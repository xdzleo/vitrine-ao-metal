//! Window identity and the same security boundary for UIA and SendInput.
#![allow(dead_code)]
use crate::bridge_model::Target;
use windows::{
    core::*,
    Win32::{
        Foundation::*,
        Security::*,
        System::{StationsAndDesktops::*, Threading::*},
        UI::WindowsAndMessaging::*,
    },
};

struct Owned(HANDLE);
impl Drop for Owned {
    fn drop(&mut self) {
        unsafe {
            let _ = CloseHandle(self.0);
        }
    }
}

pub fn hwnd(t: &Target) -> HWND {
    HWND(t.hwnd as usize as *mut _)
}
pub unsafe fn target(window: HWND) -> Option<Target> {
    if !IsWindow(window).as_bool() {
        return None;
    }
    // Providers may activate/focus a child HWND. Identity is always the top-level
    // window; a focused button must not be classified as a new application.
    let window = GetAncestor(window, GA_ROOT);
    if window.0.is_null() {
        return None;
    }
    let mut pid = 0;
    GetWindowThreadProcessId(window, Some(&mut pid));
    let process = Owned(OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?);
    let (mut born, mut exit, mut kernel, mut user) = (
        FILETIME::default(),
        FILETIME::default(),
        FILETIME::default(),
        FILETIME::default(),
    );
    GetProcessTimes(process.0, &mut born, &mut exit, &mut kernel, &mut user).ok()?;
    let mut path = [0u16; 32768];
    let mut n = path.len() as u32;
    QueryFullProcessImageNameW(
        process.0,
        PROCESS_NAME_WIN32,
        PWSTR(path.as_mut_ptr()),
        &mut n,
    )
    .ok()?;
    let mut title = [0u16; 512];
    let t = GetWindowTextW(window, &mut title).max(0) as usize;
    let mut class = [0u16; 256];
    let c = GetClassNameW(window, &mut class).max(0) as usize;
    Some(Target {
        hwnd: window.0 as usize as u64,
        pid,
        born: ((born.dwHighDateTime as u64) << 32) | born.dwLowDateTime as u64,
        exe: String::from_utf16_lossy(&path[..n as usize]),
        title: String::from_utf16_lossy(&title[..t]),
        class: String::from_utf16_lossy(&class[..c]),
    })
}
unsafe fn integrity(process: HANDLE) -> Option<u32> {
    let mut token = HANDLE::default();
    OpenProcessToken(process, TOKEN_QUERY, &mut token).ok()?;
    let token = Owned(token);
    let mut needed = 0;
    let _ = GetTokenInformation(token.0, TokenIntegrityLevel, None, 0, &mut needed);
    if needed == 0 || needed > 4096 {
        return None;
    }
    let mut data = vec![0usize; (needed as usize + 7) / 8];
    GetTokenInformation(
        token.0,
        TokenIntegrityLevel,
        Some(data.as_mut_ptr().cast()),
        needed,
        &mut needed,
    )
    .ok()?;
    let label = &*(data.as_ptr() as *const TOKEN_MANDATORY_LABEL);
    let count = *GetSidSubAuthorityCount(label.Label.Sid);
    if count == 0 {
        return None;
    }
    Some(*GetSidSubAuthority(label.Label.Sid, count as u32 - 1))
}
pub unsafe fn check(t: &Target) -> std::result::Result<(), String> {
    let current = target(hwnd(t)).ok_or("O aplicativo fechou.")?;
    if !t.same_window(&current) {
        return Err("A janela mudou. Atualize as ações.".into());
    }
    // Only the normal interactive desktop, never Winlogon/UAC or another session.
    let desktop = OpenInputDesktop(DESKTOP_CONTROL_FLAGS(0), false, DESKTOP_READOBJECTS)
        .map_err(|_| "Área de trabalho protegida.")?;
    let mut name = [0u16; 128];
    let mut used = 0;
    let result = GetUserObjectInformationW(
        HANDLE(desktop.0),
        UOI_NAME,
        Some(name.as_mut_ptr().cast()),
        256,
        Some(&mut used),
    );
    let _ = CloseDesktop(desktop);
    if result.is_err()
        || String::from_utf16_lossy(&name[..name.iter().position(|&v| v == 0).unwrap_or(128)])
            != "Default"
    {
        return Err("O Windows está em uma área de trabalho protegida.".into());
    }
    let p = Owned(
        OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, t.pid)
            .map_err(|_| "Sem acesso ao aplicativo.")?,
    );
    let mine = integrity(GetCurrentProcess()).ok_or("Não foi possível verificar a permissão.")?;
    let theirs = integrity(p.0).ok_or("Não foi possível verificar a permissão do aplicativo.")?;
    if theirs > mine {
        return Err(
            "O aplicativo tem privilégios superiores aos do Tungsten. Abra-o na sessão normal."
                .into(),
        );
    }
    Ok(())
}
