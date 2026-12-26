//! O diário da peça. Sem alocar nada: com o jogo congelado, uma tarefa dele pode estar parada com a
//! tranca da memória do processo na mão.
use std::{ffi::c_void, fmt::Write, ptr::{null, null_mut}, sync::atomic::{AtomicPtr, Ordering::Relaxed}};
use windows_sys::Win32::{Foundation::INVALID_HANDLE_VALUE, Storage::FileSystem::*, System::{Environment::*, SystemInformation::GetTickCount64, Threading::GetCurrentProcessId}};

static ARQ: AtomicPtr<c_void> = AtomicPtr::new(null_mut());

struct Linha { b: [u8; 512], n: usize }
impl Write for Linha {
    fn write_str(&mut self, s: &str) -> std::fmt::Result {
        let k = s.len().min(self.b.len() - 2 - self.n);
        self.b[self.n..self.n + k].copy_from_slice(&s.as_bytes()[..k]);
        self.n += k;
        Ok(())
    }
}
pub fn escreve(a: std::fmt::Arguments) {
    let h = ARQ.load(Relaxed);
    if h.is_null() { return; }
    let mut l = Linha { b: [0; 512], n: 0 };
    let t = unsafe { GetTickCount64() } % 1_000_000;
    let _ = write!(l, "{:3}.{:03} ", t / 1000, t % 1000);
    let _ = l.write_fmt(a);
    let n = l.n;
    l.b[n..n + 2].copy_from_slice(b"\r\n");
    unsafe { WriteFile(h, l.b.as_ptr(), n as u32 + 2, &mut 0, null_mut()); }
}
#[macro_export]
macro_rules! diz { ($($a:tt)*) => { $crate::diario::escreve(format_args!($($a)*)) } }

/// `%LOCALAPPDATA%\Vitrine\guardados\jogo-<pid>.log`; sem a pasta, sem diário.
pub fn abrir() {
    unsafe {
        let mut p = [0u16; 400];
        let var: Vec<u16> = "LOCALAPPDATA\0".encode_utf16().collect();
        let n = GetEnvironmentVariableW(var.as_ptr(), p.as_mut_ptr(), 300) as usize;
        if n == 0 || n >= 300 { return; }
        let fim: Vec<u16> = format!("\\Vitrine\\guardados\\jogo-{}.log\0", GetCurrentProcessId()).encode_utf16().collect();
        p[n..n + fim.len()].copy_from_slice(&fim);
        let h = CreateFileW(p.as_ptr(), FILE_APPEND_DATA, FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE, null(), CREATE_ALWAYS, 0, null_mut());
        if h != INVALID_HANDLE_VALUE { ARQ.store(h, Relaxed); }
    }
}
