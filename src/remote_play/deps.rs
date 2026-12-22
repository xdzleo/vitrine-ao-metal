//! Dependência opcional do host: o barramento de controles virtuais ViGEmBus.
//! O lowlat fala com o driver por IOCTL; não precisa do ViGEmClient.dll.
//! Os drivers HID e de tela do próprio lowlat não entram aqui: são assinados
//! para teste e exigiriam o modo de teste do Windows.
use super::{directory, Result};
use sha2::{Digest, Sha256};

const VERSION: &str = "1.22.0";
const URL: &str = "https://github.com/nefarius/ViGEmBus/releases/download/v1.22.0/ViGEmBus_1.22.0_x64_x86_arm64.exe";
/// Conferido em 2026-11-08: instalador oficial, assinatura válida da Nefarius Software Solutions e.U.
const SHA256: &str = "89220a7865076b342892f98865f3499fb7c4cfd673159e89d352c360fd014c6a";
const MAX: usize = 16 << 20;

/// O serviço do driver existe? É o mesmo teste que o lowlatd faz.
pub(super) fn vigem_installed() -> bool {
    use windows::{core::w, Win32::System::Registry::*};
    let mut key = HKEY::default();
    unsafe {
        let ok = RegOpenKeyExW(HKEY_LOCAL_MACHINE, w!("SYSTEM\\CurrentControlSet\\Services\\ViGEmBus"), 0, KEY_READ, &mut key).is_ok();
        if ok { let _ = RegCloseKey(key); }
        ok
    }
}

fn hex(bytes: &[u8]) -> String { bytes.iter().map(|b| format!("{b:02x}")).collect() }

/// Baixa, confere o hash e roda o instalador pedindo administrador.
/// `Ok(true)` quando o Windows pede reinício para concluir.
pub(super) async fn install_vigem() -> Result<bool> {
    if vigem_installed() { return Ok(false); }
    let client = reqwest::Client::builder().connect_timeout(std::time::Duration::from_secs(10))
        .timeout(std::time::Duration::from_secs(180)).https_only(true)
        .user_agent(concat!("Vitrine/", env!("CARGO_PKG_VERSION"))).build()
        .map_err(|_| "Não foi possível iniciar a conexão segura.".to_owned())?;
    let mut response = client.get(URL).send().await.map_err(|_| "Não foi possível baixar o ViGEmBus. Confira a internet.".to_owned())?;
    if !response.status().is_success() { return Err(format!("O GitHub recusou o download do ViGEmBus ({}).", response.status().as_u16())); }
    let mut data = Vec::new();
    while let Some(chunk) = response.chunk().await.map_err(|_| "O download do ViGEmBus foi interrompido.".to_owned())? {
        if data.len() + chunk.len() > MAX { return Err("O instalador do ViGEmBus veio maior que o esperado.".into()); }
        data.extend_from_slice(&chunk);
    }
    if hex(&Sha256::digest(&data)) != SHA256 { return Err("O instalador do ViGEmBus não confere com a versão verificada; nada foi instalado.".into()); }
    let dir = directory();
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let file = dir.join(format!("ViGEmBus_{VERSION}.exe"));
    crate::update_store::atomic(&file, &data)?;
    let code = tokio::task::spawn_blocking(move || run_elevated(&file)).await.map_err(|e| e.to_string())??;
    match code {
        0 | 3010 | 1641 if vigem_installed() => Ok(code != 0),
        0 | 3010 | 1641 => Ok(true),
        1223 | 1602 => Err("A instalação do ViGEmBus foi cancelada.".into()),
        code => Err(format!("O instalador do ViGEmBus terminou com o código {code}.")),
    }
}

fn run_elevated(file: &std::path::Path) -> Result<u32> {
    use windows::{core::{w, HSTRING, PCWSTR}, Win32::{Foundation::*, System::Threading::*, UI::Shell::*}};
    let path = HSTRING::from(file.as_os_str());
    let mut info = SHELLEXECUTEINFOW {
        cbSize: std::mem::size_of::<SHELLEXECUTEINFOW>() as u32,
        fMask: SEE_MASK_NOCLOSEPROCESS | SEE_MASK_NOASYNC,
        lpVerb: w!("runas"), lpFile: PCWSTR(path.as_ptr()),
        // Instalador WiX: mostra o progresso, não pergunta nada e não reinicia sozinho.
        lpParameters: w!("/passive /norestart"),
        nShow: 1, ..Default::default()
    };
    // O pedido de administrador precisa da frente, que a dashboard tranca (`foco_trava`).
    crate::foco_trava::liberar();
    unsafe {
        if ShellExecuteExW(&mut info).is_err() {
            let error = GetLastError();
            return if error == ERROR_CANCELLED { Ok(1223) } else { Err(format!("O Windows não abriu o instalador ({}).", error.0)) };
        }
        if info.hProcess.is_invalid() { return Err("O instalador abriu sem um processo para acompanhar.".into()); }
        WaitForSingleObject(info.hProcess, INFINITE);
        let mut code = 0u32;
        let _ = GetExitCodeProcess(info.hProcess, &mut code);
        let _ = CloseHandle(info.hProcess);
        Ok(code)
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn pinned_installer_is_the_official_release() {
        assert!(super::URL.starts_with("https://github.com/nefarius/ViGEmBus/releases/download/v1.22.0/"));
        assert_eq!(super::SHA256.len(), 64);
    }
}
