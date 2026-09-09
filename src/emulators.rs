//! Installed classics and controller-only emulator configuration.
//! Launch profiles follow the user's Hydra implementation; no Hydra process,
//! Electron dependency, account library or title-name guessing is involved.
use crate::system_panel::{Action, Page, Row, Snapshot};
use serde::{Deserialize, Serialize};
use std::{
    collections::HashSet,
    io::{Read, Seek, SeekFrom},
    path::{Path, PathBuf},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum System {
    Ps1,
    Ps2,
    Ps3,
    Xbox360,
    Switch,
}
impl System {
    pub const ALL: [Self; 5] = [Self::Ps1, Self::Ps2, Self::Ps3, Self::Xbox360, Self::Switch];
    pub fn label(self) -> &'static str {
        match self {
            Self::Ps1 => "PlayStation",
            Self::Ps2 => "PlayStation 2",
            Self::Ps3 => "PlayStation 3",
            Self::Xbox360 => "Xbox 360",
            Self::Switch => "Nintendo Switch",
        }
    }
    pub fn emulator(self) -> &'static str {
        match self {
            Self::Ps1 => "DuckStation",
            Self::Ps2 => "PCSX2",
            Self::Ps3 => "RPCS3",
            Self::Xbox360 => "Xenia",
            Self::Switch => "Ryujinx",
        }
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Setup {
    pub system: System,
    pub executable: PathBuf,
    pub roots: Vec<PathBuf>,
}
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Config {
    pub setups: Vec<Setup>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Game {
    pub name: String,
    pub system: System,
    pub rom: PathBuf,
}
pub const PREFIX: &str = "vitrine-emu:";
fn directory() -> PathBuf {
    std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir)
        .join("Vitrine")
}
fn read_json<T: serde::de::DeserializeOwned + Default>(path: &Path) -> T {
    crate::update_store::read_bounded(path, 8 * 1024 * 1024)
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_default()
}
impl Config {
    pub fn load() -> Self {
        read_json(&directory().join("emulators.json"))
    }
    fn setup(&mut self, system: System) -> &mut Setup {
        if !self.setups.iter().any(|s| s.system == system) {
            self.setups.push(Setup {
                system,
                executable: PathBuf::new(),
                roots: Vec::new(),
            });
        }
        self.setups.iter_mut().find(|s| s.system == system).unwrap()
    }
    fn save(&self) -> Result<(), String> {
        std::fs::create_dir_all(directory()).map_err(|e| e.to_string())?;
        crate::update_store::atomic(
            &directory().join("emulators.json"),
            &serde_json::to_vec_pretty(self).map_err(|e| e.to_string())?,
        )
    }
}
pub fn profile(path: &Path) -> Option<System> {
    if path.extension()?.to_str()?.to_ascii_lowercase() != "exe" {
        return None;
    }
    let stem = path.file_stem()?.to_str()?.to_ascii_lowercase();
    if ["install", "setup", "unins", "crash", "updater"]
        .iter()
        .any(|s| stem.contains(s))
    {
        return None;
    }
    let system = if stem.starts_with("duckstation") {
        System::Ps1
    } else if stem.starts_with("pcsx2") {
        System::Ps2
    } else if stem.starts_with("rpcs3") {
        System::Ps3
    } else if stem == "xenia" || stem.starts_with("xenia_") || stem.starts_with("xenia-") {
        System::Xbox360
    } else if stem == "ryujinx" || stem.starts_with("ryujinx-") {
        System::Switch
    } else {
        return None;
    };
    let mut file = std::fs::File::open(path).ok()?;
    let mut header = [0; 64];
    file.read_exact(&mut header).ok()?;
    if &header[..2] != b"MZ" {
        return None;
    }
    let offset = u32::from_le_bytes(header[60..64].try_into().ok()?) as u64;
    if offset > 1024 * 1024 {
        return None;
    }
    file.seek(SeekFrom::Start(offset)).ok()?;
    let mut signature = [0; 6];
    file.read_exact(&mut signature).ok()?;
    (&signature[..4] == b"PE\0\0"
        && matches!(
            u16::from_le_bytes([signature[4], signature[5]]),
            0x8664 | 0x14c
        ))
    .then_some(system)
}
pub fn arguments(system: System, executable: &Path, rom: &Path) -> Vec<std::ffi::OsString> {
    let mut args: Vec<std::ffi::OsString> = match system {
        System::Ps1 => ["-batch", "-fullscreen", "--"].map(Into::into).to_vec(),
        System::Ps2
            if executable
                .parent()
                .is_some_and(|p| p.join("plugins").is_dir())
                && !executable
                    .file_stem()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .contains("-qt") =>
        {
            let mut args = vec![rom.as_os_str().to_owned()];
            args.extend(["--nogui", "--fullboot", "--fullscreen"].map(Into::into));
            return args;
        }
        System::Ps2 => ["-batch", "-fullscreen", "--"].map(Into::into).to_vec(),
        System::Ps3 => vec!["--no-gui".into()],
        System::Xbox360 => vec!["--fullscreen=true".into()],
        System::Switch => vec!["--fullscreen".into()],
    };
    args.push(rom.as_os_str().to_owned());
    args
}
pub fn target(game: &Game) -> String {
    use base64::Engine as _;
    format!(
        "{PREFIX}{}",
        base64::engine::general_purpose::URL_SAFE_NO_PAD
            .encode(serde_json::to_vec(game).unwrap_or_default())
    )
}
fn decode(uri: &str) -> Result<Game, String> {
    use base64::Engine as _;
    let value = uri
        .strip_prefix(PREFIX)
        .filter(|v| v.len() < 32768)
        .ok_or("Alvo de emulador inválido")?;
    let bytes = base64::engine::general_purpose::URL_SAFE_NO_PAD
        .decode(value)
        .map_err(|_| "Alvo inválido")?;
    serde_json::from_slice(&bytes).map_err(|_| "Alvo de emulador inválido".into())
}
pub fn configured_executable(uri:&str)->Option<PathBuf>{
    let game=decode(uri).ok()?;
    Config::load().setups.into_iter().find(|s|s.system==game.system&&profile(&s.executable)==Some(game.system)).map(|s|s.executable)
}
pub fn start(uri: &str) -> Result<windows::Win32::Foundation::HANDLE, String> {
    start_with(uri, &Config::load())
}
fn start_with(uri: &str, config: &Config) -> Result<windows::Win32::Foundation::HANDLE, String> {
    use std::os::windows::{io::IntoRawHandle, process::CommandExt};
    let game = decode(uri)?;
    let setup = config
        .setups
        .iter()
        .find(|s| s.system == game.system)
        .ok_or("Configure o emulador em Configurações > Clássicos")?;
    if profile(&setup.executable) != Some(game.system) {
        return Err(
            "Executável do emulador indisponível. Confira as configurações de Clássicos.".into(),
        );
    }
    let rom = std::fs::canonicalize(&game.rom)
        .map_err(|_| "O arquivo do jogo não está mais instalado")?;
    if !setup
        .roots
        .iter()
        .filter_map(|p| std::fs::canonicalize(p).ok())
        .any(|root| rom.starts_with(root))
        || !is_rom(game.system, &rom, true)
    {
        return Err("Jogo fora das pastas configuradas".into());
    }
    let child = std::process::Command::new(&setup.executable)
        .args(arguments(game.system, &setup.executable, &game.rom))
        .current_dir(
            setup
                .executable
                .parent()
                .ok_or("Pasta do emulador inválida")?,
        )
        .creation_flags(0x08000000)
        .spawn()
        .map_err(|e| format!("Não foi possível iniciar o emulador: {e}"))?;
    Ok(windows::Win32::Foundation::HANDLE(child.into_raw_handle()))
}
fn is_rom(system: System, path: &Path, explicit: bool) -> bool {
    let name = path
        .file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .to_ascii_lowercase();
    let ext = path
        .extension()
        .unwrap_or_default()
        .to_string_lossy()
        .to_ascii_lowercase();
    match system {
        System::Ps1 => matches!(ext.as_str(), "cue" | "chd" | "m3u" | "pbp"),
        System::Ps2 => {
            matches!(ext.as_str(), "chd" | "cso")
                || (explicit && matches!(ext.as_str(), "iso" | "mdf"))
        }
        System::Ps3 => {
            name == "eboot.bin"
                && path.parent().is_some_and(|p| {
                    p.file_name()
                        .is_some_and(|v| v.eq_ignore_ascii_case("USRDIR"))
                })
        }
        System::Xbox360 => {
            if ext == "xex" {
                if name != "default.xex"
                    && path
                        .parent()
                        .is_some_and(|p| p.join("default.xex").is_file())
                {
                    return false;
                }
                let mut magic = [0; 4];
                return std::fs::File::open(path)
                    .and_then(|mut f| f.read_exact(&mut magic))
                    .is_ok()
                    && [b"XEX2", b"XEX1", b"XEX%", b"XEX-", b"XEX?", b"XEX0"].contains(&&magic);
            }
            if ext != "iso" {
                // GOD boots its STFS header, never a .data directory or an
                // isolated DLC/title-update container.
                if !path.parent().is_some_and(|p| {
                    p.file_name()
                        .is_some_and(|n| n.eq_ignore_ascii_case("00007000"))
                }) {
                    return false;
                }
                if !PathBuf::from(format!("{}.data", path.display())).is_dir() {
                    return false;
                }
                let mut magic = [0; 4];
                return std::fs::File::open(path)
                    .and_then(|mut f| f.read_exact(&mut magic))
                    .is_ok()
                    && [b"CON ", b"LIVE", b"PIRS"].contains(&&magic);
            }
            // XGD images use different disc offsets. Never classify an ordinary
            // PC installer ISO as Xbox from its title/extension alone.
            let Ok(mut file) = std::fs::File::open(path) else {
                return false;
            };
            [0x10000u64, 0xfd90000 + 0x10000, 0x2080000 + 0x10000]
                .iter()
                .any(|offset| {
                    let mut magic = [0u8; 20];
                    file.seek(SeekFrom::Start(*offset)).is_ok()
                        && file.read_exact(&mut magic).is_ok()
                        && magic == *b"MICROSOFT*XBOX*MEDIA"
                })
        }
        System::Switch => matches!(ext.as_str(), "nsp" | "xci"),
    }
}
fn walk(root: &Path, depth: usize, budget: &mut usize, visit: &mut impl FnMut(&Path)) {
    if depth > 8 || *budget == 0 {
        return;
    }
    let Ok(entries) = std::fs::read_dir(root) else {
        return;
    };
    for entry in entries.flatten() {
        if *budget == 0 {
            break;
        }
        *budget -= 1;
        let path = entry.path();
        let Ok(meta) = entry.metadata() else {
            continue;
        };
        use std::os::windows::fs::MetadataExt;
        if meta.file_attributes() & 0x400 != 0 {
            continue;
        }
        if meta.is_file() {
            visit(&path);
        } else if meta.is_dir() {
            let name = entry.file_name().to_string_lossy().to_ascii_lowercase();
            if ![
                "node_modules",
                "target",
                "vendor",
                ".git",
                ".cache",
                "cache",
                "$recycle.bin",
                "system volume information",
            ]
            .contains(&name.as_str())
            {
                walk(&path, depth + 1, budget, visit);
            }
        }
    }
}
pub fn scan(config: &Config) -> Vec<Game> {
    let mut out = Vec::new();
    let mut seen = HashSet::new();
    for setup in &config.setups {
        for root in &setup.roots {
            let mut budget = 30000;
            walk(root, 0, &mut budget, &mut |path| {
                if out.len() < 10000 && is_rom(setup.system, path, true) {
                    let key = path.to_string_lossy().to_ascii_lowercase();
                    if seen.insert(key) {
                        let stem = path.file_stem().unwrap_or_default().to_string_lossy();
                        let name = if stem.eq_ignore_ascii_case("default")
                            || stem.eq_ignore_ascii_case("eboot")
                        {
                            let mut dir = path.parent();
                            while dir.is_some_and(|p| {
                                p.file_name().is_some_and(|n| {
                                    n.eq_ignore_ascii_case("USRDIR")
                                        || n.eq_ignore_ascii_case("PS3_GAME")
                                })
                            }) {
                                dir = dir.and_then(Path::parent);
                            }
                            dir.and_then(Path::file_name)
                                .unwrap_or_default()
                                .to_string_lossy()
                                .into_owned()
                        } else {
                            stem.into_owned()
                        };
                        out.push(Game {
                            name,
                            system: setup.system,
                            rom: path.to_owned(),
                        });
                    }
                }
            });
        }
    }
    out.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    out
}
fn installed(games: Vec<Game>) -> Vec<crate::installed::Game> {
    games
        .into_iter()
        .filter(|g| g.rom.is_file())
        .map(|game| {
            let cover_url = crate::classic_art::key(&game);
            crate::installed::Game {
            target: target(&game),
            name: game.name,
            app_id: 0,
            cover_url,
            store: crate::installed::Store::Classics,
            install_dir: game.rom.parent().unwrap_or(Path::new("")).into(),
        }})
        .collect()
}
pub fn cached() -> Vec<crate::installed::Game> {
    installed(read_json(&directory().join("classics.json")))
}

#[derive(Clone, Debug)]
pub enum Work {
    Home,
    System(System),
    Detect,
    Browse {
        system: System,
        path: Option<PathBuf>,
        folder: bool,
    },
    Choose {
        system: System,
        path: PathBuf,
        folder: bool,
    },
    RemoveRoot {
        system: System,
        path: PathBuf,
    },
    Scan,
    Back,
}
#[derive(Default)]
pub struct Browser {
    history: Vec<Work>,
    current: Option<Work>,
}
pub struct Outcome {
    pub snapshot: Snapshot,
    pub games: Option<Vec<crate::installed::Game>>,
    pub exit: bool,
}
fn row(key: String, label: String, detail: String, work: Work) -> Row {
    Row {
        key,
        label,
        detail,
        action: Action::Emulator(work),
        enabled: true,
    }
}
impl Browser {
    pub fn run(&mut self, mut work: Work) -> Result<Outcome, String> {
        let mut config = Config::load();
        let mut games = None;
        let mut message = String::new();
        if matches!(work, Work::Home) {
            self.current = None;
            self.history.clear();
        }
        if matches!(work, Work::Back) {
            if let Some(previous) = self.history.pop() {
                work = previous;
                self.current = None;
            } else {
                return Ok(Outcome {
                    snapshot: Snapshot::default(),
                    games: None,
                    exit: true,
                });
            }
        } else if let Some(previous) = self.current.take() {
            if self.history.len() < 64 {
                self.history.push(previous);
            }
        }
        match &work {
            Work::Detect => {
                let home = std::env::var_os("USERPROFILE")
                    .map(PathBuf::from)
                    .unwrap_or_default();
                let mut roots = vec![home.join("Downloads"), home.join("Emulators")];
                if let Some(roaming) = std::env::var_os("APPDATA") {
                    roots.push(PathBuf::from(roaming).join("hydra/emulators"));
                }
                for root in roots {
                    let mut budget = 12000;
                    walk(&root, 0, &mut budget, &mut |path| {
                        if let Some(system) = profile(path) {
                            let setup = config.setup(system);
                            if !setup.executable.is_file() {
                                setup.executable = path.into();
                            }
                        }
                    });
                }
                for setup in &mut config.setups {
                    if setup.roots.is_empty() {
                        if setup.system == System::Ps3 {
                            if let Some(parent) = setup.executable.parent() {
                                let games = parent.join("dev_hdd0/game");
                                if games.is_dir() {
                                    setup.roots.push(games);
                                }
                            }
                        }
                        // These systems have unambiguous on-disk entry points.
                        // Disc formats shared by PS1/PS2 require an explicit root.
                        if matches!(setup.system, System::Ps3 | System::Xbox360)
                            && home.join("Downloads").is_dir()
                        {
                            setup.roots.push(home.join("Downloads"));
                        }
                    }
                }
                config.save()?;
                let found = scan(&config);
                message=format!("Emuladores localizados; {} jogos instalados encontrados. Configure outras pastas se necessário.",found.len());
                crate::update_store::atomic(
                    &directory().join("classics.json"),
                    &serde_json::to_vec(&found).map_err(|e| e.to_string())?,
                )?;
                games = Some(installed(found));
                work = Work::Home;
            }
            Work::Choose {
                system,
                path,
                folder,
            } => {
                let path =
                    std::fs::canonicalize(path).map_err(|_| "Pasta ou arquivo indisponível")?;
                let setup = config.setup(*system);
                if *folder {
                    if !path.is_dir() {
                        return Err("Selecione uma pasta".into());
                    }
                    if !setup.roots.iter().any(|p| p == &path) {
                        setup.roots.push(path);
                    }
                } else {
                    if profile(&path) != Some(*system) {
                        return Err(format!(
                            "Escolha um executável válido do {}",
                            system.emulator()
                        ));
                    }
                    setup.executable = path;
                }
                config.save()?;
                self.history = vec![Work::Home];
                work = Work::System(*system);
                message =
                    "Configuração salva. Use Atualizar biblioteca para procurar os jogos.".into();
            }
            Work::RemoveRoot { system, path } => {
                config.setup(*system).roots.retain(|p| p != path);
                config.save()?;
                self.history = vec![Work::Home];
                work = Work::System(*system);
                message = "Pasta removida da busca. Os arquivos permanecem no disco.".into();
            }
            Work::Scan => {
                let found = scan(&config);
                message = format!("{} jogos instalados encontrados", found.len());
                std::fs::create_dir_all(directory()).map_err(|e| e.to_string())?;
                crate::update_store::atomic(
                    &directory().join("classics.json"),
                    &serde_json::to_vec(&found).map_err(|e| e.to_string())?,
                )?;
                games = Some(installed(found));
                work = Work::Home;
            }
            _ => {}
        }
        let mut rows = Vec::new();
        match &work {
            Work::Home => {
                for system in System::ALL {
                    let configured = config
                        .setups
                        .iter()
                        .any(|s| s.system == system && s.executable.is_file());
                    rows.push(row(
                        format!("emu-{system:?}"),
                        system.label().into(),
                        format!(
                            "{} · {}",
                            system.emulator(),
                            if configured {
                                "Configurado"
                            } else {
                                "Selecionar emulador"
                            }
                        ),
                        Work::System(system),
                    ));
                }
                rows.push(row(
                    "detect".into(),
                    "Localizar emuladores instalados".into(),
                    "Procura limitada às pastas de emuladores e Downloads".into(),
                    Work::Detect,
                ));
                rows.push(row(
                    "scan".into(),
                    "Atualizar biblioteca de Clássicos".into(),
                    "Somente arquivos instalados nas pastas configuradas".into(),
                    Work::Scan,
                ));
            }
            Work::System(system) => {
                let setup = config.setup(*system);
                rows.push(row(
                    "exe".into(),
                    format!("Selecionar {}", system.emulator()),
                    setup.executable.display().to_string(),
                    Work::Browse {
                        system: *system,
                        path: None,
                        folder: false,
                    },
                ));
                rows.push(row(
                    "roms".into(),
                    "Adicionar pasta de jogos".into(),
                    format!("{} pastas configuradas", setup.roots.len()),
                    Work::Browse {
                        system: *system,
                        path: None,
                        folder: true,
                    },
                ));
                rows.push(row(
                    "scan".into(),
                    "Atualizar biblioteca".into(),
                    "Importar os jogos encontrados nas pastas".into(),
                    Work::Scan,
                ));
                for path in &setup.roots {
                    rows.push(row(
                        format!("remove:{}", path.display()),
                        "Remover pasta da busca".into(),
                        path.display().to_string(),
                        Work::RemoveRoot {
                            system: *system,
                            path: path.clone(),
                        },
                    ));
                }
                message = if message.is_empty() {
                    format!(
                        "{} · BIOS, firmware e controles são os configurados no emulador.",
                        system.label()
                    )
                } else {
                    message
                };
            }
            Work::Browse {
                system,
                path,
                folder,
            } => {
                if let Some(path) = path {
                    message = path.display().to_string();
                    if *folder {
                        rows.push(row(
                            "choose".into(),
                            "Usar esta pasta".into(),
                            path.display().to_string(),
                            Work::Choose {
                                system: *system,
                                path: path.clone(),
                                folder: true,
                            },
                        ));
                    }
                    if let Some(parent) = path.parent() {
                        rows.push(row(
                            "up".into(),
                            "Pasta anterior".into(),
                            String::new(),
                            Work::Browse {
                                system: *system,
                                path: Some(parent.into()),
                                folder: *folder,
                            },
                        ));
                    }
                    let mut entries = std::fs::read_dir(path)
                        .map_err(|_| "Não foi possível ler esta pasta")?
                        .take(5000)
                        .flatten()
                        .collect::<Vec<_>>();
                    entries.sort_by_key(|e| e.file_name().to_string_lossy().to_ascii_lowercase());
                    for entry in entries {
                        let path = entry.path();
                        let kind = entry
                            .file_type()
                            .map_err(|_| "Arquivo mudou durante a leitura")?;
                        if kind.is_symlink() {
                            continue;
                        }
                        if kind.is_dir() || (!folder && profile(&path) == Some(*system)) {
                            let action = if kind.is_dir() {
                                Work::Browse {
                                    system: *system,
                                    path: Some(path.clone()),
                                    folder: *folder,
                                }
                            } else {
                                Work::Choose {
                                    system: *system,
                                    path: path.clone(),
                                    folder: false,
                                }
                            };
                            rows.push(row(
                                path.display().to_string(),
                                entry.file_name().to_string_lossy().into_owned(),
                                if kind.is_dir() { "Pasta" } else { "Emulador" }.into(),
                                action,
                            ));
                        }
                    }
                } else {
                    if let Some(parent)=config.setup(*system).executable.parent().filter(|p|p.is_dir()) {
                        rows.push(row("emulator-folder".into(),"Pasta do emulador".into(),parent.display().to_string(),Work::Browse{system:*system,path:Some(parent.into()),folder:*folder}));
                    }
                    for drive in crate::download::unidades() {
                        let path = PathBuf::from(&drive);
                        rows.push(row(
                            drive.clone(),
                            drive,
                            String::new(),
                            Work::Browse {
                                system: *system,
                                path: Some(path),
                                folder: *folder,
                            },
                        ));
                    }
                    if let Some(home) = std::env::var_os("USERPROFILE") {
                        for name in ["Downloads", "Documents"] {
                            let path = PathBuf::from(&home).join(name);
                            rows.push(row(
                                name.into(),
                                name.into(),
                                path.display().to_string(),
                                Work::Browse {
                                    system: *system,
                                    path: Some(path),
                                    folder: *folder,
                                },
                            ));
                        }
                    }
                    message = if *folder {
                        "Escolha onde estão os jogos"
                    } else {
                        "Escolha o executável do emulador"
                    }
                    .into();
                }
            }
            _ => {}
        }
        if matches!(work, Work::Home) {
            self.history.clear();
        }
        self.current = Some(work);
        Ok(Outcome {
            snapshot: Snapshot {
                page: Page::Emulators,
                rows,
                message,
            },
            games,
            exit: false,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn classifies_installed_files_and_keeps_paths_as_single_arguments() {
        let dir =
            std::env::temp_dir().join(format!("vitrine-emulator-fixture-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let executable = dir.join("xenia_canary.exe");
        let mut pe = vec![0u8; 256];
        pe[..2].copy_from_slice(b"MZ");
        pe[60..64].copy_from_slice(&128u32.to_le_bytes());
        pe[128..134].copy_from_slice(&[b'P', b'E', 0, 0, 0x64, 0x86]);
        std::fs::write(&executable, pe).unwrap();
        assert_eq!(profile(&executable), Some(System::Xbox360));
        let rom = dir.join("Test & game.xex");
        std::fs::write(&rom, b"XEX2fixture").unwrap();
        let pc = dir.join("PC installer.iso");
        std::fs::write(&pc, b"ordinary PC data").unwrap();
        let config = Config {
            setups: vec![Setup {
                system: System::Xbox360,
                executable: executable.clone(),
                roots: vec![dir.clone()],
            }],
        };
        let games = scan(&config);
        assert_eq!(games.len(), 1);
        assert_eq!(decode(&target(&games[0])).unwrap().rom, rom);
        let args = arguments(System::Xbox360, &executable, &rom);
        assert_eq!(args.len(), 2);
        assert_eq!(args[0], "--fullscreen=true");
        assert_eq!(args[1], rom.as_os_str());
        for path in [rom, pc, executable] {
            std::fs::remove_file(path).unwrap();
        }
        std::fs::remove_dir(dir).unwrap();
    }
    #[test]
    fn legacy_pcsx2_does_not_receive_modern_qt_flags() {
        let dir =
            std::env::temp_dir().join(format!("vitrine-pcsx2-fixture-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("plugins")).unwrap();
        let args = arguments(
            System::Ps2,
            &dir.join("pcsx2.exe"),
            Path::new("C:/Game.iso"),
        );
        assert_eq!(args[1], "--nogui");
        let qt = arguments(
            System::Ps2,
            &dir.join("pcsx2-qt.exe"),
            Path::new("C:/Game.iso"),
        );
        assert_eq!(qt[0], "-batch");
        std::fs::remove_dir(dir.join("plugins")).unwrap();
        std::fs::remove_dir(dir).unwrap();
    }
    #[test]
    fn god_header_and_xex_are_recognized_without_dlc_or_secondary_duplicates() {
        let dir = std::env::temp_dir().join(format!("vitrine-god-fixture-{}", std::process::id()));
        let god = dir.join("00007000/fixture");
        std::fs::create_dir_all(dir.join("00007000/fixture.data")).unwrap();
        std::fs::write(&god, b"LIVEfixture").unwrap();
        assert!(is_rom(System::Xbox360, &god, true));
        let dlc = dir.join("fixture");
        std::fs::write(&dlc, b"LIVEfixture").unwrap();
        assert!(!is_rom(System::Xbox360, &dlc, true));
        let primary = dir.join("default.xex");
        std::fs::write(&primary, b"XEX2fixture").unwrap();
        let secondary = dir.join("multiplayer.xex");
        std::fs::write(&secondary, b"XEX2fixture").unwrap();
        assert!(is_rom(System::Xbox360, &primary, true));
        assert!(!is_rom(System::Xbox360, &secondary, true));
        for p in [god, dlc, primary, secondary] {
            std::fs::remove_file(p).unwrap();
        }
        std::fs::remove_dir(dir.join("00007000/fixture.data")).unwrap();
        std::fs::remove_dir(dir.join("00007000")).unwrap();
        std::fs::remove_dir(dir).unwrap();
    }
    #[test]
    #[ignore = "Runs only with the disposable hidden fixture compiled by emulator-background-smoke.py"]
    fn launches_hidden_fixture_for_all_profiles_and_tracks_exit() {
        use windows::Win32::{Foundation::*, System::Threading::*};
        let binary =
            PathBuf::from(std::env::var_os("VITRINE_EMULATOR_FIXTURE").expect("fixture binary"));
        let root = binary.parent().unwrap();
        for (system, name, rom_name) in [
            (System::Ps1, "duckstation.exe", "Test & game.chd"),
            (System::Ps2, "pcsx2-qt.exe", "Test & game.iso"),
            (System::Ps3, "rpcs3.exe", "USRDIR/EBOOT.BIN"),
            (System::Xbox360, "xenia.exe", "default.xex"),
            (System::Switch, "Ryujinx.exe", "Test & game.nsp"),
        ] {
            let dir = root.join(system.emulator());
            std::fs::create_dir_all(&dir).unwrap();
            let exe = dir.join(name);
            std::fs::copy(&binary, &exe).unwrap();
            let rom = dir.join(rom_name);
            std::fs::create_dir_all(rom.parent().unwrap()).unwrap();
            std::fs::write(&rom, b"XEX2fixture").unwrap();
            let game = Game {
                name: "fixture".into(),
                system,
                rom: rom.clone(),
            };
            let config = Config {
                setups: vec![Setup {
                    system,
                    executable: exe.clone(),
                    roots: vec![dir.clone()],
                }],
            };
            let handle = start_with(&target(&game), &config).unwrap();
            unsafe {
                assert_eq!(WaitForSingleObject(handle, 5000), WAIT_OBJECT_0);
                let mut code = 1;
                GetExitCodeProcess(handle, &mut code).unwrap();
                CloseHandle(handle).unwrap();
                assert_eq!(code, 0);
            }
            let actual = std::fs::read_to_string(dir.join("argv.txt")).unwrap();
            let expected = arguments(system, &exe, &rom)
                .iter()
                .map(|a| a.to_string_lossy())
                .collect::<Vec<_>>()
                .join("\n");
            assert_eq!(actual, expected);
            let outside = Game {
                name: "outside".into(),
                system,
                rom: binary.clone(),
            };
            assert!(start_with(&target(&outside), &config).is_err());
        }
    }
}
