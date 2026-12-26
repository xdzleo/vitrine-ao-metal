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
/// O monitor que as funções abaixo leem e mudam: a tela do console. Vazio, a
/// principal do Windows (o comportamento de antes de existir a escolha).
static DEVICE: std::sync::Mutex<Vec<u16>> = std::sync::Mutex::new(Vec::new());
pub fn set_device(gdi: &str) {
    if let Ok(mut device) = DEVICE.lock() {
        *device = gdi.encode_utf16().chain(std::iter::once(0)).collect();
    }
}
fn device() -> Vec<u16> {
    DEVICE.lock().map(|d| d.clone()).unwrap_or_default()
}
fn name(device: &[u16]) -> PCWSTR {
    if device.is_empty() { PCWSTR::null() } else { PCWSTR(device.as_ptr()) }
}
/// O nome GDI da tela que as funções abaixo mudam (`\\.\DISPLAY2`), vazio na principal.
/// A escolha vale só neste processo: o supervisor, que mostra a confirmação e aplica o
/// modo, recebe o nome pela linha de comando (`--display-preview`).
pub fn device_name() -> String {
    let d = device();
    String::from_utf16_lossy(&d[..d.len().saturating_sub(1)])
}
/// Onde está essa tela na área de trabalho: a confirmação abre nela, e não na principal.
pub fn rect() -> Option<RECT> {
    unsafe extern "system" fn visitar(monitor: HMONITOR, _: HDC, _: *mut RECT, dados: LPARAM) -> BOOL {
        let (alvo, achado) = &mut *(dados.0 as *mut (String, Option<RECT>));
        let mut info = MONITORINFOEXW::default();
        info.monitorInfo.cbSize = std::mem::size_of::<MONITORINFOEXW>() as u32;
        if GetMonitorInfoW(monitor, &mut info.monitorInfo).as_bool() {
            let fim = info.szDevice.iter().position(|&c| c == 0).unwrap_or(info.szDevice.len());
            let e_ela = if alvo.is_empty() {
                info.monitorInfo.dwFlags & windows::Win32::UI::WindowsAndMessaging::MONITORINFOF_PRIMARY != 0
            } else {
                String::from_utf16_lossy(&info.szDevice[..fim]).eq_ignore_ascii_case(alvo)
            };
            if e_ela {
                *achado = Some(info.monitorInfo.rcMonitor);
                return BOOL(0);
            }
        }
        BOOL(1)
    }
    let mut dados: (String, Option<RECT>) = (device_name(), None);
    unsafe {
        let _ = EnumDisplayMonitors(HDC::default(), None, Some(visitar), LPARAM(&mut dados as *mut _ as isize));
    }
    dados.1
}
pub fn current() -> Result<Mode, String> {
    current_on(&device())
}
/// O modo da tela principal do Windows, qualquer que seja a do console.
pub fn principal() -> Result<Mode, String> {
    current_on(&[])
}
fn current_on(device: &[u16]) -> Result<Mode, String> {
    unsafe {
        let mut dm = DEVMODEW {
            dmSize: std::mem::size_of::<DEVMODEW>() as u16,
            ..Default::default()
        };
        if !EnumDisplaySettingsW(name(device), ENUM_CURRENT_SETTINGS, &mut dm).as_bool() {
            return Err("Não foi possível ler a tela principal".into());
        }
        Ok(mode(&dm))
    }
}
fn enumerate() -> Vec<DEVMODEW> {
    enumerate_on(&device())
}
fn enumerate_on(device: &[u16]) -> Vec<DEVMODEW> {
    unsafe {
        let mut all = Vec::new();
        for index in 0..4096 {
            let mut dm = DEVMODEW {
                dmSize: std::mem::size_of::<DEVMODEW>() as u16,
                ..Default::default()
            };
            if !EnumDisplaySettingsW(name(device), ENUM_DISPLAY_SETTINGS_MODE(index), &mut dm)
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
    ordenar(&enumerate())
}
/// Os modos de uma tela qualquer (`\\.\DISPLAY2`), sem mudar a que este processo usa.
#[allow(dead_code)]
pub fn list_de(gdi: &str) -> Vec<Mode> {
    let device: Vec<u16> = gdi.encode_utf16().chain(std::iter::once(0)).collect();
    ordenar(&enumerate_on(&device))
}
fn ordenar(modos: &[DEVMODEW]) -> Vec<Mode> {
    let mut modes: Vec<_> = modos.iter().map(mode).collect();
    modes.sort_unstable_by(|a, b| b.cmp(a));
    modes.dedup();
    modes
}
pub fn apply(value: Mode, flags: CDS_TYPE) -> Result<(), String> {
    apply_on(&device(), value, flags)
}
fn apply_on(device: &[u16], value: Mode, flags: CDS_TYPE) -> Result<(), String> {
    let mut dm = enumerate_on(device)
        .into_iter()
        .find(|dm| mode(dm) == value)
        .ok_or("O modo deixou de estar disponível no monitor")?;
    // Trocar o modo não muda o lugar da tela no arranjo.
    dm.dmFields &= !DM_POSITION;
    let result = unsafe {
        ChangeDisplaySettingsExW(name(device), Some(&dm), HWND::default(), flags, None)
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
/// O modo a restaurar e EM QUAL TELA: sem a tela, quem recuperava depois de uma queda
/// aplicava o modo antigo da TV na tela atual do processo — a principal, se a TV não
/// estava ligada nessa hora. O arquivo antigo (só o modo) ainda é lido.
#[derive(serde::Serialize, serde::Deserialize)]
struct Pendente {
    #[serde(flatten)]
    mode: Mode,
    #[serde(default)]
    device: String,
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
            if let Ok(p) = serde_json::from_slice::<Pendente>(&bytes) {
                let alvo: Vec<u16> = if p.device.is_empty() {
                    device()
                } else {
                    p.device.encode_utf16().chain(std::iter::once(0)).collect()
                };
                if apply_on(&alvo, p.mode, CDS_TYPE(0)).is_ok() {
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
        let bytes = serde_json::to_vec(&Pendente { mode: old, device: device_name() })
            .map_err(|e| e.to_string())?;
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn o_pendente_guarda_a_tela_e_le_o_formato_antigo() {
        let novo = serde_json::to_vec(&Pendente {
            mode: Mode { width: 3840, height: 2160, hz: 60 },
            device: r"\\.\DISPLAY2".into(),
        })
        .unwrap();
        let p: Pendente = serde_json::from_slice(&novo).unwrap();
        assert_eq!(p.mode, Mode { width: 3840, height: 2160, hz: 60 });
        assert_eq!(p.device, r"\\.\DISPLAY2", "a recuperação volta na tela certa");
        let antigo: Pendente = serde_json::from_slice(br#"{"width":1920,"height":1080,"hz":60}"#).unwrap();
        assert_eq!(antigo.mode, Mode { width: 1920, height: 1080, hz: 60 });
        assert!(antigo.device.is_empty(), "o arquivo de antes fica na tela atual");
    }
}
