//! O jogo visto de fora: os pedidos à peça que mora nele, e a turma que usa os ajudantes dela.
use crate::{erro, falta, ponte::*, Erro, R};
use std::{ffi::c_void, ptr::null_mut, sync::{atomic::{AtomicBool, AtomicUsize, Ordering::*}, Mutex}, time::{Duration, Instant}};
use windows_sys::Win32::{Foundation::*, System::{Diagnostics::Debug::ReadProcessMemory, Memory::*, SystemInformation::*, Threading::*}};

#[link(name = "ntdll")]
extern "system" {
    fn NtSuspendProcess(p: HANDLE) -> i32;
    fn NtResumeProcess(p: HANDLE) -> i32;
}

pub const GB: f64 = 1_073_741_824.0;
/// RAM livre no PC, em GB.
pub fn livre() -> f64 {
    let mut m: MEMORYSTATUSEX = unsafe { std::mem::zeroed() };
    m.dwLength = std::mem::size_of::<MEMORYSTATUSEX>() as u32;
    unsafe { GlobalMemoryStatusEx(&mut m) };
    m.ullAvailPhys as f64 / GB
}

/// Memória alinhada em página: o disco sem cache só aceita assim.
pub struct Paginas(*mut u8, usize);
unsafe impl Send for Paginas {}
impl Paginas {
    pub fn novas(n: usize) -> Self {
        let p = unsafe { VirtualAlloc(null_mut(), n, MEM_COMMIT | MEM_RESERVE, PAGE_READWRITE) } as *mut u8;
        assert!(!p.is_null(), "sem memória para o condutor");
        Self(p, n)
    }
}
impl std::ops::Deref for Paginas { type Target = [u8]; fn deref(&self) -> &[u8] { unsafe { std::slice::from_raw_parts(self.0, self.1) } } }
impl std::ops::DerefMut for Paginas { fn deref_mut(&mut self) -> &mut [u8] { unsafe { std::slice::from_raw_parts_mut(self.0, self.1) } } }
impl Drop for Paginas { fn drop(&mut self) { unsafe { VirtualFree(self.0.cast(), 0, MEM_RELEASE); } } }

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Faixa { pub a: u64, pub n: u64 }
impl Faixa { pub fn fim(&self) -> u64 { self.a + self.n } }

/// Emenda `f` na última se elas se encostam.
pub fn junta(v: &mut Vec<Faixa>, f: Faixa) {
    match v.last_mut() { Some(u) if u.fim() == f.a => u.n += f.n, _ => v.push(f) }
}

/// Onde cada trabalhador trabalha: a mesa dele fica de uma turma para a outra.
pub struct Mesa { pub eu: usize, pub crua: Paginas, pub saida: Paginas, pub bloco: Paginas }

/// Que memória do jogo: a comum dele, ou a que a placa também lê.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Tipo { Comum, DaPlaca }

pub struct Jogo {
    pub h: HANDLE,
    ponte: *const Ponte,
    copia: *mut u8,
    pede: HANDLE,
    ok: HANDLE,
    chama: [HANDLE; NAJ],
    feito: [HANDLE; NAJ],
    mesas: Vec<Mutex<Mesa>>,
}
unsafe impl Send for Jogo {}
unsafe impl Sync for Jogo {}

impl Jogo {
    pub fn achar(pid: u32, nasc: u64) -> R<Self> {
        unsafe {
            let h = OpenProcess(PROCESS_ALL_ACCESS, 0, pid);
            if h.is_null() || nasceu(h) != nasc { return falta(erro::IDENTIDADE, "o jogo não é mais o mesmo"); }
            let m = OpenFileMappingW(FILE_MAP_ALL_ACCESS, 0, nome(pid, nasc, "").as_ptr());
            if m.is_null() { return falta(erro::SEM_PECA, "a peça não está no jogo"); }
            let ponte = MapViewOfFile(m, FILE_MAP_ALL_ACCESS, 0, 0, 0).Value as *const Ponte;
            if ponte.is_null() { return falta(erro::SEM_PECA, "a peça não abriu"); }
            let j = Self {
                h, ponte, copia: null_mut(), pede: evento(pid, nasc, ".pede")?, ok: evento(pid, nasc, ".ok")?,
                chama: [null_mut(); NAJ], feito: [null_mut(); NAJ],
                mesas: (0..NAJ).map(|eu| Mutex::new(Mesa { eu, crua: Paginas::novas(T), saida: Paginas::novas(T + T / 4), bloco: Paginas::novas(BK) })).collect(),
            };
            let p = j.p();
            if p.magica.load(Acquire) != MAGICA || p.versao.load(Acquire) != VERSAO || p.pronta.load(Acquire) != 1 {
                return falta(erro::SEM_PECA, "a peça do jogo é de outra versão, ou não ficou pronta");
            }
            Ok(j)
        }
    }
    pub fn p(&self) -> &Ponte { unsafe { &*self.ponte } }

    /// A memória de passagem e os ajudantes: só existem depois de `cmd::PREPARAR`.
    pub fn abrir_passagem(&mut self, pid: u32, nasc: u64) -> R<()> {
        unsafe {
            let m = OpenFileMappingW(FILE_MAP_ALL_ACCESS, 0, nome(pid, nasc, ".copia").as_ptr());
            if m.is_null() { return falta(erro::SEM_PECA, "sem a memória de passagem"); }
            self.copia = MapViewOfFile(m, FILE_MAP_ALL_ACCESS, 0, 0, 0).Value.cast();
            CloseHandle(m);
            if self.copia.is_null() { return falta(erro::SEM_PECA, "a memória de passagem não abriu"); }
            for i in 0..NAJ {
                self.chama[i] = evento(pid, nasc, &format!(".chama{i}"))?;
                self.feito[i] = evento(pid, nasc, &format!(".feito{i}"))?;
            }
        }
        Ok(())
    }
    /// Entrega à peça um identificador deste processo: se ele cair, ela solta o jogo.
    pub fn me_apresento(&self) -> R<()> {
        let mut la = null_mut();
        let ok = unsafe { DuplicateHandle(GetCurrentProcess(), GetCurrentProcess(), self.h, &mut la, PROCESS_SYNCHRONIZE, 0, 0) };
        if ok == 0 { return falta(erro::SEM_PECA, "o jogo recusou o condutor"); }
        self.p().condutor.store(la as u64, SeqCst);
        Ok(())
    }

    pub fn pede(&self, cmd: i32) -> R<()> {
        unsafe {
            ResetEvent(self.ok);
            self.p().cmd.store(cmd, SeqCst);
            SetEvent(self.pede);
            match WaitForMultipleObjects(2, [self.ok, self.h].as_ptr(), 0, 90_000) {
                WAIT_OBJECT_0 => Ok(()),
                r if r == WAIT_OBJECT_0 + 1 => falta(erro::PERDIDO, "o jogo fechou no meio"),
                _ => falta(erro::MUDO, format!("a peça não respondeu ao pedido {cmd}")),
            }
        }
    }
    /// Põe um lote de volta na placa: quantos ela recusou, e se ele voltou inteiro para ela.
    pub fn devolver(&self, lote: i32) -> R<(i32, bool)> {
        self.p().lote.store(lote, SeqCst);
        self.pede(cmd::DEVOLVER)?;
        Ok((self.p().falhas.load(SeqCst), self.p().vram.load(SeqCst) != 0))
    }
    pub fn seguir(&self) -> R<()> { self.pede(cmd::SEGUIR) }

    pub fn congelar(&self) -> bool { unsafe { NtSuspendProcess(self.h) == 0 } }
    pub fn descongelar(&self) -> bool { unsafe { NtResumeProcess(self.h) == 0 } }
    pub fn encerrar(&self) { unsafe { TerminateProcess(self.h, 0xE000_5251); } }

    /// A faixa da memória de passagem do ajudante `eu`.
    #[allow(clippy::mut_from_ref)]
    pub fn faixa(&self, eu: usize) -> &mut [u8] { unsafe { std::slice::from_raw_parts_mut(self.copia.add(eu * T), T) } }
    /// Um pedido ao ajudante `eu`, e a espera por ele.
    pub fn manda(&self, eu: usize, op: i32, de: u64, n: u64) -> R<()> {
        let v = &self.p().vagas[eu];
        v.op.store(op, Relaxed);
        v.de.store(de, Relaxed);
        v.n.store(n, Relaxed);
        v.erro.store(0, Relaxed);
        v.estado.store(1, SeqCst);
        unsafe { SetEvent(self.chama[eu]); }
        for _ in 0..300 { if v.estado.load(Acquire) == 2 { break; } std::hint::spin_loop(); }
        let t = Instant::now();
        while v.estado.load(Acquire) != 2 {
            unsafe { WaitForSingleObject(self.feito[eu], 50); }
            if t.elapsed() > Duration::from_secs(20) { return falta(erro::MUDO, format!("o ajudante {eu} não respondeu")); }
        }
        v.estado.store(0, Release);
        if v.erro.load(Relaxed) != 0 { return falta(erro::MEMORIA, format!("a memória {de:#x}+{n:#x} recusou a operação {op}")); }
        Ok(())
    }
    /// Copia `f` do jogo. O resultado fica na faixa do ajudante ou, se ele não conseguiu, em `reserva`.
    pub fn le<'a>(&'a self, eu: usize, f: Faixa, reserva: &'a mut [u8]) -> R<&'a [u8]> {
        if self.manda(eu, op::LER, f.a, f.n).is_ok() { return Ok(&self.faixa(eu)[..f.n as usize]); }
        let mut lidos = 0;
        let ok = unsafe { ReadProcessMemory(self.h, f.a as *const c_void, reserva.as_mut_ptr().cast(), f.n as usize, &mut lidos) };
        if ok == 0 || lidos as u64 != f.n { return falta(erro::MEMORIA, format!("não li {:#x}+{:#x}", f.a, f.n)); }
        Ok(&reserva[..f.n as usize])
    }
    /// Escreve as peças da faixa do ajudante nos lugares delas.
    pub fn espalha(&self, eu: usize, pecas: &[Peca]) -> R<()> {
        if pecas.is_empty() { return Ok(()); }
        assert!(std::mem::size_of_val(pecas) <= BK);
        unsafe { std::ptr::copy_nonoverlapping(pecas.as_ptr(), self.copia.add(NAJ * T + eu * BK).cast(), pecas.len()); }
        self.manda(eu, op::ESCREVER, 0, pecas.len() as u64)
    }

    /// As regiões do jogo que entram na foto: privadas, e só as grandes. As pequenas não saem do lugar.
    pub fn regioes(&self, tipo: Tipo) -> Vec<Faixa> { self.regioes_de(tipo, 1 << 20) }
    pub fn regioes_de(&self, tipo: Tipo, menor: u64) -> Vec<Faixa> {
        let (mut r, mut p) = (Vec::new(), 0u64);
        let (ma, mn) = (self.p().minha.load(Relaxed), self.p().minha_n.load(Relaxed));
        let mut m: MEMORY_BASIC_INFORMATION = unsafe { std::mem::zeroed() };
        while unsafe { VirtualQueryEx(self.h, p as *const c_void, &mut m, std::mem::size_of_val(&m)) } != 0 {
            let f = Faixa { a: m.BaseAddress as u64, n: m.RegionSize as u64 };
            p = f.fim();
            let serve = match tipo {
                Tipo::Comum => m.Protect == PAGE_READWRITE,
                Tipo::DaPlaca => m.Protect == PAGE_READWRITE | PAGE_WRITECOMBINE || m.Protect == PAGE_READWRITE | PAGE_NOCACHE,
            };
            let da_peca = f.a < ma + mn && f.fim() > ma;
            if serve && !da_peca && m.State == MEM_COMMIT && m.Type == MEM_PRIVATE && f.n >= menor { r.push(f); }
        }
        r
    }

    /// Divide o trabalho pela turma. O primeiro erro para todos, e é ele que volta.
    pub fn todos<V: Sync>(&self, v: &[V], quantos: usize, f: impl Fn(usize, &V, &mut Mesa) -> R<()> + Sync) -> R<()> {
        let (vez, parar, ruim) = (AtomicUsize::new(0), AtomicBool::new(false), Mutex::new(None::<Erro>));
        std::thread::scope(|s| {
            for mesa in &self.mesas[..quantos.min(v.len())] {
                let (vez, parar, ruim, f) = (&vez, &parar, &ruim, &f);
                s.spawn(move || {
                    let mut mesa = mesa.lock().unwrap();
                    while !parar.load(Relaxed) {
                        let i = vez.fetch_add(1, Relaxed);
                        if i >= v.len() { break; }
                        if let Err(e) = f(i, &v[i], &mut mesa) {
                            parar.store(true, Relaxed);
                            ruim.lock().unwrap().get_or_insert(e);
                        }
                    }
                });
            }
        });
        ruim.into_inner().unwrap().map_or(Ok(()), Err)
    }
    /// Solta regiões inteiras de uma vez: tudo ali já está guardado, ou é zero.
    pub fn solta_tudo(&self, v: &[Faixa]) -> R<()> {
        const PASSO: u64 = 64 << 20;
        let p: Vec<Faixa> = v.iter().flat_map(|x| (0..x.n).step_by(PASSO as usize).map(|o| Faixa { a: x.a + o, n: PASSO.min(x.n - o) })).collect();
        self.todos(&p, 6, |_, x, m| self.manda(m.eu, op::SOLTAR, x.a, x.n))
    }
}
fn evento(pid: u32, nasc: u64, fim: &str) -> R<HANDLE> {
    let e = unsafe { OpenEventW(EVENT_ALL_ACCESS, 0, nome(pid, nasc, fim).as_ptr()) };
    if e.is_null() { falta(erro::SEM_PECA, format!("sem o aviso {fim}")) } else { Ok(e) }
}
