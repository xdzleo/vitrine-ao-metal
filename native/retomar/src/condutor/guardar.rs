//! O jogo inteiro para o SSD: a memória da placa vira RAM, a RAM vira arquivo, em lotes, para nunca
//! precisar dos dois tamanhos ao mesmo tempo.
//!
//! CADA PÁGINA TEM UM DONO SÓ: o conteúdo mais novo dela que não seja zero. No fim tudo é lido de
//! novo até não haver diferença nenhuma, e só então a memória é solta de vez.
use crate::{arquivo::{Arquivo, Rec}, erro, falta, jogo::*, placa::Placa, ponte::*, voltar, Erro, R};
use std::{collections::HashMap, path::Path, sync::{atomic::{AtomicU64, Ordering::*}, Arc, Mutex}, time::Instant};
use twox_hash::{XxHash3_128, XxHash3_64};
use windows_sys::Win32::System::ProcessStatus::*;

/// Lotes que não são da placa: a RAM comum do jogo, e o que mudou no caminho (volta antes de tudo).
pub const COMUM: i32 = -1;
pub const VARRIDA: i32 = -2;
const PPB: usize = T / PG;
/// GB de RAM livre para começar: a placa esvazia passando por ela. Um jogo pequeno cabe em menos.
const RAM_MINIMA: f64 = 6.0;
const FOLGA_DA_RAM: f64 = 2.5;

/// Um pedaço de 4 MB do jogo.
struct Bloco {
    /// O resumo de cada página: 0 nunca vista, 1 vista zerada.
    h: [u64; PPB],
    /// O registro que a guarda.
    r: [u32; PPB],
    /// Já solta: se ninguém mexeu desde então, está vazia.
    solta: [bool; PPB],
    regs: Vec<Rec>,
}
#[derive(Clone, Copy, PartialEq)]
enum Quais { Novas, Todas, SemConteudo }

struct Foto<'a> {
    j: &'a Jogo,
    arq: &'a Arquivo,
    blocos: Mutex<HashMap<u64, Arc<Mutex<Bloco>>>>,
    regioes: Mutex<HashMap<Tipo, Vec<Faixa>>>,
    /// Lê até o que tem certeza de estar vazio.
    desconfia: bool,
    novos: AtomicU64,
    gravados: AtomicU64,
    mudaram: AtomicU64,
}

pub fn resumo(p: &[u8]) -> u64 { XxHash3_64::oneshot(p).max(2) }
pub fn resumo_do_bloco(h: &[u64]) -> [u64; 2] {
    let r = XxHash3_128::oneshot(unsafe { std::slice::from_raw_parts(h.as_ptr().cast(), std::mem::size_of_val(h)) });
    [r as u64, (r >> 64) as u64]
}
fn zerada(p: &[u8]) -> bool {
    let (_, m, _) = unsafe { p.align_to::<[u64; 16]>() };
    m.iter().all(|c| c.iter().fold(0, |a, b| a | b) == 0)
}
/// Corta uma região nas divisas de 4 MB.
fn cortes(v: &[Faixa]) -> Vec<Faixa> {
    let mut q = Vec::new();
    for x in v {
        let mut a = x.a;
        while a < x.fim() {
            let f = ((a / T as u64 + 1) * T as u64).min(x.fim());
            q.push(Faixa { a, n: f - a });
            a = f;
        }
    }
    q
}

impl Foto<'_> {
    fn bloco(&self, a: u64) -> Arc<Mutex<Bloco>> {
        self.blocos.lock().unwrap().entry(a / T as u64)
            .or_insert_with(|| Arc::new(Mutex::new(Bloco { h: [0; PPB], r: [0; PPB], solta: [false; PPB], regs: Vec::new() }))).clone()
    }
    fn da(&self, t: Tipo) -> Vec<Faixa> { self.regioes.lock().unwrap().entry(t).or_insert_with(|| self.j.regioes(t)).clone() }

    /// As páginas que existem de verdade, pelo que o Windows diz de cada uma.
    fn existem(&self, t: Tipo, quais: Quais) -> R<Vec<Faixa>> {
        let q = cortes(&self.da(t));
        let saida: Vec<Mutex<Vec<Faixa>>> = q.iter().map(|_| Mutex::new(Vec::new())).collect();
        self.j.todos(&q, NAJ, |i, x, m| {
            let n = x.n as usize / PG;
            let w = unsafe { std::slice::from_raw_parts_mut(m.saida.as_mut_ptr() as *mut PSAPI_WORKING_SET_EX_INFORMATION, n) };
            for (k, w) in w.iter_mut().enumerate() { w.VirtualAddress = (x.a + (k * PG) as u64) as *mut _; }
            if unsafe { K32QueryWorkingSetEx(self.j.h, w.as_mut_ptr().cast(), std::mem::size_of_val(w) as u32) } == 0 {
                return falta(erro::MEMORIA, "o Windows não disse que memória o jogo tem");
            }
            let b = self.bloco(x.a);
            let b = b.lock().unwrap();
            let b0 = x.a as usize % T / PG;
            let mut s = saida[i].lock().unwrap();
            for (k, w) in w.iter().enumerate() {
                let f = unsafe { w.VirtualAttributes.Flags } as u64;
                // Dentro do jogo; ou fora dele, mas ainda na RAM (1) ou no arquivo de paginação (2).
                let (dentro, fora, alterada) = (f & 1 != 0, f >> 22 & 3, f >> 27 & 1 != 0);
                if !dentro && fora == 0 { continue; }
                if !self.desconfia && !dentro && fora == 1 && !alterada && b.solta[b0 + k] { continue; }
                let h = b.h[b0 + k];
                if match quais { Quais::Todas => true, Quais::Novas => h == 0, Quais::SemConteudo => h <= 1 } {
                    junta(&mut s, Faixa { a: x.a + (k * PG) as u64, n: PG as u64 });
                }
            }
            Ok(())
        })?;
        Ok(saida.into_iter().flat_map(|m| m.into_inner().unwrap()).collect())
    }

    /// Lê, resume, comprime e grava. Com `solta`, devolve a RAM logo em seguida.
    fn grava(&self, v: &[Faixa], lote: i32, solta: bool) -> R<()> {
        // Antes do primeiro descarte: daqui em diante, sem o arquivo não há como seguir.
        if solta { self.j.p().sem_volta.store(1, SeqCst); }
        self.j.todos(v, NAJ, |_, x, m| self.pedaco(*x, lote, solta, m))
    }
    fn pedaco(&self, x: Faixa, lote: i32, solta: bool, m: &mut Mesa) -> R<()> {
        let Mesa { eu, crua, saida, bloco } = m;
        let dados = self.j.le(*eu, x, crua)?;
        let (b0, np) = (x.a as usize % T / PG, x.n as usize / PG);
        let pagina = |k: usize| &dados[k * PG..(k + 1) * PG];
        let mut hs = [0u64; PPB];
        for k in 0..np { hs[k] = if zerada(pagina(k)) { 1 } else { resumo(pagina(k)) }; }

        let guarda = self.bloco(x.a);
        let mut sai = Vec::new();
        {
            let mut b = guarda.lock().unwrap();
            let b = &mut *b;
            let (mut novos, mut o) = (Vec::<(Rec, bool)>::new(), 0usize);
            let mut k = 0;
            while k < np {
                let ini = (x.a + (k * PG) as u64) & !(BK as u64 - 1);
                let ate = (((ini + BK as u64 - x.a) / PG as u64) as usize).min(np);
                let mut r = Rec { onde: ini, lote, ..Default::default() };
                let (mut quais, mut n) = ([0usize; 16], 0);
                for p in k..ate {
                    let onde = x.a + (p * PG) as u64;
                    let velho = &mut b.h[b0 + p];
                    // Uma página que zerou depois de guardada fica com o último conteúdo que teve.
                    if hs[p] == 1 && *velho == 0 { *velho = 1; }
                    if solta && hs[p] != 1 { junta(&mut sai, Faixa { a: onde, n: PG as u64 }); }
                    if hs[p] == 1 || *velho == hs[p] { continue; }
                    let bit = 1u16 << ((onde - ini) / PG as u64);
                    if *velho > 1 {
                        let dono = b.r[b0 + p] as usize;
                        let dono = if dono < b.regs.len() { &mut b.regs[dono] } else { &mut novos[dono - b.regs.len()].0 };
                        dono.vale &= !bit;
                        self.mudaram.fetch_add(1, Relaxed);
                    }
                    *velho = hs[p];
                    b.r[b0 + p] = (b.regs.len() + novos.len()) as u32;
                    r.tem |= bit;
                    quais[n] = p;
                    n += 1;
                }
                k = ate;
                if n == 0 { continue; }
                r.vale = r.tem;
                r.h = resumo_do_bloco(&std::array::from_fn::<u64, 16, _>(|i| if i < n { hs[quais[i]] } else { 0 })[..n]);
                self.novos.fetch_add((n * PG) as u64, Relaxed);
                if let Some((pos, ctam)) = self.arq.igual(r.h, n) {
                    (r.pos, r.ctam) = (pos, ctam);
                    novos.push((r, false));
                    continue;
                }
                let cru: &[u8] = if quais[n - 1] - quais[0] == n - 1 { &dados[quais[0] * PG..(quais[0] + n) * PG] } else {
                    for i in 0..n { bloco[i * PG..(i + 1) * PG].copy_from_slice(pagina(quais[i])); }
                    &bloco[..n * PG]
                };
                let c = match lz4_flex::block::compress_into(cru, &mut saida[o..]) {
                    Ok(c) if c <= cru.len() - cru.len() / 16 => c,
                    _ => { saida[o..o + cru.len()].copy_from_slice(cru); cru.len() }
                };
                (r.pos, r.ctam) = (o as u64, c as u32);
                novos.push((r, true));
                o = (o + c).next_multiple_of(16);
            }
            if o > 0 {
                let n = o.next_multiple_of(PG);
                let pos = self.arq.vaga(n as u64);
                self.arq.grava(&saida[..n], pos)?;
                self.gravados.fetch_add(n as u64, Relaxed);
                for (r, meu) in &mut novos { if *meu { r.pos += pos; } }
            }
            b.regs.extend(novos.into_iter().map(|n| n.0));
        }
        for s in sai {
            self.j.manda(*eu, op::SOLTAR, s.a, s.n)?;
            let k = s.a as usize % T / PG;
            guarda.lock().unwrap().solta[k..k + s.n as usize / PG].fill(true);
        }
        Ok(())
    }
    /// Solta tudo de um tipo. Só com o tipo inteiro já guardado, e nada chegando da placa.
    fn solta_tudo(&self, t: Tipo) -> R<()> {
        self.j.p().sem_volta.store(1, SeqCst);
        let v = self.da(t);
        for x in cortes(&v) {
            if let Some(b) = self.blocos.lock().unwrap().get(&(x.a / T as u64)) {
                let k = x.a as usize % T / PG;
                b.lock().unwrap().solta[k..k + x.n as usize / PG].fill(true);
            }
        }
        self.j.solta_tudo(&v)
    }
    fn ler_comum(&self) -> R<()> {
        self.grava(&self.existem(Tipo::Comum, Quais::Todas)?, COMUM, false)?;
        self.solta_tudo(Tipo::Comum)
    }
    fn registros(&self) -> Vec<Rec> {
        self.blocos.lock().unwrap().values().flat_map(|b| b.lock().unwrap().regs.iter().filter(|r| r.vale != 0).copied().collect::<Vec<_>>()).collect()
    }
}

pub struct Feito { pub novos: u64, pub gravados: u64, pub arquivo: u64, pub vivo: u64, pub parar: f64, pub placa_livre: f64, pub total: f64 }

/// As panes de mentira da `prova.ps1`: `falha-…` dá erro naquele ponto, `cai-…` derruba o condutor.
fn pane(prova: &str, ponto: &str) -> R<()> {
    match prova.split_once('-') {
        Some(("falha", p)) if p == ponto => falta(erro::DISCO, "pane de mentira"),
        Some(("cai", p)) if p == ponto => std::process::abort(),
        _ => Ok(()),
    }
}

/// `prova`: "confere" lê até o que tem certeza de estar vazio; as outras, ver `pane`.
pub fn guardar(pid: u32, nasc: u64, caminho: &Path, prova: &str) -> R<Feito> {
    let t = Instant::now();
    let ram = livre();
    let mut j = Jogo::achar(pid, nasc)?;
    let tudo_dele = privada(&j);
    let precisa = (FOLGA_DA_RAM + tudo_dele).min(RAM_MINIMA);
    if ram < precisa { return falta(erro::POUCA_RAM, format!("só {ram:.1} GB de RAM livre, e precisa de {precisa:.1}")); }
    cabe_no_disco(tudo_dele, caminho)?;
    // --- preparar, com o jogo ainda andando
    j.me_apresento()?;
    j.pede(cmd::PREPARAR)?;
    if j.p().falhas.load(SeqCst) != 0 { return falta(erro::SEM_PECA, "a peça não se preparou"); }
    j.abrir_passagem(pid, nasc)?;
    let (placa, arq) = std::thread::scope(|s| {
        let p = s.spawn(|| Placa::do_jogo(pid));
        let a = Arquivo::abrir(caminho, true).map(|a| { let i = a.indice(); (a, i) });
        (p.join().unwrap(), a)
    });
    let (mut placa, (arq, velho)) = (placa?, arq?);
    let foto = Foto {
        j: &j, arq: &arq, blocos: Default::default(), regioes: Default::default(), desconfia: prova == "confere",
        novos: AtomicU64::new(0), gravados: AtomicU64::new(0), mudaram: AtomicU64::new(0),
    };
    j.p().placa.store(placa.qual(), SeqCst);
    let mut calma = false;
    if let Some((c, r)) = velho {
        arq.aproveita(&r);
        if (c.pid, c.nasceu) == (pid as u64, nasc) {
            calma = c.calma != 0;
            // A volta zerou e soltou a cópia do que mora na placa: vazia até a placa esvaziar de novo.
            let limpa = j.p().limpa.load(SeqCst) != 0;
            for r in r.iter().filter(|r| limpa && r.lote > 0) {
                let (b, k) = (foto.bloco(r.onde), r.onde as usize % T / PG);
                for q in 0..16 { if r.vale >> q & 1 != 0 { b.lock().unwrap().solta[k + q] = true; } }
            }
        }
    }
    let preparar = t.elapsed().as_secs_f64();
    // --- parar
    let t1 = Instant::now();
    j.pede(cmd::PARAR)?;
    if j.p().parado.load(SeqCst) == 0 {
        let m = j.p().motivo.load(SeqCst);
        return Err(Erro { codigo: erro::NAO_PAROU + m, texto: format!("o jogo não parou, motivo {m}") });
    }
    let parar = t1.elapsed().as_secs_f64();
    let mut lotes = 0;
    let r = tudo(&foto, &mut placa, &mut lotes, calma, t1, prova).and_then(|(placa_livre, calma)| {
        let regs = foto.registros();
        let arquivo = arq.grava_indice(pid, nasc, lotes, calma, &regs)?;
        j.pede(cmd::GUARDADO)?;
        Ok(Feito {
            novos: foto.novos.load(Relaxed), gravados: foto.gravados.load(Relaxed), arquivo,
            vivo: regs.iter().map(|r| r.ctam as u64).sum(), parar, placa_livre, total: 0.0,
        })
    });
    match r {
        Ok(mut f) => {
            if !j.congelar() { eprintln!("o Windows não suspendeu o jogo; ele continua parado pela peça"); }
            unsafe { K32EmptyWorkingSet(j.h); }
            f.total = t.elapsed().as_secs_f64();
            eprintln!("preparar {preparar:.2}, parar {parar:.2}, placa livre em {:.2}; RAM livre {ram:.1} -> {:.1} GB", f.placa_livre, livre());
            Ok(f)
        }
        Err(e) => { placa.solta(); Err(desfaz(&j, &arq, &foto, lotes, e)) }
    }
}

/// GB que o jogo tem, contando o da placa.
fn privada(j: &Jogo) -> f64 {
    let mut m: PROCESS_MEMORY_COUNTERS_EX = unsafe { std::mem::zeroed() };
    m.cb = std::mem::size_of_val(&m) as u32;
    unsafe { K32GetProcessMemoryInfo(j.h, (&raw mut m).cast(), m.cb); }
    m.PrivateUsage as f64 / GB
}
/// O pior caso é tudo o que o jogo tem, sem comprimir nada.
fn cabe_no_disco(tudo_dele: f64, caminho: &Path) -> R<()> {
    use std::os::windows::ffi::OsStrExt;
    let pasta: Vec<u16> = caminho.parent().unwrap_or(caminho).as_os_str().encode_wide().chain([0]).collect();
    let mut sobra = 0;
    if unsafe { windows_sys::Win32::Storage::FileSystem::GetDiskFreeSpaceExW(pasta.as_ptr(), &mut sobra, std::ptr::null_mut(), std::ptr::null_mut()) } == 0 {
        return falta(erro::DISCO, "sem a pasta dos jogos guardados");
    }
    let (sobra, quer) = (sobra as f64 / GB + std::fs::metadata(caminho).map_or(0.0, |m| m.len() as f64 / GB), tudo_dele + 10.0);
    if sobra < quer { return falta(erro::DISCO_CHEIO, format!("o disco tem {sobra:.0} GB e o jogo pode precisar de {quer:.0}")); }
    Ok(())
}

/// O caminho todo, com o jogo parado. Devolve quando a placa ficou livre, e se a RAM comum ficou
/// quieta enquanto ela esvaziava.
fn tudo(f: &Foto, placa: &mut Placa, lotes: &mut i32, calma: bool, t1: Instant, prova: &str) -> R<(f64, bool)> {
    const LOTE: f64 = 4.5;
    let (j, p) = (f.j, f.j.p());
    // Se da outra vez a placa não mexeu na RAM comum, as duas vão juntas. Senão, a RAM vai antes.
    let juntas = calma && livre() > 9.0;
    if !juntas { f.ler_comum()?; }
    let (mut placa_livre, mut teto, mut comum_foi) = (0.0, 1.2, !juntas);
    loop {
        // Os primeiros são pequenos: quanto antes a RAM comum sair, mais cabe nos seguintes.
        let quer = if *lotes == 0 { LOTE } else { teto *= 2.0; LOTE.min(teto / 2.0) };
        p.bytes.store((quer.min((livre() - 4.0) * 0.9).max(1.0) * GB) as i64, SeqCst);
        j.pede(cmd::SOLTAR)?;
        let (lote, da_placa, fim) = (p.lote.load(SeqCst), p.vram.load(SeqCst) != 0, p.fim.load(SeqCst) != 0);
        let mb = p.bytes.load(SeqCst) as f64 / 1_048_576.0;
        *lotes = lote + 1;
        if p.falhas.load(SeqCst) != 0 { eprintln!("  a placa recusou soltar {}", p.falhas.load(SeqCst)); }
        let t3 = Instant::now();
        let antes = placa.do_jogo_nela();
        placa.deixou(mb);
        let ao_lado = da_placa && !comum_foi;
        std::thread::scope(|s| {
            let ram = ao_lado.then(|| s.spawn(|| f.ler_comum()));
            if da_placa && p.n.load(SeqCst) != 0 {
                placa.empurra(if fim { 100.0 } else { antes - mb * 0.97 }, if fim { 512.0 } else { 0.0 });
            }
            if fim { placa.solta(); placa_livre = t1.elapsed().as_secs_f64(); }
            ram.map_or(Ok(()), |r| r.join().unwrap())
        })?;
        comum_foi |= ao_lado;
        // O Windows cria e apaga memória do jogo enquanto a placa esvazia.
        f.regioes.lock().unwrap().remove(&Tipo::DaPlaca);
        let t4 = Instant::now();
        let (g0, n0) = (f.gravados.load(Relaxed), f.novos.load(Relaxed));
        let sobrou = placa.do_jogo_nela();
        let aperta = !fim && livre() < sobrou / 1024.0 + 4.0;
        f.grava(&f.existem(Tipo::DaPlaca, if da_placa { Quais::SemConteudo } else { Quais::Novas })?, lote, aperta)?;
        eprintln!("  lote {lote}: {} peças, {mb:.0} MB; placa {antes:.0} -> {sobrou:.0} em {:.2} s; {:.0} MB novos, {:.0} gravados em {:.2} s; RAM livre {:.1}",
            p.n.load(SeqCst), (t4 - t3).as_secs_f64(), (f.novos.load(Relaxed) - n0) as f64 / 1_048_576.0, (f.gravados.load(Relaxed) - g0) as f64 / 1_048_576.0, t4.elapsed().as_secs_f64(), livre());
        if fim { break; }
    }
    pane(prova, "cedo")?;
    if !comum_foi { f.ler_comum()?; }
    // --- conferir: de novo, até não haver diferença
    let n0 = f.novos.load(Relaxed);
    f.grava(&f.existem(Tipo::Comum, Quais::Todas)?, VARRIDA, false)?;
    let calma = f.novos.load(Relaxed) - n0 < 1 << 20;
    if !calma {
        eprintln!("  a RAM comum mudou enquanto a placa esvaziava: volta antes dela");
        for b in f.blocos.lock().unwrap().values() {
            for r in b.lock().unwrap().regs.iter_mut().filter(|r| r.lote == COMUM) { r.lote = VARRIDA; }
        }
    }
    let mut vez = 0;
    loop {
        let (n, m) = (f.novos.load(Relaxed), f.mudaram.load(Relaxed));
        f.grava(&f.existem(Tipo::DaPlaca, Quais::Todas)?, VARRIDA, false)?;
        let dif = f.novos.load(Relaxed) - n;
        if vez > 0 || dif > 0 { eprintln!("  conferência {}: {} KB novos, {} páginas mudadas", vez + 1, dif >> 10, f.mudaram.load(Relaxed) - m); }
        if dif == 0 { break; }
        vez += 1;
        if vez == 8 { return falta(erro::NAO_CONFERE, "a memória do jogo não para de mudar"); }
    }
    f.solta_tudo(Tipo::Comum)?;
    f.solta_tudo(Tipo::DaPlaca)?;
    pane(prova, "tarde")?;
    Ok((placa_livre, calma))
}

/// Alguma coisa falhou com o jogo parado: ele volta como estava, e a pessoa nem percebe.
fn desfaz(j: &Jogo, arq: &Arquivo, f: &Foto, lotes: i32, e: Erro) -> Erro {
    eprintln!("falhou ({}), desfazendo", e.texto);
    let r = if j.p().sem_volta.load(SeqCst) == 0 {
        (0..lotes).rev().try_for_each(|q| j.devolver(q).map(|_| ())).and_then(|_| j.seguir())
    } else {
        voltar::devolver(j, arq, f.registros(), lotes, false).map(|_| ())
    };
    match r {
        Ok(()) => e,
        Err(outro) => {
            j.encerrar();
            Erro { codigo: erro::PERDIDO, texto: format!("{}; e desfazer falhou: {}", e.texto, outro.texto) }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn as_regioes_sao_cortadas_nas_divisas() {
        let t = T as u64;
        assert_eq!(cortes(&[Faixa { a: t - 4096, n: t + 8192 }]), [Faixa { a: t - 4096, n: 4096 }, Faixa { a: t, n: t }, Faixa { a: 2 * t, n: 4096 }]);
        let mut p = Paginas::novas(PG);
        assert!(zerada(&p));
        p[4095] = 1;
        assert!(!zerada(&p));
    }
}
