//! O caminho de volta: o SSD enche a RAM do jogo, a RAM enche a placa, e ele segue de onde parou.
//!
//! Os lotes voltam do último para o primeiro, lidos adiante enquanto a placa recebe o anterior. A
//! cópia que fica na RAM não serve mais depois que a placa pegou, e é devolvida no caminho.
use crate::{arquivo::{Arquivo, Rec}, erro, falta, guardar::{resumo, resumo_do_bloco, COMUM, VARRIDA}, jogo::*, placa, ponte::*, R};
use std::{collections::{BTreeMap, HashMap}, path::Path, sync::{atomic::{AtomicBool, AtomicU64, Ordering::*}, mpsc}, time::Instant};

pub struct Feito { pub devolvidos: u64, pub lidos: u64, pub falhas: i32, pub total: f64 }

pub fn voltar(pid: u32, nasc: u64, caminho: &Path) -> R<Feito> {
    let mut j = Jogo::achar(pid, nasc)?;
    let r = (|| {
        if j.p().parado.load(SeqCst) == 0 { return falta(erro::NAO_GUARDADO, "o jogo não está guardado"); }
        let arq = Arquivo::abrir(caminho, false)?;
        let Some((c, r)) = arq.indice() else { return falta(erro::DISCO, "o arquivo do jogo não confere") };
        if (c.pid, c.nasceu) != (pid as u64, nasc) { return falta(erro::DISCO, "o arquivo é de outro jogo"); }
        j.abrir_passagem(pid, nasc)?;
        j.me_apresento()?;
        if !j.descongelar() { return falta(erro::SEM_PECA, "o Windows não soltou o jogo"); }
        j.pede(cmd::CHEGUEI)?;
        devolver(&j, &arq, r, c.lotes as i32, true)
    })();
    // Sem a memória dele de volta, o jogo não tem como seguir.
    match r {
        Err(mut e) if e.codigo != erro::NAO_GUARDADO => {
            j.encerrar();
            e.codigo = erro::PERDIDO;
            Err(e)
        }
        r => r,
    }
}

/// Uma leitura do disco: os registros `i..i+n`, que estão juntos em `pos..pos+t`.
#[derive(Debug, PartialEq)]
struct Leitura { i: usize, n: usize, pos: u64, t: usize }
/// Junta os vizinhos numa leitura só, de até 4 MB lidos e 4 MB abertos.
fn leituras(l: &[Rec]) -> Vec<Leitura> {
    const P: u64 = PG as u64;
    let (mut v, mut cru) = (Vec::<Leitura>::new(), 0);
    for (i, r) in l.iter().enumerate() {
        let (a, z) = (r.pos & !(P - 1), (r.pos + r.ctam as u64).next_multiple_of(P));
        match v.last_mut() {
            Some(u) if a <= u.pos + u.t as u64 + (64 << 10) && z - u.pos <= T as u64 && cru + r.cru() <= T => {
                cru += r.cru();
                u.n += 1;
                u.t = u.t.max((z - u.pos) as usize);
            }
            _ => { v.push(Leitura { i, n: 1, pos: a, t: (z - a) as usize }); cru = r.cru(); }
        }
    }
    v
}

/// `vivas`: o que o jogo tem agora, em ordem. O que o Windows apagou depois da foto era sobra da placa.
struct Volta<'a> { j: &'a Jogo, arq: &'a Arquivo, por: BTreeMap<i32, Vec<Rec>>, vivas: Vec<Faixa>, sumidos: AtomicU64, devolvidos: AtomicU64, lidos: AtomicU64 }
impl Volta<'_> {
    fn viva(&self, a: u64) -> bool {
        let i = self.vivas.partition_point(|f| f.a <= a);
        i > 0 && a < self.vivas[i - 1].fim()
    }
    /// Um lote, do disco para os lugares dele. Cada bloco é conferido antes de entrar no jogo.
    fn lote(&self, q: i32) -> R<()> {
        let Some(l) = self.por.get(&q) else { return Ok(()) };
        self.j.todos(&leituras(l), NAJ, |_, x, m| {
            let Mesa { eu, saida, .. } = m;
            let lido = &mut saida[..x.t];
            self.arq.le(lido, x.pos)?;
            self.lidos.fetch_add(x.t as u64, Relaxed);
            let (faixa, mut pecas, mut o) = (self.j.faixa(*eu), Vec::<Peca>::with_capacity(1024), 0);
            for r in &l[x.i..x.i + x.n] {
                let (de, cru) = (&lido[(r.pos - x.pos) as usize..][..r.ctam as usize], r.cru());
                let para = &mut faixa[o..o + cru];
                if r.ctam as usize == cru { para.copy_from_slice(de); }
                else if lz4_flex::block::decompress_into(de, para).ok() != Some(cru) { return falta(erro::DISCO, "um bloco não abriu"); }
                let mut hs = [0u64; 16];
                for (h, p) in hs.iter_mut().zip(para.chunks_exact(PG)) { *h = resumo(p); }
                if resumo_do_bloco(&hs[..cru / PG]) != r.h { return falta(erro::DISCO, "um bloco voltou diferente do disco"); }
                for bit in (0..16).filter(|b| r.tem >> b & 1 != 0) {
                    let onde = r.onde + (bit * PG) as u64;
                    if r.vale >> bit & 1 != 0 && !self.viva(onde) { self.sumidos.fetch_add(1, Relaxed); }
                    else if r.vale >> bit & 1 != 0 {
                        match pecas.last_mut() {
                            Some(u) if u.onde + u.n as u64 == onde && (u.o + u.n) as usize == o => u.n += PG as u32,
                            _ => pecas.push(Peca { onde, o: o as u32, n: PG as u32 }),
                        }
                        self.devolvidos.fetch_add(PG as u64, Relaxed);
                    }
                    o += PG;
                }
            }
            self.j.espalha(*eu, &pecas)
        })
    }
}

/// O que da RAM serve só de cópia da placa, por lote que a leva. Um bloco com páginas de dois lotes
/// espera o último dos dois; os que têm memória do próprio jogo ficam de fora.
fn copias(por: &BTreeMap<i32, Vec<Rec>>, lotes: i32) -> Vec<Vec<u64>> {
    let mut dono = HashMap::<u64, i32>::new();
    for (q, l) in por { for r in l.iter().filter(|r| r.vale != 0) {
        // Os lotes voltam do maior para o menor: o último a precisar do bloco é o menor.
        dono.entry(r.onde).and_modify(|d| *d = (*d).min(*q)).or_insert(*q);
    } }
    let mut v = vec![Vec::new(); lotes.max(1) as usize];
    for (a, q) in dono { if q > 0 { v[q as usize].push(a); } }
    for l in &mut v { l.sort_unstable(); }
    v
}
/// Os blocos dentro das regiões que ainda existem.
fn dentro(blocos: &[u64], regioes: &[Faixa]) -> Vec<Faixa> {
    let (mut z, mut k) = (Vec::<Faixa>::new(), 0);
    for &a in blocos {
        let fim = a + BK as u64;
        while k < regioes.len() && regioes[k].fim() <= a { k += 1; }
        for r in regioes[k..].iter().take_while(|r| r.a < fim) {
            let (p, f) = (a.max(r.a), fim.min(r.fim()));
            // O descarte não atravessa de uma região para a outra.
            match z.last_mut() {
                Some(u) if u.fim() == p && p != r.a && u.n < T as u64 => u.n += f - p,
                _ => z.push(Faixa { a: p, n: f - p }),
            }
        }
    }
    z
}

/// Devolve tudo e solta o jogo. Sem `limpa`, a cópia da placa fica na RAM: é o desfazer.
pub fn devolver(j: &Jogo, arq: &Arquivo, regs: Vec<Rec>, lotes: i32, limpa: bool) -> R<Feito> {
    let t = Instant::now();
    let mut por = BTreeMap::<i32, Vec<Rec>>::new();
    let tudo: u64 = regs.iter().map(|r| r.vale.count_ones() as u64 * PG as u64).sum();
    for r in regs { por.entry(r.lote).or_default().push(r); }
    for l in por.values_mut() { l.sort_unstable_by_key(|r| r.pos); }
    let mut vivas = [j.regioes_de(Tipo::Comum, 0), j.regioes_de(Tipo::DaPlaca, 0)].concat();
    vivas.sort_unstable_by_key(|f| f.a);
    let v = Volta { j, arq, por, vivas, sumidos: AtomicU64::new(0), devolvidos: AtomicU64::new(0), lidos: AtomicU64::new(0) };
    // Com pouca RAM, a comum espera as cópias da placa saírem.
    let juntas = livre() > tudo as f64 / GB + 3.0;
    /* A FAXINA SÓ COM A PLACA FOLGADA. Cheia, ela aceita o jogo e deixa parte dele morando na RAM: a
     * "cópia" de lá é a única que existe, e zerá-la estragaria as texturas. */
    j.p().limpa.store(0, SeqCst);
    let folga = if std::env::var_os("MATRIX_RETOMAR_TESTE").is_some() { 0.0 } else { 768.0 };
    let quer = j.p().da_placa.load(SeqCst) as f64 / 1_048_576.0 + folga;
    let limpa = std::thread::scope(|s| {
        let cabe = s.spawn(|| limpa && placa::vazios(j.p().placa.load(SeqCst)) >= quer);
        v.lote(VARRIDA).and_then(|_| v.lote(0)).map(|_| cabe.join().unwrap())
    })?;
    let antes = t.elapsed().as_secs_f64();
    let copias = copias(&v.por, lotes);
    let regioes = j.regioes(Tipo::DaPlaca);
    let faxina = |q: i32| -> R<()> {
        j.todos(&dentro(&copias[q as usize], &regioes), NAJ, |_, x, m| {
            // Zerada antes: na próxima vez nem precisa ser lida de novo.
            j.manda(m.eu, op::ZERAR, x.a, x.n)?;
            j.manda(m.eu, op::SOLTAR, x.a, x.n)
        })
    };
    let (mut falhas, mut inteiros, desistiu) = (0, limpa, AtomicBool::new(false));
    std::thread::scope(|s| -> R<()> {
        let (avisa, pronto) = mpsc::channel::<()>();
        let (v, desistiu, faxina) = (&v, &desistiu, &faxina);
        let mut leitor = Some(s.spawn(move || -> R<()> {
            for q in (1..lotes).rev() {
                if desistiu.load(Relaxed) { return Ok(()); }
                v.lote(q)?;
                let _ = avisa.send(());
            }
            if juntas { v.lote(COMUM)?; }
            Ok(())
        }));
        let mut limpando: Option<std::thread::ScopedJoinHandle<R<()>>> = None;
        for q in (0..lotes).rev() {
            // O leitor sumiu sem avisar: o erro está com ele.
            if q > 0 && pronto.recv().is_err() { break; }
            match j.devolver(q) {
                Ok((n, inteiro)) => {
                    if n != 0 { eprintln!("  a placa recusou {n} do lote {q}"); }
                    falhas += n;
                    inteiros &= q == 0 || inteiro && n == 0;
                }
                Err(e) => { desistiu.store(true, Relaxed); return Err(e); }
            }
            // Um lote de atraso: o resto de um pode ter sido guardado junto do seguinte.
            if inteiros && q > 0 && q + 1 < lotes {
                if let Some(l) = leitor.take() { l.join().unwrap()?; }
                if let Some(l) = limpando.take() { l.join().unwrap()?; }
                limpando = Some(s.spawn(move || faxina(q + 1)));
            }
        }
        if let Some(l) = leitor.take() { l.join().unwrap()?; }
        if let Some(l) = limpando.take() { l.join().unwrap()?; }
        Ok(())
    })?;
    if inteiros && lotes > 1 { faxina(1)?; }
    j.p().limpa.store(i32::from(inteiros), SeqCst);
    if !juntas { v.lote(COMUM)?; }
    j.seguir()?;
    let f = Feito { devolvidos: v.devolvidos.load(Relaxed), lidos: v.lidos.load(Relaxed), falhas, total: t.elapsed().as_secs_f64() };
    eprintln!("voltou em {:.2} s (antes da placa {antes:.2}); {lotes} lotes, juntas={juntas}, faxina={inteiros}, {} páginas já não existiam; RAM livre {:.1} GB", f.total, v.sumidos.load(Relaxed), livre());
    Ok(f)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn rec(onde: u64, pos: u64, ctam: u32, tem: u16, lote: i32) -> Rec { Rec { onde, pos, ctam, tem, vale: tem, lote, ..Default::default() } }

    #[test]
    fn os_vizinhos_viram_uma_leitura_so() {
        let l = [rec(0, 4096, 1000, 0xFFFF, 1), rec(65536, 5104, 2000, 0xFFFF, 1), rec(131072, 10 << 20, 4096, 1, 1)];
        assert_eq!(leituras(&l), [Leitura { i: 0, n: 2, pos: 4096, t: 4096 }, Leitura { i: 2, n: 1, pos: 10 << 20, t: 4096 }]);
        // Nunca mais do que cabe na faixa de um ajudante, mesmo que no disco seja pouco.
        let muitos: Vec<Rec> = (0..200).map(|i| rec(i * 65536, 4096 + i * 100, 90, 0xFFFF, 1)).collect();
        for x in leituras(&muitos) { assert!(x.n * BK <= T); }
    }
    #[test]
    fn a_copia_so_sai_depois_do_ultimo_lote_que_a_usa() {
        let mut por = BTreeMap::<i32, Vec<Rec>>::new();
        for r in [rec(0, 0, 1, 1, 3), rec(0, 0, 1, 2, 2), rec(65536, 0, 1, 1, 3), rec(131072, 0, 1, 1, 3), rec(131072, 0, 1, 2, VARRIDA), rec(196608, 0, 1, 1, 0)] {
            por.entry(r.lote).or_default().push(r);
        }
        assert_eq!(copias(&por, 4), [vec![], vec![], vec![0], vec![65536]]);
        // E não passa de uma região para a outra, mesmo encostadas.
        let r = [Faixa { a: 0, n: 65536 + 4096 }, Faixa { a: 65536 + 4096, n: 65536 }];
        assert_eq!(dentro(&[0, 65536], &r), [Faixa { a: 0, n: 69632 }, Faixa { a: 69632, n: 61440 }]);
    }
}
