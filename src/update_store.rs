//! Durable per-user dashboard slots. The installed supervisor is never replaced.
//! No network, registry, or periodic work. Writes hold an exclusive Windows lock.
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    fs::{File, OpenOptions},
    io::{Read, Write},
    os::windows::fs::{MetadataExt, OpenOptionsExt},
    path::{Path, PathBuf},
};
use windows::{core::PCWSTR, Win32::Storage::FileSystem::*};
pub type Result<T> = std::result::Result<T, String>;
pub const PROTOCOL: u32 = 1;
pub const MAX_PACKAGE: u64 = 512 * 1024 * 1024;
pub const MAX_PAYLOAD: u64 = 1024 * 1024 * 1024;
/// User-writable slots must never inherit an elevated supervisor token. Elevated
/// (the Vitrine always opens elevated, see `elevacao.rs`), slots live under the
/// install folder in Program Files, which only an administrator can change.
pub fn can_run_slots() -> bool {
    !elevated() || protected(&root())
}

/// `path` is inside Program Files (64-bit), where only an administrator writes.
fn protected(path: &Path) -> bool {
    let base = std::env::var_os("ProgramW6432").or_else(|| std::env::var_os("ProgramFiles"))
        .map(|p| p.to_string_lossy().to_lowercase()).unwrap_or_else(|| "c:\\program files".into());
    let base = base.trim_end_matches('\\');
    let target = path.to_string_lossy().to_lowercase();
    target.len() > base.len() && target.starts_with(base) && target.as_bytes()[base.len()] == b'\\'
}

pub fn elevated() -> bool {
    use windows::Win32::{Foundation::*, Security::*, System::Threading::*};
    unsafe {
        let mut token = HANDLE::default();
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token).is_err() {
            return false;
        }
        let mut elevation = TOKEN_ELEVATION::default();
        let mut bytes = 0;
        let valid = GetTokenInformation(
            token,
            TokenElevation,
            Some((&mut elevation as *mut TOKEN_ELEVATION).cast()),
            std::mem::size_of::<TOKEN_ELEVATION>() as u32,
            &mut bytes,
        )
        .is_ok();
        let _ = CloseHandle(token);
        valid && elevation.TokenIsElevated != 0
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct FileInfo {
    pub bytes: u64,
    pub sha256: String,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Manifest {
    pub format: u32,
    pub version: String,
    pub minimum_supervisor: String,
    pub files: BTreeMap<String, FileInfo>,
}
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct State {
    pub active: Option<String>,
    pub previous: Option<String>,
    pub pending: bool,
    pub attempted: bool,
    pub note: String,
}
/// Where slots live: the install folder when elevated (protected), the user's
/// folder otherwise. Both the supervisor and the dashboard compute the same one.
pub fn root() -> PathBuf {
    if elevated() { installed_root().join("updates") } else { user_root() }
}

/// The user's own Vitrine folder for updates (and per-user secrets).
pub fn user_root() -> PathBuf {
    std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir)
        .join("Vitrine/updates")
}
pub fn installed_root() -> PathBuf {
    // Only a path hint from our supervisor; boot still checks Program Files.
    std::env::var_os("VITRINE_INSTALL_ROOT")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            std::env::current_exe()
                .unwrap_or_default()
                .parent()
                .unwrap_or(Path::new("."))
                .to_owned()
        })
}
pub fn helper() -> PathBuf {
    installed_root().join("vitrine_shell.exe")
}
pub fn version(s: &str) -> Result<[u32; 3]> {
    let v: Vec<_> = s.split('.').map(str::parse::<u32>).collect();
    if v.len() != 3 || v.iter().any(|n| n.is_err()) || s.len() > 32 {
        return Err("Versão inválida".into());
    }
    let n = [
        v[0].as_ref().unwrap().to_owned(),
        v[1].as_ref().unwrap().to_owned(),
        v[2].as_ref().unwrap().to_owned(),
    ];
    if s != format!("{}.{}.{}", n[0], n[1], n[2]) {
        return Err("Versão não canônica".into());
    }
    Ok(n)
}
fn slot_name(s: &str) -> bool {
    s.len() <= 64
        && s.split_once('-').is_some_and(|(v, h)| {
            version(v).is_ok() && h.len() == 16 && h.bytes().all(|c| c.is_ascii_hexdigit())
        })
}
pub fn read_bounded(path: &Path, limit: u64) -> Result<Vec<u8>> {
    let f = File::open(path).map_err(|e| e.to_string())?;
    if f.metadata().map_err(|e| e.to_string())?.len() > limit {
        return Err("Arquivo excede o limite".into());
    }
    let mut data = Vec::new();
    f.take(limit + 1)
        .read_to_end(&mut data)
        .map_err(|e| e.to_string())?;
    if data.len() as u64 > limit {
        return Err("Arquivo excede o limite".into());
    }
    Ok(data)
}
pub fn atomic(path: &Path, data: &[u8]) -> Result<()> {
    let tmp = path.with_extension("tmp");
    let mut f = File::create(&tmp).map_err(|e| e.to_string())?;
    f.write_all(data)
        .and_then(|_| f.sync_all())
        .map_err(|e| e.to_string())?;
    drop(f);
    let wide = |p: &Path| {
        p.as_os_str()
            .to_string_lossy()
            .encode_utf16()
            .chain(Some(0))
            .collect::<Vec<_>>()
    };
    unsafe {
        MoveFileExW(
            PCWSTR(wide(&tmp).as_ptr()),
            PCWSTR(wide(path).as_ptr()),
            MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH,
        )
        .map_err(|e| e.to_string())
    }
}
pub fn load(root: &Path) -> Result<State> {
    if !root.join("state.json").exists() {
        return Ok(State::default());
    }
    let state: State = serde_json::from_slice(&read_bounded(&root.join("state.json"), 16384)?)
        .map_err(|e| e.to_string())?;
    if state
        .active
        .iter()
        .chain(state.previous.iter())
        .any(|s| !slot_name(s))
    {
        return Err("Referência de atualização inválida".into());
    }
    Ok(state)
}
struct Store {
    root: PathBuf,
    _lock: File,
}
impl Store {
    fn open(root: &Path) -> Result<Self> {
        std::fs::create_dir_all(root).map_err(|e| e.to_string())?;
        no_reparse(root)?;
        let lock = OpenOptions::new()
            .create(true)
            .read(true)
            .write(true)
            .share_mode(0)
            .open(root.join("update.lock"))
            .map_err(|_| "Outra operação de atualização está em andamento")?;
        Ok(Self {
            root: root.to_owned(),
            _lock: lock,
        })
    }
    fn save(&self, state: &State) -> Result<()> {
        atomic(
            &self.root.join("state.json"),
            &serde_json::to_vec(state).map_err(|e| e.to_string())?,
        )
    }
}
fn no_reparse(path: &Path) -> Result<()> {
    for p in path.ancestors() {
        if std::fs::symlink_metadata(p).is_ok_and(|m| m.file_attributes() & 0x400 != 0) {
            return Err("Destino de atualização contém um redirecionamento de pasta".into());
        }
    }
    Ok(())
}
pub fn file_name(s: &str) -> bool {
    if s.is_empty() || s.len() > 220 || s.contains('\\') || s.contains(':') || s.starts_with('/') {
        return false;
    }
    if s.split('/').any(|p| {
        p.is_empty()
            || p == "."
            || p == ".."
            || p.ends_with('.')
            || p.ends_with(' ')
            || !p
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b))
            || matches!(
                p.split('.')
                    .next()
                    .unwrap_or("")
                    .to_ascii_uppercase()
                    .as_str(),
                "CON"
                    | "PRN"
                    | "AUX"
                    | "NUL"
                    | "COM1"
                    | "COM2"
                    | "COM3"
                    | "COM4"
                    | "COM5"
                    | "COM6"
                    | "COM7"
                    | "COM8"
                    | "COM9"
                    | "LPT1"
                    | "LPT2"
                    | "LPT3"
                    | "LPT4"
                    | "LPT5"
                    | "LPT6"
                    | "LPT7"
                    | "LPT8"
                    | "LPT9"
            )
    }) {
        return false;
    }
    matches!(
        s,
        "vitrine.exe"
            | "vitrine_cli.exe"
            | "steam_achievements.exe"
            | "ui_bridge.exe"
            | "torrent_host.exe"
            | "vitrine_sensor.exe"
            | "vitrine_toast.exe"
            | "dstorage.dll"
            | "dstoragecore.dll"
            | "BUILD.json"
    ) || [
        "assets/",
        "media/",
        "licenses/",
        "docs/",
        "launcher_profiles/",
    ]
    .iter()
    .any(|p| s.starts_with(p))
}
pub fn manifest(root: &Path, slot: &str) -> Result<Manifest> {
    if !slot_name(slot) {
        return Err("Versão inválida".into());
    }
    let dir = root.join("versions").join(slot);
    no_reparse(&dir)?;
    let m: Manifest = serde_json::from_slice(&read_bounded(&dir.join("UPDATE.json"), 262144)?)
        .map_err(|e| e.to_string())?;
    validate(&m, env!("CARGO_PKG_VERSION"))?;
    if !slot.starts_with(&format!("{}-", m.version)) {
        return Err("Versão do pacote não corresponde à pasta".into());
    }
    Ok(m)
}
fn validate(m: &Manifest, supervisor: &str) -> Result<()> {
    if m.format != PROTOCOL || version(&m.minimum_supervisor)? > version(supervisor)? {
        return Err("Esta versão exige instalar um Setup mais recente".into());
    }
    version(&m.version)?;
    if m.files.is_empty() || m.files.len() > 256 {
        return Err("Manifesto de atualização inválido".into());
    }
    let mut total = 0u64;
    let mut names = std::collections::HashSet::new();
    for (name, f) in &m.files {
        if !file_name(name)
            || !names.insert(name.to_ascii_lowercase())
            || f.bytes > 256 * 1024 * 1024
            || f.sha256.len() != 64
            || !f.sha256.bytes().all(|b| b.is_ascii_hexdigit())
        {
            return Err("Conteúdo de atualização inválido".into());
        }
        total = total.checked_add(f.bytes).ok_or("Pacote grande demais")?;
    }
    if total > MAX_PAYLOAD
        || ![
            "vitrine.exe",
            "steam_achievements.exe",
            "ui_bridge.exe",
            "dstorage.dll",
            "dstoragecore.dll",
        ]
        .iter()
        .all(|n| m.files.contains_key(*n))
    {
        return Err("Pacote incompleto ou grande demais".into());
    }
    Ok(())
}
pub fn sha256(path: &Path) -> Result<String> {
    use sha2::{Digest, Sha256};
    let mut hash = Sha256::new();
    let mut file = File::open(path).map_err(|e| e.to_string())?;
    let mut buf = [0u8; 65536];
    loop {
        let n = file.read(&mut buf).map_err(|e| e.to_string())?;
        if n == 0 {
            break;
        }
        hash.update(&buf[..n]);
    }
    Ok(format!("{:x}", hash.finalize()))
}
pub fn stage(root: &Path, package: &Path, expected: &str, supervisor: &str) -> Result<String> {
    let _store = Store::open(root)?;
    if expected.len() != 64
        || !expected.bytes().all(|c| c.is_ascii_hexdigit())
        || std::fs::metadata(package).map_err(|e| e.to_string())?.len() > MAX_PACKAGE
        || sha256(package)? != expected.to_ascii_lowercase()
    {
        return Err("A verificação SHA-256 do pacote falhou".into());
    }
    let file = File::open(package).map_err(|e| e.to_string())?;
    let mut archive = zip::ZipArchive::new(file).map_err(|e| e.to_string())?;
    if archive.len() > 257 {
        return Err("Pacote tem arquivos demais".into());
    }
    let mut bytes = Vec::new();
    archive
        .by_name("UPDATE.json")
        .map_err(|_| "Manifesto ausente")?
        .take(262145)
        .read_to_end(&mut bytes)
        .map_err(|e| e.to_string())?;
    if bytes.len() > 262144 {
        return Err("Manifesto grande demais".into());
    }
    let m: Manifest = serde_json::from_slice(&bytes).map_err(|e| e.to_string())?;
    validate(&m, supervisor)?;
    if archive.len() != m.files.len() + 1 {
        return Err("Pacote contém arquivos não declarados".into());
    }
    let name = format!("{}-{}", &m.version, &expected[..16].to_ascii_lowercase());
    let versions = root.join("versions");
    std::fs::create_dir_all(&versions).map_err(|e| e.to_string())?;
    no_reparse(&versions)?;
    let target = versions.join(&name);
    // Never overwrite a live slot. A second download of the same package verifies it.
    if target.exists() {
        verify_slot(root, &name)?;
        return Ok(name);
    }
    let pending = versions.join(format!(
        ".staging-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos()
    ));
    std::fs::create_dir(&pending).map_err(|e| e.to_string())?;
    let result = (|| {
        let mut seen = std::collections::HashSet::new();
        for i in 0..archive.len() {
            let mut entry = archive.by_index(i).map_err(|e| e.to_string())?;
            let n = entry.name().to_owned();
            if !seen.insert(n.clone())
                || entry.is_dir()
                || entry.unix_mode().is_some_and(|v| v & 0o170000 == 0o120000)
            {
                return Err("Entrada duplicada ou link no pacote".into());
            }
            if n == "UPDATE.json" {
                continue;
            }
            let info = m.files.get(&n).ok_or("Arquivo não declarado")?;
            if entry.size() != info.bytes {
                return Err("Tamanho incorreto no pacote".into());
            }
            let dest = pending.join(&n);
            std::fs::create_dir_all(dest.parent().ok_or("Destino inválido")?)
                .map_err(|e| e.to_string())?;
            let mut f = OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&dest)
                .map_err(|e| e.to_string())?;
            let copied = std::io::copy(&mut (&mut entry).take(info.bytes + 1), &mut f)
                .map_err(|e| e.to_string())?;
            f.sync_all().map_err(|e| e.to_string())?;
            drop(f);
            if copied != info.bytes || sha256(&dest)? != info.sha256.to_ascii_lowercase() {
                return Err("Arquivo corrompido no pacote".into());
            }
        }
        atomic(&pending.join("UPDATE.json"), &bytes)?;
        std::fs::rename(&pending, &target).map_err(|e| e.to_string())?;
        Ok(name)
    })();
    if result.is_err()
        && pending.parent() == Some(versions.as_path())
        && pending.exists()
        && no_reparse(&pending).is_ok()
    {
        let _ = std::fs::remove_dir_all(&pending);
    }
    result
}
pub fn verify_slot(root: &Path, slot: &str) -> Result<()> {
    let m = manifest(root, slot)?;
    for (n, f) in m.files {
        let p = root.join("versions").join(slot).join(n);
        no_reparse(&p)?;
        if std::fs::metadata(&p).map_err(|e| e.to_string())?.len() != f.bytes
            || sha256(&p)? != f.sha256.to_ascii_lowercase()
        {
            return Err("Arquivos da versão foram alterados; baixe novamente".into());
        }
    }
    Ok(())
}
pub fn activate(root: &Path, slot: &str) -> Result<()> {
    let store = Store::open(root)?;
    verify_slot(root, slot)?;
    let mut s = load(root)?;
    if s.pending {
        return Err("A versão atual ainda está em validação".into());
    }
    if s.active.as_deref() == Some(slot) {
        return Err("Esta versão já está selecionada".into());
    }
    s.previous = s.active.take();
    s.active = Some(slot.into());
    s.pending = true;
    s.attempted = false;
    s.note = "Nova versão preparada para a próxima abertura".into();
    store.save(&s)?;
    podar(root, &s);
    Ok(())
}
/* SÓ A ATIVA E A ANTERIOR FICAM: cada atualização pelo menu deixava a pasta de uma versão
 * inteira (até 1 GB) para trás, para sempre. As outras saem, e as preparações largadas no
 * meio também. Só nomes do nosso formato e nunca um redirecionamento: o apagar não sai de
 * `versions`. Chamada com a trava (`Store`) na mão, depois do estado gravado. */
fn podar(root: &Path, s: &State) {
    let versions = root.join("versions");
    if no_reparse(&versions).is_err() {
        return;
    }
    let Ok(itens) = std::fs::read_dir(&versions) else { return };
    for item in itens.flatten() {
        let nome = item.file_name().to_string_lossy().into_owned();
        let manter = s.active.as_deref() == Some(nome.as_str()) || s.previous.as_deref() == Some(nome.as_str());
        if manter || !(slot_name(&nome) || nome.starts_with(".staging-")) {
            continue;
        }
        let pasta = item.path();
        if std::fs::symlink_metadata(&pasta).is_ok_and(|m| m.is_dir() && m.file_attributes() & 0x400 == 0) {
            let _ = std::fs::remove_dir_all(&pasta);
        }
    }
}
fn revert(s: &mut State, reason: &str) {
    s.active = s.previous.take();
    s.pending = false;
    s.attempted = false;
    s.note = reason.into();
}
pub fn rollback(root: &Path) -> Result<()> {
    let store = Store::open(root)?;
    let mut s = load(root)?;
    if s.active.is_none() {
        return Err("A instalação original já está em uso".into());
    }
    if let Some(slot) = &s.previous {
        verify_slot(root, slot)?;
    }
    revert(&mut s, "Versão anterior restaurada");
    store.save(&s)
}
pub fn failed(root: &Path) -> Result<bool> {
    let store = Store::open(root)?;
    let mut s = load(root)?;
    if !s.pending {
        return Ok(false);
    }
    revert(
        &mut s,
        "A nova versão falhou ao abrir. Versão anterior restaurada.",
    );
    store.save(&s)?;
    Ok(true)
}
pub fn healthy(root: &Path, slot: Option<&str>) -> Result<()> {
    let store = Store::open(root)?;
    let mut s = load(root)?;
    if s.pending && s.active.as_deref() == slot && s.attempted {
        s.pending = false;
        s.attempted = false;
        s.note = "Versão validada pelo supervisor".into();
        store.save(&s)?;
    }
    Ok(())
}
pub struct Launch {
    pub exe: PathBuf,
    pub slot: Option<String>,
    pub trial: bool,
}
pub fn begin(root: &Path, base: &Path) -> Result<Launch> {
    let store = Store::open(root)?;
    let mut s = load(root)?;
    if s.pending && s.attempted {
        revert(
            &mut s,
            "A validação anterior foi interrompida. Versão anterior restaurada.",
        );
        store.save(&s)?;
    }
    let mut chosen = None;
    if let Some(slot) = s.active.clone() {
        match manifest(root, &slot) {
            Ok(m) if version(&m.version)? > version(env!("CARGO_PKG_VERSION"))? => {
                let dir = root.join("versions").join(&slot);
                let exe = dir.join("vitrine.exe");
                // Hash the executable once per launch, not the whole media runtime.
                no_reparse(&exe)?;
                if m.files
                    .get("vitrine.exe")
                    // Sem caixa, como `stage` e `verify_slot`: o manifesto pode vir em maiúsculas.
                    .is_some_and(|f| sha256(&exe).is_ok_and(|h| h.eq_ignore_ascii_case(&f.sha256)))
                {
                    chosen = Some((slot, exe));
                }
            }
            _ => {}
        }
        if chosen.is_none() {
            s.active = None;
            s.previous = None;
            s.pending = false;
            s.attempted = false;
            s.note="Instalação original em uso; versão adicional indisponível ou substituída pelo Setup".into();
            store.save(&s)?;
        }
    }
    if let Some((slot, exe)) = chosen {
        if s.pending {
            s.attempted = true;
            store.save(&s)?;
        }
        Ok(Launch {
            exe,
            slot: Some(slot),
            trial: s.pending,
        })
    } else {
        Ok(Launch {
            exe: base.join("vitrine.exe"),
            slot: None,
            trial: false,
        })
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn sandbox() -> PathBuf {
        let path = std::env::temp_dir().join(format!(
            "Vitrine-update-test-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir(&path).unwrap();
        path
    }
    fn package(dir: &Path, bad_hash: bool) -> PathBuf {
        use sha2::{Digest, Sha256};
        let data = b"MZ update test fixture";
        let hash = format!("{:x}", Sha256::digest(data));
        let names = [
            "vitrine.exe",
            "steam_achievements.exe",
            "ui_bridge.exe",
            "dstorage.dll",
            "dstoragecore.dll",
        ];
        let m = Manifest {
            format: PROTOCOL,
            version: "99.1.0".into(),
            minimum_supervisor: "1.7.0".into(),
            files: names
                .iter()
                .map(|n| {
                    (
                        n.to_string(),
                        FileInfo {
                            bytes: data.len() as u64,
                            sha256: if bad_hash {
                                "0".repeat(64)
                            } else {
                                hash.clone()
                            },
                        },
                    )
                })
                .collect(),
        };
        let path = dir.join(if bad_hash { "bad.zip" } else { "good.zip" });
        let mut zip = zip::ZipWriter::new(File::create(&path).unwrap());
        let opts = zip::write::SimpleFileOptions::default();
        zip.start_file("UPDATE.json", opts).unwrap();
        zip.write_all(&serde_json::to_vec(&m).unwrap()).unwrap();
        for n in names {
            zip.start_file(n, opts).unwrap();
            zip.write_all(data).unwrap();
        }
        zip.finish().unwrap();
        path
    }
    #[test]
    fn rejects_windows_path_aliases_and_incompatible_manifests() {
        for n in [
            "../vitrine.exe",
            "media/../a",
            "media/a:stream",
            "C:/vitrine.exe",
            "/vitrine.exe",
            "media\\a",
            "media/NUL.txt",
            "media/COM1",
            "media/a.",
            "media//a",
            "vitrine_shell.exe",
        ] {
            assert!(!file_name(n), "{n}");
        }
        assert!(file_name("assets/console/ambient/61a273e74ec6fc88.bc7"));
        assert!(version("1.2.3").is_ok());
        assert!(version("1.2").is_err());
        assert!(version("01.2.3").is_err());
        let m = Manifest {
            format: PROTOCOL,
            version: "99.1.0".into(),
            minimum_supervisor: "99.0.0".into(),
            files: BTreeMap::new(),
        };
        assert!(validate(&m, "1.7.0").is_err());
    }
    #[test]
    fn failed_package_never_activates_and_verified_slot_detects_tampering() {
        let dir = sandbox();
        let root = dir.join("updates");
        let bad = package(&dir, true);
        assert!(stage(&root, &bad, &sha256(&bad).unwrap(), "1.7.0").is_err());
        assert!(load(&root).unwrap().active.is_none());
        assert_eq!(std::fs::read_dir(root.join("versions")).unwrap().count(), 0);
        let good = package(&dir, false);
        assert!(stage(&root, &good, &"0".repeat(64), "1.7.0").is_err());
        let slot = stage(&root, &good, &sha256(&good).unwrap(), "1.7.0").unwrap();
        std::fs::write(
            root.join("versions").join(&slot).join("vitrine.exe"),
            b"altered",
        )
        .unwrap();
        assert!(activate(&root, &slot).is_err());
        assert!(load(&root).unwrap().active.is_none());
        std::fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn crash_power_loss_health_and_manual_rollback_are_durable() {
        let dir = sandbox();
        let root = dir.join("updates");
        let base = dir.join("base");
        let zip = package(&dir, false);
        let slot = stage(&root, &zip, &sha256(&zip).unwrap(), "1.7.0").unwrap();
        activate(&root, &slot).unwrap();
        assert!(begin(&root, &base).unwrap().trial);
        assert!(load(&root).unwrap().attempted);
        // A whole supervisor/power loss leaves an attempted receipt.
        assert_eq!(begin(&root, &base).unwrap().exe, base.join("vitrine.exe"));
        assert!(load(&root).unwrap().active.is_none());
        activate(&root, &slot).unwrap();
        let launch = begin(&root, &base).unwrap();
        healthy(&root, Some("wrong-slot")).unwrap();
        assert!(load(&root).unwrap().pending);
        healthy(&root, launch.slot.as_deref()).unwrap();
        assert!(!load(&root).unwrap().pending);
        assert!(!failed(&root).unwrap());
        assert!(begin(&root, &base).unwrap().slot.is_some());
        rollback(&root).unwrap();
        assert_eq!(begin(&root, &base).unwrap().exe, base.join("vitrine.exe"));
        activate(&root, &slot).unwrap();
        begin(&root, &base).unwrap();
        assert!(failed(&root).unwrap());
        assert!(!failed(&root).unwrap());
        std::fs::remove_dir_all(dir).unwrap();
    }
    /// O manifesto com o hash em maiúsculas passa no `stage` e no `verify_slot`; a abertura
    /// também tem de aceitar, senão a versão era descartada e o estado zerado.
    #[test]
    fn hash_em_maiusculas_no_manifesto_abre_a_versao() {
        let dir = sandbox();
        let root = dir.join("updates");
        let base = dir.join("base");
        let zip = package(&dir, false);
        let slot = stage(&root, &zip, &sha256(&zip).unwrap(), "1.7.0").unwrap();
        let caminho = root.join("versions").join(&slot).join("UPDATE.json");
        let mut m: Manifest = serde_json::from_slice(&std::fs::read(&caminho).unwrap()).unwrap();
        for f in m.files.values_mut() {
            f.sha256 = f.sha256.to_ascii_uppercase();
        }
        std::fs::write(&caminho, serde_json::to_vec(&m).unwrap()).unwrap();
        verify_slot(&root, &slot).unwrap();
        activate(&root, &slot).unwrap();
        let launch = begin(&root, &base).unwrap();
        assert_eq!(launch.slot.as_deref(), Some(slot.as_str()));
        assert!(launch.trial && launch.exe.starts_with(root.join("versions")));
        std::fs::remove_dir_all(dir).unwrap();
    }
    /// Ativar deixa só a nova e a anterior; o resto do `versions` que é nosso sai, o que
    /// não é nosso fica.
    #[test]
    fn ativar_tira_as_versoes_velhas_e_fica_com_a_anterior() {
        let dir = sandbox();
        let root = dir.join("updates");
        let zip = package(&dir, false);
        let slot = stage(&root, &zip, &sha256(&zip).unwrap(), "1.7.0").unwrap();
        let versions = root.join("versions");
        let (anterior, velha, largada, alheia) = ("1.0.0-0123456789abcdef", "0.9.0-fedcba9876543210", ".staging-1-2", "outra coisa");
        for p in [anterior, velha, largada, alheia] {
            std::fs::create_dir_all(versions.join(p).join("media")).unwrap();
            std::fs::write(versions.join(p).join("media").join("x.bin"), b"x").unwrap();
        }
        let estado = State { active: Some(anterior.into()), ..Default::default() };
        std::fs::write(root.join("state.json"), serde_json::to_vec(&estado).unwrap()).unwrap();
        activate(&root, &slot).unwrap();
        let s = load(&root).unwrap();
        assert_eq!((s.active.as_deref(), s.previous.as_deref()), (Some(slot.as_str()), Some(anterior)));
        let mut sobrou: Vec<String> = std::fs::read_dir(&versions).unwrap().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect();
        sobrou.sort();
        let mut esperado = vec![anterior.to_string(), alheia.to_string(), slot.clone()];
        esperado.sort();
        assert_eq!(sobrou, esperado);
        verify_slot(&root, &slot).unwrap();
        std::fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn corrupt_receipt_is_not_overwritten_and_lock_is_exclusive() {
        let dir = sandbox();
        let store = Store::open(&dir).unwrap();
        assert!(Store::open(&dir).is_err());
        drop(store);
        std::fs::write(dir.join("state.json"), b"{bad").unwrap();
        assert!(begin(&dir, &dir).is_err());
        assert_eq!(std::fs::read(dir.join("state.json")).unwrap(), b"{bad");
        std::fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    #[ignore = "Checks an explicitly provided release ZIP in an isolated artifacts directory"]
    fn verifies_release_package_without_activation(){
        let package=PathBuf::from(std::env::var_os("VITRINE_RELEASE_PACKAGE").expect("release package"));
        let root=PathBuf::from(std::env::var_os("VITRINE_RELEASE_TEST_ROOT").expect("isolated root"));
        assert!(root.starts_with(Path::new(env!("CARGO_MANIFEST_DIR")).join("artifacts")));
        assert!(!root.exists(),"Never reuse an update store for this test");
        let slot=stage(&root,&package,&sha256(&package).unwrap(),"1.8.0").unwrap();
        verify_slot(&root,&slot).unwrap();let manifest=manifest(&root,&slot).unwrap();
        assert!(manifest.files.contains_key("media/aria2c.exe"));
        assert!(!manifest.files.contains_key("aria2c.exe"));
        assert!(load(&root).unwrap().active.is_none());
        println!("verified_release_package={} files={} minimum_supervisor={} activated=false",manifest.version,manifest.files.len(),manifest.minimum_supervisor);
    }

}

#[cfg(test)]
mod pacote_tests {
    /// Todo executável que o instalador empacota cabe num pacote de atualização. O
    /// `torrent_host.exe` ia no pacote e a lista o recusava: a atualização pelo menu
    /// falharia inteira com "manifesto inválido".
    #[test]
    fn todo_executavel_do_instalador_cabe_no_pacote() {
        let script = include_str!("../scripts/build-installer.py");
        let inicio = script.find("for name in ['vitrine.exe'").expect("lista de executáveis no build-installer.py");
        let lista = &script[inicio..inicio + script[inicio..].find(']').unwrap()];
        let nomes: Vec<&str> = lista.split('\'').skip(1).step_by(2).collect();
        assert!(nomes.len() >= 8, "{nomes:?}");
        for nome in nomes {
            if nome == "vitrine_shell.exe" { continue; } // o supervisor nunca vai no pacote
            assert!(super::file_name(nome), "{nome} não cabe num pacote de atualização");
        }
    }
}
