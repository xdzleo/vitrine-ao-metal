//! A peça do quick resume que mora dentro do jogo. Ver `LEIAME.md`.
//!
//! PEQUENA E CALADA: enquanto a pessoa joga, são os ganchos que anotam e uma tarefa dormindo. Tudo o
//! mais (os ajudantes, a memória de passagem) nasce quando o Matrix pede para guardar.
//!
//! COM O JOGO PARADO, NADA DE ALOCAR: a tranca da memória do processo pode estar na mão de uma
//! tarefa congelada. Entre `parar` e `seguir` só há vetores fixos e chamadas diretas ao Windows.
#[path = "../ponte.rs"]
mod ponte;
mod diario;
mod ganchos;
mod janelas;
mod parada;
mod passagem;
mod tabela;

use ponte::*;
use std::{ffi::c_void, ptr::null_mut, sync::atomic::Ordering::*};
use windows_sys::Win32::{Foundation::*, System::{Memory::*, Threading::*}};

unsafe extern "system" fn atender(_: *mut c_void) -> u32 {
    let (pid, nasc) = (GetCurrentProcessId(), nasceu(GetCurrentProcess()));
    let h = CreateFileMappingW(INVALID_HANDLE_VALUE, null_mut(), PAGE_READWRITE, 0, TAM_PONTE as u32, nome(pid, nasc, "").as_ptr());
    if h.is_null() { return 0; }
    let ponte = MapViewOfFile(h, FILE_MAP_ALL_ACCESS, 0, 0, 0).Value as *mut Ponte;
    if ponte.is_null() { return 0; }
    let p = &*ponte;
    // Uma segunda cópia da peça no mesmo jogo não faz nada.
    if p.magica.swap(MAGICA, SeqCst) == MAGICA { return 0; }
    diario::abrir();
    p.versao.store(VERSAO, SeqCst);
    let pede = CreateEventW(null_mut(), 0, 0, nome(pid, nasc, ".pede").as_ptr());
    let ok = CreateEventW(null_mut(), 0, 0, nome(pid, nasc, ".ok").as_ptr());
    ganchos::SEGUREI.store(CreateEventW(null_mut(), 0, 0, null_mut()), SeqCst);
    if pede.is_null() || ok.is_null() || !tabela::criar() || !ganchos::instalar() {
        diz!("não entrei: ganchos recusados");
        p.pronta.store(-1, SeqCst);
        return 0;
    }
    p.minha.store(tabela::ONDE.load(Relaxed), SeqCst);
    p.minha_n.store(tabela::TAMANHO as u64, SeqCst);
    p.pronta.store(1, SeqCst);
    diz!("no jogo, processo {pid}");
    let mut condutor: HANDLE = null_mut();
    loop {
        let quem = [pede, condutor];
        let r = WaitForMultipleObjects(if condutor.is_null() { 1 } else { 2 }, quem.as_ptr(), 0, INFINITE);
        if r == WAIT_OBJECT_0 + 1 {
            trocar(&mut condutor, null_mut());
            if p.parado.load(SeqCst) != 0 { sem_condutor(p); }
            continue;
        }
        if r != WAIT_OBJECT_0 { return 0; }
        let parado = p.parado.load(SeqCst) != 0;
        match p.cmd.load(SeqCst) {
            cmd::PREPARAR if !parado => {
                trocar(&mut condutor, p.condutor.swap(0, SeqCst) as HANDLE);
                let bom = passagem::preparar(ponte, pid, nasc) && parada::preparar() && ganchos::vigiar_nascimentos(true);
                janelas::anotar();
                p.falhas.store(i32::from(!bom), SeqCst);
                p.filas.store(ganchos::filas() as i32, SeqCst);
                p.quadros.store(ganchos::QUADROS.load(Relaxed), SeqCst);
            }
            cmd::PARAR if !parado => match parada::parar() {
                Ok(()) => {
                    p.motivo.store(0, SeqCst);
                    p.da_placa.store(0, SeqCst);
                    p.alocacoes.store(tabela::tab().vivas as i32, SeqCst);
                    p.parado.store(1, SeqCst);
                }
                Err(m) => p.motivo.store(m, SeqCst),
            },
            cmd::SOLTAR if parado => {
                let l = parada::soltar_lote(p.bytes.load(SeqCst));
                p.lote.store(l.qual, SeqCst);
                p.n.store(l.n, SeqCst);
                p.bytes.store(l.bytes, SeqCst);
                p.falhas.store(l.falhas, SeqCst);
                p.vram.store(i32::from(l.qual > 0), SeqCst);
                if l.qual > 0 { p.da_placa.fetch_add(l.bytes, SeqCst); }
                p.fim.store(i32::from(l.fim), SeqCst);
            }
            cmd::DEVOLVER if parado => {
                let (falhas, inteiro) = parada::devolver_lote(p.lote.load(SeqCst));
                p.falhas.store(falhas, SeqCst);
                p.vram.store(i32::from(inteiro), SeqCst);
            }
            cmd::SEGUIR if parado => { andar(p); trocar(&mut condutor, null_mut()); }
            cmd::GUARDADO if parado => trocar(&mut condutor, null_mut()),
            cmd::CHEGUEI if parado => trocar(&mut condutor, p.condutor.swap(0, SeqCst) as HANDLE),
            outro => { p.falhas.store(-1, SeqCst); diz!("pedido {outro} fora de hora (parado={parado})"); }
        }
        SetEvent(ok);
    }
}
unsafe fn trocar(velho: &mut HANDLE, novo: HANDLE) {
    if !velho.is_null() { CloseHandle(*velho); }
    *velho = novo;
}
/* SEM CONDUTOR, O JOGO NÃO FICA PRESO. Se ele cair no meio, o jogo segue sozinho; se já tinha jogado
 * memória fora, não há como seguir, e o processo acaba em vez de ficar parado para sempre. */
unsafe fn sem_condutor(p: &Ponte) {
    if p.sem_volta.load(SeqCst) != 0 {
        diz!("o condutor sumiu no meio: o jogo não tem volta");
        TerminateProcess(GetCurrentProcess(), 0xE000_5251);
    }
    diz!("o condutor sumiu: o jogo segue");
    for q in (0..=p.lote.load(SeqCst).max(0)).rev() { parada::devolver_lote(q); }
    andar(p);
}
unsafe fn andar(p: &Ponte) {
    parada::esquecer_lotes();
    p.parado.store(0, SeqCst);
    p.sem_volta.store(0, SeqCst);
    p.lote.store(0, SeqCst);
    parada::seguir();
    janelas::mostrar();
    passagem::desfazer();
    ganchos::vigiar_nascimentos(false);
    diz!("o jogo segue");
}

/// # Safety
/// Chamada pelo carregador do Windows.
#[no_mangle]
pub unsafe extern "system" fn DllMain(_eu: HINSTANCE, por_que: u32, _: *mut c_void) -> i32 {
    if por_que == 1 {
        // Os ganchos ficam para uma tarefa: aqui dentro o carregador do Windows está trancado.
        let t = CreateThread(null_mut(), 0, Some(atender), null_mut(), 0, null_mut());
        if t.is_null() { return 0; }
        CloseHandle(t);
    }
    1
}
