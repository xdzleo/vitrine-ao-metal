//! Os ganchos no pedido que o DirectX, o Vulkan e o driver fazem ao Windows (D3DKMT, em `win32u`).
//! É o ponto por onde os três passam, e abaixo de overlays como o do RivaTuner.
//!
//! Eles só anotam (o que há na placa, até onde cada fila já foi) e, na hora de parar o jogo, seguram
//! a entrega do quadro. Nenhum muda o que o jogo pediu.
use crate::{diz, tabela::{self, tab}};
use std::{ffi::c_void, ptr::null_mut, sync::atomic::{AtomicBool, AtomicI32, AtomicI64, AtomicPtr, AtomicU32, AtomicU64, Ordering::*}};
use windows_sys::Wdk::Graphics::Direct3D::*;
use windows_sys::Win32::{Foundation::{CloseHandle, HANDLE}, System::Threading::*};

type St = i32;
extern "system" {
    fn MH_Initialize() -> i32;
    fn MH_CreateHookApi(modulo: *const u16, nome: *const u8, meu: *const c_void, antigo: *mut *mut c_void) -> i32;
    fn MH_CreateHookApiEx(modulo: *const u16, nome: *const u8, meu: *const c_void, antigo: *mut *mut c_void, alvo: *mut *mut c_void) -> i32;
    fn MH_EnableHook(alvo: *const c_void) -> i32;
    fn MH_DisableHook(alvo: *const c_void) -> i32;
}

/// O endereço da função de verdade.
struct Antiga(AtomicPtr<c_void>);
impl Antiga {
    const fn nova() -> Self { Self(AtomicPtr::new(null_mut())) }
    unsafe fn chama<A>(&self, a: *mut A) -> St {
        let f: unsafe extern "system" fn(*mut A) -> St = std::mem::transmute(self.0.load(Relaxed));
        f(a)
    }
}

static CRIAR: Antiga = Antiga::nova();
static APAGAR2: Antiga = Antiga::nova();
static APAGAR: Antiga = Antiga::nova();
static TIRAR: Antiga = Antiga::nova();
static POR: Antiga = Antiga::nova();
static MAPEAR: Antiga = Antiga::nova();
static PAG_CRIAR: Antiga = Antiga::nova();
static PAG_APAGAR: Antiga = Antiga::nova();
static FILA_CRIAR: Antiga = Antiga::nova();
static FILA_APAGAR: Antiga = Antiga::nova();
static MANDAR: Antiga = Antiga::nova();
static MANDAR_VELHO: Antiga = Antiga::nova();
static QUADRO: [Antiga; 5] = [const { Antiga::nova() }; 5];

/// Uma fila de paginação: por ela a memória volta para a placa.
#[derive(Clone, Copy)]
pub struct Paginacao { pub dev: u32, pub fila: u32, pub cerca: *const AtomicU64, usos: u64 }
const MAX_PAG: usize = 256;
/// Só com a tranca da tabela na mão.
static mut PAG: [Paginacao; MAX_PAG] = [Paginacao { dev: 0, fila: 0, cerca: null_mut(), usos: 0 }; MAX_PAG];
static mut NPAG: usize = 0;
static mut USO: u64 = 0;

/// Uma fila de trabalho da placa: o último mandado e, lido direto da memória dela, o último pronto.
struct Fila { h: AtomicU32, feito: AtomicPtr<AtomicU64>, mandou: AtomicI64 }
const MAX_FILAS: usize = 512;
/// A vaga está sendo preenchida.
const ENCHENDO: u32 = u32::MAX;
static FILAS: [Fila; MAX_FILAS] = [const { Fila { h: AtomicU32::new(0), feito: AtomicPtr::new(null_mut()), mandou: AtomicI64::new(0) } }; MAX_FILAS];
static NFILAS: AtomicU32 = AtomicU32::new(0);

/// O jogo usa filas de antes de a peça chegar: não dá para saber se a placa parou.
pub static TARDE: AtomicBool = AtomicBool::new(false);
/// O quadro já foi entregue pela fila nova: ver `parada::por_espera`.
pub static QUADRO_PELA_FILA: AtomicBool = AtomicBool::new(false);
pub static QUADROS: AtomicU64 = AtomicU64::new(0);
/// Mandando parar: quem chega para entregar um quadro espera.
pub static SEGURAR: AtomicBool = AtomicBool::new(false);
/// Quantos podem passar mesmo assim, para a placa terminar o que depende deles.
pub static PASSE: AtomicI32 = AtomicI32::new(0);
/// Avisa a peça de que alguém foi seguro.
pub static SEGUREI: AtomicPtr<c_void> = AtomicPtr::new(null_mut());

unsafe extern "system" fn criar(c: *mut D3DKMT_CREATEALLOCATION) -> St {
    let r = CRIAR.chama(c);
    if r >= 0 && !c.is_null() {
        let v = &*c;
        let lista = v.Anonymous2.pAllocationInfo2;
        if !lista.is_null() {
            // Compartilhada, de memória do jogo, da tela, entre placas, ou de uma seção.
            let pular = v.Flags._bitfield & (0x2 | 0x20 | 0x400 | 0x800 | 0x20000) != 0;
            tabela::trancar();
            for i in 0..v.NumAllocations as usize {
                let a = &*lista.add(i);
                tab().nova(a.hAllocation, v.hDevice, v.hResource, pular || a.Flags.Value & 1 != 0 || !a.Anonymous1.pSystemMem.is_null());
            }
            tabela::soltar();
        }
    }
    r
}
unsafe fn esquece(res: u32, lista: *const u32, n: u32) {
    tabela::trancar();
    if res != 0 { tab().apaga_recurso(res); }
    else if !lista.is_null() { for i in 0..n as usize { tab().apaga(*lista.add(i)); } }
    tabela::soltar();
}
unsafe extern "system" fn apagar2(d: *mut D3DKMT_DESTROYALLOCATION2) -> St {
    if let Some(d) = d.as_ref() { esquece(d.hResource, d.phAllocationList, d.AllocationCount); }
    APAGAR2.chama(d)
}
unsafe extern "system" fn apagar(d: *mut D3DKMT_DESTROYALLOCATION) -> St {
    if let Some(d) = d.as_ref() { esquece(d.hResource, d.phAllocationList, d.AllocationCount); }
    APAGAR.chama(d)
}
unsafe extern "system" fn tirar(e: *mut D3DKMT_EVICT) -> St {
    let r = TIRAR.chama(e);
    if r >= 0 {
        let v = &*e;
        tabela::trancar();
        for i in 0..v.NumAllocations as usize {
            if let Some(a) = tab().por_handle(*v.AllocationList.add(i)) { if a.resid > 0 { a.resid -= 1; } }
        }
        tabela::soltar();
    }
    r
}
unsafe extern "system" fn por(m: *mut D3DDDI_MAKERESIDENT) -> St {
    // Vale também a resposta "pendente" (0x103), que é a comum: o pedido foi aceito.
    let r = POR.chama(m);
    if r >= 0 {
        let v = &*m;
        tabela::trancar();
        for i in 0..v.NumAllocations as usize {
            if let Some(a) = tab().por_handle(*v.AllocationList.add(i)) { a.resid += 1; }
        }
        let filas = &mut *(&raw mut PAG);
        USO += 1;
        match filas[..NPAG].iter_mut().rev().find(|f| f.fila == v.hPagingQueue) {
            // O número de uma fila apagada se repete: vale a última que o jogo usou.
            Some(f) => f.usos = USO,
            None => TARDE.store(true, Relaxed),
        }
        tabela::soltar();
    }
    r
}
unsafe extern "system" fn mapear(m: *mut D3DDDI_MAPGPUVIRTUALADDRESS) -> St {
    let r = MAPEAR.chama(m);
    let v = &*m;
    if r >= 0 && v.hAllocation != 0 {
        let t = (v.OffsetInPages + v.SizeInPages) * 4096;
        tabela::trancar();
        if let Some(a) = tab().por_handle(v.hAllocation) { a.tam = a.tam.max(t); }
        tabela::soltar();
    }
    r
}
unsafe extern "system" fn pag_criar(q: *mut D3DKMT_CREATEPAGINGQUEUE) -> St {
    let r = PAG_CRIAR.chama(q);
    if r >= 0 {
        let v = &*q;
        tabela::trancar();
        if NPAG < MAX_PAG {
            (*(&raw mut PAG))[NPAG] = Paginacao { dev: v.hDevice, fila: v.hPagingQueue, cerca: v.FenceValueCPUVirtualAddress.cast(), usos: 0 };
            NPAG += 1;
        }
        tabela::soltar();
    }
    r
}
unsafe extern "system" fn pag_apagar(q: *mut D3DDDI_DESTROYPAGINGQUEUE) -> St {
    let h = (*q).hPagingQueue;
    let r = PAG_APAGAR.chama(q);
    if r >= 0 {
        tabela::trancar();
        let filas = &mut *(&raw mut PAG);
        if let Some(i) = filas[..NPAG].iter().rposition(|f| f.fila == h) { NPAG -= 1; filas[i] = filas[NPAG]; }
        tabela::soltar();
    }
    r
}
/// A fila de paginação que o jogo usou por último naquele dispositivo. Com a tranca na mão.
pub unsafe fn paginacao(dev: u32) -> Option<Paginacao> {
    let filas = &*(&raw const PAG);
    filas[..NPAG].iter().filter(|f| f.dev == dev).max_by_key(|f| f.usos).copied()
}

unsafe extern "system" fn fila_criar(q: *mut D3DKMT_CREATEHWQUEUE) -> St {
    let r = FILA_CRIAR.chama(q);
    let v = &*q;
    if r >= 0 && !v.HwQueueProgressFenceCPUVirtualAddress.is_null() {
        // A vaga de uma fila apagada serve de novo: o jogo que recria as filas não esgota a lista.
        for (i, f) in FILAS.iter().enumerate() {
            if f.h.compare_exchange(0, ENCHENDO, AcqRel, Relaxed).is_ok() {
                f.mandou.store(0, Relaxed);
                f.feito.store(v.HwQueueProgressFenceCPUVirtualAddress.cast(), Relaxed);
                f.h.store(v.hHwQueue, Release);
                NFILAS.fetch_max(i as u32 + 1, AcqRel);
                break;
            }
        }
    }
    r
}
unsafe extern "system" fn fila_apagar(q: *mut D3DKMT_DESTROYHWQUEUE) -> St {
    // Antes de apagar: depois, a memória do contador já não existe.
    let h = (*q).hHwQueue;
    if h != 0 { if let Some(f) = usadas().iter().find(|f| f.h.load(Acquire) == h) { f.h.store(0, Release); } }
    FILA_APAGAR.chama(q)
}
fn usadas() -> &'static [Fila] { &FILAS[..(NFILAS.load(Acquire) as usize).min(MAX_FILAS)] }
pub fn filas() -> usize { usadas().iter().filter(|f| f.h.load(Relaxed) != 0).count() }
fn anota(h: u32, valor: u64) {
    match usadas().iter().find(|f| f.h.load(Relaxed) == h) {
        Some(f) => { f.mandou.fetch_max(valor as i64, AcqRel); }
        None => TARDE.store(true, Relaxed),
    }
}
/// Uma fila com trabalho por terminar: qual, até onde mandou e até onde fez.
pub fn ocupada() -> Option<(usize, i64, u64)> {
    usadas().iter().enumerate().filter(|(_, f)| !matches!(f.h.load(Acquire), 0 | ENCHENDO)).find_map(|(i, f)| {
        let mandou = f.mandou.load(Acquire);
        let feito = unsafe { (*f.feito.load(Relaxed)).load(Acquire) };
        ((feito as i64) < mandou).then_some((i, mandou, feito))
    })
}

unsafe fn segura(quadro: bool) {
    if quadro { QUADROS.fetch_add(1, Relaxed); }
    // Quem ainda não entregou quadro nenhum para no envio de trabalho.
    if !SEGURAR.load(Acquire) || !quadro && QUADROS.load(Relaxed) != 0 { return; }
    SetEvent(SEGUREI.load(Relaxed));
    while SEGURAR.load(Acquire) {
        if PASSE.try_update(AcqRel, Relaxed, |p| (p > 0).then_some(p - 1)).is_ok() { break; }
        Sleep(1);
    }
}
unsafe extern "system" fn mandar(p: *mut D3DKMT_SUBMITCOMMANDTOHWQUEUE) -> St {
    anota((*p).hHwQueue, (*p).HwQueueProgressFenceId);
    segura(false);
    MANDAR.chama(p)
}
unsafe extern "system" fn mandar_velho(p: *mut c_void) -> St {
    segura(false);
    MANDAR_VELHO.chama(p)
}
unsafe extern "system" fn quadro<const I: usize>(p: *mut c_void) -> St {
    if I == 1 { QUADRO_PELA_FILA.store(true, Relaxed); }
    if I == 2 { let v = &*(p as *const D3DKMT_SUBMITPRESENTBLTTOHWQUEUE); anota(v.hHwQueue, v.HwQueueProgressFenceId); }
    segura(true);
    QUADRO[I].chama(p)
}

/// As chamadas de verdade, para a própria peça tirar e devolver sem se anotar.
pub unsafe fn tira_da_placa(e: *mut D3DKMT_EVICT) -> St { TIRAR.chama(e) }
pub unsafe fn poe_na_placa(m: *mut D3DDDI_MAKERESIDENT) -> St { POR.chama(m) }

/// Uma peça do Matrix de cada vez mexendo nos ganchos deste jogo.
unsafe fn sozinha<T>(f: impl FnOnce() -> T) -> T {
    let tranca: HANDLE = CreateMutexW(null_mut(), 0, crate::ponte::nome_da_tranca(GetCurrentProcessId()).as_ptr());
    if !tranca.is_null() { WaitForSingleObject(tranca, 5000); }
    let r = f();
    if !tranca.is_null() { ReleaseMutex(tranca); CloseHandle(tranca); }
    r
}

/* UMA TAREFA QUE NASCE COM O JOGO PARADO (do Windows, de um overlay) espera na primeira instrução
 * dela. Esperar no `DllMain` é tarde: até lá o carregador já alocou memória do jogo, e a volta, que
 * repõe tudo como estava na foto, deixava essa memória com dois donos. */
static NASCER: Antiga = Antiga::nova();
static NASCER_ALVO: AtomicPtr<c_void> = AtomicPtr::new(null_mut());
pub static PRESO: AtomicBool = AtomicBool::new(false);
pub static NASCERAM: AtomicI32 = AtomicI32::new(0);
#[link(name = "ntdll")]
extern "system" { fn NtDelayExecution(alerta: u8, quanto: *const i64) -> i32; }
unsafe extern "system" fn nascer(a: usize, b: usize, c: usize, d: usize) {
    if PRESO.load(SeqCst) {
        NASCERAM.fetch_add(1, SeqCst);
        // Direto no Windows: nada do que as bibliotecas usam está pronto nesta tarefa.
        while PRESO.load(SeqCst) { NtDelayExecution(0, &-10_000); }
    }
    let f: unsafe extern "system" fn(usize, usize, usize, usize) = std::mem::transmute(NASCER.0.load(Relaxed));
    f(a, b, c, d)
}
/// Só existe entre o pedido de guardar e a volta.
pub unsafe fn vigiar_nascimentos(liga: bool) -> bool {
    sozinha(|| {
        if NASCER_ALVO.load(Relaxed).is_null() {
            let ntdll: Vec<u16> = "ntdll\0".encode_utf16().collect();
            if MH_CreateHookApiEx(ntdll.as_ptr(), c"LdrInitializeThunk".as_ptr().cast(), nascer as _, NASCER.0.as_ptr(), NASCER_ALVO.as_ptr()) != 0 { return false; }
        }
        let alvo = NASCER_ALVO.load(Relaxed);
        // 5 e 6: já estava ligado, já estava desligado.
        matches!(if liga { MH_EnableHook(alvo) } else { MH_DisableHook(alvo) }, 0 | 5 | 6)
    })
}

/// Instala tudo de uma vez. `false`: nenhum gancho foi ligado, e o jogo segue sem quick resume.
pub unsafe fn instalar() -> bool { sozinha(|| instala()) }
unsafe fn instala() -> bool {
    let modulo: Vec<u16> = "win32u\0".encode_utf16().collect();
    let mut ok = MH_Initialize() == 0;
    let mut g = |nome: &[u8], meu: *const c_void, antiga: &Antiga, precisa: bool| {
        let k = MH_CreateHookApi(modulo.as_ptr(), nome.as_ptr(), meu, antiga.0.as_ptr());
        if k != 0 {
            diz!("gancho {}: {k}", std::str::from_utf8(&nome[..nome.len() - 1]).unwrap_or("?"));
            ok &= !precisa;
        }
    };
    g(b"NtGdiDdDDICreateAllocation\0", criar as _, &CRIAR, true);
    g(b"NtGdiDdDDIDestroyAllocation2\0", apagar2 as _, &APAGAR2, true);
    g(b"NtGdiDdDDIDestroyAllocation\0", apagar as _, &APAGAR, true);
    g(b"NtGdiDdDDIEvict\0", tirar as _, &TIRAR, true);
    g(b"NtGdiDdDDIMakeResident\0", por as _, &POR, true);
    g(b"NtGdiDdDDIMapGpuVirtualAddress\0", mapear as _, &MAPEAR, true);
    g(b"NtGdiDdDDICreatePagingQueue\0", pag_criar as _, &PAG_CRIAR, true);
    g(b"NtGdiDdDDIDestroyPagingQueue\0", pag_apagar as _, &PAG_APAGAR, true);
    g(b"NtGdiDdDDICreateHwQueue\0", fila_criar as _, &FILA_CRIAR, true);
    g(b"NtGdiDdDDIDestroyHwQueue\0", fila_apagar as _, &FILA_APAGAR, true);
    g(b"NtGdiDdDDISubmitCommandToHwQueue\0", mandar as _, &MANDAR, true);
    g(b"NtGdiDdDDISubmitCommand\0", mandar_velho as _, &MANDAR_VELHO, true);
    g(b"NtGdiDdDDIPresent\0", quadro::<0> as _, &QUADRO[0], true);
    // Os outros caminhos do quadro mudam entre versões do Windows: sem um deles, valem os demais.
    g(b"NtDxgkSubmitPresentToHwQueue\0", quadro::<1> as _, &QUADRO[1], false);
    g(b"NtDxgkSubmitPresentBltToHwQueue\0", quadro::<2> as _, &QUADRO[2], false);
    g(b"NtGdiDdDDIPresentRedirected\0", quadro::<3> as _, &QUADRO[3], false);
    g(b"NtGdiDdDDIPresentMultiPlaneOverlay3\0", quadro::<4> as _, &QUADRO[4], false);
    ok && MH_EnableHook(null_mut()) == 0
}
