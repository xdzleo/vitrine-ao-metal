//! Os consoles retrô, pelo RetroArch: um executável e um núcleo por console.
//!
//! A TABELA É O CONTRATO: núcleo (o nome do arquivo no buildbot do libretro),
//! extensões que só aquele console usa, o repositório de capas do
//! libretro-thumbnails (o mesmo banco que o próprio RetroArch consulta) e os
//! arquivos de BIOS que o núcleo exige, na pasta `system` do RetroArch.
//!
//! DISCO NÃO SE RECONHECE PELA EXTENSÃO: `.cue`, `.iso` e `.chd` servem a meia
//! dúzia de consoles. O que decide é a assinatura gravada no próprio disco
//! (`SEGADISCSYSTEM`, `SEGA SEGASATURN`, o volume Opera do 3DO, o cabeçalho do
//! PC Engine CD). CHD é comprimido e não dá para ler sem descomprimir: aí o
//! que decide é o nome da pasta ou do arquivo, e na dúvida fica o PS1.
use crate::emulators::System;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

pub struct Retro {
    pub core: &'static str,
    pub extensions: &'static [&'static str],
    pub thumbnails: &'static str,
    /// Grupos de BIOS: cada grupo precisa de UM dos arquivos dele.
    pub bios: &'static [&'static [&'static str]],
}

pub fn info(system: System) -> Option<Retro> {
    use System::*;
    let r = |core, extensions, thumbnails, bios| Some(Retro { core, extensions, thumbnails, bios });
    match system {
        Atari2600 => r("stella", &["a26"], "Atari_-_2600", &[]),
        Atari7800 => r("prosystem", &["a78"], "Atari_-_7800", &[]),
        Lynx => r("handy", &["lnx"], "Atari_-_Lynx", &[&["lynxboot.img"]]),
        Jaguar => r("virtualjaguar", &["j64", "jag"], "Atari_-_Jaguar", &[]),
        Coleco => r("gearcoleco", &["col"], "Coleco_-_ColecoVision", &[&["colecovision.rom"]]),
        Intellivision => r("freeintv", &["int"], "Mattel_-_Intellivision", &[&["exec.bin"], &["grom.bin"]]),
        Nes => r("mesen", &["nes", "unf", "unif"], "Nintendo_-_Nintendo_Entertainment_System", &[]),
        Fds => r("mesen", &["fds"], "Nintendo_-_Family_Computer_Disk_System", &[&["disksys.rom"]]),
        Snes => r("snes9x", &["sfc", "smc"], "Nintendo_-_Super_Nintendo_Entertainment_System", &[]),
        N64 => r("mupen64plus_next", &["n64", "z64", "v64"], "Nintendo_-_Nintendo_64", &[]),
        VirtualBoy => r("mednafen_vb", &["vb", "vboy"], "Nintendo_-_Virtual_Boy", &[]),
        GameBoy => r("gambatte", &["gb"], "Nintendo_-_Game_Boy", &[]),
        GameBoyColor => r("gambatte", &["gbc"], "Nintendo_-_Game_Boy_Color", &[]),
        GameBoyAdvance => r("mgba", &["gba"], "Nintendo_-_Game_Boy_Advance", &[]),
        Nds => r("melondsds", &["nds"], "Nintendo_-_Nintendo_DS", &[]),
        Sg1000 => r("genesis_plus_gx", &["sg"], "Sega_-_SG-1000", &[]),
        MasterSystem => r("genesis_plus_gx", &["sms"], "Sega_-_Master_System_-_Mark_III", &[]),
        GameGear => r("genesis_plus_gx", &["gg"], "Sega_-_Game_Gear", &[]),
        Genesis => r("genesis_plus_gx", &["md", "gen", "smd"], "Sega_-_Mega_Drive_-_Genesis", &[]),
        Sega32x => r("picodrive", &["32x"], "Sega_-_32X", &[]),
        SegaCd => r("genesis_plus_gx", &[], "Sega_-_Mega-CD_-_Sega_CD", &[&["bios_CD_U.bin", "bios_CD_E.bin", "bios_CD_J.bin"]]),
        Saturn => r("mednafen_saturn", &[], "Sega_-_Saturn", &[&["sega_101.bin", "mpr-17933.bin"]]),
        Dreamcast => r("flycast", &["gdi", "cdi"], "Sega_-_Dreamcast", &[]),
        PcEngine => r("mednafen_pce_fast", &["pce", "sgx"], "NEC_-_PC_Engine_-_TurboGrafx_16", &[]),
        PcEngineCd => r("mednafen_pce_fast", &[], "NEC_-_PC_Engine_CD_-_TurboGrafx-CD", &[&["syscard3.pce"]]),
        NeoGeoPocket => r("mednafen_ngp", &["ngp"], "SNK_-_Neo_Geo_Pocket", &[]),
        NeoGeoPocketColor => r("mednafen_ngp", &["ngc"], "SNK_-_Neo_Geo_Pocket_Color", &[]),
        WonderSwan => r("mednafen_wswan", &["ws"], "Bandai_-_WonderSwan", &[]),
        WonderSwanColor => r("mednafen_wswan", &["wsc"], "Bandai_-_WonderSwan_Color", &[]),
        ThreeDo => r("opera", &[], "The_3DO_Company_-_3DO", &[&["panafz10.bin", "panafz1.bin", "panafz10e-anvil.bin", "goldstar.bin", "sanyotry.bin"]]),
        // Sem extensão própria: `.iso`, `.cso`, `.chd` e `.pbp` são também dos PlayStations (ver `is_rom`).
        Psp => r("ppsspp", &[], "Sony_-_PlayStation_Portable", &[]),
        _ => None,
    }
}

/// Os núcleos distintos, para baixar uma vez cada.
pub fn cores() -> Vec<&'static str> {
    let mut out: Vec<&str> = System::ALL.into_iter().filter_map(info).map(|r| r.core).collect();
    out.sort();
    out.dedup();
    out
}

pub fn core_path(retroarch: &Path, core: &str) -> PathBuf {
    retroarch.parent().unwrap_or(Path::new(".")).join("cores").join(format!("{core}_libretro.dll"))
}

/// O que falta de BIOS para este console, já como frase. Vazio: nada falta.
pub fn missing_bios(system: System, retroarch: &Path) -> String {
    let Some(r) = info(system) else { return String::new() };
    let dir = retroarch.parent().unwrap_or(Path::new(".")).join("system");
    let falta: Vec<String> = r
        .bios
        .iter()
        .filter(|group| !group.iter().any(|f| dir.join(f).is_file()))
        .map(|group| group.join(" ou "))
        .collect();
    if falta.is_empty() {
        String::new()
    } else {
        format!("{}: falta {} em {}", system.label(), falta.join(" e "), dir.display())
    }
}

/* ------------------------------------------------------------------ */
/* Discos                                                             */
/* ------------------------------------------------------------------ */

fn read_head(path: &Path, size: usize) -> Vec<u8> {
    let mut out = Vec::new();
    if let Ok(file) = std::fs::File::open(path) {
        let _ = file.take(size as u64).read_to_end(&mut out);
    }
    out
}

fn find(hay: &[u8], needle: &[u8]) -> bool {
    hay.windows(needle.len()).any(|w| w == needle)
}

/// O texto de uma lista (`.cue`, `.m3u`). O `.cue` antigo é gravado em ANSI, e um acento no
/// nome do jogo fazia a leitura como UTF-8 falhar: o disco perdia o console dele.
fn texto_da_lista(path: &Path) -> Option<String> {
    let bytes = read_head(path, 64 * 1024 + 1);
    if bytes.len() > 64 * 1024 {
        return None;
    }
    Some(match String::from_utf8(bytes) {
        Ok(t) => t.trim_start_matches('\u{feff}').to_string(),
        Err(e) => e.as_bytes().iter().map(|&b| b as char).collect(),
    })
}

/// Os discos de um `.m3u`, na ordem em que ele os lista.
pub fn m3u_files(m3u: &Path) -> Vec<PathBuf> {
    let dir = m3u.parent().unwrap_or(Path::new("."));
    texto_da_lista(m3u)
        .unwrap_or_default()
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        // `.\Disco 1.cue` é o mesmo `Disco 1.cue` da pasta do .m3u.
        .map(|l| dir.join(l.trim_start_matches(".\\").trim_start_matches("./")))
        .take(100)
        .collect()
}

/// Os arquivos de dados de um `.cue` (as faixas `FILE "x.bin" BINARY`).
pub fn cue_files(cue: &Path) -> Vec<PathBuf> {
    let Some(text) = texto_da_lista(cue) else { return Vec::new() };
    let dir = cue.parent().unwrap_or(Path::new("."));
    text.lines()
        .filter_map(|line| {
            let line = line.trim();
            let rest = line.get(..5).filter(|p| p.trim_end().eq_ignore_ascii_case("file")).map(|_| line[5..].trim())?;
            let name = if let Some(r) = rest.strip_prefix('"') { r.split('"').next()? } else { rest.split_whitespace().next()? };
            let name = Path::new(name).file_name()?;
            Some(dir.join(name))
        })
        .take(100)
        .collect()
}

/// O console de um disco pela assinatura gravada nele. `None`: não deu para
/// dizer (CHD, ou um disco sem nenhuma das marcas conhecidas).
pub fn disc_system(path: &Path) -> Option<System> {
    let ext = path.extension()?.to_string_lossy().to_ascii_lowercase();
    let files = match ext.as_str() {
        "cue" => cue_files(path),
        "iso" | "bin" | "img" => vec![path.to_path_buf()],
        _ => return None,
    };
    for (n, file) in files.iter().enumerate() {
        // A primeira faixa decide quase tudo; o PC Engine CD grava a marca na
        // faixa 2 (a 1 é áudio), então as outras também são olhadas.
        let head = read_head(file, 0x10000);
        if head.len() < 0x40 {
            continue;
        }
        if n == 0 {
            // Raw de 2352 começa com 12 bytes de sincronismo; ISO, direto.
            let start = if head.starts_with(&[0, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0]) { 16 } else { 0 };
            let sector = &head[start..(start + 0x100).min(head.len())];
            if sector.starts_with(b"SEGADISCSYSTEM") {
                return Some(System::SegaCd);
            }
            if sector.starts_with(b"SEGA SEGASATURN") {
                return Some(System::Saturn);
            }
            // Volume Opera do 3DO: registro 1, cinco bytes 0x5A, versão 1.
            if sector.starts_with(&[0x01, 0x5a, 0x5a, 0x5a, 0x5a, 0x5a, 0x01]) {
                return Some(System::ThreeDo);
            }
            for at in [0x9320usize, 0x8008] {
                if head.get(at..at + 11) == Some(b"PLAYSTATION".as_slice()) {
                    // Os primeiros jogos de PS2 saíram em CD, com a mesma marca.
                    return Some(crate::emulators::playstation_do_disco(file).unwrap_or(System::Ps1));
                }
            }
        }
        if find(&head, b"PC Engine CD-ROM SYSTEM") {
            return Some(System::PcEngineCd);
        }
    }
    None
}

/// Pista pelo nome do caminho, para CHD: as fontes organizam por console.
pub fn path_hint(path: &Path) -> Option<System> {
    let text = path.to_string_lossy().to_ascii_lowercase();
    let has = |words: &[&str]| words.iter().any(|w| text.contains(w));
    if has(&["sega cd", "mega cd", "mega-cd", "segacd", "megacd"]) {
        Some(System::SegaCd)
    } else if has(&["saturn"]) {
        Some(System::Saturn)
    } else if has(&["pc engine cd", "pc-engine cd", "pce cd", "pce-cd", "turbografx-cd", "turbografx cd", "tg-cd", "tgcd"]) {
        Some(System::PcEngineCd)
    } else if has(&["3do"]) {
        Some(System::ThreeDo)
    } else if has(&["dreamcast"]) {
        Some(System::Dreamcast)
    } else {
        None
    }
}

/// O caminho fala de PlayStation 2: é o que separa o jogo de PS2 em CD, dentro de um CHD.
pub fn hint_ps2(path: &Path) -> bool {
    let text = path.to_string_lossy().to_ascii_lowercase();
    let words: Vec<&str> = text.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).collect();
    words.iter().any(|w| matches!(*w, "ps2" | "playstation2")) || words.windows(2).any(|w| w == ["playstation", "2"])
}

/// O cartucho da Sega em `.bin`: o cabeçalho diz "SEGA" em 0x100, e no 32X, "SEGA 32X".
pub fn sega_bin(path: &Path) -> Option<System> {
    let size = path.metadata().ok()?.len();
    if !(0x200..=16 * 1024 * 1024).contains(&size) {
        return None;
    }
    sega_header(&read_head(path, 0x200))
}

fn sega_header(head: &[u8]) -> Option<System> {
    let name = head.get(0x100..0x110)?;
    if name.starts_with(b"SEGA 32X") {
        Some(System::Sega32x)
    } else if name.starts_with(b"SEGA") || name.starts_with(b" SEGA") {
        Some(System::Genesis)
    } else {
        None
    }
}

/// Quanto do começo de uma ROM `proves` olha.
pub const HEAD: usize = 4096;

/// Só letras: nenhum byte de controle além de tabulação e quebra de linha.
fn is_text(head: &[u8]) -> bool {
    head.iter().all(|&b| b >= 0x20 || matches!(b, b'\t' | b'\n' | b'\r' | 0x0c | 0x1a | 0x1b))
}

/// O arquivo é mesmo um cartucho deste console, e não outra coisa com a mesma extensão?
///
/// A EXTENSÃO SOZINHA NÃO DECIDE na pasta de downloads, que também tem jogo de PC: o
/// `setup.int` do OpenTyrian virava um jogo de Intellivision, e `.vb` (Visual Basic), `.ws`
/// (os scripts do Witcher 3), `.col` e `.gen` são arquivos comuns de jogo. `head` é o começo
/// do arquivo (até `HEAD`), `size` o tamanho e `tail` os últimos 16 bytes, quando se tem.
pub fn proves(system: System, ext: &str, head: &[u8], size: u64, tail: Option<&[u8]>) -> bool {
    use System::*;
    let at = |i: usize, magic: &[u8]| head.get(i..i + magic.len()) == Some(magic);
    let binary = |min: u64| size >= min && !is_text(head);
    // Blocos de 1 KB, com ou sem os 512 bytes que os copiadores punham na frente.
    let blocks = |min: u64| binary(min) && matches!(size % 1024, 0 | 512);
    match system {
        Nes => at(0, b"NES\x1a") || at(0, b"UNIF"),
        Fds => at(0, b"FDS\x1a") || at(0, b"\x01*NINTENDO-HVC*"),
        Snes => binary(0x8000),
        N64 => [[0x80, 0x37, 0x12, 0x40], [0x37, 0x80, 0x40, 0x12], [0x40, 0x12, 0x37, 0x80]].iter().any(|m| at(0, m)),
        VirtualBoy => binary(0x10000) && size.is_power_of_two(),
        GameBoy | GameBoyColor => at(0x104, &[0xce, 0xed, 0x66, 0x66]) || (binary(0x8000) && size % 0x4000 == 0),
        GameBoyAdvance => at(4, &[0x24, 0xff, 0xae, 0x51]) || (head.get(0xb2) == Some(&0x96) && binary(0xc0)),
        Nds => at(0xc0, &[0x24, 0xff, 0xae, 0x51]) || at(0x15c, &[0x56, 0xcf]),
        Atari2600 => binary(2048),
        Atari7800 => at(1, b"ATARI7800") || blocks(0x4000),
        Lynx => at(0, b"LYNX") || blocks(0x8000),
        Jaguar => blocks(0x10000),
        Coleco => at(0, &[0xaa, 0x55]) || at(0, &[0x55, 0xaa]),
        Intellivision => head.first() == Some(&0xa8) || (binary(4096) && size % 1024 == 0),
        Sg1000 | MasterSystem | GameGear | PcEngine => blocks(0x2000),
        // O `.smd` vem embaralhado, com a marca do copiador no lugar do "SEGA".
        Genesis => sega_header(head) == Some(Genesis) || (ext == "smd" && at(8, &[0xaa, 0xbb])),
        Sega32x => sega_header(head).is_some(),
        NeoGeoPocket | NeoGeoPocketColor => head.get(..0x1c).is_some_and(|h| find(h, b"SNK")),
        WonderSwan | WonderSwanColor => binary(0x8000) && tail.map_or(size % 0x8000 == 0, |t| t.first() == Some(&0xea)),
        Dreamcast => match ext {
            // O `.gdi` começa pelo número de faixas; o `.cdi` acaba na versão do DiscJuggler.
            "gdi" => size < 64 * 1024 && String::from_utf8_lossy(head).split_whitespace().next().and_then(|n| n.parse::<u32>().ok()).is_some_and(|n| (1..=99).contains(&n)),
            _ => tail.and_then(|t| t.get(8..12)).is_some_and(|v| matches!(v, [4..=6, 0, 0, 0x80])),
        },
        _ => false,
    }
}

/// `proves` de um arquivo do disco.
pub fn proven(system: System, path: &Path) -> bool {
    let ext = path.extension().unwrap_or_default().to_string_lossy().to_ascii_lowercase();
    let Ok(size) = path.metadata().map(|m| m.len()) else { return false };
    let head = read_head(path, HEAD);
    let tail = (size >= 16)
        .then(|| {
            let mut file = std::fs::File::open(path).ok()?;
            let mut end = [0u8; 16];
            file.seek(SeekFrom::Start(size - 16)).ok()?;
            file.read_exact(&mut end).ok()?;
            Some(end)
        })
        .flatten();
    proves(system, &ext, &head, size, tail.as_ref().map(|t| t.as_slice()))
}

/// O RetroArch na pasta: o executável principal, não o instalador.
pub fn find_retroarch(root: &Path) -> Option<PathBuf> {
    let mut stack = vec![(root.to_path_buf(), 0)];
    while let Some((dir, depth)) = stack.pop() {
        let candidate = dir.join("retroarch.exe");
        if candidate.is_file() {
            return Some(candidate);
        }
        if depth < 3 {
            // Uma subpasta sem permissão (ou sumida no meio) só fica de fora: com `?`
            // aqui, ela encerrava a busca toda e o RetroArch ao lado não era achado.
            for entry in std::fs::read_dir(&dir).into_iter().flatten().flatten() {
                if entry.path().is_dir() {
                    stack.push((entry.path(), depth + 1));
                }
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_retro_system_has_core_and_thumbnails() {
        let retro: Vec<System> = System::ALL.into_iter().filter(|s| info(*s).is_some()).collect();
        assert_eq!(retro.len(), 31);
        for s in retro {
            let r = info(s).unwrap();
            assert!(!r.core.is_empty() && !r.thumbnails.is_empty(), "{s:?}");
        }
        // Nenhuma extensão é de dois consoles: a extensão sozinha decide.
        let mut seen = std::collections::HashSet::new();
        for s in System::ALL {
            for e in info(s).map(|r| r.extensions).unwrap_or(&[]) {
                assert!(seen.insert(*e), "extensão repetida: {e}");
            }
        }
    }

    #[test]
    fn discs_are_told_apart_by_their_signature() {
        let dir = std::env::temp_dir().join(format!("vitrine-retro-disc-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let write = |name: &str, raw: bool, sig: &[u8]| {
            let mut b = vec![0u8; 0x10000];
            let at = if raw {
                b[..12].copy_from_slice(&[0, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0]);
                16
            } else {
                0
            };
            b[at..at + sig.len()].copy_from_slice(sig);
            std::fs::write(dir.join(name), b).unwrap();
            dir.join(name)
        };
        assert_eq!(disc_system(&write("cd.iso", false, b"SEGADISCSYSTEM  ")), Some(System::SegaCd));
        let saturn = write("sat.bin", true, b"SEGA SEGASATURN ");
        std::fs::write(dir.join("Saturn game.cue"), "FILE \"sat.bin\" BINARY\n  TRACK 01 MODE1/2352\n").unwrap();
        assert_eq!(disc_system(&dir.join("Saturn game.cue")), Some(System::Saturn));
        assert_eq!(disc_system(&saturn), Some(System::Saturn));
        assert_eq!(disc_system(&write("3do.iso", false, &[1, 0x5a, 0x5a, 0x5a, 0x5a, 0x5a, 1])), Some(System::ThreeDo));
        let mut pce = vec![0u8; 0x10000];
        pce[0x810..0x810 + 23].copy_from_slice(b"PC Engine CD-ROM SYSTEM");
        std::fs::write(dir.join("t2.bin"), pce).unwrap();
        std::fs::write(dir.join("t1.bin"), vec![0u8; 0x10000]).unwrap();
        std::fs::write(dir.join("PCE.cue"), "FILE \"t1.bin\" BINARY\nFILE \"t2.bin\" BINARY\n").unwrap();
        assert_eq!(disc_system(&dir.join("PCE.cue")), Some(System::PcEngineCd));
        assert_eq!(disc_system(&write("nada.iso", false, b"WIN32")), None);
        assert_eq!(path_hint(Path::new("C:/Jogos/Sega Saturn/Nights.chd")), Some(System::Saturn));
        assert_eq!(path_hint(Path::new("C:/Jogos/Crash.chd")), None);
        let mut md = vec![0u8; 0x400];
        md[0x100..0x104].copy_from_slice(b"SEGA");
        std::fs::write(dir.join("sonic.bin"), md).unwrap();
        assert_eq!(sega_bin(&dir.join("sonic.bin")), Some(System::Genesis));
        assert_eq!(sega_bin(&dir.join("t1.bin")), None);
        let mut x32 = vec![0u8; 0x400];
        x32[0x100..0x108].copy_from_slice(b"SEGA 32X");
        std::fs::write(dir.join("doom.bin"), x32).unwrap();
        assert_eq!(sega_bin(&dir.join("doom.bin")), Some(System::Sega32x));
        // O .cue antigo, em ANSI e com acento, e o `File` escrito de outro jeito.
        std::fs::write(dir.join("Ação.cue"), b"File \"sat.bin\" BINARY\r\nREM Edi\xe7\xe3o\r\n").unwrap();
        assert_eq!(disc_system(&dir.join("Ação.cue")), Some(System::Saturn));
        assert!(hint_ps2(Path::new("D:/Jogos/PS2/Ico.chd")) && hint_ps2(Path::new("D:/PlayStation 2/Ico.chd")));
        assert!(!hint_ps2(Path::new("D:/PlayStation/Tekken 2.chd")));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// Os arquivos de jogo de PC que têm extensão de ROM.
    #[test]
    fn arquivo_de_pc_com_extensao_de_rom_nao_e_rom() {
        use System::*;
        let script = b"function OnSpawned( spawnData : SEntitySpawnData )\n{\n}\n".repeat(80);
        for (s, ext) in [(WonderSwan, "ws"), (VirtualBoy, "vb"), (Intellivision, "int"), (Coleco, "col"), (GameBoy, "gb"), (Snes, "sfc"), (Sg1000, "sg"), (Genesis, "gen"), (Dreamcast, "gdi")] {
            assert!(!proves(s, ext, &script, 65536, Some(&script[..16])), "{ext}");
        }
        // O `setup.int` do OpenTyrian: binário, mas de 7451 bytes.
        let mut dados = vec![0u8; 4096];
        dados[1] = 7;
        assert!(!proves(Intellivision, "int", &dados, 7451, None));
        assert!(proves(Intellivision, "int", &dados, 16384, None));
        assert!(proves(Snes, "sfc", &dados, 524288 + 512, None));
        assert!(!proves(N64, "n64", &dados, 8 << 20, None));
        assert!(proves(N64, "z64", &[0x80, 0x37, 0x12, 0x40, 0], 8 << 20, None));
        assert!(proves(WonderSwan, "ws", &dados, 1 << 20, Some(&[0xea, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0])));
        assert!(proves(Dreamcast, "gdi", b"3\r\n1 0 4 2352 track01.bin 0\r\n", 90, None));
        assert!(proves(Dreamcast, "cdi", &dados, 700 << 20, Some(&[0, 0, 0, 0, 0, 0, 0, 0, 6, 0, 0, 0x80, 0, 0, 0, 0])));
    }

    /// Uma subpasta que não se deixa listar (a busca a abre antes da do RetroArch)
    /// encerrava a busca inteira com `None`.
    #[test]
    fn pasta_sem_permissao_nao_esconde_o_retroarch() {
        let raiz = std::env::temp_dir().join(format!("vitrine-retro-acha-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&raiz);
        std::fs::create_dir_all(raiz.join("a_retro")).unwrap();
        std::fs::create_dir_all(raiz.join("z_trancada")).unwrap();
        std::fs::write(raiz.join("a_retro").join("retroarch.exe"), b"MZ").unwrap();
        let trancada = raiz.join("z_trancada");
        let icacls = |args: &[&str]| std::process::Command::new("icacls").arg(&trancada).args(args).output().unwrap().status.success();
        // Todos (S-1-1-0): negado listar a pasta.
        assert!(icacls(&["/deny", "*S-1-1-0:(RD)"]));
        let trancou = std::fs::read_dir(&trancada).is_err();
        let achado = find_retroarch(&raiz);
        icacls(&["/remove:d", "*S-1-1-0"]);
        let _ = std::fs::remove_dir_all(&raiz);
        // Um processo de administrador pode listar mesmo assim: aí não há o que provar aqui.
        if !trancou { return; }
        assert_eq!(achado, Some(raiz.join("a_retro").join("retroarch.exe")));
    }
}
