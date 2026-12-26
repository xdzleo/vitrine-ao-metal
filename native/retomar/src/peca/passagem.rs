//! Os ajudantes: tarefas dentro do jogo que copiam, escrevem e soltam a memória dele a pedido do
//! condutor. São as únicas que andam com o jogo parado, além de quem atende os pedidos.
//!
//! LER ERRADO NÃO PODE DERRUBAR O JOGO. As cópias são escritas à mão para o endereço da instrução
//! dizer se a falta foi delas: `falta` desvia dali para a saída com erro.
use crate::ponte::*;
use std::{arch::global_asm, ffi::c_void, ptr::null_mut, sync::atomic::{AtomicU32, AtomicU64, Ordering::*}};
use windows_sys::Win32::{Foundation::*, System::{Diagnostics::Debug::*, Memory::*, Threading::*}};

/* Todas recebem (rcx, rdx, r8 = bytes, múltiplo de 64) e devolvem 0 em eax. Só usam registradores
 * que a convenção do Windows deixa perder, e não mexem na pilha: sair delas é um `ret`.
 * `movntdqa` porque a memória que a placa lê não passa pelo cache: sem ela, 6 s por GB. */
global_asm!(
    ".globl mr_inicio", "mr_inicio:",
    ".globl mr_le", "mr_le:",
    "mfence", "test r8, r8", "jz 3f",
    "2:",
    "movntdqa xmm0, [rdx]", "movntdqa xmm1, [rdx+16]", "movntdqa xmm2, [rdx+32]", "movntdqa xmm3, [rdx+48]",
    "movdqa [rcx], xmm0", "movdqa [rcx+16], xmm1", "movdqa [rcx+32], xmm2", "movdqa [rcx+48], xmm3",
    "add rcx, 64", "add rdx, 64", "sub r8, 64", "jnz 2b",
    "3:", "xor eax, eax", "ret",
    ".globl mr_escreve", "mr_escreve:",
    "test r8, r8", "jz 3f",
    "2:",
    "movdqa xmm0, [rdx]", "movdqa xmm1, [rdx+16]", "movdqa xmm2, [rdx+32]", "movdqa xmm3, [rdx+48]",
    "movntdq [rcx], xmm0", "movntdq [rcx+16], xmm1", "movntdq [rcx+32], xmm2", "movntdq [rcx+48], xmm3",
    "add rcx, 64", "add rdx, 64", "sub r8, 64", "jnz 2b",
    "3:", "sfence", "xor eax, eax", "ret",
    ".globl mr_zera", "mr_zera:",
    "pxor xmm0, xmm0", "test r8, r8", "jz 3f",
    "2:",
    "movntdq [rcx], xmm0", "movntdq [rcx+16], xmm0", "movntdq [rcx+32], xmm0", "movntdq [rcx+48], xmm0",
    "add rcx, 64", "sub r8, 64", "jnz 2b",
    "3:", "sfence", "xor eax, eax", "ret",
    ".globl mr_fim", "mr_fim:",
    "mov eax, 1", "ret",
);
extern "system" {
    fn mr_inicio();
    fn mr_le(para: *mut u8, de: *const u8, n: usize) -> i32;
    fn mr_escreve(para: *mut u8, de: *const u8, n: usize) -> i32;
    fn mr_zera(p: *mut u8, nada: usize, n: usize) -> i32;
    fn mr_fim();
}
unsafe extern "system" fn falta(e: *mut EXCEPTION_POINTERS) -> i32 {
    let c = &mut *(*e).ContextRecord;
    let (rip, de, ate) = (c.Rip as usize, mr_inicio as *const () as usize, mr_fim as *const () as usize);
    if (de..ate).contains(&rip) {
        let r = &*(*e).ExceptionRecord;
        crate::diz!("falta {:#x} em +{:#x}: {:#x}", r.ExceptionCode, rip - de, r.ExceptionInformation[1]);
        c.Rip = ate as u64;
        return -1;
    }
    0
}

static COPIA: AtomicU64 = AtomicU64::new(0);
static COPIA_H: AtomicU64 = AtomicU64::new(0);
static PONTE: AtomicU64 = AtomicU64::new(0);
static TAREFAS: [AtomicU32; NAJ] = [const { AtomicU32::new(0) }; NAJ];
static CHAMA: [AtomicU64; NAJ] = [const { AtomicU64::new(0) }; NAJ];
static FEITO: [AtomicU64; NAJ] = [const { AtomicU64::new(0) }; NAJ];

pub fn e_ajudante(id: u32) -> bool { TAREFAS.iter().any(|t| t.load(Relaxed) == id) }

/// Cria a memória de passagem e, na primeira vez, os ajudantes. Com o jogo ainda andando.
pub unsafe fn preparar(ponte: *mut Ponte, pid: u32, nasc: u64) -> bool {
    if COPIA.load(Relaxed) == 0 {
        let h = CreateFileMappingW(INVALID_HANDLE_VALUE, null_mut(), PAGE_READWRITE, 0, TAM_COPIA as u32, nome(pid, nasc, ".copia").as_ptr());
        if h.is_null() { return false; }
        let v = MapViewOfFile(h, FILE_MAP_ALL_ACCESS, 0, 0, 0).Value;
        if v.is_null() { CloseHandle(h); return false; }
        COPIA_H.store(h as u64, Relaxed);
        COPIA.store(v as u64, Release);
    }
    if PONTE.swap(ponte as u64, AcqRel) != 0 { return true; }
    AddVectoredExceptionHandler(1, Some(falta));
    for i in 0..NAJ {
        CHAMA[i].store(CreateEventW(null_mut(), 0, 0, nome(pid, nasc, &format!(".chama{i}")).as_ptr()) as u64, Relaxed);
        FEITO[i].store(CreateEventW(null_mut(), 0, 0, nome(pid, nasc, &format!(".feito{i}")).as_ptr()) as u64, Relaxed);
        let mut id = 0;
        let t = CreateThread(null_mut(), 64 << 10, Some(ajuda), i as *const c_void, STACK_SIZE_PARAM_IS_A_RESERVATION, &mut id);
        if t.is_null() || CHAMA[i].load(Relaxed) == 0 || FEITO[i].load(Relaxed) == 0 { return false; }
        TAREFAS[i].store(id, Relaxed);
        CloseHandle(t);
    }
    true
}
/// O jogo voltou: 65 MB a menos ocupados nele. Os ajudantes ficam dormindo.
pub unsafe fn desfazer() {
    let v = COPIA.swap(0, AcqRel);
    if v != 0 { UnmapViewOfFile(MEMORY_MAPPED_VIEW_ADDRESS { Value: v as *mut c_void }); }
    let h = COPIA_H.swap(0, AcqRel);
    if h != 0 { CloseHandle(h as HANDLE); }
}

unsafe extern "system" fn ajuda(qual: *mut c_void) -> u32 {
    let i = qual as usize;
    let v = &(*(PONTE.load(Acquire) as *const Ponte)).vagas[i];
    loop {
        WaitForSingleObject(CHAMA[i].load(Relaxed) as HANDLE, INFINITE);
        let base = COPIA.load(Acquire) as *mut u8;
        if v.estado.load(Acquire) != 1 || base.is_null() { continue; }
        let (de, n) = (v.de.load(Relaxed) as *mut u8, v.n.load(Relaxed) as usize);
        let faixa = base.add(i * T);
        let erro = match v.op.load(Relaxed) {
            op::LER => mr_le(faixa, de, n.min(T)),
            op::ESCREVER => {
                let lista = base.add(NAJ * T + i * BK) as *const Peca;
                let mut e = 0;
                for k in 0..n.min(BK / std::mem::size_of::<Peca>()) {
                    let p = *lista.add(k);
                    if p.o as usize + p.n as usize > T { e = 1; break; }
                    e = mr_escreve(p.onde as *mut u8, faixa.add(p.o as usize), p.n as usize);
                    if e != 0 { break; }
                }
                e
            }
            op::ZERAR => mr_zera(de, 0, n),
            // Na memória da placa o `DiscardVirtualMemory` é recusado; estes dois juntos servem.
            op::SOLTAR => { VirtualAlloc(de.cast(), n, MEM_RESET, PAGE_READWRITE); VirtualUnlock(de.cast(), n); 0 }
            _ => 1,
        };
        v.erro.store(erro, Relaxed);
        v.estado.store(2, Release);
        SetEvent(FEITO[i].load(Relaxed) as HANDLE);
    }
}
