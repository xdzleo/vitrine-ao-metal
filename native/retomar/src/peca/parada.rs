//! Parar o jogo num ponto em que ele não note: entre dois quadros, com a placa sem nada dele por
//! fazer, e todas as tarefas congeladas. E a memória da placa, que sai em lotes e volta em lotes.
use crate::{diz, ganchos::{self, *}, janelas, passagem, tabela::{self, tab}};
use std::{ptr::null_mut, sync::atomic::{AtomicBool, AtomicPtr, AtomicU32, Ordering::*}};
use windows_sys::Wdk::Graphics::Direct3D::*;
use windows_sys::Win32::{Foundation::*, System::{SystemInformation::GetTickCount64, Threading::*}};

#[link(name = "ntdll")]
extern "system" {
    fn NtGetNextThread(p: HANDLE, t: HANDLE, acesso: u32, a: u32, f: u32, nova: *mut HANDLE) -> i32;
}

const MAX_TAREFAS: usize = 4096;
static mut TAREFAS: [HANDLE; MAX_TAREFAS] = [null_mut(); MAX_TAREFAS];
static mut IDS: [u32; MAX_TAREFAS] = [0; MAX_TAREFAS];
static mut NT: usize = 0;

unsafe fn congelar() {
    NT = 0;
    PRESO.store(true, SeqCst);
    let (eu, ocioso) = (GetCurrentThreadId(), ESPERA_ID.load(Relaxed));
    let (lista, ids) = (&mut *(&raw mut TAREFAS), &mut *(&raw mut IDS));
    // Enquanto uma parava, outra podia estar nascendo: até uma volta inteira sem novidade.
    for _ in 0..4 {
        let (mut atual, mut guardada, mut novas): (HANDLE, bool, usize) = (null_mut(), false, 0);
        loop {
            let mut prox = null_mut();
            let acabou = NtGetNextThread(GetCurrentProcess(), atual, THREAD_ALL_ACCESS, 0, 0, &mut prox) < 0;
            if !atual.is_null() && !guardada { CloseHandle(atual); }
            if acabou { break; }
            let id = GetThreadId(prox);
            guardada = id != eu && id != ocioso && !passagem::e_ajudante(id) && !ids[..NT].contains(&id)
                && NT < MAX_TAREFAS && SuspendThread(prox) != u32::MAX;
            if guardada {
                (lista[NT], ids[NT]) = (prox, id);
                NT += 1;
                novas += 1;
            }
            atual = prox;
        }
        if novas == 0 { break; }
    }
}
unsafe fn descongelar() {
    PRESO.store(false, SeqCst);
    let n = NASCERAM.swap(0, SeqCst);
    if n != 0 { diz!("{n} tarefas nasceram com o jogo parado; esperaram"); }
    let lista = &*(&raw const TAREFAS);
    for h in &lista[..NT] { ResumeThread(*h); CloseHandle(*h); }
    NT = 0;
}

/* O CAMINHO ANTIGO, para quem não tem filas novas (placa sem agendamento próprio, DirectX 11 em
 * alguns drivers): perguntar ao Windows se o dispositivo está à toa. NUNCA com a entrega de quadros
 * pela fila nova: lá as duas chamadas esperam uma pela outra dentro do Windows, para sempre, e o
 * jogo vira um processo que não fecha. Numa tarefa à parte, porque a chamada não tem prazo. */
static ESPERA_ID: AtomicU32 = AtomicU32::new(0);
static ESPERA_DEV: AtomicU32 = AtomicU32::new(0);
static ESPERA_VAI: AtomicPtr<core::ffi::c_void> = AtomicPtr::new(null_mut());
static ESPERA_FIM: AtomicPtr<core::ffi::c_void> = AtomicPtr::new(null_mut());
static PENDENTE: AtomicBool = AtomicBool::new(false);
unsafe extern "system" fn espera(_: *mut core::ffi::c_void) -> u32 {
    loop {
        WaitForSingleObject(ESPERA_VAI.load(Relaxed), INFINITE);
        D3DKMTWaitForIdle(&D3DKMT_WAITFORIDLE { hDevice: ESPERA_DEV.load(Relaxed) });
        SetEvent(ESPERA_FIM.load(Relaxed));
    }
}
pub unsafe fn preparar() -> bool {
    if ESPERA_ID.load(Relaxed) != 0 { return true; }
    ESPERA_VAI.store(CreateEventW(null_mut(), 0, 0, null_mut()), Relaxed);
    ESPERA_FIM.store(CreateEventW(null_mut(), 0, 0, null_mut()), Relaxed);
    let mut id = 0;
    let t = CreateThread(null_mut(), 64 << 10, Some(espera), null_mut(), STACK_SIZE_PARAM_IS_A_RESERVATION, &mut id);
    ESPERA_ID.store(id, Relaxed);
    if t.is_null() { return false; }
    CloseHandle(t);
    true
}
unsafe fn por_espera(devs: &[u32], ms: u32) -> bool {
    let fim = ESPERA_FIM.load(Relaxed);
    if PENDENTE.load(Relaxed) {
        if WaitForSingleObject(fim, ms) != WAIT_OBJECT_0 { return false; }
        PENDENTE.store(false, Relaxed);
    }
    for d in devs {
        ESPERA_DEV.store(*d, Relaxed);
        SetEvent(ESPERA_VAI.load(Relaxed));
        if WaitForSingleObject(fim, ms) != WAIT_OBJECT_0 { PENDENTE.store(true, Relaxed); return false; }
    }
    true
}
unsafe fn dispositivos(v: &mut [u32; 64]) -> usize {
    let mut n = 0;
    for a in tab().minhas() { if n < v.len() && !v[..n].contains(&a.dev) { v[n] = a.dev; n += 1; } }
    n
}
/// As filas em dia por três olhadas seguidas.
unsafe fn em_dia(ms: u64) -> bool {
    let (ate, mut boas) = (GetTickCount64() + ms, 0);
    loop {
        if ocupada().is_none() { boas += 1; if boas == 3 { return true; } } else { boas = 0; }
        if GetTickCount64() > ate { return false; }
        Sleep(1);
    }
}
fn soltar_quadros() { PASSE.store(0, SeqCst); SEGURAR.store(false, SeqCst); }

/// Para o jogo. `Err(motivo)`: ele segue normal, como se nada tivesse acontecido.
/// Com `Ok`, a tranca da tabela fica na mão da peça até `seguir`.
pub unsafe fn parar() -> Result<(), i32> {
    use crate::ponte::motivo::*;
    let porfila = ganchos::filas() > 0;
    if TARDE.load(Relaxed) || !porfila && QUADRO_PELA_FILA.load(Relaxed) { return Err(CHEGUEI_TARDE); }
    let t0 = GetTickCount64();
    ResetEvent(SEGUREI.load(Relaxed));
    PASSE.store(0, SeqCst);
    SEGURAR.store(true, SeqCst);
    if WaitForSingleObject(SEGUREI.load(Relaxed), 5000) != WAIT_OBJECT_0 { soltar_quadros(); return Err(SEM_QUADRO); }
    // Só agora: coberta antes, a janela faria o jogo parar de entregar quadros.
    janelas::esconder();
    let r = parar_de_vez(porfila, t0);
    if r.is_err() { soltar_quadros(); janelas::mostrar(); }
    r
}
/* SEGURO SÓ A ENTREGA DO QUADRO: o jogo e a placa terminam o que começaram. Se alguma fila espera
 * por um quadro que segurei, deixo passar de um em um até ela esvaziar. */
unsafe fn parar_de_vez(porfila: bool, t0: u64) -> Result<(), i32> {
    use crate::ponte::motivo::*;
    let mut devs = [0u32; 64];
    for vez in 0..if porfila { 300 } else { 60 } {
        if vez > 0 { PASSE.store(1 + vez % 5, SeqCst); Sleep(if porfila { 4 } else { 12 }); }
        if porfila {
            if !em_dia(40) {
                if vez < 5 { diz!("vez {vez}: segue ocupada {:?}", ocupada()); }
                continue;
            }
        } else {
            tabela::trancar();
            let n = dispositivos(&mut devs);
            tabela::soltar();
            if !por_espera(&devs[..n], if vez < 3 { 400 } else { 900 }) { continue; }
        }
        tabela::trancar();
        congelar();
        let n = dispositivos(&mut devs);
        let quieta = n > 0 && if porfila { em_dia(60) } else { por_espera(&devs[..n], 150) };
        if quieta {
            esquecer_lotes();
            diz!("parado em {} ms, na vez {vez}: {} tarefas, {} alocações, {n} dispositivos, por fila={porfila}", GetTickCount64() - t0, { NT }, tab().vivas);
            return Ok(());
        }
        descongelar();
        tabela::soltar();
        if n == 0 { return Err(SEM_PLACA); }
    }
    diz!("desisti: a placa não ficou à toa");
    Err(PLACA_OCUPADA)
}
pub unsafe fn seguir() {
    soltar_quadros();
    tabela::soltar();
    descongelar();
}

static mut LOTES: i32 = 0;
/// Nenhum lote saiu ainda.
pub unsafe fn esquecer_lotes() {
    LOTES = 0;
    for a in tab().minhas() { a.lote = -1; }
}
pub struct Lote { pub qual: i32, pub n: i32, pub bytes: i64, pub falhas: i32, pub fim: bool }
unsafe fn na_ram(a: &tabela::Al) -> bool {
    let mut onde = 0;
    let mut q: D3DKMT_QUERYALLOCATIONRESIDENCY = std::mem::zeroed();
    (q.hDevice, q.phAllocationList, q.AllocationCount, q.pResidencyStatus) = (a.dev, &a.h, 1, &mut onde);
    D3DKMTQueryAllocationResidency(&q) < 0 || onde != D3DKMT_ALLOCATIONRESIDENCYSTATUS_RESIDENTINGPUMEMORY
}
/// Tira da placa o próximo lote, até somar `ate`. O lote 0 é o que já mora na RAM do PC.
pub unsafe fn soltar_lote(ate: i64) -> Lote {
    let mut l = Lote { qual: LOTES, n: 0, bytes: 0, falhas: 0, fim: true };
    for a in tab().minhas() {
        if a.lote >= 0 { continue; }
        if l.qual > 0 && l.bytes >= ate { l.fim = false; break; }
        if l.qual == 0 && !na_ram(a) { l.fim = false; continue; }
        for _ in 0..a.resid {
            let mut e: D3DKMT_EVICT = std::mem::zeroed();
            (e.hDevice, e.NumAllocations, e.AllocationList) = (a.dev, 1, &a.h);
            if ganchos::tira_da_placa(&mut e) < 0 { l.falhas += 1; }
        }
        a.lote = l.qual;
        l.n += 1;
        l.bytes += if a.tam != 0 { a.tam as i64 } else { 1 << 20 };
    }
    LOTES += 1;
    l
}

struct Pedido { fila: u32, ultimo: u64 }
impl Pedido {
    unsafe fn pede(&mut self, l: &[u32]) -> bool {
        let mut m: D3DDDI_MAKERESIDENT = std::mem::zeroed();
        (m.hPagingQueue, m.NumAllocations, m.AllocationList) = (self.fila, l.len() as u32, l.as_ptr());
        let r = ganchos::poe_na_placa(&mut m);
        if r >= 0 { self.ultimo = self.ultimo.max(m.PagingFenceValue); }
        r >= 0
    }
    /// Recusado junto: um a um, e o que ainda não couber tenta mais uma vez.
    unsafe fn vai(&mut self, l: &[u32], ruins: &mut i32) {
        if l.is_empty() || self.pede(l) { return; }
        for h in l {
            if self.pede(&[*h]) { continue; }
            if *ruins < 50 { Sleep(20); }
            if !self.pede(&[*h]) { *ruins += 1; }
        }
    }
}
static mut LISTA: [u32; 1024] = [0; 1024];
/// Põe um lote de volta na placa: pede tudo de uma vez e espera só no fim. Devolve as falhas, e se
/// ele voltou inteiro para ela. Com a placa cheia, o Windows aceita o pedido e deixa parte na RAM.
pub unsafe fn devolver_lote(lote: i32) -> (i32, bool) {
    let lista = &mut *(&raw mut LISTA);
    let (mut devs, mut ruins, t0) = ([0u32; 64], 0, GetTickCount64());
    let n = dispositivos(&mut devs);
    for d in &devs[..n] {
        if !tab().minhas().any(|a| a.dev == *d && a.lote == lote) { continue; }
        let Some(f) = ganchos::paginacao(*d) else { ruins += 1; continue };
        let mut p = Pedido { fila: f.fila, ultimo: 0 };
        // Cada pedido vale por um: quem o jogo pediu três vezes volta três vezes.
        for vez in 0..64 {
            let (mut k, mut teve) = (0, false);
            for a in tab().minhas().filter(|a| a.dev == *d && a.lote == lote && a.resid > vez) {
                lista[k] = a.h;
                k += 1;
                teve = true;
                if k == lista.len() { p.vai(&lista[..k], &mut ruins); k = 0; }
            }
            p.vai(&lista[..k], &mut ruins);
            if !teve { break; }
        }
        if p.ultimo != 0 && !f.cerca.is_null() {
            let ate = GetTickCount64() + 20_000;
            while (*f.cerca).load(Acquire) < p.ultimo {
                if GetTickCount64() > ate { ruins += 1; break; }
                Sleep(1);
            }
        }
    }
    let ficaram = tab().minhas().filter(|a| a.lote == lote && na_ram(a)).count();
    diz!("lote {lote} de volta em {} ms, falhas {ruins}, na RAM {ficaram}", GetTickCount64() - t0);
    (ruins, ficaram == 0)
}
