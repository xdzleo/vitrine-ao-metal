//! BATERIA DO CONTROLE GAMESIR, para a cápsula do perfil (Home e menu rápido).
//!
//! POR QUE NÃO O XINPUT: o receptor da GameSir se apresenta como controle de Xbox 360
//! com fio, e `XInputGetBatteryInformation` responde sempre "com fio, cheio".
//!
//! DE ONDE VEM: o receptor tem uma interface HID do fabricante (página de uso 0xFFF0,
//! relatórios de 64 bytes). Lá ele manda o relatório 0x12 com o estado do controle:
//! byte 35 é "carregando" (1 = sim) e o byte 36 é a carga em %. É o que o GameSir
//! Connect lê (`proxyG7ProCE.parseGamepadState`). Sozinho ele fica calado: só fala
//! por uns 2 segundos depois do "sinal de vida" `0F F2 00`, que o próprio GameSir
//! Connect manda. Então, a cada `INTERVALO`, abre, manda o sinal, pega o primeiro 0x12
//! e fecha. Medido no G7 Pro 8K (receptor 3537:10C6), com o GameSir Connect fechado.

use std::sync::atomic::{AtomicU16, Ordering};
use std::time::Duration;

use windows::core::PCWSTR;
use windows::Win32::Devices::DeviceAndDriverInstallation::*;
use windows::Win32::Devices::HumanInterfaceDevice::*;
use windows::Win32::Foundation::{CloseHandle, GENERIC_READ, GENERIC_WRITE, HANDLE, HWND, LPARAM, WAIT_OBJECT_0, WPARAM};
use windows::Win32::Storage::FileSystem::*;
use windows::Win32::System::Threading::{CreateEventW, WaitForSingleObject};
use windows::Win32::System::IO::{CancelIoEx, GetOverlappedResult, OVERLAPPED};
use windows::Win32::UI::WindowsAndMessaging::{PostMessageW, WM_APP};

/// A leitura mudou: a janela acorda e redesenha.
pub const WM_BATERIA: u32 = WM_APP + 41;
const GAMESIR: u16 = 0x3537;
const PAGINA_DO_FABRICANTE: u16 = 0xFFF0;
const RELATORIO_DE_ESTADO: u8 = 0x12;
const SINAL_DE_VIDA: [u8; 3] = [0x0F, 0xF2, 0x00];
/// A carga muda devagar; o GameSir Connect pergunta a cada minuto.
const INTERVALO: Duration = Duration::from_secs(30);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Bateria {
    pub porcento: u8,
    pub carregando: bool,
}

/// 0 = sem controle GameSir; senão `0x100 | porcento | carregando << 9`.
static ATUAL: AtomicU16 = AtomicU16::new(0);

pub fn atual() -> Option<Bateria> {
    let v = ATUAL.load(Ordering::Relaxed);
    (v & 0x100 != 0).then(|| Bateria { porcento: (v & 0xFF) as u8, carregando: v & 0x200 != 0 })
}

fn guardar(b: Option<Bateria>) -> bool {
    let v = b.map_or(0, |b| 0x100 | b.porcento as u16 | (b.carregando as u16) << 9);
    ATUAL.swap(v, Ordering::Relaxed) != v
}

/// Lê os bytes 35 (carregando) e 36 (carga) do relatório de estado.
pub fn ler_relatorio(r: &[u8]) -> Option<Bateria> {
    if r.len() < 37 || r[0] != RELATORIO_DE_ESTADO || r[36] > 100 {
        return None;
    }
    Some(Bateria { porcento: r[36], carregando: r[35] == 1 })
}

/// Pergunta em segundo plano e avisa a janela quando a leitura muda.
pub fn iniciar(hwnd: HWND) {
    let janela = hwnd.0 as isize;
    let _ = std::thread::Builder::new().name("bateria-controle".into()).spawn(move || loop {
        // O receptor com o controle desligado responde 0%: não há carga para mostrar.
        let b = unsafe { perguntar() }.filter(|b| b.porcento > 0 || b.carregando);
        if guardar(b) {
            unsafe {
                let _ = PostMessageW(HWND(janela as *mut _), WM_BATERIA, WPARAM(0), LPARAM(0));
            }
        }
        std::thread::sleep(INTERVALO);
    });
}

/// Acha a interface do fabricante de um receptor GameSir e lê a bateria uma vez.
unsafe fn perguntar() -> Option<Bateria> {
    let guid = HidD_GetHidGuid();
    let set = SetupDiGetClassDevsW(Some(&guid), PCWSTR::null(), None, DIGCF_PRESENT | DIGCF_DEVICEINTERFACE).ok()?;
    let mut achou = None;
    let mut index = 0;
    loop {
        let mut interface = SP_DEVICE_INTERFACE_DATA { cbSize: std::mem::size_of::<SP_DEVICE_INTERFACE_DATA>() as u32, ..Default::default() };
        if SetupDiEnumDeviceInterfaces(set, None, &guid, index, &mut interface).is_err() {
            break;
        }
        index += 1;
        let mut required = 0u32;
        let _ = SetupDiGetDeviceInterfaceDetailW(set, &interface, None, 0, Some(&mut required), None);
        if required == 0 {
            continue;
        }
        let mut buffer = vec![0u64; (required as usize).div_ceil(8)];
        let detail = buffer.as_mut_ptr() as *mut SP_DEVICE_INTERFACE_DETAIL_DATA_W;
        (*detail).cbSize = if cfg!(target_pointer_width = "64") { 8 } else { 6 };
        if SetupDiGetDeviceInterfaceDetailW(set, &interface, Some(detail), required, None, None).is_err() {
            continue;
        }
        let path = PCWSTR::from_raw((*detail).DevicePath.as_ptr());
        // Filtra pelo caminho antes de abrir: abrir teclado e mouse dá "acesso negado".
        if !path.to_string().unwrap_or_default().to_ascii_lowercase().contains("vid_3537") {
            continue;
        }
        if let Some(b) = ler(path) {
            achou = Some(b);
            break;
        }
    }
    let _ = SetupDiDestroyDeviceInfoList(set);
    achou
}

unsafe fn ler(path: PCWSTR) -> Option<Bateria> {
    let handle = CreateFileW(
        path,
        GENERIC_READ.0 | GENERIC_WRITE.0,
        FILE_SHARE_READ | FILE_SHARE_WRITE,
        None,
        OPEN_EXISTING,
        FILE_FLAG_OVERLAPPED,
        None,
    )
    .ok()?;
    let r = conversar(handle);
    let _ = CloseHandle(handle);
    r
}

unsafe fn conversar(handle: HANDLE) -> Option<Bateria> {
    let mut attributes = HIDD_ATTRIBUTES { Size: std::mem::size_of::<HIDD_ATTRIBUTES>() as u32, ..Default::default() };
    if !HidD_GetAttributes(handle, &mut attributes).as_bool() || attributes.VendorID != GAMESIR {
        return None;
    }
    let mut preparsed = PHIDP_PREPARSED_DATA::default();
    if !HidD_GetPreparsedData(handle, &mut preparsed).as_bool() {
        return None;
    }
    let mut caps = HIDP_CAPS::default();
    let ok = HidP_GetCaps(preparsed, &mut caps).is_ok();
    HidD_FreePreparsedData(preparsed);
    if !ok || caps.UsagePage != PAGINA_DO_FABRICANTE || caps.InputReportByteLength < 37 || caps.OutputReportByteLength < 3 {
        return None;
    }
    let evento = CreateEventW(None, true, false, PCWSTR::null()).ok()?;
    let r = (|| {
        let mut saida = vec![0u8; caps.OutputReportByteLength as usize];
        saida[..3].copy_from_slice(&SINAL_DE_VIDA);
        io(handle, evento, &mut saida, true, 300)?;
        let mut entrada = vec![0u8; caps.InputReportByteLength as usize];
        // O 0x12 vem a cada poucos milissegundos; outros relatórios podem vir no meio.
        let ate = std::time::Instant::now() + Duration::from_millis(800);
        while std::time::Instant::now() < ate {
            let n = io(handle, evento, &mut entrada, false, 300)?;
            if let Some(b) = ler_relatorio(&entrada[..n]) {
                return Some(b);
            }
        }
        None
    })();
    let _ = CloseHandle(evento);
    r
}

/// Uma leitura ou escrita com prazo; devolve os bytes transferidos.
unsafe fn io(handle: HANDLE, evento: HANDLE, buf: &mut [u8], escrever: bool, prazo_ms: u32) -> Option<usize> {
    let mut ov = OVERLAPPED { hEvent: evento, ..Default::default() };
    let _ = windows::Win32::System::Threading::ResetEvent(evento);
    let _ = if escrever { WriteFile(handle, Some(buf), None, Some(&mut ov)) } else { ReadFile(handle, Some(buf), None, Some(&mut ov)) };
    let mut n = 0u32;
    if WaitForSingleObject(evento, prazo_ms) != WAIT_OBJECT_0 {
        let _ = CancelIoEx(handle, Some(&ov));
        let _ = GetOverlappedResult(handle, &ov, &mut n, true);
        return None;
    }
    GetOverlappedResult(handle, &ov, &mut n, false).ok()?;
    Some(n as usize)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Relatório real do G7 Pro 8K: 100%, sem carregar.
    #[test]
    fn le_o_relatorio_de_estado_do_g7() {
        let hex = "12808080800f05006200acf40059007f00d0ffa2f8611cf9ee00000000000000000000006403ffffffffffffffffffffffffffffff0084817c7c0f05";
        let r: Vec<u8> = (0..hex.len()).step_by(2).map(|i| u8::from_str_radix(&hex[i..i + 2], 16).unwrap()).collect();
        assert_eq!(ler_relatorio(&r), Some(Bateria { porcento: 100, carregando: false }));
        let mut c = r.clone();
        c[35] = 1;
        c[36] = 42;
        assert_eq!(ler_relatorio(&c), Some(Bateria { porcento: 42, carregando: true }));
    }

    #[test]
    fn recusa_outros_relatorios_e_carga_impossivel() {
        let mut r = vec![0u8; 64];
        r[0] = 0x10;
        r[36] = 50;
        assert_eq!(ler_relatorio(&r), None, "resposta de comando, não estado");
        r[0] = 0x12;
        r[36] = 0xFF;
        assert_eq!(ler_relatorio(&r), None);
        assert_eq!(ler_relatorio(&r[..20]), None);
    }

    #[test]
    fn guarda_e_devolve() {
        assert!(guardar(Some(Bateria { porcento: 7, carregando: true })));
        assert_eq!(atual(), Some(Bateria { porcento: 7, carregando: true }));
        assert!(!guardar(Some(Bateria { porcento: 7, carregando: true })), "sem mudança, sem aviso");
        assert!(guardar(None));
        assert_eq!(atual(), None);
    }
}
