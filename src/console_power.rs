//! Explicit, confirmed power requests only. Windows retains normal app vetoes.
use crate::console_model::PowerAction;
use windows::{
    core::*,
    Win32::{
        Foundation::*,
        Security::*,
        System::{Shutdown::*, Threading::*},
    },
};
pub fn execute(action: PowerAction) -> Result<()> {
    if matches!(action, PowerAction::Exit | PowerAction::CloseGame | PowerAction::Hide) {
        return Ok(());
    }
    unsafe {
        let mut token = HANDLE::default();
        OpenProcessToken(
            GetCurrentProcess(),
            TOKEN_ADJUST_PRIVILEGES | TOKEN_QUERY,
            &mut token,
        )?;
        struct Token(HANDLE);
        impl Drop for Token {
            fn drop(&mut self) {
                unsafe {
                    let _ = CloseHandle(self.0);
                }
            }
        }
        let token = Token(token);
        let mut luid = LUID::default();
        LookupPrivilegeValueW(None, SE_SHUTDOWN_NAME, &mut luid)?;
        let privileges = TOKEN_PRIVILEGES {
            PrivilegeCount: 1,
            Privileges: [LUID_AND_ATTRIBUTES {
                Luid: luid,
                Attributes: SE_PRIVILEGE_ENABLED,
            }],
        };
        let mut old = TOKEN_PRIVILEGES::default();
        let mut length = 0;
        AdjustTokenPrivileges(
            token.0,
            false,
            Some(&privileges),
            std::mem::size_of::<TOKEN_PRIVILEGES>() as u32,
            Some(&mut old),
            Some(&mut length),
        )?;
        let privilege_error = GetLastError();
        if privilege_error == ERROR_NOT_ALL_ASSIGNED {
            return Err(Error::from_win32());
        }
        if action == PowerAction::Repouso {
            // Sem forçar, e sem desligar os eventos de acordar (a rede, os alarmes): é o
            // "Suspender" do menu Iniciar. A chamada só volta quando o PC acorda.
            let dormiu = windows::Win32::System::Power::SetSuspendState(false, false, false);
            let falha = Error::from_win32();
            let _ = AdjustTokenPrivileges(token.0, false, Some(&old), 0, None, None);
            return if dormiu.as_bool() { Ok(()) } else { Err(falha) };
        }
        // Deliberately no EWX_FORCE/FORCEIFHUNG: unsaved apps can veto shutdown.
        let result = ExitWindowsEx(
            if action == PowerAction::Restart {
                EWX_REBOOT
            } else {
                EWX_POWEROFF
            },
            SHTDN_REASON_MAJOR_APPLICATION | SHTDN_REASON_MINOR_OTHER | SHTDN_REASON_FLAG_PLANNED,
        );
        let _ = AdjustTokenPrivileges(token.0, false, Some(&old), 0, None, None);
        result
    }
}
