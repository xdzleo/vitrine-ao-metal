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
    /// Pelo Lichii. Jogos numa pasta com "Switch 2" no caminho (ver `pasta_switch2`).
    Switch2,
    // Pelo RetroArch (ver `retro.rs`).
    Atari2600,
    Atari7800,
    Lynx,
    Jaguar,
    Coleco,
    Intellivision,
    Nes,
    Fds,
    Snes,
    N64,
    VirtualBoy,
    GameBoy,
    GameBoyColor,
    GameBoyAdvance,
    Nds,
    Sg1000,
    MasterSystem,
    GameGear,
    Genesis,
    Sega32x,
    SegaCd,
    Saturn,
    Dreamcast,
    PcEngine,
    PcEngineCd,
    NeoGeoPocket,
    NeoGeoPocketColor,
    WonderSwan,
    WonderSwanColor,
    ThreeDo,
    Psp,
}
impl System {
    /// Os de emulador próprio. Os outros são do RetroArch.
    pub const STANDALONE: [Self; 6] = [Self::Ps1, Self::Ps2, Self::Ps3, Self::Xbox360, Self::Switch, Self::Switch2];
    /// O Switch 2 vem antes do Switch: a pasta dele decide antes da extensão comum.
    pub const ALL: [Self; 37] = [
        Self::Ps1, Self::Ps2, Self::Ps3, Self::Xbox360, Self::Switch2, Self::Switch,
        Self::Atari2600, Self::Atari7800, Self::Lynx, Self::Jaguar, Self::Coleco, Self::Intellivision,
        Self::Nes, Self::Fds, Self::Snes, Self::N64, Self::VirtualBoy,
        Self::GameBoy, Self::GameBoyColor, Self::GameBoyAdvance, Self::Nds,
        Self::Sg1000, Self::MasterSystem, Self::GameGear, Self::Genesis, Self::Sega32x,
        Self::SegaCd, Self::Saturn, Self::Dreamcast,
        Self::PcEngine, Self::PcEngineCd, Self::NeoGeoPocket, Self::NeoGeoPocketColor,
        Self::WonderSwan, Self::WonderSwanColor, Self::ThreeDo, Self::Psp,
    ];
    pub fn is_retro(self) -> bool {
        crate::retro::info(self).is_some()
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::Ps1 => "PlayStation",
            Self::Ps2 => "PlayStation 2",
            Self::Ps3 => "PlayStation 3",
            Self::Xbox360 => "Xbox 360",
            Self::Switch => "Nintendo Switch",
            Self::Switch2 => "Nintendo Switch 2",
            Self::Atari2600 => "Atari 2600",
            Self::Atari7800 => "Atari 7800",
            Self::Lynx => "Atari Lynx",
            Self::Jaguar => "Atari Jaguar",
            Self::Coleco => "ColecoVision",
            Self::Intellivision => "Intellivision",
            Self::Nes => "NES",
            Self::Fds => "Famicom Disk System",
            Self::Snes => "Super Nintendo",
            Self::N64 => "Nintendo 64",
            Self::VirtualBoy => "Virtual Boy",
            Self::GameBoy => "Game Boy",
            Self::GameBoyColor => "Game Boy Color",
            Self::GameBoyAdvance => "Game Boy Advance",
            Self::Nds => "Nintendo DS",
            Self::Sg1000 => "SG-1000",
            Self::MasterSystem => "Master System",
            Self::GameGear => "Game Gear",
            Self::Genesis => "Mega Drive",
            Self::Sega32x => "Sega 32X",
            Self::SegaCd => "Sega CD",
            Self::Saturn => "Sega Saturn",
            Self::Dreamcast => "Dreamcast",
            Self::PcEngine => "PC Engine",
            Self::PcEngineCd => "PC Engine CD",
            Self::NeoGeoPocket => "Neo Geo Pocket",
            Self::NeoGeoPocketColor => "Neo Geo Pocket Color",
            Self::WonderSwan => "WonderSwan",
            Self::WonderSwanColor => "WonderSwan Color",
            Self::ThreeDo => "3DO",
            Self::Psp => "PSP",
        }
    }
    pub fn emulator(self) -> &'static str {
        match self {
            Self::Ps1 => "DuckStation",
            Self::Ps2 => "PCSX2",
            Self::Ps3 => "RPCS3",
            Self::Xbox360 => "Xenia",
            Self::Switch => "Ryujinx",
            Self::Switch2 => "Lichii",
            _ => "RetroArch",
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
    /// O RetroArch, que serve a todos os consoles retrô.
    #[serde(default)]
    pub retroarch: PathBuf,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Game {
    pub name: String,
    pub system: System,
    pub rom: PathBuf,
}
pub const PREFIX: &str = "vitrine-emu:";
pub(crate) fn directory() -> PathBuf {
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
    /// Pronto para abrir jogos deste console?
    pub fn ready(&self, system: System) -> bool {
        match crate::retro::info(system) {
            Some(r) => self.retroarch.is_file() && crate::retro::core_path(&self.retroarch, r.core).is_file(),
            None => self.setups.iter().any(|s| s.system == system && s.executable.is_file()),
        }
    }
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
    } else if stem == "lichii" || stem.starts_with("lichii-") {
        System::Switch2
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
    if let Some(r) = crate::retro::info(system) {
        return vec![
            "-L".into(),
            crate::retro::core_path(executable, r.core).into_os_string(),
            "-f".into(),
            rom.as_os_str().to_owned(),
        ];
    }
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
        // Lichii (família do yuzu): `-f` tela cheia, `-g` o jogo.
        System::Switch2 => vec!["-f".into(), "-g".into()],
        _ => Vec::new(),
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
pub(crate) fn decode(uri: &str) -> Result<Game, String> {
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
/// O arquivo do jogo de um alvo de emulador (o alvo é um código, não um caminho).
pub fn rom_of(uri: &str) -> Option<PathBuf> { decode(uri).ok().map(|g| g.rom) }
/// O console de um alvo de emulador, para escolher quem vigia as conquistas.
pub fn system_of(uri: &str) -> Option<System> {
    decode(uri).ok().map(|g| g.system)
}
pub fn configured_executable(uri:&str)->Option<PathBuf>{
    let game=decode(uri).ok()?;
    let config=Config::load();
    if game.system.is_retro(){return config.ready(game.system).then_some(config.retroarch);}
    config.setups.into_iter().find(|s|s.system==game.system&&profile(&s.executable)==Some(game.system)).map(|s|s.executable)
}
pub fn start(uri: &str) -> Result<windows::Win32::Foundation::HANDLE, String> {
    start_with(uri, &Config::load())
}
fn start_with(uri: &str, config: &Config) -> Result<windows::Win32::Foundation::HANDLE, String> {
    use std::os::windows::{io::IntoRawHandle, process::CommandExt};
    let game = decode(uri)?;
    let (executable, roots) = if game.system.is_retro() {
        if !config.ready(game.system) {
            return Err(preparar_ao_fundo(game.system, &game.rom));
        }
        (config.retroarch.clone(), Vec::new())
    } else {
        let Some(setup) = config.setups.iter().find(|s| s.system == game.system && s.executable.is_file()) else {
            return Err(preparar_ao_fundo(game.system, &game.rom));
        };
        if profile(&setup.executable) != Some(game.system) {
            return Err(
                "Executável do emulador indisponível. Confira as configurações de Emuladores.".into(),
            );
        }
        (setup.executable.clone(), raizes(setup))
    };
    let rom = std::fs::canonicalize(&game.rom)
        .map_err(|_| "O arquivo do jogo não está mais instalado")?;
    /* AS MESMAS PASTAS DA BUSCA: as cadastradas (regra aberta) e a de
     * downloads da Vitrine (regra estrita). Sem a segunda, o jogo baixado
     * aparecia nos Clássicos e não abria. */
    let inside = |root: &Path| std::fs::canonicalize(root).is_ok_and(|r| rom.starts_with(r));
    let allowed = roots.iter().any(|r| inside(r) && is_rom(game.system, &rom, true))
        || (downloads_roots().iter().any(|d| inside(d)) && is_rom(game.system, &rom, false));
    if !allowed {
        return Err("Jogo fora das pastas configuradas".into());
    }
    // Sem a BIOS, o emulador abriria uma caixa de erro que o controle não fecha.
    let falta = falta_para_abrir(game.system, config);
    if !falta.is_empty() {
        return Err(falta);
    }
    /* A CONFIGURAÇÃO É CONFERIDA A CADA ABERTURA: a conta, a tela ou a própria instalação
     * podem ter mudado. Não deu, o jogo abre assim mesmo. */
    if let Err(e) = crate::emu_config::preparar(game.system, &executable) {
        eprintln!("emulador: {e}");
    }
    let args = arguments(game.system, &executable, &game.rom);
    let pasta = executable.parent().ok_or("Pasta do emulador inválida")?;
    /* SEM OS DIREITOS DE ADMINISTRADOR do Tungsten: o Ryujinx se recusa a abrir com eles,
     * e os outros não precisam. Os que a pessoa instalou por conta própria seguem como
     * sempre: a pasta deles pode só aceitar escrita de administrador. */
    let comum = game.system == System::Switch || crate::emu_config::nosso(&executable);
    if comum && crate::elevacao::elevado() {
        if let Some(h) = crate::elevacao::abrir_comum(&executable, &args, pasta) {
            return Ok(h);
        }
    }
    let child = std::process::Command::new(&executable)
        .args(args)
        .current_dir(pasta)
        .creation_flags(0x08000000)
        .spawn()
        .map_err(|e| format!("Não foi possível iniciar o emulador: {e}"))?;
    Ok(windows::Win32::Foundation::HANDLE(child.into_raw_handle()))
}
/// O jogo está numa pasta de Switch 2: "Switch 2", "Switch2", "Switch_2", "NS2" ou
/// "Nintendo Switch 2" em algum nível do caminho. Os dois consoles usam `.nsp`/`.xci`,
/// e o ID do título no nome não separa os dois com certeza: a pasta separa.
pub fn pasta_switch2(path: &Path) -> bool {
    path.ancestors().skip(1).take(6).any(|d| {
        let nome: String = d.file_name().unwrap_or_default().to_string_lossy().to_lowercase()
            .chars().filter(|c| c.is_alphanumeric()).collect();
        nome == "switch2" || nome == "ns2" || nome == "nintendoswitch2" || nome.ends_with("switch2")
    })
}

/// As pastas de jogos que o próprio Lichii tem cadastradas (`user/config/qt-config.ini`,
/// `Paths\gamedirs\N\path=`). As internas dele (SDMC, NAND) ficam de fora.
pub fn pastas_do_lichii(exe: &Path) -> Vec<PathBuf> {
    let Some(dir) = exe.parent() else { return Vec::new() };
    let ini = dir.join("user").join("config").join("qt-config.ini");
    let Ok(texto) = crate::update_store::read_bounded(&ini, 4 * 1024 * 1024) else { return Vec::new() };
    let mut out: Vec<PathBuf> = Vec::new();
    for linha in String::from_utf8_lossy(&texto).lines() {
        let Some((chave, valor)) = linha.split_once('=') else { continue };
        let chave = chave.trim();
        if !(chave.starts_with("Paths\\gamedirs\\") && chave.ends_with("\\path")) {
            continue;
        }
        let p = PathBuf::from(valor.trim().replace('/', "\\"));
        if p.is_absolute() && p.is_dir() && !out.contains(&p) {
            out.push(p);
        }
    }
    out
}

/// As pastas onde procurar os jogos deste emulador: as cadastradas na Vitrine e, no
/// Lichii, as dele também.
fn raizes(setup: &Setup) -> Vec<PathBuf> {
    let mut out = setup.roots.clone();
    if setup.system == System::Switch2 {
        for p in pastas_do_lichii(&setup.executable) {
            if !out.contains(&p) {
                out.push(p);
            }
        }
    }
    out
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
        /* CHD SERVE AOS DOIS PLAYSTATIONS: o metadado diz se é CD (PS1) ou DVD
         * (PS2). Sem dar para ler, só numa pasta escolhida pela pessoa. */
        System::Ps1 => match ext.as_str() {
            "m3u" => m3u_de(system, path, explicit),
            // O PSP usa o mesmo `.pbp` nos jogos dele, que o DuckStation não abre.
            "pbp" => pbp_de_ps1(path).unwrap_or(explicit),
            // O disco sem o .cue: só o que se prova, porque `.bin` é de todo mundo.
            "bin" | "img" => playstation_do_disco(path) == Some(System::Ps1),
            // ISO de PS1 (o SYSTEM.CNF diz `BOOT`, sem o 2): antes ia para o PCSX2.
            "iso" => iso_playstation_de(path) == Some(System::Ps1),
            // Disco de outro console (Saturn, Sega CD...) não é PS1.
            // Sem marca nenhuma pode ser um CD de música ou de PC: aí, só na pasta escolhida.
            "cue" => match crate::retro::disc_system(path) {
                Some(s) => s == System::Ps1,
                None => explicit && crate::retro::path_hint(path).is_none(),
            },
            "chd" => match chd_kind(path) {
                Some(Chd::Cd) => crate::retro::path_hint(path).is_none() && !crate::retro::hint_ps2(path),
                Some(_) => false,
                None => explicit,
            },
            _ => false,
        },
        System::Ps2 => match ext.as_str() {
            // O `.cso` nasceu no PSP: o volume dentro dele diz de quem é o disco.
            "cso" => match cso_volume(path) {
                Some(v) => v.starts_with(b"PLAYSTATION") || (explicit && !v.starts_with(b"PSP")),
                None => explicit,
            },
            // Os primeiros jogos de PS2 saíram em CD: num CHD, só a pasta diz.
            "chd" => match chd_kind(path) {
                Some(Chd::Cd) => explicit || crate::retro::hint_ps2(path),
                // O UMD do PSP também é "DVD" no CHD: ia para o PCSX2, que não o abre.
                Some(Chd::Dvd) => !e_psp(path),
                k => k.is_none() && explicit,
            },
            // PS2 em CD: o PCSX2 abre o .bin, e não o .cue.
            "bin" | "img" => playstation_do_disco(path) == Some(System::Ps2),
            /* ISO DE PS2 SE PROVA: o volume ISO 9660 do disco diz "PLAYSTATION".
             * Na pasta de downloads, um ISO de jogo de PC nunca vira PS2. */
            "iso" => match iso_playstation_de(path) {
                Some(System::Ps2) => true,
                // Disco de PS1 nunca vai para o PCSX2, nem numa pasta escolhida.
                Some(_) => false,
                None => explicit && crate::retro::disc_system(path).is_none(),
            },
            "mdf" => explicit,
            _ => false,
        },
        System::Ps3 => {
            name == "eboot.bin"
                && path.parent().is_some_and(|p| {
                    p.file_name()
                        .is_some_and(|v| v.eq_ignore_ascii_case("USRDIR"))
                })
                // A atualização de um jogo de disco (CATEGORY "GD", em dev_hdd0/game)
                // tem EBOOT.BIN e não abre sozinha: o jogo é o do disco.
                && !path.parent().and_then(Path::parent).is_some_and(|d| {
                    crate::classic_art::sfo_campo(&d.join("PARAM.SFO"), b"CATEGORY").as_deref() == Some("GD")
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
        // A mesma extensão nos dois: quem decide é a pasta. Sem a pasta do Switch 2,
        // segue no Ryujinx, como sempre foi.
        // `.nup` é só do Switch 2. Numa pasta cadastrada para ele (ou nas pastas do
        // próprio Lichii), o `.nsp`/`.xci` também é dele.
        System::Switch2 => !switch_extra(&name) && (ext == "nup" || (matches!(ext.as_str(), "nsp" | "xci") && (explicit || pasta_switch2(path)))),
        System::Switch => matches!(ext.as_str(), "nsp" | "xci") && !pasta_switch2(path) && !switch_extra(&name),
        retro => {
            let Some(info) = crate::retro::info(retro) else { return false };
            /* `.md` TAMBÉM É MARKDOWN: o `ThirdPartyNotices.md` da Unreal fazia um
             * jogo de PC inteiro virar Mega Drive. Só vale com o "SEGA" do cartucho. */
            if retro == System::Genesis && ext == "md" {
                return crate::retro::proven(retro, path);
            }
            // As outras extensões também são de arquivo de PC (ver `retro::proves`): na pasta
            // que a pessoa escolheu para o console, vale a palavra dela.
            if info.extensions.contains(&ext.as_str()) {
                return explicit || crate::retro::proven(retro, path);
            }
            use crate::retro::{disc_system, path_hint, sega_bin};
            match (retro, ext.as_str()) {
                // ROM de cartucho compactada: o RetroArch abre o .zip direto.
                (r, "zip") if r != System::Dreamcast => zip_com_rom(r, path, info.extensions, explicit),
                (System::Genesis | System::Sega32x, "bin") => sega_bin(path) == Some(retro),
                (System::SegaCd | System::Saturn | System::Dreamcast | System::PcEngineCd, "m3u") => m3u_de(retro, path, explicit),
                (System::SegaCd | System::Saturn | System::ThreeDo | System::PcEngineCd, "cue" | "iso") => {
                    disc_system(path) == Some(retro)
                        || (disc_system(path).is_none() && path_hint(path) == Some(retro))
                }
                (System::SegaCd | System::Saturn | System::ThreeDo | System::PcEngineCd, "chd") => {
                    chd_kind(path) == Some(Chd::Cd) && path_hint(path) == Some(retro)
                }
                (System::Psp, "iso" | "cso" | "chd" | "pbp") => e_psp(path),
                (System::Dreamcast, "chd") => {
                    chd_kind(path) == Some(Chd::Gd)
                        || (chd_kind(path) == Some(Chd::Cd) && path_hint(path) == Some(retro))
                }
                _ => false,
            }
        }
    }
}
#[cfg(test)]
pub(crate) fn switch_extra_publico(nome: &str) -> bool {
    switch_extra(nome)
}

/// Update (`…800`) ou DLC de Switch, pelo Title ID do nome ou pela marca do repack.
/// Abertos sozinhos não são jogo: o emulador os aplica sobre o jogo base.
fn switch_extra(nome: &str) -> bool {
    let n = nome.to_ascii_lowercase();
    if ["[upd", "[update", "[dlc", "(update", "(dlc"].iter().any(|m| n.contains(m)) {
        return true;
    }
    // Por bytes, não por `&str`: um nome com acento ou árabe faria o corte cair
    // no meio de um caractere e derrubar o painel inteiro na varredura.
    let b = n.as_bytes();
    (0..b.len().saturating_sub(15)).any(|i| {
        let parte = &b[i..i + 16];
        let borda = (i == 0 || !b[i - 1].is_ascii_hexdigit()) && b.get(i + 16).is_none_or(|c| !c.is_ascii_hexdigit());
        borda
            && (parte.starts_with(b"01") || parte.starts_with(b"04"))
            && parte.iter().all(u8::is_ascii_hexdigit)
            && std::str::from_utf8(parte)
                .ok()
                .and_then(|s| u64::from_str_radix(s, 16).ok())
                .is_some_and(|id| id & 0xFFF != 0)
    })
}

/// Um .zip pequeno (até 4 arquivos) com uma ROM de cartucho deste console dentro. O que está
/// dentro passa pela mesma prova do arquivo solto: um .zip com um `README.md` virava um jogo
/// de Mega Drive.
fn zip_com_rom(system: System, path: &Path, extensoes: &[&str], explicit: bool) -> bool {
    let Ok(arquivo) = std::fs::File::open(path) else { return false };
    let Ok(mut zip) = zip::ZipArchive::new(std::io::BufReader::new(arquivo)) else { return false };
    if zip.len() > 4 {
        return false;
    }
    (0..zip.len()).any(|i| {
        let Ok(dentro) = zip.by_index(i) else { return false };
        let ext = Path::new(dentro.name()).extension().unwrap_or_default().to_string_lossy().to_ascii_lowercase();
        if !dentro.is_file() || !extensoes.contains(&ext.as_str()) {
            return false;
        }
        if explicit && ext != "md" {
            return true;
        }
        let tamanho = dentro.size();
        let mut cabeca = Vec::new();
        let _ = dentro.take(crate::retro::HEAD as u64).read_to_end(&mut cabeca);
        crate::retro::proves(system, &ext, &cabeca, tamanho, None)
    })
}

/// O `.m3u` é do console do primeiro disco que ele lista. ERA SEMPRE DO PS1: a lista de um
/// jogo de Saturn ou de Dreamcast abria no DuckStation, e a de músicas virava um jogo.
fn m3u_de(system: System, path: &Path, explicit: bool) -> bool {
    let e_lista = |p: &Path| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("m3u"));
    crate::retro::m3u_files(path).iter().find(|d| d.is_file() && !e_lista(d)).is_some_and(|disco| is_rom(system, disco, explicit))
}

/// O `.pbp` é de PS1 (`Some(true)`), de PSP (`Some(false)`) ou nem é um `.pbp`?
fn pbp_de_ps1(path: &Path) -> Option<bool> {
    let mut f = std::fs::File::open(path).ok()?;
    let mut cabeca = [0u8; 40];
    f.read_exact(&mut cabeca).ok()?;
    if &cabeca[..4] != b"\0PBP" {
        return None;
    }
    // A última parte (DATA.PSAR) é o disco, e começa por estas marcas.
    f.seek(SeekFrom::Start(u32::from_le_bytes(cabeca[36..40].try_into().ok()?) as u64)).ok()?;
    let mut marca = [0u8; 12];
    Some(f.read_exact(&mut marca).is_ok() && (marca.starts_with(b"PSISOIMG") || marca.starts_with(b"PSTITLEIMG")))
}

/// É um disco (ou um jogo da loja) de PSP? O volume do disco diz "PSP GAME".
fn e_psp(path: &Path) -> bool {
    let volume = match path.extension().unwrap_or_default().to_string_lossy().to_ascii_lowercase().as_str() {
        "pbp" => return pbp_de_ps1(path) == Some(false),
        "cso" => cso_volume(path),
        "chd" => (chd_kind(path) == Some(Chd::Dvd)).then(|| chd_volume(path)).flatten(),
        _ => iso_volume(path),
    };
    volume.is_some_and(|v| v.starts_with(b"PSP GAME"))
}

/// O setor 16 de um ISO 9660, a partir do identificador de sistema.
fn volume_do_setor(setor: &[u8]) -> Option<Vec<u8>> {
    (setor.get(1..6)? == b"CD001").then(|| setor[8..].iter().take(32).copied().collect())
}

fn iso_volume(path: &Path) -> Option<Vec<u8>> {
    let mut f = std::fs::File::open(path).ok()?;
    f.seek(SeekFrom::Start(16 * 2048)).ok()?;
    let mut setor = [0u8; 40];
    f.read_exact(&mut setor).ok()?;
    volume_do_setor(&setor)
}

/// O mesmo num `.chd` de DVD, que é comprimido em blocos.
fn chd_volume(path: &Path) -> Option<Vec<u8>> {
    let mut disco = chd::Chd::open(std::io::BufReader::new(std::fs::File::open(path).ok()?), None).ok()?;
    let bloco = disco.header().hunk_size() as usize;
    if !(2048..=1 << 24).contains(&bloco) {
        return None;
    }
    let onde = 16 * 2048;
    let (mut cru, mut dados) = (Vec::new(), disco.get_hunksized_buffer());
    disco.hunk((onde / bloco) as u32).ok()?.read_hunk_in(&mut cru, &mut dados).ok()?;
    volume_do_setor(dados.get(onde % bloco..)?)
}

/// O volume dentro de um `.cso`, a partir do identificador de sistema.
fn cso_volume(path: &Path) -> Option<Vec<u8>> {
    const ONDE: u64 = 16 * 2048;
    let mut f = std::fs::File::open(path).ok()?;
    let mut h = [0u8; 24];
    f.read_exact(&mut h).ok()?;
    let bloco = u32::from_le_bytes(h[16..20].try_into().ok()?) as u64;
    if &h[..4] != b"CISO" || !(2048..=1 << 20).contains(&bloco) || h[21] > 15 {
        return None;
    }
    f.seek(SeekFrom::Start(24 + ONDE / bloco * 4)).ok()?;
    let mut par = [0u8; 8];
    f.read_exact(&mut par).ok()?;
    let (de, ate) = (u32::from_le_bytes(par[..4].try_into().ok()?), u32::from_le_bytes(par[4..].try_into().ok()?));
    let onde = |v: u32| ((v & 0x7fff_ffff) as u64) << h[21];
    let tamanho = onde(ate).checked_sub(onde(de)).filter(|n| *n <= 2 * bloco + 0x10000)?;
    f.seek(SeekFrom::Start(onde(de))).ok()?;
    let mut cru = Vec::new();
    f.take(tamanho).read_to_end(&mut cru).ok()?;
    let mut dados = Vec::new();
    if de & 0x8000_0000 != 0 {
        dados = cru;
    } else {
        // O fim do bloco pode ter enchimento: vale o que saiu antes dele.
        let _ = flate2::read::DeflateDecoder::new(cru.as_slice()).take(bloco).read_to_end(&mut dados);
    }
    let i = (ONDE % bloco) as usize;
    let volume = dados.get(i..i + 40)?;
    (&volume[1..6] == b"CD001").then(|| volume[8..].to_vec())
}

/// De qual PlayStation é um ISO: o volume diz "PLAYSTATION" nos dois, e o
/// `SYSTEM.CNF` da raiz decide (`BOOT2` no PS2, `BOOT` no PS1). Sem SYSTEM.CNF
/// legível, vale o que valia antes: PS2.
fn iso_playstation_de(path: &Path) -> Option<System> {
    let mut disco = Disco::abrir(path)?;
    disco.playstation().then(|| disco.do_cnf().unwrap_or(System::Ps2))
}

/// O mesmo para o disco cru (`.bin`, `.img`), só quando o `SYSTEM.CNF` diz.
pub(crate) fn playstation_do_disco(path: &Path) -> Option<System> {
    let mut disco = Disco::abrir(path)?;
    if disco.playstation() { disco.do_cnf() } else { None }
}

/// Um disco ISO 9660, em setores de 2048 bytes (o `.iso`) ou crus, de 2352 (o `.bin`).
struct Disco {
    arquivo: std::fs::File,
    setor: u64,
    /// Onde os dados começam em cada setor.
    desvio: u64,
}
impl Disco {
    fn abrir(path: &Path) -> Option<Disco> {
        let mut arquivo = std::fs::File::open(path).ok()?;
        for (setor, desvio) in [(2048u64, 0u64), (2352, 24), (2352, 16)] {
            let mut marca = [0u8; 5];
            if arquivo.seek(SeekFrom::Start(16 * setor + desvio + 1)).is_ok() && arquivo.read_exact(&mut marca).is_ok() && &marca == b"CD001" {
                return Some(Disco { arquivo, setor, desvio });
            }
        }
        None
    }
    fn ler(&mut self, lba: u64, tamanho: usize) -> Option<Vec<u8>> {
        let mut out = Vec::with_capacity(tamanho);
        let mut n = lba;
        while out.len() < tamanho {
            let mut parte = vec![0u8; (tamanho - out.len()).min(2048)];
            self.arquivo.seek(SeekFrom::Start(n * self.setor + self.desvio)).ok()?;
            self.arquivo.read_exact(&mut parte).ok()?;
            out.append(&mut parte);
            n += 1;
        }
        Some(out)
    }
    /// O identificador de sistema do volume (setor 16, byte 8).
    fn playstation(&mut self) -> bool {
        self.ler(16, 19).is_some_and(|v| v[8..].starts_with(b"PLAYSTATION"))
    }
    fn do_cnf(&mut self) -> Option<System> {
        let cnf = self.system_cnf()?;
        if cnf.contains("BOOT2") {
            Some(System::Ps2)
        } else if cnf.contains("BOOT") {
            Some(System::Ps1)
        } else {
            None
        }
    }
    /// O começo do `SYSTEM.CNF` da raiz.
    fn system_cnf(&mut self) -> Option<String> {
        let pvd = self.ler(16, 2048)?;
        let raiz = &pvd[156..190];
        let lba = u32::from_le_bytes(raiz[2..6].try_into().ok()?) as u64;
        let tamanho = (u32::from_le_bytes(raiz[10..14].try_into().ok()?) as usize).min(64 * 1024);
        let dir = self.ler(lba, tamanho)?;
        let mut i = 0;
        while i + 33 < dir.len() {
            let len = dir[i] as usize;
            if len == 0 {
                // O resto do setor está vazio: segue no próximo.
                i = (i / 2048 + 1) * 2048;
                continue;
            }
            let nome_len = dir[i + 32] as usize;
            let nome = dir.get(i + 33..i + 33 + nome_len)?;
            if nome.eq_ignore_ascii_case(b"SYSTEM.CNF;1") || nome.eq_ignore_ascii_case(b"SYSTEM.CNF") {
                let lba = u32::from_le_bytes(dir[i + 2..i + 6].try_into().ok()?) as u64;
                let n = (u32::from_le_bytes(dir[i + 10..i + 14].try_into().ok()?) as usize).min(512);
                return Some(String::from_utf8_lossy(&self.ler(lba, n)?).to_ascii_uppercase());
            }
            i += len;
        }
        None
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Chd {
    Cd,
    Dvd,
    /// GD-ROM: Dreamcast.
    Gd,
}

/// O tipo de mídia do CHD pelo metadado, `None` quando não dá para ler.
fn chd_kind(path: &Path) -> Option<Chd> {
    let mut file = std::fs::File::open(path).ok()?;
    let mut header = [0u8; 56];
    file.read_exact(&mut header).ok()?;
    if &header[..8] != b"MComprHD" {
        return None;
    }
    let version = u32::from_be_bytes(header[12..16].try_into().ok()?);
    let at = if version >= 5 { 48 } else { 36 };
    let mut offset = u64::from_be_bytes(header[at..at + 8].try_into().ok()?);
    for _ in 0..32 {
        if offset == 0 {
            break;
        }
        let mut entry = [0u8; 16];
        file.seek(SeekFrom::Start(offset)).ok()?;
        file.read_exact(&mut entry).ok()?;
        match &entry[..4] {
            b"DVD " => return Some(Chd::Dvd),
            b"CHGT" | b"CHGD" => return Some(Chd::Gd),
            b"CHT2" | b"CHTR" | b"CHCD" => return Some(Chd::Cd),
            _ => offset = u64::from_be_bytes(entry[8..16].try_into().ok()?),
        }
    }
    None
}

/// O quanto de uma pasta de jogos se percorre: no total e em cada subpasta dela. ERA UM
/// LIMITE SÓ PARA TUDO, de 30 mil: dois ou três jogos grandes de PC o gastavam, e as ROMs das
/// pastas seguintes não apareciam.
const ENTRADAS: usize = 600_000;
const POR_PASTA: usize = 30_000;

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
                if depth == 0 {
                    let mut parte = (*budget).min(POR_PASTA);
                    let tinha = parte;
                    walk(&path, 1, &mut parte, visit);
                    *budget -= tinha - parte;
                } else {
                    walk(&path, depth + 1, budget, visit);
                }
            }
        }
    }
}
/// As pastas de downloads da Vitrine: a de agora e as de antes de uma troca de pasta, que
/// continuam tendo os jogos delas (ver `download::Prefs::pastas_de_jogos`).
pub fn downloads_roots() -> Vec<PathBuf> {
    crate::download::Prefs::ler(&directory()).pastas_de_jogos(&directory())
}

/// A pasta onde a Vitrine grava os downloads: o que se baixa de ROM cai aqui.
pub fn downloads_root() -> PathBuf {
    let prefs = crate::download::Prefs::ler(&directory());
    if prefs.pasta.trim().is_empty() {
        directory().join("Jogos")
    } else {
        PathBuf::from(prefs.pasta.trim())
    }
}

/// Há uma ROM de algum sistema nesta pasta? É o que tira um download dos
/// "arquivos soltos" e o põe nos Clássicos.
pub fn has_rom(folder: &Path) -> Option<System> {
    let mut found = None;
    let mut budget = 4000;
    walk(folder, 0, &mut budget, &mut |path| {
        if found.is_none() {
            found = System::ALL.into_iter().find(|&s| is_rom(s, path, false));
        }
    });
    found
}

/// O nome que aparece na tela. O de dentro do alvo (`game_name`) não muda nunca: é por ele que
/// o tempo jogado e os favoritos acham o jogo.
fn nome_na_tela(game: &Game) -> String {
    /* O jogo baixado do Xbox 360 é um arquivo de nome "85475918A997C237F3B3": o nome de verdade
     * está no cabeçalho dele. */
    if game.system == System::Xbox360 && game.rom.extension().is_none() {
        let mut nome = [0u8; 0x80];
        let lido = std::fs::File::open(&game.rom).and_then(|mut f| { f.seek(SeekFrom::Start(0x411))?; f.read_exact(&mut nome) });
        if lido.is_ok() {
            let letras: Vec<u16> = nome.chunks_exact(2).map(|b| u16::from_be_bytes([b[0], b[1]])).take_while(|&c| c != 0).collect();
            let nome = String::from_utf16_lossy(&letras).trim().to_string();
            if !nome.is_empty() && !nome.contains(char::REPLACEMENT_CHARACTER) { return nome; }
        }
    }
    crate::download::sem_porcento(&game.name)
}

/// O nome do jogo: o da pasta quando o arquivo é genérico (default.xex, EBOOT.BIN).
fn game_name(path: &Path) -> String {
    let stem = path.file_stem().unwrap_or_default().to_string_lossy();
    if stem.eq_ignore_ascii_case("default") || stem.eq_ignore_ascii_case("eboot") {
        let mut dir = path.parent();
        while dir.is_some_and(|p| {
            p.file_name().is_some_and(|n| n.eq_ignore_ascii_case("USRDIR") || n.eq_ignore_ascii_case("PS3_GAME"))
        }) {
            dir = dir.and_then(Path::parent);
        }
        dir.and_then(Path::file_name).unwrap_or_default().to_string_lossy().into_owned()
    } else if path.extension().is_some_and(|e| ["nsp", "xci", "nup"].iter().any(|x| e.eq_ignore_ascii_case(x))) {
        // "Zelda [0400486024DEC000][v131072]" vira "Zelda".
        let mut nome = String::new();
        let mut fundo = 0usize;
        for c in stem.chars() {
            match c {
                '[' => fundo += 1,
                ']' if fundo > 0 => fundo -= 1,
                _ if fundo == 0 => nome.push(c),
                _ => {}
            }
        }
        let nome = nome.split_whitespace().collect::<Vec<_>>().join(" ");
        if nome.is_empty() { stem.into_owned() } else { nome }
    } else {
        stem.into_owned()
    }
}

/// O caminho do jeito comum: o `canonicalize` do Windows devolve `\\?\C:\...`, que não
/// bate com a mesma pasta escrita como `C:\...`.
fn sem_verbatim(p: &Path) -> PathBuf {
    let Some(s) = p.to_str() else { return p.to_path_buf() };
    if let Some(resto) = s.strip_prefix(r"\\?\UNC\") {
        return PathBuf::from(format!(r"\\{resto}"));
    }
    match s.strip_prefix(r"\\?\") {
        Some(resto) if resto.as_bytes().get(1) == Some(&b':') => PathBuf::from(resto),
        _ => p.to_path_buf(),
    }
}

/// A chave de um caminho para comparar: sem o `\\?\`, com `\` e em minúsculas.
fn chave(p: &Path) -> String {
    sem_verbatim(p).to_string_lossy().replace('/', "\\").to_ascii_lowercase()
}

/// As pastas de jogo de uma raiz de downloads com este estado no `vitrine.jogo`.
fn marcadas(raiz: &Path, estado: &str) -> Vec<PathBuf> {
    let linha = format!("estado={estado}");
    std::fs::read_dir(raiz).into_iter().flatten().flatten().map(|e| e.path())
        .filter(|p| std::fs::read(p.join("vitrine.jogo")).is_ok_and(|b| String::from_utf8_lossy(&b).lines().any(|l| l.trim() == linha)))
        .collect()
}

/// Há jogo de console baixado que não está na lista guardada? As versões anteriores deixavam de
/// fora o de console sem emulador pronto, e o de PSP elas nem conheciam: o ISO dele ficou
/// marcado como instalador de PC, e aqui a marca é corrigida.
pub fn faltando() -> bool {
    let lista: Vec<Game> = read_json(&directory().join("classics.json"));
    let listados: Vec<String> = lista.iter().map(|g| chave(&g.rom)).collect();
    let mut falta = false;
    for raiz in downloads_roots() {
        for estado in ["instalar", "arquivos"] {
            for pasta in marcadas(&raiz, estado) {
                let de_psp = std::fs::read_dir(&pasta).into_iter().flatten().flatten().any(|e| is_rom(System::Psp, &e.path(), false));
                if !de_psp || crate::download::varrer_pasta(&pasta).1 != "classico" { continue; }
                let marca = pasta.join("vitrine.jogo");
                let Ok(texto) = std::fs::read_to_string(&marca) else { continue };
                let novo: Vec<String> = texto.lines().map(|l| match l.split_once('=') {
                    Some(("alvo", _)) => format!("alvo={}", pasta.display()),
                    Some(("estado", _)) => "estado=classico".into(),
                    _ => l.to_string(),
                }).collect();
                let _ = crate::update_store::atomic(&marca, (novo.join("\n") + "\n").as_bytes());
            }
        }
        falta |= marcadas(&raiz, "classico").iter().any(|pasta| {
            let dela = format!("{}\\", chave(pasta));
            !listados.iter().any(|r| r.starts_with(&dela)) && has_rom(pasta).is_some()
        });
    }
    falta
}

pub fn scan(config: &Config) -> Vec<Game> { scan_em(config, downloads_roots()) }

fn scan_em(config: &Config, baixados: Vec<PathBuf>) -> Vec<Game> {
    /* CADA PASTA É PERCORRIDA UMA VEZ, testando os consoles dela: a pasta de
     * downloads vale para todo console pronto (35 passadas por ela seria
     * ler o disco 35 vezes). Lá dentro a regra é a estrita (`explicit =
     * false`), porque a pasta também tem jogo de PC. */
    let mut plan: Vec<(PathBuf, bool, Vec<System>)> = Vec::new();
    for setup in &config.setups {
        for root in raizes(setup) {
            plan.push((root, true, vec![setup.system]));
        }
    }
    // A pasta de downloads de agora e as de antes da troca: a ROM baixada ontem continua aqui.
    for downloads in baixados {
        let ready: Vec<System> = System::ALL
            .into_iter()
            .filter(|&s| config.ready(s))
            .filter(|&s| !config.setups.iter().any(|x| x.system == s && x.roots.iter().any(|r| chave(r) == chave(&downloads))))
            .collect();
        /* O JOGO BAIXADO APARECE MESMO SEM O EMULADOR DELE: só o console pronto era procurado,
         * e quando o emulador não instalava (ou a pessoa fechava no meio) o jogo sumia, sem
         * aviso. Só nas pastas que o download já marcou como jogo de console: nas outras há
         * arquivo de PC que parece ROM. Abrir um deles instala o emulador (`start_with`). */
        let faltam: Vec<System> = System::ALL.into_iter().filter(|&s| !config.ready(s)).collect();
        let marcadas = if faltam.is_empty() { Vec::new() } else { marcadas(&downloads, "classico") };
        if !ready.is_empty() {
            plan.push((downloads, false, ready));
        }
        plan.extend(marcadas.into_iter().map(|p| (p, false, faltam.clone())));
    }
    let mut out = Vec::new();
    let mut seen = HashSet::new();
    for (root, explicit, systems) in &plan {
        let mut budget = ENTRADAS;
        walk(root, 0, &mut budget, &mut |path| {
            if out.len() >= 10000 {
                return;
            }
            let Some(system) = systems.iter().copied().find(|&s| is_rom(s, path, *explicit)) else {
                return;
            };
            /* A MESMA PASTA EM DOIS FORMATOS (`C:\...` do Localizar e `\\?\C:\...` da
             * escolha na tela) dava cada jogo duas vezes nos Clássicos. */
            if seen.insert(chave(path)) {
                out.push(Game { name: game_name(path), system, rom: path.to_owned() });
            }
        });
    }
    /* JOGO DE VÁRIOS DISCOS: o .m3u é o jogo; os discos que ele lista não aparecem
     * de novo (eram "Disco 1", "Disco 2" e o .m3u, três cartões para um jogo). O mesmo com
     * o .cue e o arquivo de dados dele. */
    let listados: HashSet<String> = out
        .iter()
        .flat_map(|g| match g.rom.extension().unwrap_or_default().to_string_lossy().to_ascii_lowercase().as_str() {
            "m3u" => crate::retro::m3u_files(&g.rom),
            "cue" => crate::retro::cue_files(&g.rom),
            _ => Vec::new(),
        })
        .map(|p| chave(&p))
        .collect();
    if !listados.is_empty() {
        out.retain(|g| !listados.contains(&chave(&g.rom)));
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
            name: nome_na_tela(&game),
            app_id: 0,
            cover_url,
            store: crate::installed::Store::Classics,
            install_dir: game.rom.parent().unwrap_or(Path::new("")).into(),
        }})
        .collect()
}
/// Procura de novo e grava o resultado: o que um download que terminou chama.
pub fn rescan() -> Result<Vec<crate::installed::Game>, String> {
    let found = scan(&Config::load());
    std::fs::create_dir_all(directory()).map_err(|e| e.to_string())?;
    crate::update_store::atomic(
        &directory().join("classics.json"),
        &serde_json::to_vec(&found).map_err(|e| e.to_string())?,
    )?;
    Ok(installed(found))
}

pub fn cached() -> Vec<crate::installed::Game> {
    let mut jogos: Vec<Game> = read_json(&directory().join("classics.json"));
    sem_intrusos(&mut jogos, &Config::load());
    installed(jogos)
}

/// Os mesmos, com a ROM e o console de cada um.
pub fn com_as_roms() -> Vec<(crate::installed::Game, PathBuf, &'static str)> {
    let mut jogos: Vec<Game> = read_json(&directory().join("classics.json"));
    sem_intrusos(&mut jogos, &Config::load());
    jogos.into_iter().filter_map(|g| {
        let (rom, console) = (g.rom.clone(), g.system.label());
        installed(vec![g]).pop().map(|j| (j, rom, console))
    }).collect()
}

/// Tira da lista guardada o arquivo de PC que as versões anteriores tomaram por ROM (ver
/// `retro::proves`): ele ficava nos Clássicos até a próxima busca. Só os pequenos são
/// abertos de novo, para a lista não custar a abertura de cada ROM.
fn sem_intrusos(jogos: &mut Vec<Game>, config: &Config) {
    jogos.retain(|g| {
        let ext = g.rom.extension().unwrap_or_default().to_string_lossy().to_ascii_lowercase();
        let cartucho = crate::retro::info(g.system).is_some_and(|r| r.extensions.contains(&ext.as_str()));
        if !cartucho || !g.rom.metadata().is_ok_and(|m| m.len() < 64 * 1024) {
            return true;
        }
        let onde = chave(&g.rom);
        let escolhida = config.setups.iter().filter(|s| s.system == g.system).flat_map(|s| &s.roots)
            .any(|r| Path::new(&onde).starts_with(chave(r)));
        is_rom(g.system, &g.rom, escolhida)
    });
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
    /// Baixa (ou atualiza) o emulador oficial e o configura.
    Install(System),
    /// Todos os que ainda não estão configurados.
    InstallAll,
    /// A página do RetroArch: os consoles retrô e as BIOS.
    Retro,
    /// Baixa (ou atualiza) o RetroArch e todos os núcleos.
    InstallRetroArch,
    /// Pede usuário e senha do RetroAchievements (o teclado é da tela).
    RaLogin,
    RaLogout,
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
/// Entrar ou sair do RetroAchievements: a mesma conta serve ao RetroArch, ao DuckStation
/// e ao PCSX2.
fn linha_da_conta() -> Row {
    match crate::conquistas_extra::ra_session() {
        Some(s) => row(
            "ra-logout".into(),
            format!("RetroAchievements: {}", s.user),
            "Conectado · aperte para sair".into(),
            Work::RaLogout,
        ),
        None => row(
            "ra-login".into(),
            "Entrar no RetroAchievements".into(),
            "Conquistas nos jogos de PS1, PS2 e retrô, com uma conta só".into(),
            Work::RaLogin,
        ),
    }
}

/// Uma instalação por vez: a da tela e a de um download que terminou gravam o mesmo
/// `emulators.json`.
static INSTALANDO: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// O emulador que abre este alvo e ainda não está pronto. `None`: pronto, ou não é de emulador.
pub fn falta_o_emulador(alvo: &str) -> Option<System> { system_of(alvo).filter(|s| !Config::load().ready(*s)) }

/// Um download terminou com uma ROM: deixa o emulador dela instalado e configurado.
/// Devolve o recado final ("" quando a pasta não tem ROM).
pub fn garantir(pasta: &Path, aviso: &dyn Fn(String)) -> Result<String, String> {
    match has_rom(pasta) { Some(system) => garantir_de(system, aviso), None => Ok(String::new()) }
}

fn garantir_de(system: System, aviso: &dyn Fn(String)) -> Result<String, String> {
    let _uma = INSTALANDO.lock().unwrap_or_else(|e| e.into_inner());
    let mut config = Config::load();
    let mut lembrete = String::new();
    if !config.ready(system) {
        aviso(format!("Preparando o {} para o jogo de {}…", system.emulator(), system.label()));
        if system.is_retro() && config.retroarch.is_file() {
            // O RetroArch já está aí: falta só o núcleo deste console.
            crate::emu_baixar::instalar_nucleo(system, &config.retroarch, aviso)?;
        } else if system.is_retro() {
            config.retroarch = crate::emu_baixar::instalar_retroarch(aviso)?;
            if !config.ready(system) {
                config.save()?;
                return Err(format!("O núcleo do {} não veio: tente abrir o jogo de novo.", system.label()));
            }
        } else {
            let exe = crate::emu_baixar::instalar(system, aviso)?;
            config.setup(system).executable = exe;
        }
        config.save()?;
        if system == System::Xbox360 {
            lembrete = format!(" {}", crate::emu_config::XENIA_LEMBRETE);
            crate::emu_config::xenia_lembrete_visto();
        }
    }
    // Nos retrô a BIOS é só um lembrete: há núcleos que abrem sem ela.
    let falta = if system.is_retro() { crate::retro::missing_bios(system, &config.retroarch) } else { falta_para_abrir(system, &config) };
    Ok(if falta.is_empty() { format!("Jogo de {} pronto nos Clássicos.{lembrete}", system.label()) } else { falta })
}

/// Alguém abriu um jogo sem o emulador dele pronto: instala ao fundo, e a notificação diz
/// quando dá para jogar.
fn preparar_ao_fundo(system: System, rom: &Path) -> String {
    static ANDANDO: std::sync::Mutex<Vec<&'static str>> = std::sync::Mutex::new(Vec::new());
    let (nome, rom) = (system.emulator(), rom.to_path_buf());
    let recado = format!("Preparando o {nome} para os jogos de {}. O Matrix avisa quando der para jogar.", system.label());
    let mut andando = ANDANDO.lock().unwrap_or_else(|e| e.into_inner());
    if andando.contains(&nome) {
        return recado;
    }
    andando.push(nome);
    let iniciou = std::thread::Builder::new().name("matrix-emulador".into()).spawn(move || {
        let fim = garantir_de(system, &|_| {}).unwrap_or_else(|e| format!("{}: {e}", rom.file_stem().unwrap_or_default().to_string_lossy()));
        ANDANDO.lock().unwrap_or_else(|e| e.into_inner()).retain(|n| *n != nome);
        crate::notificacoes::de_jogo("Clássicos", &fim);
    });
    if iniciou.is_err() { andando.retain(|n| *n != nome); }
    recado
}

/// O que falta para um jogo deste console abrir (a BIOS, as chaves), já como frase.
/// Só nos emuladores que o Tungsten instalou: nos outros, a pasta pode ser outra.
fn falta_para_abrir(system: System, config: &Config) -> String {
    if system.is_retro() {
        return String::new();
    }
    match config.setups.iter().find(|s| s.system == system) {
        Some(s) if crate::emu_config::nosso(&s.executable) && !crate::emu_config::bios_em_outro_lugar(system, &s.executable) => {
            crate::emu_baixar::frase_bios(system, &s.executable)
        }
        _ => String::new(),
    }
}

impl Browser {
    /// Onde a conta foi pedida: os retrô, ou a página do PS1 ou do PS2.
    pub fn pagina_da_conta(&self) -> Work {
        match &self.current {
            Some(Work::System(s)) if matches!(s, System::Ps1 | System::Ps2) => Work::System(*s),
            _ => Work::Retro,
        }
    }
    pub fn run(&mut self, work: Work) -> Result<Outcome, String> {
        self.run_with(work, &|_| {})
    }
    pub fn run_with(&mut self, mut work: Work, aviso: &dyn Fn(String)) -> Result<Outcome, String> {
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
                for root in &roots {
                    if !config.retroarch.is_file() {
                        if let Some(exe) = crate::retro::find_retroarch(root) {
                            config.retroarch = exe;
                        }
                    }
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
                let path = sem_verbatim(
                    &std::fs::canonicalize(path).map_err(|_| "Pasta ou arquivo indisponível")?,
                );
                let setup = config.setup(*system);
                if *folder {
                    if !path.is_dir() {
                        return Err("Selecione uma pasta".into());
                    }
                    if !setup.roots.iter().any(|p| chave(p) == chave(&path)) {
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
            Work::Install(_) | Work::InstallAll | Work::InstallRetroArch => {
                let _uma = INSTALANDO.lock().unwrap_or_else(|e| e.into_inner());
                // Um download pode ter instalado outro emulador enquanto se esperava.
                config = Config::load();
                let systems: Vec<System> = match &work {
                    Work::Install(system) => vec![*system],
                    Work::InstallRetroArch => Vec::new(),
                    _ => System::STANDALONE
                        .into_iter()
                        .filter(|&s| !config.ready(s))
                        .collect(),
                };
                let mut feitos = Vec::new();
                let mut erros = Vec::new();
                let mut falta = Vec::new();
                let retro_missing = !config.retroarch.is_file()
                    || System::ALL.into_iter().any(|s| s.is_retro() && !config.ready(s));
                if matches!(work, Work::InstallRetroArch) || (matches!(work, Work::InstallAll) && retro_missing) {
                    match crate::emu_baixar::instalar_retroarch(aviso) {
                        Ok(exe) => {
                            config.retroarch = exe;
                            config.save()?;
                            feitos.push("RetroArch");
                        }
                        Err(e) => erros.push(e),
                    }
                }
                for system in &systems {
                    match crate::emu_baixar::instalar(*system, aviso) {
                        Ok(exe) => {
                            let bios = crate::emu_baixar::frase_bios(*system, &exe);
                            if !bios.is_empty() {
                                falta.push(bios);
                            }
                            config.setup(*system).executable = exe;
                            config.save()?;
                            feitos.push(system.emulator());
                            if *system == System::Xbox360 {
                                falta.push(crate::emu_config::XENIA_LEMBRETE.into());
                                crate::emu_config::xenia_lembrete_visto();
                            }
                        }
                        Err(e) => erros.push(e),
                    }
                }
                let found = scan(&config);
                crate::update_store::atomic(
                    &directory().join("classics.json"),
                    &serde_json::to_vec(&found).map_err(|e| e.to_string())?,
                )?;
                games = Some(installed(found));
                message = if feitos.is_empty() && erros.is_empty() {
                    "Todos os emuladores já estão configurados.".into()
                } else {
                    let mut partes = Vec::new();
                    if !feitos.is_empty() {
                        partes.push(format!("Pronto: {}.", feitos.join(", ")));
                    }
                    partes.extend(erros);
                    partes.extend(falta);
                    partes.join(" ")
                };
                self.history = vec![Work::Home];
                work = match work {
                    Work::Install(system) => Work::System(system),
                    Work::InstallRetroArch => Work::Retro,
                    _ => Work::Home,
                };
            }
            Work::RaLogout => {
                crate::conquistas_extra::ra_logout();
                crate::emu_config::repassar_conta(&config);
                message = "Você saiu do RetroAchievements.".into();
                // De volta à página de onde se saiu: os retrô, o PS1 ou o PS2.
                work = self.history.pop().unwrap_or(Work::Retro);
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
                let mut pendentes = Vec::new();
                for system in System::STANDALONE {
                    let configured = config.ready(system);
                    let (instalada, nova) = if configured {
                        crate::emu_baixar::atualizacao(system.emulator(), &config.setup(system).executable)
                    } else {
                        Default::default()
                    };
                    let estado = match (configured, &nova) {
                        (false, _) => "Não instalado: abra para baixar".to_string(),
                        (true, Some(nova)) => {
                            pendentes.push(system.emulator());
                            if instalada.is_empty() { format!("Atualização disponível: {nova}") } else { format!("Atualização disponível: {instalada} → {nova}") }
                        }
                        (true, None) if instalada.is_empty() => "Configurado".to_string(),
                        (true, None) => format!("Configurado · {instalada}"),
                    };
                    rows.push(row(
                        format!("emu-{system:?}"),
                        system.label().into(),
                        format!("{} · {estado}", system.emulator()),
                        Work::System(system),
                    ));
                }
                let (retro_instalada, retro_nova) = if config.retroarch.is_file() {
                    crate::emu_baixar::atualizacao("RetroArch", &config.retroarch)
                } else {
                    Default::default()
                };
                if retro_nova.is_some() {
                    pendentes.push("RetroArch");
                }
                if message.is_empty() && !pendentes.is_empty() {
                    message = format!("Atualização pendente: {}. Abra o emulador e escolha Atualizar.", pendentes.join(", "));
                }
                let retro_total = System::ALL.into_iter().filter(|s| s.is_retro()).count();
                let retro_ready = System::ALL.into_iter().filter(|&s| s.is_retro() && config.ready(s)).count();
                rows.push(row(
                    "emu-retroarch".into(),
                    "Consoles retrô".into(),
                    if retro_ready == 0 {
                        format!("RetroArch · {retro_total} consoles · Não instalado: abra para baixar")
                    } else if let Some(nova) = &retro_nova {
                        format!("RetroArch · {retro_ready} de {retro_total} consoles prontos · Atualização disponível: {nova}")
                    } else if retro_instalada.is_empty() {
                        format!("RetroArch · {retro_ready} de {retro_total} consoles prontos")
                    } else {
                        format!("RetroArch {retro_instalada} · {retro_ready} de {retro_total} consoles prontos")
                    },
                    Work::Retro,
                ));
                if System::ALL.into_iter().any(|s| !config.ready(s)) {
                    rows.push(row(
                        "install-all".into(),
                        "Baixar todos os emuladores".into(),
                        "Versões oficiais mais recentes, já configuradas".into(),
                        Work::InstallAll,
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
            Work::Retro => {
                let pronto = config.retroarch.is_file();
                rows.push(linha_da_conta());
                let (instalada, nova) = if pronto { crate::emu_baixar::atualizacao("RetroArch", &config.retroarch) } else { Default::default() };
                rows.push(row(
                    "install-retroarch".into(),
                    format!("{} RetroArch e núcleos", if pronto { "Atualizar" } else { "Baixar" }),
                    match (&nova, instalada.is_empty()) {
                        (Some(nova), true) => format!("Atualização disponível: {nova}"),
                        (Some(nova), false) => format!("Atualização disponível: {instalada} → {nova}"),
                        (None, false) => format!("Você tem a versão mais recente ({instalada})"),
                        (None, true) => "Versão estável oficial e um núcleo por console".into(),
                    },
                    Work::InstallRetroArch,
                ));
                rows.push(row(
                    "scan".into(),
                    "Atualizar biblioteca".into(),
                    "Os jogos baixados pelo Matrix aparecem sozinhos".into(),
                    Work::Scan,
                ));
                let mut faltas = Vec::new();
                for system in System::ALL.into_iter().filter(|s| s.is_retro()) {
                    let info = crate::retro::info(system).unwrap();
                    let bios = if pronto { crate::retro::missing_bios(system, &config.retroarch) } else { String::new() };
                    let detail = if !pronto {
                        format!("núcleo {}", info.core)
                    } else if !config.ready(system) {
                        format!("núcleo {} ausente: atualize o RetroArch", info.core)
                    } else if !bios.is_empty() {
                        faltas.push(bios);
                        "Pronto · falta a BIOS".into()
                    } else {
                        "Pronto".into()
                    };
                    rows.push(row(format!("retro-{system:?}"), system.label().into(), detail, Work::Retro));
                }
                if message.is_empty() {
                    message = if !pronto {
                        "Baixe o RetroArch para jogar Atari, Nintendo, Sega, NEC, SNK, Bandai e 3DO.".into()
                    } else if faltas.is_empty() {
                        "Todos os consoles prontos.".into()
                    } else {
                        let dir = config.retroarch.parent().map(|d| d.join("system").display().to_string()).unwrap_or_default();
                        format!("{} consoles precisam da BIOS do seu aparelho, na pasta {dir}.", faltas.len())
                    };
                }
            }
            Work::System(system) => {
                let setup = config.setup(*system);
                let instalado = setup.executable.is_file();
                let (instalada, nova) = if instalado { crate::emu_baixar::atualizacao(system.emulator(), &setup.executable) } else { Default::default() };
                rows.push(row(
                    "install".into(),
                    format!("{} {}", if instalado { "Atualizar" } else { "Baixar" }, system.emulator()),
                    match (&nova, instalada.is_empty()) {
                        (Some(nova), true) => format!("Atualização disponível: {nova}"),
                        (Some(nova), false) => format!("Atualização disponível: {instalada} → {nova}"),
                        (None, false) => format!("Você tem a versão mais recente ({instalada})"),
                        (None, true) => "Versão oficial mais recente, configurada sozinha".into(),
                    },
                    Work::Install(*system),
                ));
                if matches!(system, System::Ps1 | System::Ps2) {
                    rows.push(linha_da_conta());
                }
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
                let bios = if instalado { crate::emu_baixar::frase_bios(*system, &setup.executable) } else { String::new() };
                message = if message.is_empty() && !bios.is_empty() {
                    bios
                } else if message.is_empty() {
                    format!(
                        "{} · Os jogos baixados pelo Matrix aparecem sozinhos nos Clássicos.",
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
                ..Default::default()
            },
            games,
            exit: false,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Nome com letras de mais de um byte não pode derrubar a varredura.
    /// O primeiro é o arquivo real do DRIVE Rally (Unity) que fechava o painel
    /// a cada abertura na 1.19.10.
    #[test]
    fn switch_extra_aceita_nome_nao_ascii() {
        assert!(!switch_extra("localization-string-tables-arabic-العربية_assets_all.bundle"));
        assert!(!switch_extra("لعبة العربية الكاملة والنهائية للعبة.nsp"));
        assert!(!switch_extra("Pokémon Édition Spéciale Complète.nsp"));
        assert!(switch_extra("لعبة 0100A0D004FB0800 تحديث.nsp"));
        assert!(!switch_extra("لعبة 0100A0D004FB0000.nsp"));
    }

    /// O caminho da thread de downloads: a pasta de um jogo Unity com a tradução
    /// árabe é varrida, não vira clássico e não derruba nada.
    #[test]
    fn has_rom_em_jogo_unity_com_traducao_arabe() {
        let dir = std::env::temp_dir().join(format!("vitrine-unity-arabe-{}", std::process::id()));
        let fundo = dir.join("DRIVERally_Data/StreamingAssets/aa/StandaloneWindows64");
        std::fs::create_dir_all(&fundo).unwrap();
        std::fs::write(fundo.join("localization-string-tables-arabic-العربية_assets_all.bundle"), b"x").unwrap();
        std::fs::write(dir.join("DRIVE Rally.exe"), b"MZ").unwrap();
        assert_eq!(has_rom(&dir), None);
        let _ = std::fs::remove_dir_all(&dir);
    }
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
        let config = Config { retroarch: PathBuf::new(),
            setups: vec![Setup {
                system: System::Xbox360,
                executable: executable.clone(),
                roots: vec![dir.clone()],
            }],
        };
        // A varredura passa também pelos downloads deste PC, que podem ter jogo de verdade.
        let mut games = scan(&config);
        games.retain(|g| g.rom.starts_with(&dir));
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
    /// A pasta do Localizar (`C:\...`) e a mesma escolhida na tela (`\\?\C:\...`):
    /// cada jogo aparece uma vez só, e escolher de novo não cadastra outra.
    #[test]
    fn a_mesma_pasta_em_dois_formatos_nao_duplica_os_jogos() {
        let dir = std::env::temp_dir().join(format!("vitrine-verbatim-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("Disco")).unwrap();
        std::fs::write(dir.join("Jogo.xex"), b"XEX2fixture").unwrap();
        let verbatim = std::fs::canonicalize(&dir).unwrap();
        assert!(verbatim.to_string_lossy().starts_with(r"\\?\"));
        assert_eq!(chave(&verbatim), chave(&dir));
        assert_eq!(sem_verbatim(Path::new(r"\\?\UNC\nas\jogos")), PathBuf::from(r"\\nas\jogos"));
        assert_eq!(sem_verbatim(Path::new(r"\\?\Volume{abc}\x")), PathBuf::from(r"\\?\Volume{abc}\x"));
        let config = Config {
            retroarch: PathBuf::new(),
            setups: vec![Setup { system: System::Xbox360, executable: PathBuf::new(), roots: vec![dir.clone(), verbatim] }],
        };
        assert_eq!(scan_em(&config, Vec::new()).len(), 1);
        // Discos de um .m3u escritos com `.\` não viram cartões soltos.
        std::fs::write(dir.join("Disco/Jogo (Disco 1).cue"), b"FILE \"x.bin\" BINARY").unwrap();
        std::fs::write(dir.join("Disco/Jogo.m3u"), b".\\Jogo (Disco 1).cue\r\n").unwrap();
        let ps1 = Config {
            retroarch: PathBuf::new(),
            setups: vec![Setup { system: System::Ps1, executable: PathBuf::new(), roots: vec![dir.join("Disco")] }],
        };
        let jogos: Vec<String> = scan_em(&ps1, Vec::new()).into_iter().map(|g| g.name).collect();
        assert_eq!(jogos, vec!["Jogo".to_string()]);
        let _ = std::fs::remove_dir_all(&dir);
    }
    fn chd(dir: &Path, name: &str, tag: &[u8; 4]) -> PathBuf {
        // Cabeçalho v5 com um único metadado logo depois dele.
        let mut b = vec![0u8; 124 + 16];
        b[..8].copy_from_slice(b"MComprHD");
        b[8..12].copy_from_slice(&124u32.to_be_bytes());
        b[12..16].copy_from_slice(&5u32.to_be_bytes());
        b[48..56].copy_from_slice(&124u64.to_be_bytes());
        b[124..128].copy_from_slice(tag);
        let path = dir.join(name);
        std::fs::write(&path, b).unwrap();
        path
    }
    #[test]
    fn downloads_folder_only_takes_roms_that_prove_their_system() {
        let dir = std::env::temp_dir().join(format!("vitrine-rom-proof-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let mut ps2 = vec![0u8; 0x8020];
        ps2[0x8001..0x8006].copy_from_slice(b"CD001");
        ps2[0x8008..0x8013].copy_from_slice(b"PLAYSTATION");
        std::fs::write(dir.join("Jogo PS2.iso"), &ps2).unwrap();
        let mut pc = vec![0u8; 0x8020];
        pc[0x8001..0x8006].copy_from_slice(b"CD001");
        pc[0x8008..0x800f].copy_from_slice(b"WIN32  ");
        std::fs::write(dir.join("Instalador PC.iso"), &pc).unwrap();
        assert!(is_rom(System::Ps2, &dir.join("Jogo PS2.iso"), false));
        assert!(!is_rom(System::Ps2, &dir.join("Instalador PC.iso"), false));
        assert!(!is_rom(System::Xbox360, &dir.join("Instalador PC.iso"), false));
        let dvd = chd(&dir, "dvd.chd", b"DVD ");
        let cd = chd(&dir, "cd.chd", b"CHT2");
        assert!(is_rom(System::Ps2, &dvd, false) && !is_rom(System::Ps1, &dvd, false));
        assert!(is_rom(System::Ps1, &cd, false) && !is_rom(System::Ps2, &cd, false));
        let odd = dir.join("odd.chd");
        std::fs::write(&odd, b"not a chd").unwrap();
        assert!(!is_rom(System::Ps1, &odd, false) && !is_rom(System::Ps2, &odd, false));
        assert!(is_rom(System::Ps2, &odd, true));
        assert!(has_rom(&dir).is_some());
        std::fs::remove_dir_all(&dir).unwrap();
        let pc_only = std::env::temp_dir().join(format!("vitrine-pc-only-{}", std::process::id()));
        std::fs::create_dir_all(&pc_only).unwrap();
        std::fs::write(pc_only.join("Instalador PC.iso"), &pc).unwrap();
        std::fs::write(pc_only.join("game.exe"), b"MZ").unwrap();
        assert_eq!(has_rom(&pc_only), None);
        std::fs::remove_dir_all(&pc_only).unwrap();
    }
    #[test]
    fn markdown_de_jogo_de_pc_nao_vira_mega_drive() {
        let dir = std::env::temp_dir().join(format!("vitrine-md-{}", std::process::id()));
        let fundo = dir.join("Jogo").join("Binaries");
        std::fs::create_dir_all(&fundo).unwrap();
        std::fs::write(fundo.join("ThirdPartyNotices.md"), "# Notices\n".repeat(200)).unwrap();
        std::fs::write(dir.join("Jogo").join("Jogo.exe"), b"MZ").unwrap();
        assert_eq!(has_rom(&dir), None);

        let mut rom = vec![0u8; 0x400];
        rom[0x100..0x104].copy_from_slice(b"SEGA");
        std::fs::write(dir.join("Sonic.md"), rom).unwrap();
        assert_eq!(has_rom(&dir), Some(System::Genesis));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Os setores de 2048 de um ISO dentro de setores crus de 2352.
    fn cru(iso: &[u8]) -> Vec<u8> {
        iso.chunks(2048)
            .flat_map(|s| {
                let mut c = vec![0u8; 2352];
                c[..12].copy_from_slice(&[0, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0]);
                c[24..24 + s.len()].copy_from_slice(s);
                c
            })
            .collect()
    }

    #[test]
    fn cada_disco_vai_para_o_console_dele() {
        let dir = std::env::temp_dir().join(format!("vitrine-discos-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let w = |nome: &str, b: &[u8]| { std::fs::write(dir.join(nome), b).unwrap(); dir.join(nome) };
        iso_com_cnf(&dir.join("t.tmp"), "BOOT2 = cdrom0:\\SCUS_971.13;1\r\n");
        let ps2 = std::fs::read(dir.join("t.tmp")).unwrap();
        iso_com_cnf(&dir.join("t.tmp"), "BOOT = cdrom:\\SCUS_949.00;1\r\n");
        let ps1 = std::fs::read(dir.join("t.tmp")).unwrap();
        std::fs::remove_file(dir.join("t.tmp")).unwrap();
        // PS2 em CD: abre pelo .bin, e nunca no DuckStation.
        let bin2 = w("Ico.bin", &cru(&ps2));
        let cue2 = w("Ico.cue", b"FILE \"Ico.bin\" BINARY\n");
        assert!(is_rom(System::Ps2, &bin2, false) && !is_rom(System::Ps1, &bin2, false));
        assert!(!is_rom(System::Ps1, &cue2, true));
        // PS1: o .cue é o jogo, e o .bin que ele lista não aparece de novo.
        w("Crash.bin", &cru(&ps1));
        let cue1 = w("Crash.cue", b"FILE \"Crash.bin\" BINARY\n");
        assert!(is_rom(System::Ps1, &cue1, false));
        // CD de música: nunca na pasta de downloads.
        w("Trilha.bin", &vec![0u8; 0x10000]);
        let album = w("Trilha.cue", b"FILE \"Trilha.bin\" BINARY\n");
        assert!(!is_rom(System::Ps1, &album, false) && is_rom(System::Ps1, &album, true));
        let musicas = w("Trilha.m3u", b"01 - Tema.mp3\n");
        w("01 - Tema.mp3", b"ID3");
        assert!(!is_rom(System::Ps1, &musicas, false) && !is_rom(System::Ps1, &musicas, true));
        // O .m3u de Saturn é de Saturn.
        let mut sat = vec![0u8; 0x10000];
        sat[..15].copy_from_slice(b"SEGA SEGASATURN");
        w("Panzer.iso", &sat);
        let lista = w("Panzer.m3u", b"#EXTM3U\nPanzer.iso\n");
        assert!(is_rom(System::Saturn, &lista, false) && !is_rom(System::Ps1, &lista, false));
        // .pbp de PSP e de PS1.
        let pbp = |marca: &[u8]| { let mut d = vec![0u8; 64]; d[..4].copy_from_slice(b"\0PBP"); d[36] = 40; d[40..40 + marca.len()].copy_from_slice(marca); d };
        assert!(is_rom(System::Ps1, &w("Final.pbp", &pbp(b"PSISOIMG0000")), false));
        assert!(!is_rom(System::Ps1, &w("Homebrew.pbp", &pbp(b"outra coisa")), true));
        // .cso: o volume dentro dele diz de quem é.
        let cso = |sistema: &[u8]| {
            use std::io::Write;
            let mut setor = vec![0u8; 2048];
            setor[1..6].copy_from_slice(b"CD001");
            setor[8..8 + sistema.len()].copy_from_slice(sistema);
            let mut z = flate2::write::DeflateEncoder::new(Vec::new(), flate2::Compression::default());
            z.write_all(&setor).unwrap();
            let dados = z.finish().unwrap();
            let mut d = Vec::new();
            d.extend_from_slice(b"CISO");
            d.extend_from_slice(&24u32.to_le_bytes());
            d.extend_from_slice(&(17u64 * 2048).to_le_bytes());
            d.extend_from_slice(&2048u32.to_le_bytes());
            d.extend_from_slice(&[1, 0, 0, 0]);
            let inicio = 24 + 18 * 4u32;
            for _ in 0..17 { d.extend_from_slice(&inicio.to_le_bytes()); }
            d.extend_from_slice(&(inicio + dados.len() as u32).to_le_bytes());
            d.extend_from_slice(&dados);
            d
        };
        assert!(is_rom(System::Ps2, &w("God Hand.cso", &cso(b"PLAYSTATION")), false));
        assert!(!is_rom(System::Ps2, &w("Lumines.cso", &cso(b"PSP GAME")), true));
        let config = Config { retroarch: PathBuf::new(), setups: [System::Ps1, System::Ps2, System::Saturn].map(|system| Setup { system, executable: PathBuf::new(), roots: vec![dir.clone()] }).to_vec() };
        let mut jogos: Vec<String> = scan(&config).into_iter().filter(|g| g.rom.starts_with(&dir) && !g.rom.ends_with("Trilha.cue"))
            .map(|g| format!("{:?} {}", g.system, g.rom.file_name().unwrap().to_string_lossy())).collect();
        jogos.sort();
        assert_eq!(jogos, ["Ps1 Crash.cue", "Ps1 Final.pbp", "Ps2 God Hand.cso", "Ps2 Ico.bin", "Saturn Panzer.m3u"]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    fn iso_de_psp(caminho: &Path) {
        let mut iso = vec![0u8; 17 * 2048];
        iso[16 * 2048] = 1;
        iso[16 * 2048 + 1..16 * 2048 + 6].copy_from_slice(b"CD001");
        iso[16 * 2048 + 8..16 * 2048 + 40].copy_from_slice(b"PSP GAME                        ");
        std::fs::write(caminho, iso).unwrap();
    }

    /// O defeito de verdade: o jogo terminava de baixar e sumia, porque o emulador do console
    /// dele não estava instalado (ou porque o app nem conhecia o PSP).
    #[test]
    fn o_jogo_baixado_aparece_mesmo_sem_o_emulador() {
        let raiz = std::env::temp_dir().join(format!("vitrine-some-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&raiz);
        let pasta = |nome: &str, estado: &str| {
            let p = raiz.join(nome);
            std::fs::create_dir_all(&p).unwrap();
            std::fs::write(p.join("vitrine.jogo"), format!("titulo={nome}\nalvo={}\nestado={estado}\n", p.display())).unwrap();
            p
        };
        let psp = pasta("Crash [1]", "classico");
        iso_de_psp(&psp.join("Crash%20-%20Mind%20over%20Mutant.iso"));
        assert_eq!(has_rom(&psp), Some(System::Psp));
        assert_eq!(crate::download::varrer_pasta(&psp).1, "classico", "e não um instalador de PC");
        let x360 = pasta("Budokai [2]", "classico").join("4E4D0856/00007000");
        std::fs::create_dir_all(x360.join("85475918A997C237F3B3.data")).unwrap();
        let mut god = vec![0u8; 0x2000];
        god[..4].copy_from_slice(b"LIVE");
        for (i, c) in "DBZ Budokai HD".encode_utf16().enumerate() { god[0x411 + i * 2..0x413 + i * 2].copy_from_slice(&c.to_be_bytes()); }
        std::fs::write(x360.join("85475918A997C237F3B3"), god).unwrap();
        // Numa pasta de jogo de PC, o que parece ROM continua de fora.
        iso_de_psp(&pasta("Jogo de PC [3]", "jogavel").join("dados.iso"));
        let jogos = scan_em(&Config::default(), vec![raiz.clone()]);
        assert_eq!(jogos.iter().map(|g| g.system).collect::<Vec<_>>(), [System::Xbox360, System::Psp]);
        let na_tela: Vec<String> = installed(jogos.clone()).into_iter().map(|g| g.name).collect();
        assert_eq!(na_tela, ["DBZ Budokai HD", "Crash - Mind over Mutant"]);
        // O alvo não muda com o nome da tela: é a chave do tempo jogado.
        assert_eq!(decode(&target(&jogos[1])).unwrap().name, "Crash%20-%20Mind%20over%20Mutant");
        let _ = std::fs::remove_dir_all(&raiz);
    }

    /// Só lê: o que a busca acha neste PC, com as pastas e os emuladores de verdade.
    #[test]
    #[ignore = "mostra os jogos desta máquina"]
    fn jogos_desta_maquina() {
        for g in installed(scan(&Config::load())) { println!("{} · {}", g.name, g.install_dir.display()); }
    }

    /// `VITRINE_CHD_PSP=<jogo.chd>`: um CHD de PSP de verdade.
    #[test]
    #[ignore = "precisa de um CHD de PSP"]
    fn chd_de_psp_de_verdade() {
        let p = PathBuf::from(std::env::var_os("VITRINE_CHD_PSP").unwrap());
        let t = std::time::Instant::now();
        println!("{:?} {:?}", chd_kind(&p), chd_volume(&p).map(|v| String::from_utf8_lossy(&v).into_owned()));
        println!("{:?}", t.elapsed());
        assert!(is_rom(System::Psp, &p, false));
        assert!(!is_rom(System::Ps2, &p, false) && !is_rom(System::Ps2, &p, true));
        assert_eq!(System::ALL.into_iter().filter(|&s| is_rom(s, &p, false)).collect::<Vec<_>>(), [System::Psp]);
    }

    #[test]
    fn arquivo_de_pc_guardado_como_classico_some_da_lista() {
        let dir = std::env::temp_dir().join(format!("vitrine-intruso-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("data")).unwrap();
        std::fs::write(dir.join("data/setup.int"), vec![1u8; 7451]).unwrap();
        std::fs::write(dir.join("data/README.md"), b"# leia").unwrap();
        assert_eq!(has_rom(&dir), None);
        // O .zip de um programa, com o README.md dentro.
        {
            use std::io::Write;
            let mut z = zip::ZipWriter::new(std::fs::File::create(dir.join("mod.zip")).unwrap());
            z.start_file("README.md", zip::write::SimpleFileOptions::default()).unwrap();
            z.write_all(b"# leia").unwrap();
            z.finish().unwrap();
        }
        assert_eq!(has_rom(&dir), None);
        let jogo = |nome: &str| Game { name: "setup".into(), system: System::Intellivision, rom: dir.join(nome) };
        let mut jogos = vec![jogo("data/setup.int")];
        sem_intrusos(&mut jogos, &Config::default());
        assert!(jogos.is_empty());
        // Na pasta que a pessoa escolheu para o console, fica.
        let mut jogos = vec![jogo("data/setup.int")];
        let config = Config { retroarch: PathBuf::new(), setups: vec![Setup { system: System::Intellivision, executable: PathBuf::new(), roots: vec![dir.clone()] }] };
        sem_intrusos(&mut jogos, &config);
        assert_eq!(jogos.len(), 1);
        let _ = std::fs::remove_dir_all(&dir);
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
    /// Um ISO 9660 mínimo: volume "PLAYSTATION" e um SYSTEM.CNF na raiz.
    fn iso_com_cnf(caminho: &Path, cnf: &str) {
        let mut d = vec![0u8; 2048 * 24];
        d[0x8000] = 1;
        d[0x8001..0x8006].copy_from_slice(b"CD001");
        d[0x8008..0x8013].copy_from_slice(b"PLAYSTATION");
        let raiz = 0x8000 + 156;
        d[raiz] = 34;
        d[raiz + 2..raiz + 6].copy_from_slice(&20u32.to_le_bytes());
        d[raiz + 10..raiz + 14].copy_from_slice(&2048u32.to_le_bytes());
        let r = 20 * 2048;
        let nome = b"SYSTEM.CNF;1";
        d[r] = (33 + nome.len()) as u8 + 1;
        d[r + 2..r + 6].copy_from_slice(&21u32.to_le_bytes());
        d[r + 10..r + 14].copy_from_slice(&(cnf.len() as u32).to_le_bytes());
        d[r + 32] = nome.len() as u8;
        d[r + 33..r + 33 + nome.len()].copy_from_slice(nome);
        d[21 * 2048..21 * 2048 + cnf.len()].copy_from_slice(cnf.as_bytes());
        std::fs::write(caminho, d).unwrap();
    }

    #[test]
    fn iso_de_ps1_vai_para_o_ps1_e_o_de_ps2_para_o_ps2() {
        let dir = std::env::temp_dir().join(format!("vitrine-iso-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let ps1 = dir.join("Crash.iso");
        iso_com_cnf(&ps1, "BOOT = cdrom:\\SCUS_949.00;1\r\nTCB = 4\r\n");
        let ps2 = dir.join("Shadow.iso");
        iso_com_cnf(&ps2, "BOOT2 = cdrom0:\\SCUS_972.06;1\r\nVER = 1.00\r\n");
        assert!(is_rom(System::Ps1, &ps1, false));
        assert!(!is_rom(System::Ps2, &ps1, true), "PS1 nunca no PCSX2, nem em pasta escolhida");
        assert!(is_rom(System::Ps2, &ps2, false));
        assert!(!is_rom(System::Ps1, &ps2, false));
        assert_eq!(has_rom(&dir).is_some(), true);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn update_e_dlc_de_switch_nao_sao_jogos() {
        let p = |s: &str| PathBuf::from(s);
        assert!(is_rom(System::Switch, &p(r"D:\Jogos\Zelda [01007EF00011E000][v0].nsp"), false));
        assert!(!is_rom(System::Switch, &p(r"D:\Jogos\Zelda [01007EF00011E800][v786432].nsp"), false), "update");
        assert!(!is_rom(System::Switch, &p(r"D:\Jogos\Zelda [01007EF00011F001][DLC].nsp"), false), "DLC");
        assert!(!is_rom(System::Switch, &p(r"D:\Jogos\Mario Kart [UPD].nsp"), false));
        assert!(is_rom(System::Switch, &p(r"D:\Jogos\Mario Kart.xci"), false), "sem ID: vale o nome");
        assert!(!is_rom(System::Switch2, &p(r"D:\Switch 2\Ocarina [0400486024DEC800].nup"), false));
        assert!(is_rom(System::Switch2, &p(r"D:\Switch 2\Ocarina [0400486024DEC000][v131072].nup"), false));
    }

    #[test]
    fn rom_em_zip_e_patch_de_ps3_e_discos_do_m3u() {
        let dir = std::env::temp_dir().join(format!("vitrine-emu-bugs-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        // ROM de SNES dentro de um .zip.
        let zip_path = dir.join("Super Mario World (USA).zip");
        {
            use std::io::Write;
            let mut z = zip::ZipWriter::new(std::fs::File::create(&zip_path).unwrap());
            z.start_file("Super Mario World (USA).sfc", zip::write::SimpleFileOptions::default()).unwrap();
            z.write_all(&vec![0u8; 0x8000]).unwrap();
            z.finish().unwrap();
        }
        assert!(is_rom(System::Snes, &zip_path, false));
        assert!(!is_rom(System::GameBoyAdvance, &zip_path, false));
        // Patch de PS3 (CATEGORY GD) não é jogo; o jogo de HDD (HG) é.
        let sfo = |cat: &str| {
            let (chave, valor) = (b"CATEGORY\0", format!("{cat}\0\0"));
            let mut d = Vec::new();
            d.extend_from_slice(b"\0PSF");
            d.extend_from_slice(&0x101u32.to_le_bytes());
            d.extend_from_slice(&(20u32 + 16).to_le_bytes());
            d.extend_from_slice(&(20u32 + 16 + chave.len() as u32).to_le_bytes());
            d.extend_from_slice(&1u32.to_le_bytes());
            d.extend_from_slice(&0u16.to_le_bytes());
            d.extend_from_slice(&0x0204u16.to_le_bytes());
            d.extend_from_slice(&(valor.len() as u32).to_le_bytes());
            d.extend_from_slice(&(valor.len() as u32).to_le_bytes());
            d.extend_from_slice(&0u32.to_le_bytes());
            d.extend_from_slice(chave);
            d.extend_from_slice(valor.as_bytes());
            d
        };
        for (pasta, cat) in [("BLUS30443", "GD"), ("NPUB30001", "HG")] {
            let usr = dir.join("dev_hdd0/game").join(pasta).join("USRDIR");
            std::fs::create_dir_all(&usr).unwrap();
            std::fs::write(usr.join("EBOOT.BIN"), b"x").unwrap();
            std::fs::write(usr.parent().unwrap().join("PARAM.SFO"), sfo(cat)).unwrap();
        }
        assert!(!is_rom(System::Ps3, &dir.join("dev_hdd0/game/BLUS30443/USRDIR/EBOOT.BIN"), true), "patch");
        assert!(is_rom(System::Ps3, &dir.join("dev_hdd0/game/NPUB30001/USRDIR/EBOOT.BIN"), true));
        // Vários discos: só o .m3u aparece.
        let discos = dir.join("FF7");
        std::fs::create_dir_all(&discos).unwrap();
        for n in 1..=3 {
            std::fs::write(discos.join(format!("FF7 (Disc {n}).cue")), format!("FILE \"FF7 (Disc {n}).bin\" BINARY\n")).unwrap();
        }
        std::fs::write(discos.join("FF7.m3u"), "FF7 (Disc 1).cue\nFF7 (Disc 2).cue\nFF7 (Disc 3).cue\n").unwrap();
        let config = Config { retroarch: PathBuf::new(), setups: vec![Setup { system: System::Ps1, executable: PathBuf::new(), roots: vec![discos.clone()] }] };
        let jogos: Vec<String> = scan(&config).into_iter().filter(|g| g.rom.starts_with(&discos)).map(|g| g.name).collect();
        assert_eq!(jogos, ["FF7"], "um cartão para o jogo de três discos");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn switch_2_vai_pela_pasta() {
        let p = |s: &str| PathBuf::from(s);
        for caminho in [
            r"D:\Jogos\Switch 2\Mario Kart World.xci",
            r"D:\Jogos\Switch2\DK Bananza.nsp",
            r"D:\NS2\Jogo.nsp",
            r"D:\Nintendo Switch 2\RPG\Jogo.xci",
            r"D:\roms\nintendo_switch_2\Jogo.nsp",
        ] {
            assert!(is_rom(System::Switch2, &p(caminho), false), "{caminho}");
            assert!(!is_rom(System::Switch, &p(caminho), false), "{caminho}");
        }
        for caminho in [r"D:\Jogos\Switch\Zelda.nsp", r"D:\Switch 2 jogos antigos\x.txt", r"D:\Jogos\Zelda.xci"] {
            assert!(!is_rom(System::Switch2, &p(caminho), false), "{caminho}");
        }
        assert!(is_rom(System::Switch, &p(r"D:\Jogos\Switch\Zelda.nsp"), false));
        // O nome do jogo não conta, só as pastas.
        assert!(is_rom(System::Switch, &p(r"D:\Jogos\Switch2.nsp"), false));
        // Avaliado antes do Switch na varredura.
        let ordem = System::ALL;
        assert!(ordem.iter().position(|&s| s == System::Switch2) < ordem.iter().position(|&s| s == System::Switch));
        assert_eq!(System::Switch2.label(), "Nintendo Switch 2");
        assert_eq!(System::Switch2.emulator(), "Lichii");
        let rom = p(r"D:\Switch 2\Jogo.xci");
        let args: Vec<String> = arguments(System::Switch2, &p(r"C:\Lichii\lichii.exe"), &rom)
            .iter().map(|a| a.to_string_lossy().into_owned()).collect();
        assert_eq!(args, ["-f", "-g", r"D:\Switch 2\Jogo.xci"]);
        // .nup é sempre Switch 2, em qualquer pasta (inclusive a de downloads).
        let nup = p(r"C:\Vitrine\Jogos\Zelda [NUP]\The Legend of Zelda Ocarina of Time [0400486024DEC000][v131072].nup");
        assert!(is_rom(System::Switch2, &nup, false));
        assert!(!is_rom(System::Switch, &nup, false));
        assert_eq!(game_name(&nup), "The Legend of Zelda Ocarina of Time");
        // Numa pasta cadastrada para o Switch 2, o .nsp é dele.
        assert!(is_rom(System::Switch2, &p(r"D:\Jogos\Mario.nsp"), true));
    }

    /// Com o Lichii de verdade da máquina: `VITRINE_LICHII_EXE=... -- --ignored lichii_da_maquina`.
    #[test]
    #[ignore]
    fn lichii_da_maquina() {
        let exe = PathBuf::from(std::env::var_os("VITRINE_LICHII_EXE").expect("VITRINE_LICHII_EXE"));
        assert_eq!(profile(&exe), Some(System::Switch2));
        println!("pastas: {:?}", pastas_do_lichii(&exe));
        let config = Config { retroarch: PathBuf::new(), setups: vec![Setup { system: System::Switch2, executable: exe, roots: Vec::new() }] };
        let jogos = scan(&config);
        for j in &jogos { println!("{:?} | {} | {}", j.system, j.name, j.rom.display()); }
        assert!(jogos.iter().any(|j| j.system == System::Switch2));
    }

    #[test]
    fn le_as_pastas_do_lichii() {
        let base = std::env::temp_dir().join(format!("vitrine-lichii-ini-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let jogos = base.join("Meus jogos");
        std::fs::create_dir_all(&jogos).unwrap();
        std::fs::create_dir_all(base.join("emu/user/config")).unwrap();
        let ini = format!(
            "[UI]\nPaths\\gamedirs\\size=3\nPaths\\gamedirs\\1\\path=SDMC\nPaths\\gamedirs\\1\\deep_scan=false\nPaths\\gamedirs\\2\\path={}\nPaths\\gamedirs\\2\\path\\default=false\nPaths\\gamedirs\\3\\path=C:/nao/existe\nPaths\\romsPath=C:/outra\n",
            jogos.to_string_lossy().replace('\\', "/")
        );
        std::fs::write(base.join("emu/user/config/qt-config.ini"), ini).unwrap();
        let achadas = pastas_do_lichii(&base.join("emu/lichii.exe"));
        assert_eq!(achadas.len(), 1);
        assert_eq!(std::fs::canonicalize(&achadas[0]).unwrap(), std::fs::canonicalize(&jogos).unwrap());
        let _ = std::fs::remove_dir_all(&base);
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
            (System::Switch2, "lichii.exe", "Switch 2/Test & game.nsp"),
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
            let config = Config { retroarch: PathBuf::new(),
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
