//! Documented per-user CustomShell policy, with an exact-value rollback receipt.
//! Does not change machine Winlogon, credentials, UAC or another user's profile.
use std::{
    io::Write,
    path::{Path, PathBuf},
};
use windows::{
    core::{w, PCWSTR},
    Win32::{Foundation::*, Storage::FileSystem::*, System::Registry::*},
};
const POLICY: &str = r"Software\Microsoft\Windows\CurrentVersion\Policies\System";
#[derive(serde::Serialize, serde::Deserialize)]
struct Receipt {
    previous: Option<String>,
    installed: String,
}
struct Key(HKEY);
impl Drop for Key {
    fn drop(&mut self) {
        unsafe {
            let _ = RegCloseKey(self.0);
        }
    }
}
fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}
fn error(e: WIN32_ERROR) -> String {
    format!(
        "O Windows recusou a configuração desta conta (código {}).",
        e.0
    )
}
fn read(key: &str) -> Result<Option<String>, String> {
    read_at(HKEY_CURRENT_USER, key, "Shell")
}
fn read_at(hive: HKEY, key: &str, name: &str) -> Result<Option<String>, String> {
    unsafe {
        let mut h = HKEY::default();
        let status = RegOpenKeyExW(hive, PCWSTR(wide(key).as_ptr()), 0, KEY_QUERY_VALUE, &mut h);
        if status == ERROR_FILE_NOT_FOUND {
            return Ok(None);
        }
        status.ok().map_err(|_| error(status))?;
        let key = Key(h);
        let mut bytes = 0;
        let mut kind = REG_VALUE_TYPE::default();
        let status = RegQueryValueExW(
            key.0,
            PCWSTR(wide(name).as_ptr()),
            None,
            Some(&mut kind),
            None,
            Some(&mut bytes),
        );
        if status == ERROR_FILE_NOT_FOUND {
            return Ok(None);
        }
        status.ok().map_err(|_| error(status))?;
        if kind != REG_SZ || bytes > 65536 || bytes % 2 != 0 {
            return Err("Uma política de shell incompatível já existe nesta conta.".into());
        }
        let mut value = vec![0u16; bytes as usize / 2];
        let status = RegQueryValueExW(
            key.0,
            PCWSTR(wide(name).as_ptr()),
            None,
            None,
            Some(value.as_mut_ptr().cast()),
            Some(&mut bytes),
        );
        status.ok().map_err(|_| error(status))?;
        value.truncate(bytes as usize / 2);
        if value.last() == Some(&0) {
            value.pop();
        }
        String::from_utf16(&value)
            .map(Some)
            .map_err(|_| "Política de shell inválida".into())
    }
}
fn write(key: &str, value: Option<&str>) -> Result<(), String> {
    unsafe {
        let mut h = HKEY::default();
        let status = RegCreateKeyExW(
            HKEY_CURRENT_USER,
            PCWSTR(wide(key).as_ptr()),
            0,
            PCWSTR::null(),
            REG_OPTION_NON_VOLATILE,
            KEY_SET_VALUE,
            None,
            &mut h,
            None,
        );
        status.ok().map_err(|_| error(status))?;
        let key = Key(h);
        let status = if let Some(value) = value {
            let bytes: Vec<u8> = wide(value).into_iter().flat_map(u16::to_le_bytes).collect();
            RegSetValueExW(key.0, w!("Shell"), 0, REG_SZ, Some(&bytes))
        } else {
            RegDeleteValueW(key.0, w!("Shell"))
        };
        if status == ERROR_FILE_NOT_FOUND && value.is_none() {
            return Ok(());
        }
        status.ok().map_err(|_| error(status))
    }
}
fn receipt() -> PathBuf {
    std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir)
        .join("Vitrine/console-boot.json")
}
fn save(path: &Path, r: &Receipt) -> Result<(), String> {
    let parent = path.parent().ok_or("Destino inválido")?;
    std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    let temp = path.with_extension("tmp");
    let mut f = std::fs::File::create(&temp).map_err(|e| e.to_string())?;
    f.write_all(&serde_json::to_vec(r).map_err(|e| e.to_string())?)
        .and_then(|_| f.sync_all())
        .map_err(|e| e.to_string())?;
    drop(f);
    unsafe {
        MoveFileExW(
            PCWSTR(wide(&temp.to_string_lossy()).as_ptr()),
            PCWSTR(wide(&path.to_string_lossy()).as_ptr()),
            MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH,
        )
        .map_err(|e| e.to_string())
    }
}
fn configure(key: &str, receipt: &Path, shell: &str) -> Result<(), String> {
    let previous = read(key)?;
    if previous.as_deref() == Some(shell) {
        return if receipt.exists() {
            Ok(())
        } else {
            Err("A interface já foi configurada, mas o registro de restauração não está disponível.".into())
        };
    }
    if receipt.exists() {
        return Err(
            "Existe um registro anterior de modo console. Restaure antes de configurar novamente."
                .into(),
        );
    }
    save(
        receipt,
        &Receipt {
            previous,
            installed: shell.into(),
        },
    )?;
    if let Err(e) = write(key, Some(shell)) {
        let _ = std::fs::remove_file(receipt);
        return Err(e);
    }
    Ok(())
}
fn rollback(key: &str, path: &Path) -> Result<(), String> {
    let bytes =
        std::fs::read(path).map_err(|_| "Nenhuma configuração anterior salva nesta conta")?;
    if bytes.len() > 65536 {
        return Err("Registro de recuperação inválido".into());
    }
    let r: Receipt =
        serde_json::from_slice(&bytes).map_err(|_| "Registro de recuperação inválido")?;
    if read(key)?.as_deref() != Some(r.installed.as_str()) {
        return Err(
            "Outra política substituiu a configuração do Tungsten. Ela foi preservada.".into(),
        );
    }
    write(key, r.previous.as_deref())?;
    std::fs::remove_file(path).map_err(|e| e.to_string())
}
pub fn supported() -> bool {
    read_at(
        HKEY_LOCAL_MACHINE,
        r"SOFTWARE\Microsoft\Windows NT\CurrentVersion",
        "EditionID",
    )
    .ok()
    .flatten()
    .is_some_and(|e| {
        ["Professional", "Enterprise", "Education", "IoTEnterprise"]
            .iter()
            .any(|prefix| e.starts_with(prefix))
    })
}
const CONFIGURADO: &str = "Modo console configurado para esta conta no próximo login.";
const PADRAO: &str = "Desktop padrão. Ative apenas na conta destinada ao console.";
/// O recado é só o estado de agora, e não o resultado de uma mudança nem um problema.
pub fn de_sempre(recado: &str) -> bool { recado == CONFIGURADO || recado == PADRAO }
/// O que abre no login desta conta: o Tungsten (`true`), a área de trabalho, ou outra coisa.
pub fn ativo() -> Option<bool> {
    match read(POLICY) {
        Ok(Some(s)) => s.ends_with(" --console-shell").then_some(true),
        Ok(None) => Some(false),
        Err(_) => None,
    }
}
/// "Windows 11 Pro 25H2", do registro. O nome de lá ainda diz 10 no 11: quem sabe é a versão.
pub fn windows() -> String {
    let de = |nome| read_at(HKEY_LOCAL_MACHINE, r"SOFTWARE\Microsoft\Windows NT\CurrentVersion", nome).ok().flatten().unwrap_or_default();
    let numero = if de("CurrentBuild").parse::<u32>().is_ok_and(|n| n >= 22000) { "11" } else { "10" };
    let edicao = match de("EditionID").as_str() { "Professional" => "Pro".to_string(), e if e.starts_with("Core") => "Home".to_string(), e => e.to_string() };
    format!("Windows {numero} {edicao} {}", de("DisplayVersion")).split_whitespace().collect::<Vec<_>>().join(" ")
}
pub fn status() -> String {
    if !supported() {
        return "Esta edição do Windows não oferece a política de interface personalizada usada pelo Tungsten.".into();
    }
    match read(POLICY) {
        Ok(Some(s)) if s.ends_with(" --console-shell") => {
            CONFIGURADO.into()
        }
        Ok(Some(_)) => "Esta conta já possui uma interface personalizada.".into(),
        Ok(None) => PADRAO.into(),
        Err(e) => e,
    }
}
pub fn enable() -> Result<String, String> {
    if !supported() {
        return Err("Este modo exige Windows Pro, Enterprise, Education ou IoT Enterprise.".into());
    }
    let current = crate::update_store::helper()
        .canonicalize()
        .map_err(|e| e.to_string())?;
    let program_files = std::env::var_os("ProgramFiles")
        .map(PathBuf::from)
        .ok_or("Pasta de programas indisponível")?;
    let program_files = program_files.canonicalize().map_err(|e| e.to_string())?;
    if !current.starts_with(program_files) {
        return Err("Instale o Tungsten pelo Setup antes de ativar o modo console.".into());
    }
    let supervisor = current.with_file_name("vitrine_shell.exe");
    if !supervisor.is_file() || !current.with_file_name("BUILD.json").is_file() {
        return Err("Instalação incompleta; repare pelo Setup.".into());
    }
    let path = supervisor.to_string_lossy();
    let path = path.strip_prefix(r"\\?\").unwrap_or(&path);
    configure(POLICY, &receipt(), &format!("\"{path}\" --console-shell"))?;
    Ok("Modo console configurado para o próximo login desta conta. A configuração anterior foi salva.".into())
}
pub fn restore() -> Result<String, String> {
    rollback(POLICY, &receipt())?;
    Ok("Interface anterior restaurada para o próximo login desta conta.".into())
}

// Uninstall checks loaded policies and durable receipts of every Windows profile.
// It never mounts/writes somebody else's hive or silently drops their console shell.
fn children(hive: HKEY, path: &str) -> Result<Vec<String>, String> {
    unsafe {
        let mut h = HKEY::default();
        let status = RegOpenKeyExW(hive, PCWSTR(wide(path).as_ptr()), 0, KEY_READ, &mut h);
        status.ok().map_err(|_| error(status))?;
        let h = Key(h);
        let mut result = Vec::new();
        for index in 0..4096 {
            let mut buf = [0u16; 256];
            let mut len = buf.len() as u32;
            let status = RegEnumKeyExW(
                h.0,
                index,
                windows::core::PWSTR(buf.as_mut_ptr()),
                &mut len,
                None,
                windows::core::PWSTR::null(),
                None,
                None,
            );
            if status == ERROR_NO_MORE_ITEMS {
                return Ok(result);
            }
            status.ok().map_err(|_| error(status))?;
            result.push(String::from_utf16_lossy(&buf[..len as usize]));
        }
        Err("Muitos perfis para verificar com segurança".into())
    }
}
fn owned_shell(shell: &str, install: &Path) -> bool {
    let expected = format!(
        "\"{}\" --console-shell",
        install.join("vitrine_shell.exe").display()
    );
    shell.eq_ignore_ascii_case(&expected)
}
pub fn uninstall_check(install: &Path) -> Result<(), String> {
    for sid in children(HKEY_USERS, "")? {
        if let Some(shell) = read_at(HKEY_USERS, &format!(r"{sid}\{POLICY}"), "Shell")? {
            if owned_shell(&shell, install) {
                return Err("Restaure o desktop em Sistema > Inicialização, na conta configurada como console, antes de desinstalar.".into());
            }
        }
    }
    let profiles = r"SOFTWARE\Microsoft\Windows NT\CurrentVersion\ProfileList";
    for sid in children(HKEY_LOCAL_MACHINE, profiles)? {
        if !sid.starts_with("S-1-5-21-") && !sid.starts_with("S-1-12-1-") {
            continue;
        }
        let key = format!(r"{profiles}\{sid}");
        // ProfileImagePath is REG_EXPAND_SZ. Expand only the documented profile path.
        let mut buf = [0u16; 32768];
        let mut size = (buf.len() * 2) as u32;
        unsafe {
            let result = RegGetValueW(
                HKEY_LOCAL_MACHINE,
                PCWSTR(wide(&key).as_ptr()),
                w!("ProfileImagePath"),
                RRF_RT_REG_SZ | RRF_RT_REG_EXPAND_SZ,
                None,
                Some(buf.as_mut_ptr().cast()),
                Some(&mut size),
            );
            result.ok().map_err(|_| error(result))?;
        }
        let path = PathBuf::from(String::from_utf16_lossy(
            &buf[..buf.iter().position(|v| *v == 0).unwrap_or(buf.len())],
        ));
        let receipt = path.join("AppData/Local/Vitrine/console-boot.json");
        match std::fs::read(&receipt){
            Err(e) if e.kind()==std::io::ErrorKind::NotFound=>{},
            Err(_)=>return Err("Não foi possível verificar o modo console de todas as contas. Entre na conta do console e restaure o desktop antes de remover o Tungsten.".into()),
            Ok(bytes)=>{
                let r:Receipt=serde_json::from_slice(&bytes).map_err(|_|"Existe um registro de recuperação inválido; repare a instalação antes de remover")?;
                if owned_shell(&r.installed,install){return Err("Uma conta ainda possui um registro de modo console. Restaure o desktop nessa conta antes de desinstalar.".into());}
            }
        }
    }
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn isolated_policy_restores_original_and_refuses_to_clobber_new_policy() {
        let nonce = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let key = format!(r"Software\VitrineTests\Boot-{}-{nonce}", std::process::id());
        let path = std::env::temp_dir().join(format!("vitrine-boot-{nonce}.json"));
        write(&key, Some("prior-shell.exe")).unwrap();
        configure(&key, &path, "new-shell.exe").unwrap();
        assert_eq!(read(&key).unwrap().as_deref(), Some("new-shell.exe"));
        configure(&key, &path, "new-shell.exe").unwrap();
        rollback(&key, &path).unwrap();
        assert_eq!(read(&key).unwrap().as_deref(), Some("prior-shell.exe"));
        configure(&key, &path, "new-shell.exe").unwrap();
        write(&key, Some("administrator-shell.exe")).unwrap();
        assert!(rollback(&key, &path).is_err());
        assert_eq!(
            read(&key).unwrap().as_deref(),
            Some("administrator-shell.exe")
        );
        unsafe {
            let _ = RegDeleteTreeW(HKEY_CURRENT_USER, PCWSTR(wide(&key).as_ptr()));
        }
        let _ = std::fs::remove_file(path);
    }
}
