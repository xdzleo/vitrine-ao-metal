//! Onde cada emulador guarda o save de um jogo, para a nuvem dos saves (ver `saves_nuvem.rs`).
//!
//! CADA EMULADOR TEM O SEU JEITO, e o save de um jogo nem sempre é só dele:
//! - RetroArch: um arquivo com o nome da ROM (`.srm`, `.rtc`, `.sav`…) e os estados salvos;
//! - DuckStation: um cartão de memória por jogo, com o nome que o banco dele dá ao jogo;
//! - RPCS3 e Xenia: pastas com o código do título;
//! - Ryujinx e Lichii: a pasta do título dentro da do perfil;
//! - PCSX2, e o Dreamcast e o Mega CD do RetroArch: UM CARTÃO PARA TODOS OS JOGOS. Aí o que vai
//!   para a nuvem é o cartão, uma vez só: guardar uma cópia dele por jogo faria o save de um
//!   voltar no tempo ao abrir o outro.
//!
//! O nome no pacote não leva o caminho deste PC: cada arquivo é `lugar/resto`, e o `lugar` é
//! resolvido em cada computador (outro disco, outro usuário, outro perfil do emulador).

use super::nuvem_saves::{Regra, Unidade};
use super::*;
use crate::emulators::System;

/// O jogo do Tungsten é de um emulador?
pub(super) fn e_emulador(alvo: &str) -> bool {
    alvo.starts_with(crate::emulators::PREFIX)
}

/// Um nome que serve de pasta em qualquer nuvem: letras sem acento, números e hífens.
pub(super) fn apelido(nome: &str) -> String {
    use sha2::Digest;
    let s: String = nome.to_lowercase().chars().map(|c| match c {
        'á' | 'à' | 'â' | 'ã' | 'ä' => 'a',
        'é' | 'ê' | 'è' | 'ë' => 'e',
        'í' | 'î' | 'ï' => 'i',
        'ó' | 'ô' | 'õ' | 'ö' => 'o',
        'ú' | 'ü' | 'û' => 'u',
        'ç' => 'c',
        'ñ' => 'n',
        c if c.is_ascii_alphanumeric() => c,
        _ => ' ',
    }).collect();
    let mut s = s.split_whitespace().collect::<Vec<_>>().join("-");
    s.truncate(60);
    // Um nome em japonês ficaria vazio: vale o resumo dele.
    if s.len() < 3 { s = format!("{s}{}", sha2::Sha256::digest(nome.as_bytes())[..5].iter().map(|b| format!("{b:02x}")).collect::<String>()); }
    s
}

/// O nome sem o que vem entre parênteses e colchetes ("(USA)", "[!]"), para comparar.
fn sem_marcas(nome: &str) -> String {
    let (mut s, mut fundo) = (String::new(), 0u32);
    for c in nome.chars() {
        match c {
            '(' | '[' => fundo += 1,
            ')' | ']' => fundo = fundo.saturating_sub(1),
            c if fundo == 0 => s.push(c),
            _ => {}
        }
    }
    normalizar(&s)
}

/// O valor de uma chave num `.ini` simples.
fn ini(texto: &str, secao: &str, chave: &str) -> Option<String> {
    let mut dentro = secao.is_empty();
    for l in texto.lines().map(str::trim) {
        if let Some(s) = l.strip_prefix('[').and_then(|l| l.strip_suffix(']')) { dentro = s.eq_ignore_ascii_case(secao); continue; }
        if !dentro { continue; }
        if let Some((k, v)) = l.split_once('=') {
            if k.trim().eq_ignore_ascii_case(chave) { return Some(v.trim().trim_matches('"').to_string()); }
        }
    }
    None
}

fn ler(p: &Path) -> String {
    std::fs::read(p).map(|b| String::from_utf8_lossy(&b).into_owned()).unwrap_or_default()
}

fn subpastas(dir: &Path) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = std::fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.is_dir()).collect();
    v.sort();
    v
}

/// Os arquivos de uma pasta como `lugar/caminho relativo`.
fn com_lugar(lugar: &str, base: &Path, dentro: &Path) -> Vec<(String, PathBuf)> {
    arquivos_de(dentro).into_iter().filter_map(|f| {
        let rel = f.strip_prefix(base).ok()?.to_string_lossy().replace('\\', "/");
        Some((format!("{lugar}/{rel}"), f))
    }).collect()
}

/// O primeiro nome depois do lugar: `ps3-saves/BLUS30443-1/PARAM.SFO` → `BLUS30443-1`.
fn cabeca(modelo: &str) -> &str {
    modelo.split('/').nth(1).unwrap_or_default()
}

/// O save deste jogo de emulador neste PC. `conhecidos`: os arquivos (`lugar/resto`) que já se
/// sabe que são dele, de uma partida ou de uma versão da nuvem.
pub(super) fn unidade(alvo: &str, conhecidos: &[String]) -> Result<Unidade, String> {
    let game = crate::emulators::decode(alvo)?;
    let config = crate::emulators::Config::load();
    let exe = if game.system.is_retro() { config.retroarch.clone() } else {
        config.setups.iter().find(|s| s.system == game.system).map(|s| s.executable.clone()).unwrap_or_default()
    };
    let dir = exe.parent().filter(|_| exe.is_file()).ok_or_else(|| format!("o {} não está instalado neste PC", game.system.emulator()))?;
    na_pasta(&game, &exe, dir, conhecidos)
}

fn na_pasta(game: &crate::emulators::Game, exe: &Path, dir: &Path, conhecidos: &[String]) -> Result<Unidade, String> {
    let mut u = Unidade {
        chave: format!("{}-{}", sistema(game.system), apelido(&game.name)),
        nome: game.name.clone(),
        origem: game.system.emulator().to_string(),
        regra: Regra::Livre,
        ..Default::default()
    };
    match game.system {
        System::Ps1 => duckstation(&mut u, game, exe, dir, conhecidos),
        System::Ps2 => {
            u.compartilhada("ps2-cartoes", "PlayStation 2 · cartões de memória");
            let dados = dados_do(System::Ps2, exe).unwrap_or_else(|| dir.to_path_buf());
            let texto = ler(&dados.join("inis/PCSX2.ini"));
            let base = dados.join(ini(&texto, "Folders", "MemoryCards").filter(|v| !v.is_empty()).unwrap_or_else(|| "memcards".into()));
            u.arquivos = com_lugar("ps2-cartoes", &base, &base);
            u.bases.push(("ps2-cartoes".into(), base));
        }
        System::Ps3 => rpcs3(&mut u, game, dir, conhecidos),
        System::Xbox360 => xenia(&mut u, game, dir)?,
        System::Switch => ryujinx(&mut u, game, dir, conhecidos)?,
        System::Switch2 => lichii(&mut u, game, dir, conhecidos)?,
        _ => retroarch(&mut u, game, dir),
    }
    Ok(u)
}

fn sistema(s: System) -> String {
    serde_json::to_value(s).ok().and_then(|v| v.as_str().map(str::to_string)).unwrap_or_else(|| "emu".into())
}

/// A pasta de dados do DuckStation e do PCSX2: a mesma regra de onde fica o log deles.
fn dados_do(system: System, exe: &Path) -> Option<PathBuf> {
    let log = crate::emu_config::log_de_conquistas(system, exe)?;
    let p = log.parent()?;
    if system == System::Ps2 { p.parent().map(Path::to_path_buf) } else { Some(p.to_path_buf()) }
}

fn duckstation(u: &mut Unidade, game: &crate::emulators::Game, exe: &Path, dir: &Path, conhecidos: &[String]) {
    let dados = dados_do(System::Ps1, exe).unwrap_or_else(|| dir.to_path_buf());
    let texto = ler(&dados.join("settings.ini"));
    let base = dados.join(ini(&texto, "MemoryCards", "Directory").filter(|v| !v.is_empty()).unwrap_or_else(|| "memcards".into()));
    let cartoes = com_lugar("ps1-cartoes", &base, &base);
    u.bases.push(("ps1-cartoes".into(), base));
    if ini(&texto, "MemoryCards", "Card1Type").is_some_and(|t| t.eq_ignore_ascii_case("Shared")) {
        u.compartilhada("ps1-cartoes", "PlayStation · cartões de memória");
        u.arquivos = cartoes.into_iter().filter(|(m, _)| cabeca(m).starts_with("shared_card")).collect();
        return;
    }
    let rom = game.rom.file_stem().unwrap_or_default().to_string_lossy().to_string();
    let nomes: Vec<String> = [&game.name, &rom].iter().map(|n| sem_marcas(n)).filter(|n| !n.is_empty()).collect();
    u.arquivos = cartoes.into_iter().filter(|(m, _)| {
        let n = cabeca(m);
        let sem_extensao = n.rsplit_once('.').map_or(n, |(a, _)| a);
        // "Crash Bandicoot_1.mcd": o fim é o número do encaixe.
        let titulo = sem_extensao.strip_suffix("_1").or_else(|| sem_extensao.strip_suffix("_2")).unwrap_or(sem_extensao);
        conhecidos.contains(m) || nomes.contains(&sem_marcas(titulo))
    }).collect();
}

fn rpcs3(u: &mut Unidade, game: &crate::emulators::Game, dir: &Path, conhecidos: &[String]) {
    // `…/PS3_GAME/USRDIR/EBOOT.BIN`: o PARAM.SFO fica na pasta de cima.
    let codigo = game.rom.parent().and_then(Path::parent).and_then(|d| crate::classic_art::param_sfo(&d.join("PARAM.SFO"))).map(|(id, _)| id.to_uppercase());
    let home = crate::conquistas_emu::dev_hdd0(dir).join("home");
    // Quase sempre só há o 00000001; com mais de um perfil, o que tem saves.
    let perfil = subpastas(&home).into_iter().max_by_key(|p| subpastas(&p.join("savedata")).len()).unwrap_or_else(|| home.join("00000001"));
    let base = perfil.join("savedata");
    if let Some(c) = &codigo { u.chave = format!("ps3-{}", c.to_lowercase()); }
    for d in subpastas(&base) {
        let n = nome(&d);
        let dele = codigo.as_ref().is_some_and(|c| n.to_uppercase().starts_with(c.as_str())) || conhecidos.iter().any(|m| cabeca(m).eq_ignore_ascii_case(&n));
        if dele { u.arquivos.extend(com_lugar("ps3-saves", &base, &d)); }
    }
    u.bases.push(("ps3-saves".into(), base));
}

fn xenia(u: &mut Unidade, game: &crate::emulators::Game, dir: &Path) -> Result<(), String> {
    let id = crate::classic_art::title_id(&game.rom).map(|id| format!("{id:08X}")).ok_or("não deu para ler o código deste jogo de Xbox 360")?;
    u.chave = format!("xbox360-{}", id.to_lowercase());
    let conteudo = crate::conquistas_emu::raiz_xenia(dir).join("content");
    // Um perfil é uma pasta de 16 algarismos; a de zeros é a dos conteúdos de todos.
    let perfis: Vec<PathBuf> = subpastas(&conteudo).into_iter()
        .filter(|p| { let n = nome(p); n.len() == 16 && n.bytes().all(|b| b.is_ascii_hexdigit()) && n.bytes().any(|b| b != b'0') }).collect();
    let Some(perfil) = perfis.iter().find(|p| p.join(&id).join("00000001").is_dir()).or(perfis.first()) else {
        u.falta = "o Xenia ainda não tem um perfil neste PC: abra um jogo nele uma vez".into();
        return Ok(());
    };
    // 00000001 é o tipo "save"; os cabeçalhos dizem ao Xenia o nome de cada um.
    for parte in ["00000001", "Headers/00000001"] { u.arquivos.extend(com_lugar("xenia-perfil", perfil, &perfil.join(&id).join(parte))); }
    u.bases.push(("xenia-perfil".into(), perfil.clone()));
    Ok(())
}

/// O código de 16 algarismos do jogo de Switch: o do arquivo, o da lista de troféus ou o que uma
/// partida mostrou.
fn titulo_de_switch(game: &crate::emulators::Game, conhecidos: &[String]) -> Option<String> {
    crate::classic_art::switch_title_id(&game.rom).map(|id| format!("{id:016X}"))
        .or_else(|| crate::trofeus_switch::titulo_pelo_nome(std::slice::from_ref(&game.name)))
        .or_else(|| conhecidos.iter().find_map(|m| m.strip_prefix("titulo/")).map(str::to_string))
}
const SEM_TITULO: &str = "não deu para saber o código deste jogo de Switch: jogue uma vez e ele passa a ser reconhecido";

fn ryujinx(u: &mut Unidade, game: &crate::emulators::Game, dir: &Path, conhecidos: &[String]) -> Result<(), String> {
    let titulo = titulo_de_switch(game, conhecidos).ok_or(SEM_TITULO)?;
    u.chave = format!("switch-{}", titulo.to_lowercase());
    /* A PASTA DO SAVE É UM NÚMERO que o Ryujinx dá na primeira vez que o jogo grava, e só ele o
     * registra: criar uma por fora não aparece para o jogo. O tipo (da pessoa ou do console)
     * está no `ExtraData`, e é por ele que a pasta de um PC casa com a do outro. */
    let mut por_tipo: HashMap<u8, usize> = HashMap::new();
    let mut saves: Vec<PathBuf> = crate::trofeus_switch::saves(System::Switch, dir).into_iter().filter(|s| s.titulo == titulo).map(|s| s.pasta).collect();
    saves.sort();
    for pasta in saves {
        let pai = pasta.parent().unwrap_or(&pasta);
        let tipo = ["ExtraData0", "ExtraData1", "ExtraData_"].iter().find_map(|n| std::fs::read(pai.join(n)).ok()?.get(0x20).copied()).unwrap_or(1);
        let n = por_tipo.entry(tipo).or_default();
        let lugar = format!("switch-{tipo}-{n}");
        *n += 1;
        u.arquivos.extend(com_lugar(&lugar, &pasta, &pasta));
        u.bases.push((lugar, pasta));
    }
    if u.bases.is_empty() { u.falta = "abra o jogo uma vez neste PC, para o Ryujinx criar a pasta do save".into(); }
    Ok(())
}

fn lichii(u: &mut Unidade, game: &crate::emulators::Game, dir: &Path, conhecidos: &[String]) -> Result<(), String> {
    let titulo = titulo_de_switch(game, conhecidos).ok_or(SEM_TITULO)?;
    u.chave = format!("switch-{}", titulo.to_lowercase());
    let raiz = dir.join("user/nand/user/save/0000000000000000");
    let pessoas = subpastas(&raiz);
    let Some(pessoa) = pessoas.iter().find(|p| p.join(&titulo).is_dir()).or_else(|| pessoas.iter().find(|p| nome(p).bytes().any(|b| b != b'0'))).or(pessoas.first()) else {
        u.falta = "abra o jogo uma vez neste PC, para o Lichii criar o perfil".into();
        return Ok(());
    };
    // O mesmo lugar do Ryujinx: o save da pessoa tem o mesmo conteúdo nos dois.
    let base = pessoa.join(&titulo);
    u.arquivos = com_lugar("switch-1-0", &base, &base);
    u.bases.push(("switch-1-0".into(), base));
    Ok(())
}

/* ------------------------------------------------------------------ */
/* RetroArch                                                           */
/* ------------------------------------------------------------------ */

/// O que é save quando ele fica na pasta da ROM, ao lado do jogo.
const DE_SAVE: &[&str] = &["srm", "sav", "rtc", "eep", "sra", "fla", "mpk", "brm", "bkr", "bcr", "smpc", "mcr", "nv", "hi", "dsv", "ram", "flash"];

/// Uma pasta do `retroarch.cfg`. `:\saves` é a partir do executável; "default" é a de fábrica; e
/// vazia (ou a opção "na pasta do jogo" ligada) é ao lado da ROM.
fn pasta_retro(cfg: &str, dir: &Path, rom: &Path, chave: &str, no_jogo: &str, fabrica: &str) -> (PathBuf, bool) {
    let ao_lado = || (rom.parent().unwrap_or(dir).to_path_buf(), true);
    if ini(cfg, "", no_jogo).as_deref() == Some("true") { return ao_lado(); }
    match ini(cfg, "", chave).as_deref() {
        None | Some("default") => (dir.join(fabrica), false),
        Some("") => ao_lado(),
        Some(v) => match v.strip_prefix(':') {
            Some(r) => (dir.join(r.trim_start_matches(['\\', '/'])), false),
            None => (PathBuf::from(v), false),
        },
    }
}

fn retroarch(u: &mut Unidade, game: &crate::emulators::Game, dir: &Path) {
    let cfg = ler(&dir.join("retroarch.cfg"));
    let nucleo = crate::retro::info(game.system).map(|r| r.core).unwrap_or_default();
    let nome_do_nucleo = ini(&ler(&dir.join("info").join(format!("{nucleo}_libretro.info"))), "", "corename").unwrap_or_else(|| nucleo.to_string());
    let (saves, saves_no_jogo) = pasta_retro(&cfg, dir, &game.rom, "savefile_directory", "savefiles_in_content_dir", "saves");
    let opcao = |chave: &str| ini(&ler(&dir.join(format!("config/{nome_do_nucleo}/{nome_do_nucleo}.opt"))), "", chave);

    // Os consoles em que o núcleo guarda tudo num cartão só, a não ser que a opção dele diga outra coisa.
    let cartao = match game.system {
        System::Dreamcast if opcao("reicast_per_content_vmus").is_none_or(|v| v == "disabled") =>
            Some(("dreamcast-vmu", "Dreamcast · cartões de memória", "vmu_save_")),
        System::SegaCd if opcao("genesis_plus_gx_system_bram").is_none_or(|v| v == "per bios") =>
            Some(("segacd-memoria", "Sega CD · memória do console", "scd_")),
        _ => None,
    };
    if let Some((chave, nome_dele, prefixo)) = cartao {
        u.compartilhada(chave, nome_dele);
        let sistema = dir.join("system");
        for (lugar, base) in [("retroarch-saves", &saves), ("retroarch-system", &sistema)] {
            u.arquivos.extend(com_lugar(lugar, base, base).into_iter().filter(|(_, f)| {
                let n = nome(f).to_lowercase();
                n.starts_with(prefixo) && (n.ends_with(".bin") || n.ends_with(".brm"))
            }));
            u.bases.push((lugar.into(), base.clone()));
        }
        return;
    }

    /* O PSP TEM UM CARTÃO: cada jogo grava pastas com o código dele em `PSP/SAVEDATA`, e a mesma
     * partida pode ter várias. Vai o cartão inteiro, como no Dreamcast. */
    if game.system == System::Psp {
        u.compartilhada("psp-memoria", "PSP · cartão de memória");
        // O RetroArch pode separar os saves por núcleo: vale a pasta que existe, ou a que ele vai criar.
        let por_nucleo = saves.join(&nome_do_nucleo).join("PSP").join("SAVEDATA");
        let junto = saves.join("PSP").join("SAVEDATA");
        let separa = ini(&cfg, "", "sort_savefiles_enable").as_deref() == Some("true");
        let base = if por_nucleo.is_dir() || (separa && !junto.is_dir()) { por_nucleo } else { junto };
        u.arquivos = com_lugar("psp-saves", &base, &base);
        u.bases.push(("psp-saves".into(), base));
        return;
    }

    let (estados, estados_no_jogo) = pasta_retro(&cfg, dir, &game.rom, "savestate_directory", "savestates_in_content_dir", "states");
    let mut nomes = vec![game.rom.file_stem().unwrap_or_default().to_string_lossy().to_string()];
    nomes.extend(de_dentro_do_zip(&game.rom));
    for (lugar, base, no_jogo, tipo) in [("retroarch-saves", &saves, saves_no_jogo, "savefiles"), ("retroarch-estados", &estados, estados_no_jogo, "savestates")] {
        let estado = lugar == "retroarch-estados";
        // Ao lado da ROM só se olha a própria pasta: a de jogos pode ter milhares de subpastas.
        let candidatos = if no_jogo { std::fs::read_dir(base).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.is_file()).collect() } else { arquivos_de(base) };
        let mut achados: HashMap<String, (SystemTime, PathBuf)> = HashMap::new();
        for f in candidatos {
            let n = nome(&f);
            let Some(resto) = nomes.iter().find_map(|r| n.get(..r.len()).filter(|c| c.eq_ignore_ascii_case(r) && n[r.len()..].starts_with('.')).map(|_| n[r.len()..].to_lowercase())) else { continue };
            let de_estado = resto.contains(".state");
            let ext = resto.rsplit('.').next().unwrap_or_default();
            if estado != de_estado || (no_jogo && !estado && !DE_SAVE.contains(&ext)) { continue; }
            // Duas pastas de núcleo com a mesma ROM: vale o save mais novo.
            let quando = std::fs::metadata(&f).and_then(|m| m.modified()).unwrap_or(UNIX_EPOCH);
            let modelo = format!("{lugar}/{{rom}}{resto}");
            if achados.get(&modelo).is_none_or(|(q, _)| quando > *q) { achados.insert(modelo, (quando, f)); }
        }
        u.arquivos.extend(achados.into_iter().map(|(m, (_, f))| (m, f)));
        // Onde o RetroArch vai procurar o arquivo novo: com as pastas por jogo e por núcleo dele.
        let mut onde = base.clone();
        if !no_jogo {
            if ini(&cfg, "", &format!("sort_{tipo}_by_content_enable")).as_deref() == Some("true") { onde.push(nome(game.rom.parent().unwrap_or(dir))); }
            if ini(&cfg, "", &format!("sort_{tipo}_enable")).as_deref() == Some("true") { onde.push(&nome_do_nucleo); }
        }
        u.bases.push((lugar.into(), onde));
    }
    u.arquivos.sort();
    u.rom = nomes.swap_remove(0);
}

/// O RetroArch pode dar ao save o nome do arquivo de dentro do zip.
fn de_dentro_do_zip(rom: &Path) -> Vec<String> {
    if !rom.extension().is_some_and(|e| e.eq_ignore_ascii_case("zip")) { return Vec::new(); }
    let Some(zip) = std::fs::File::open(rom).ok().and_then(|f| zip::ZipArchive::new(std::io::BufReader::new(f)).ok()) else { return Vec::new() };
    zip.file_names().take(64).filter_map(|n| Path::new(n).file_stem().map(|s| s.to_string_lossy().to_string())).filter(|n| n.len() > 2).collect()
}

/* ------------------------------------------------------------------ */
/* O que a partida mostrou                                             */
/* ------------------------------------------------------------------ */

/// Os saves que o emulador gravou desde `inicio`: num DuckStation ou RPCS3 cujo nome não casa com
/// o do arquivo do jogo, é a partida que diz qual save é dele.
pub(super) fn aprender(alvo: &str, inicio: SystemTime) -> Vec<String> {
    let Ok(game) = crate::emulators::decode(alvo) else { return Vec::new() };
    let Some(exe) = crate::emulators::configured_executable(alvo) else { return Vec::new() };
    exe.parent().map(|dir| aprender_em(&game, &exe, dir, inicio)).unwrap_or_default()
}

fn aprender_em(game: &crate::emulators::Game, exe: &Path, dir: &Path, inicio: SystemTime) -> Vec<String> {
    let novo = |f: &Path| std::fs::metadata(f).and_then(|m| m.modified()).is_ok_and(|t| t >= inicio);
    match game.system {
        System::Ps1 | System::Ps3 => {
            // Todos os saves do emulador, como se fossem conhecidos, e só os que mudaram.
            let Ok(u) = na_pasta(game, exe, dir, &[]) else { return Vec::new() };
            let Some((lugar, base)) = u.bases.first() else { return Vec::new() };
            com_lugar(lugar, base, base).into_iter().filter(|(m, f)| novo(f) && !cabeca(m).starts_with("shared_card")).map(|(m, _)| m).collect()
        }
        System::Switch | System::Switch2 => {
            let mut t: Vec<String> = crate::trofeus_switch::saves(game.system, dir).into_iter()
                .filter(|s| arquivos_de(&s.pasta).iter().any(|f| novo(f))).map(|s| format!("titulo/{}", s.titulo)).collect();
            t.sort();
            t.dedup();
            // Dois títulos mudando juntos: não dá para saber qual é o deste jogo.
            if t.len() == 1 { t } else { Vec::new() }
        }
        _ => Vec::new(),
    }
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;
    use crate::emulators::Game;

    fn escrever(p: &Path, dados: &[u8]) {
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, dados).unwrap();
    }
    fn pasta(n: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("vitrine-saves-emu-{n}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }
    fn modelos(u: &Unidade) -> Vec<&str> {
        let mut v: Vec<&str> = u.arquivos.iter().map(|a| a.0.as_str()).collect();
        v.sort();
        v
    }

    #[test]
    fn retroarch_so_o_que_e_da_rom() {
        let d = pasta("retro");
        let exe = d.join("retroarch.exe");
        let rom = d.join("roms/Zelda (USA).sfc");
        escrever(&rom, b"rom");
        escrever(&d.join("info/snes9x_libretro.info"), b"corename = \"Snes9x\"\n");
        escrever(&d.join("saves/Zelda (USA).srm"), b"1");
        escrever(&d.join("saves/Zelda (USA) Hack.srm"), b"outro jogo");
        escrever(&d.join("states/Zelda (USA).state1"), b"2");
        let g = Game { name: "Zelda (USA)".into(), system: System::Snes, rom: rom.clone() };
        let u = na_pasta(&g, &exe, &d, &[]).unwrap();
        assert_eq!(u.chave, "snes-zelda-usa");
        assert_eq!(modelos(&u), ["retroarch-estados/{rom}.state1", "retroarch-saves/{rom}.srm"]);
        assert_eq!(u.onde("retroarch-saves/{rom}.rtc").unwrap(), d.join("saves").join("Zelda (USA).rtc"));

        // Com as pastas por núcleo ligadas, o save novo vai para onde o RetroArch procura.
        escrever(&d.join("retroarch.cfg"), b"sort_savefiles_enable = \"true\"\nsavefile_directory = \":\\meus\"\n");
        let u = na_pasta(&g, &exe, &d, &[]).unwrap();
        assert_eq!(u.onde("retroarch-saves/{rom}.srm").unwrap(), d.join("meus").join("Snes9x").join("Zelda (USA).srm"));

        // Ao lado da ROM: a ROM e a capa não são save.
        escrever(&d.join("retroarch.cfg"), b"savefiles_in_content_dir = \"true\"\n");
        escrever(&d.join("roms/Zelda (USA).srm"), b"3");
        escrever(&d.join("roms/Zelda (USA).png"), b"capa");
        let u = na_pasta(&g, &exe, &d, &[]).unwrap();
        assert_eq!(modelos(&u), ["retroarch-estados/{rom}.state1", "retroarch-saves/{rom}.srm"]);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn cartao_de_todos_e_um_so() {
        let d = pasta("cartao");
        let exe = d.join("pcsx2-qt.exe");
        escrever(&d.join("portable.ini"), b"");
        escrever(&d.join("memcards/Mcd001.ps2"), b"cartao");
        let g = |n: &str, s| Game { name: n.into(), system: s, rom: d.join(format!("{n}.iso")) };
        let (a, b) = (na_pasta(&g("God of War", System::Ps2), &exe, &d, &[]).unwrap(), na_pasta(&g("Okami", System::Ps2), &exe, &d, &[]).unwrap());
        assert_eq!((a.chave.as_str(), a.chave == b.chave), ("ps2-cartoes", true));
        assert_eq!(modelos(&a), ["ps2-cartoes/Mcd001.ps2"]);

        escrever(&d.join("system/dc/vmu_save_A1.bin"), b"vmu");
        escrever(&d.join("system/dc/dc_boot.bin"), b"bios");
        // O PSP tem um cartão só, com uma pasta por partida; o RetroArch pode pô-lo na pasta do núcleo.
        std::fs::create_dir_all(d.join("saves/PSP/SAVEDATA/ULUS10323DATA00")).unwrap();
        std::fs::write(d.join("saves/PSP/SAVEDATA/ULUS10323DATA00/PARAM.SFO"), b"x").unwrap();
        let u = na_pasta(&g("Crash", System::Psp), &d.join("retroarch.exe"), &d, &[]).unwrap();
        assert_eq!(u.arquivos.iter().map(|(m, _)| m.as_str()).collect::<Vec<_>>(), ["psp-saves/ULUS10323DATA00/PARAM.SFO"]);
        let u = na_pasta(&g("Sonic Adventure", System::Dreamcast), &d.join("retroarch.exe"), &d, &[]).unwrap();
        assert_eq!((u.chave.as_str(), modelos(&u)), ("dreamcast-vmu", vec!["retroarch-system/dc/vmu_save_A1.bin"]), "a BIOS nunca vai para a nuvem");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn duckstation_pelo_nome_e_pelo_que_a_partida_gravou() {
        let d = pasta("duck");
        let exe = d.join("duckstation.exe");
        escrever(&d.join("portable.txt"), b"");
        escrever(&d.join("memcards/Crash Bandicoot (USA)_1.mcd"), b"1");
        escrever(&d.join("memcards/Biohazard_1.mcd"), b"2");
        let g = |n: &str| Game { name: n.into(), system: System::Ps1, rom: d.join(format!("{n}.chd")) };
        assert_eq!(modelos(&na_pasta(&g("Crash Bandicoot (Europe)"), &exe, &d, &[]).unwrap()), ["ps1-cartoes/Crash Bandicoot (USA)_1.mcd"]);
        let re = g("Resident Evil");
        assert!(na_pasta(&re, &exe, &d, &[]).unwrap().arquivos.is_empty(), "nome diferente: ainda não se sabe");
        let antes = SystemTime::now() + Duration::from_secs(30);
        std::fs::File::options().write(true).open(d.join("memcards/Biohazard_1.mcd")).unwrap().set_modified(antes + Duration::from_secs(5)).unwrap();
        let aprendido = aprender_em(&re, &exe, &d, antes);
        assert_eq!(aprendido, ["ps1-cartoes/Biohazard_1.mcd"]);
        assert_eq!(modelos(&na_pasta(&re, &exe, &d, &aprendido).unwrap()), ["ps1-cartoes/Biohazard_1.mcd"]);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn rpcs3_e_ryujinx_pelo_codigo() {
        let d = pasta("codigo");
        escrever(&d.join("dev_hdd0/home/00000001/savedata/BLUS30443-SLOT1/DADOS"), b"1");
        escrever(&d.join("dev_hdd0/home/00000001/savedata/BCES00001/DADOS"), b"2");
        let ps3 = Game { name: "Demon's Souls".into(), system: System::Ps3, rom: d.join("jogo/PS3_GAME/USRDIR/EBOOT.BIN") };
        let u = na_pasta(&ps3, &d.join("rpcs3.exe"), &d, &["ps3-saves/BLUS30443-SLOT1/DADOS".into()]).unwrap();
        assert_eq!(modelos(&u), ["ps3-saves/BLUS30443-SLOT1/DADOS"]);

        let mut extra = vec![0u8; 0x40];
        extra[..8].copy_from_slice(&0x0100000000010000u64.to_le_bytes());
        extra[0x20] = 1;
        let sw = Game { name: "Mario".into(), system: System::Switch, rom: d.join("Mario [0100000000010000].nsp") };
        let vazio = na_pasta(&sw, &d.join("Ryujinx.exe"), &d, &[]);
        std::fs::create_dir_all(d.join("portable")).unwrap();
        assert!(vazio.is_ok());
        assert!(na_pasta(&sw, &d.join("Ryujinx.exe"), &d, &[]).unwrap().falta.contains("Ryujinx"));
        escrever(&d.join("portable/bis/user/save/0000000000000007/ExtraData0"), &extra);
        escrever(&d.join("portable/bis/user/save/0000000000000007/0/save.bin"), b"s");
        let u = na_pasta(&sw, &d.join("Ryujinx.exe"), &d, &[]).unwrap();
        assert_eq!((u.chave.as_str(), modelos(&u)), ("switch-0100000000010000", vec!["switch-1-0/save.bin"]));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn apelido_serve_de_pasta() {
        assert_eq!(apelido("Pokémon: Edição Ouro (Brasil)"), "pokemon-edicao-ouro-brasil");
        assert_eq!(apelido("ゼルダ").len(), 10);
        assert_ne!(apelido("ゼルダ"), apelido("マリオ"));
    }
}
