//! Display modes come from the driver, not guessed resolution/refresh pairs.
use std::{
    fs::{File, OpenOptions},
    io::Write,
    os::windows::fs::OpenOptionsExt,
    path::PathBuf,
};
use windows::{
    core::PCWSTR,
    Win32::{Foundation::*, Graphics::Gdi::*},
};
#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, serde::Serialize, serde::Deserialize,
)]
pub struct Mode {
    pub width: u32,
    pub height: u32,
    pub hz: u32,
}
impl Mode {
    pub fn label(self) -> String {
        format!("{} × {} · {} Hz", self.width, self.height, self.hz)
    }
}
fn mode(dm: &DEVMODEW) -> Mode {
    Mode {
        width: dm.dmPelsWidth,
        height: dm.dmPelsHeight,
        hz: dm.dmDisplayFrequency,
    }
}
pub fn current() -> Result<Mode, String> {
    unsafe {
        let mut dm = DEVMODEW {
            dmSize: std::mem::size_of::<DEVMODEW>() as u16,
            ..Default::default()
        };
        if !EnumDisplaySettingsW(PCWSTR::null(), ENUM_CURRENT_SETTINGS, &mut dm).as_bool() {
            return Err("Não foi possível ler a tela principal".into());
        }
        Ok(mode(&dm))
    }
}
fn enumerate() -> Vec<DEVMODEW> {
    unsafe {
        let mut all = Vec::new();
        for index in 0..4096 {
            let mut dm = DEVMODEW {
                dmSize: std::mem::size_of::<DEVMODEW>() as u16,
                ..Default::default()
            };
            if !EnumDisplaySettingsW(PCWSTR::null(), ENUM_DISPLAY_SETTINGS_MODE(index), &mut dm)
                .as_bool()
            {
                break;
            }
            if dm.dmBitsPerPel == 32
                && dm.dmPelsWidth >= 1280
                && dm.dmPelsHeight >= 720
                && dm.dmDisplayFrequency >= 24
            {
                all.push(dm);
            }
        }
        all
    }
}
pub fn list() -> Vec<Mode> {
    let mut modes: Vec<_> = enumerate().iter().map(mode).collect();
    modes.sort_unstable_by(|a, b| b.cmp(a));
    modes.dedup();
    modes
}
pub fn apply(value: Mode, flags: CDS_TYPE) -> Result<(), String> {
    let dm = enumerate()
        .into_iter()
        .find(|dm| mode(dm) == value)
        .ok_or("O modo deixou de estar disponível no monitor")?;
    let result = unsafe {
        ChangeDisplaySettingsExW(PCWSTR::null(), Some(&dm), HWND::default(), flags, None)
    };
    if result == DISP_CHANGE_SUCCESSFUL {
        Ok(())
    } else {
        Err(format!("O driver recusou o modo (código {})", result.0))
    }
}
fn dir() -> PathBuf {
    std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir)
        .join("Vitrine")
}
fn lock() -> Result<File, String> {
    let dir = dir();
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .share_mode(0)
        .open(dir.join("display.lock"))
        .map_err(|_| "Outra alteração de tela está em andamento".into())
}
pub fn recover() {
    let path = dir().join("display-pending.json");
    if !path.exists() {
        return;
    }
    let Ok(_lock) = lock() else {
        return;
    };
    if let Ok(bytes) = std::fs::read(&path) {
        if bytes.len() < 4096 {
            if let Ok(mode) = serde_json::from_slice::<Mode>(&bytes) {
                if apply(mode, CDS_TYPE(0)).is_ok() {
                    let _ = std::fs::remove_file(path);
                }
            }
        }
    }
}
pub struct Preview {
    old: Mode,
    kept: bool,
    _lock: File,
}
impl Preview {
    pub fn start(value: Mode) -> Result<Self, String> {
        let held = lock()?;
        let old = current()?;
        apply(value, CDS_TEST)?;
        let bytes = serde_json::to_vec(&old).map_err(|e| e.to_string())?;
        let mut file =
            File::create(dir().join("display-pending.json")).map_err(|e| e.to_string())?;
        file.write_all(&bytes)
            .and_then(|_| file.sync_all())
            .map_err(|e| e.to_string())?;
        drop(file);
        let guard = Self {
            old,
            kept: false,
            _lock: held,
        };
        apply(value, CDS_TYPE(0))?;
        Ok(guard)
    }
    pub fn keep(&mut self, value: Mode) -> Result<(), String> {
        apply(value, CDS_UPDATEREGISTRY)?;
        self.kept = true;
        let _ = std::fs::remove_file(dir().join("display-pending.json"));
        Ok(())
    }
}
impl Drop for Preview {
    fn drop(&mut self) {
        if !self.kept && apply(self.old, CDS_TYPE(0)).is_ok() {
            let _ = std::fs::remove_file(dir().join("display-pending.json"));
        }
    }
}
