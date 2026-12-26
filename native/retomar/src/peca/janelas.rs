//! As janelas do jogo guardado somem da tela e da troca de aplicativo sem o jogo saber: o "manto" do
//! gerenciador de janelas, que só o próprio processo pode pôr nas dele. Minimizar mandaria mensagem,
//! e muito jogo pausa, muda de resolução ou recria a tela com ela.
use std::{ffi::c_void, ptr::null_mut, sync::atomic::{AtomicPtr, AtomicUsize, Ordering::*}};
use windows_sys::{core::BOOL, Win32::{Foundation::*, System::{LibraryLoader::*, Threading::GetCurrentProcessId}, UI::WindowsAndMessaging::*}};

const MAX: usize = 16;
/// `DWMWA_CLOAK`.
const ATRIBUTO: u32 = 13;
static JANELAS: [AtomicPtr<c_void>; MAX] = [const { AtomicPtr::new(null_mut()) }; MAX];
static N: AtomicUsize = AtomicUsize::new(0);
static MANTO: AtomicPtr<c_void> = AtomicPtr::new(null_mut());

unsafe extern "system" fn ver(h: HWND, _: LPARAM) -> BOOL {
    let mut pid = 0;
    GetWindowThreadProcessId(h, &mut pid);
    let i = N.load(Relaxed);
    if i < MAX && pid == GetCurrentProcessId() && IsWindowVisible(h) != 0 {
        JANELAS[i].store(h, Relaxed);
        N.store(i + 1, Relaxed);
    }
    1
}
/// Com o jogo ainda andando: quais são, e a chamada que as esconde.
pub unsafe fn anotar() {
    if MANTO.load(Relaxed).is_null() {
        let nome: Vec<u16> = "dwmapi.dll\0".encode_utf16().collect();
        let m = LoadLibraryExW(nome.as_ptr(), null_mut(), LOAD_LIBRARY_SEARCH_SYSTEM32);
        if !m.is_null() {
            if let Some(f) = GetProcAddress(m, c"DwmSetWindowAttribute".as_ptr().cast()) { MANTO.store(f as *mut c_void, Relaxed); }
        }
    }
    N.store(0, Relaxed);
    EnumWindows(Some(ver), 0);
}
unsafe fn manto(poe: bool) {
    let f = MANTO.load(Relaxed);
    if f.is_null() { return; }
    let f: unsafe extern "system" fn(HWND, u32, *const c_void, u32) -> i32 = std::mem::transmute(f);
    let v = i32::from(poe);
    for j in &JANELAS[..N.load(Relaxed)] { f(j.load(Relaxed), ATRIBUTO, (&raw const v).cast(), 4); }
}
pub unsafe fn esconder() { manto(true); }
pub unsafe fn mostrar() { manto(false); N.store(0, Relaxed); }
