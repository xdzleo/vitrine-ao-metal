//! Os jogos instalados pela Epic Games e pela GOG, lidos do disco e do registro, sem as lojas
//! abertas e sem conta nenhuma.
//!
//! EPIC: um arquivo `.item` (JSON) por jogo em `ProgramData`, escrito pelo próprio cliente. O jogo
//! abre pelo endereço que a Epic põe nos atalhos dela: é o cliente que faz o login e a nuvem dele.
//! GOG: uma chave de registro por jogo, com o executável. Ele abre direto, sem o Galaxy.
//!
//! UBISOFT, ROCKSTAR, EA, BATTLE.NET E RIOT: o registro diz o que está instalado e onde, e cada jogo
//! abre pelo pedido que o cliente dele já aceita dos atalhos ("abra este jogo"), sem parar na loja.
//! O login, a licença e a nuvem continuam sendo do cliente. Onde cada um guarda isso e o pedido de
//! cada um: aprendidos com o PlayniteExtensions (MIT, Josef Němec).
//!
//! O jogo comprado na Steam que usa um desses clientes já está na Biblioteca pela Steam, e não entra
//! outra vez por aqui.

use crate::installed::{Game, Store};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

const EPIC: &str = "com.epicgames.launcher://apps/";

fn manifestos() -> PathBuf {
    std::env::var_os("ProgramData").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("C:\\ProgramData")).join("Epic\\EpicGamesLauncher\\Data\\Manifests")
}

const UBISOFT: &str = "uplay://launch/";
const EA: &str = "origin2://game/launch?offerIds=";
/// Os clientes que não têm endereço, só linha de comando: `vitrine-loja:<cliente>/<jogo>`.
const COMANDO: &str = "vitrine-loja:";

/// O jogo é aberto pelo cliente de uma dessas lojas: o processo que nasce não é o do jogo, que é
/// achado pela pasta.
pub fn pelo_cliente(alvo: &str) -> bool {
    [EPIC, UBISOFT, EA, COMANDO].iter().any(|p| alvo.starts_with(p))
}

pub fn da_epic(alvo: &str) -> bool { alvo.starts_with(EPIC) }

/// O nome da loja de um jogo daqui, pelo alvo.
pub fn loja(alvo: &str) -> &'static str {
    match alvo.strip_prefix(COMANDO).and_then(|r| r.split('/').next()) {
        Some("rockstar") => "Rockstar Games",
        Some("battlenet") => "Battle.net",
        Some("riot") => "Riot Games",
        _ if da_epic(alvo) => "Epic Games",
        _ if alvo.starts_with(UBISOFT) => "Ubisoft Connect",
        _ if alvo.starts_with(EA) => "EA app",
        _ => "GOG",
    }
}

/// A chave e o comando do desinstalador deste jogo, no "Adicionar ou remover programas".
pub fn desinstalador(g: &Game) -> Option<(String, String)> {
    let d = desinstalaveis();
    if let Some(id) = g.target.strip_prefix(UBISOFT).and_then(|r| r.split('/').next()) {
        let chave = format!("Uplay Install {id}");
        if let Some(p) = d.iter().find(|p| p.chave.eq_ignore_ascii_case(&chave) && !p.comando.is_empty()) { return Some((p.chave.clone(), p.comando.clone())); }
    }
    na_pasta(&d, &g.install_dir, &g.name)
}

pub fn desinstalador_da_pasta(pasta: &Path) -> Option<(String, String)> { na_pasta(&desinstalaveis(), pasta, "") }

/// As expansões do GOG registram a mesma pasta: vale a que tem o nome do jogo.
fn na_pasta(d: &[Desinstalavel], pasta: &Path, nome: &str) -> Option<(String, String)> {
    let aqui = igual(pasta);
    let dela = || d.iter().filter(|p| !p.comando.is_empty() && !p.pasta.is_empty() && igual(Path::new(&p.pasta)) == aqui);
    dela().find(|p| sem_marcas(&p.nome).eq_ignore_ascii_case(nome)).or_else(|| dela().next()).map(|p| (p.chave.clone(), p.comando.clone()))
}

pub fn tem_desinstalador(chave: &str) -> bool { desinstalaveis().iter().any(|p| p.chave == chave) }

/// O programa e os parâmetros de um alvo `vitrine-loja:`. `None` quando não é um, ou quando o
/// cliente saiu do PC.
pub fn comando(alvo: &str) -> Option<(PathBuf, String)> {
    let (cliente, jogo) = alvo.strip_prefix(COMANDO)?.split_once('/')?;
    // O que entra numa linha de comando: só o que esses códigos usam.
    if jogo.is_empty() || !jogo.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-' | b'.')) { return None; }
    let (exe, parametros) = match cliente {
        "rockstar" => {
            let pasta = pasta(alvo)?;
            (rockstar_exe()?, format!("-launchTitleInFolder \"{}\"", pasta.display().to_string().trim_end_matches('\\')))
        }
        "battlenet" => (battlenet_exe()?, format!("--exec=\"launch {jogo}\"")),
        "riot" => {
            let (produto, linha) = jogo.split_once('.')?;
            (riot_exe()?, format!("--launch-product={produto} --launch-patchline={linha}"))
        }
        _ => return None,
    };
    exe.is_file().then_some((exe, parametros))
}

/// Onde cada jogo dessas lojas está, da última leitura.
static PASTAS: Mutex<Vec<(String, PathBuf)>> = Mutex::new(Vec::new());

/// Os jogos dessas lojas, instalados por inteiro.
pub fn jogos() -> Vec<Game> {
    let mut v = dos_clientes();
    v.extend(gog());
    v
}

fn dos_clientes() -> Vec<Game> {
    let mut v = epic(&manifestos());
    let desinstalar = desinstalaveis();
    let outros = ubisoft(&desinstalar).into_iter().chain(rockstar(&desinstalar)).chain(ea(&desinstalar)).chain(battlenet(&desinstalar)).chain(riot(&desinstalar));
    juntar(&mut v, outros);
    *PASTAS.lock().unwrap_or_else(|e| e.into_inner()) = v.iter().map(|g| (g.target.clone(), g.install_dir.clone())).collect();
    v
}

fn igual(p: &Path) -> String { p.to_string_lossy().replace('/', "\\").trim_end_matches('\\').to_lowercase() }

/// Um jogo da Steam ou da Epic que também usa o cliente da Ubisoft, da EA ou da Rockstar aparece
/// nos dois lugares: fica o da loja em que foi comprado.
fn juntar(v: &mut Vec<Game>, outros: impl Iterator<Item = Game>) {
    let mut pastas: std::collections::HashSet<String> = v.iter().map(|g| igual(&g.install_dir)).collect();
    for g in outros {
        let p = igual(&g.install_dir);
        if p.contains("\\steamapps\\common\\") || !pastas.insert(p) { continue; }
        v.push(g);
    }
}

/// A pasta de um jogo aberto por um desses clientes, pelo alvo dele.
pub fn pasta(alvo: &str) -> Option<PathBuf> {
    if !pelo_cliente(alvo) { return None; }
    let lida = PASTAS.lock().unwrap_or_else(|e| e.into_inner()).iter().find(|(a, _)| a == alvo).map(|(_, p)| p.clone());
    lida.or_else(|| dos_clientes().into_iter().find(|g| g.target == alvo).map(|g| g.install_dir))
}

/// O que o "Adicionar ou remover programas" sabe de um programa.
#[derive(Clone, Debug, Default)]
struct Desinstalavel { chave: String, nome: String, pasta: String, comando: String }

fn desinstalaveis() -> Vec<Desinstalavel> {
    use windows::Win32::System::Registry::{HKEY_CURRENT_USER as HKCU, HKEY_LOCAL_MACHINE as HKLM};
    const DE: [(windows::Win32::System::Registry::HKEY, &str); 3] = [
        (HKLM, "SOFTWARE\\WOW6432Node\\Microsoft\\Windows\\CurrentVersion\\Uninstall"),
        (HKLM, "SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Uninstall"),
        (HKCU, "SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Uninstall"),
    ];
    DE.into_iter().flat_map(|(colmeia, raiz)| crate::instalado_onde::filhas(colmeia, raiz).into_iter().filter_map(move |chave| {
        let c = format!("{raiz}\\{chave}");
        let t = |v: &str| crate::instalado_onde::ler_texto(colmeia, &c, v).map(|s| s.trim().trim_matches('"').to_string()).unwrap_or_default();
        let nome = t("DisplayName");
        if nome.is_empty() { return None; }
        // O comando fica com as aspas dele: é nele que se procura o código do jogo.
        let comando = crate::instalado_onde::ler_texto(colmeia, &c, "UninstallString").unwrap_or_default();
        Some(Desinstalavel { chave, nome, pasta: t("InstallLocation"), comando })
    })).collect()
}

fn sem_marcas(nome: &str) -> String { nome.chars().filter(|c| !matches!(c, '™' | '®' | '©' | '℠')).collect::<String>().trim().to_string() }

fn jogo(nome: &str, alvo: String, pasta: &str) -> Option<Game> {
    let (nome, install_dir) = (sem_marcas(nome), PathBuf::from(pasta.replace('/', "\\")));
    if nome.is_empty() || !install_dir.is_absolute() || install_dir.parent().is_none() || !install_dir.is_dir() { return None; }
    Some(Game { name: nome, app_id: 0, target: alvo, cover_url: String::new(), store: Store::Vitrine, install_dir })
}

fn ubisoft(d: &[Desinstalavel]) -> Vec<Game> {
    use windows::Win32::System::Registry::HKEY_LOCAL_MACHINE as HKLM;
    ["SOFTWARE\\WOW6432Node\\Ubisoft\\Launcher\\Installs", "SOFTWARE\\Ubisoft\\Launcher\\Installs"].into_iter()
        .map(|raiz| crate::instalado_onde::filhas(HKLM, raiz).into_iter().filter_map(|id| {
            let pasta = crate::instalado_onde::ler_texto(HKLM, &format!("{raiz}\\{id}"), "InstallDir")?;
            da_ubisoft(&id, pasta.trim(), d)
        }).collect::<Vec<_>>()).find(|v| !v.is_empty()).unwrap_or_default()
}

fn da_ubisoft(id: &str, pasta: &str, d: &[Desinstalavel]) -> Option<Game> {
    if id.is_empty() || !id.bytes().all(|b| b.is_ascii_digit()) { return None; }
    let chave = format!("Uplay Install {id}");
    let nome = d.iter().find(|p| p.chave.eq_ignore_ascii_case(&chave)).map(|p| p.nome.clone())
        .or_else(|| Path::new(pasta.trim_end_matches(['/', '\\'])).file_name().map(|n| n.to_string_lossy().into_owned()))?;
    jogo(&nome, format!("{UBISOFT}{id}/0"), pasta)
}

/// O que vem depois de `marca` num comando, até o espaço ou a aspa.
fn depois<'a>(comando: &'a str, marca: &str) -> Option<&'a str> {
    let i = comando.find(marca)? + marca.len();
    let resto = &comando[i..];
    let fim = resto.find([' ', '"', '\t']).unwrap_or(resto.len());
    (fim > 0).then(|| &resto[..fim])
}

fn rockstar_exe() -> Option<PathBuf> {
    use windows::Win32::System::Registry::HKEY_LOCAL_MACHINE as HKLM;
    crate::instalado_onde::ler_texto(HKLM, "SOFTWARE\\WOW6432Node\\Rockstar Games\\Launcher", "InstallFolder").map(|p| PathBuf::from(p.trim()).join("Launcher.exe"))
}

fn rockstar(d: &[Desinstalavel]) -> Vec<Game> {
    d.iter().filter_map(|p| {
        let id = depois(&p.comando, "-uninstall=")?;
        // O próprio launcher também se desinstala por aqui.
        if id == "launcher" || !p.comando.to_ascii_lowercase().contains("rockstar games") { return None; }
        jogo(&p.nome, format!("{COMANDO}rockstar/{id}"), &p.pasta)
    }).collect()
}

fn ea(d: &[Desinstalavel]) -> Vec<Game> {
    d.iter().filter(|p| p.comando.to_ascii_lowercase().contains("\\eainstaller\\")).filter_map(|p| {
        let xml = crate::update_store::read_bounded(&Path::new(&p.pasta).join("__Installer\\installerdata.xml"), 4 * 1024 * 1024).ok()?;
        let ids = ofertas(&String::from_utf8_lossy(&xml));
        if ids.is_empty() { return None; }
        jogo(&p.nome, format!("{EA}{}&autoDownload=1", ids.join(",")), &p.pasta)
    }).collect()
}

/// Os códigos de oferta que o instalador da EA deixou na pasta do jogo (`<contentID>`).
fn ofertas(xml: &str) -> Vec<String> {
    let mut v: Vec<String> = Vec::new();
    for parte in xml.split("<contentID>").skip(1) {
        let id = parte.split('<').next().unwrap_or_default().trim();
        if !id.is_empty() && id.len() < 80 && id.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b':' | b'_' | b'-')) && !v.iter().any(|x| x == id) { v.push(id.to_string()); }
        if v.len() == 8 { break; }
    }
    v
}

fn battlenet_exe() -> Option<PathBuf> {
    desinstalaveis().into_iter().find(|p| p.nome == "Battle.net" && !p.pasta.is_empty()).map(|p| Path::new(&p.pasta).join("Battle.net.exe"))
}

/// O código que o desinstalador usa e o que o cliente entende no "abra este jogo". O começo basta
/// (`fenris_beta` é o Diablo IV), e o mais comprido manda. O WoW Classic é outro jogo com o mesmo começo.
const BATTLENET: [(&str, &str); 28] = [
    ("wow", "WoW"), ("diablo3", "D3"), ("s2", "S2"), ("s1", "S1"), ("hs_beta", "WTCG"), ("heroes", "Hero"), ("prometheus", "Pro"),
    ("viper", "VIPR"), ("odin", "ODIN"), ("w3", "W3"), ("lazarus", "LAZR"), ("zeus", "ZEUS"), ("wlby", "WLBY"), ("osi", "OSI"),
    ("rtro", "RTRO"), ("fore", "FORE"), ("anbs", "ANBS"), ("auks", "AUKS"), ("fenris", "Fen"), ("w1r", "W1R"), ("w2r", "W2R"),
    ("gryphon", "GRY"), ("aris", "ARIS"), ("scorpio", "SCOR"), ("arkansas", "ARK"), ("libra", "LBRA"), ("pinta", "PNTA"), ("aqua", "AQUA"),
];

fn battlenet(d: &[Desinstalavel]) -> Vec<Game> {
    let mut vistos = std::collections::HashSet::new();
    d.iter().filter_map(|p| {
        if !p.comando.contains("Battle.net") || p.nome.ends_with("Test") || p.nome.ends_with("Beta") { return None; }
        let uid = depois(&p.comando, "--uid=")?.to_ascii_lowercase();
        let (_, codigo) = BATTLENET.iter().filter(|(i, _)| uid == *i || *i != "wow" && uid.starts_with(i)).max_by_key(|(i, _)| i.len())?;
        if !vistos.insert(*codigo) { return None; }
        jogo(&p.nome, format!("{COMANDO}battlenet/{codigo}"), &p.pasta)
    }).collect()
}

fn riot_exe() -> Option<PathBuf> {
    let base = std::env::var_os("ProgramData").map(PathBuf::from)?;
    let b = crate::update_store::read_bounded(&base.join("Riot Games\\RiotClientInstalls.json"), 64 * 1024).ok()?;
    let v: serde_json::Value = serde_json::from_slice(&b).ok()?;
    ["rc_default", "rc_live"].into_iter().filter_map(|c| v[c].as_str()).map(PathBuf::from).find(|p| p.is_file())
}

fn riot(d: &[Desinstalavel]) -> Vec<Game> {
    d.iter().filter_map(|p| {
        let (produto, linha) = (depois(&p.comando, "--uninstall-product=")?, depois(&p.comando, "--uninstall-patchline=")?);
        jogo(&p.nome, format!("{COMANDO}riot/{produto}.{linha}"), &p.pasta)
    }).collect()
}

fn epic(dir: &Path) -> Vec<Game> {
    std::fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("item")))
        .filter_map(|p| crate::update_store::read_bounded(&p, 4 * 1024 * 1024).ok())
        .filter_map(|b| ler_item(&b)).collect()
}

fn ler_item(json: &[u8]) -> Option<Game> {
    let v: serde_json::Value = serde_json::from_slice(json.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(json)).ok()?;
    let t = |c: &str| v[c].as_str().unwrap_or_default().trim();
    if v["bIsIncompleteInstall"].as_bool() == Some(true) || v["bIsApplication"].as_bool() == Some(false) { return None; }
    // A Unreal Engine e os complementos dela também têm manifesto.
    let categorias: Vec<&str> = v["AppCategories"].as_array().into_iter().flatten().filter_map(|c| c.as_str()).collect();
    if !categorias.is_empty() && !categorias.contains(&"games") { return None; }
    // Um conteúdo extra aponta para o jogo principal.
    let (app, principal) = (t("AppName"), t("MainGameAppName"));
    if !principal.is_empty() && principal != app { return None; }
    let pasta = PathBuf::from(t("InstallLocation"));
    let nome = sem_marcas(t("DisplayName"));
    if nome.is_empty() || !pasta.is_absolute() || !pasta.is_dir() { return None; }
    // Os códigos entram num endereço: só o que a Epic usa neles.
    let limpo = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'));
    let (ns, item) = (t("CatalogNamespace"), t("CatalogItemId"));
    if !limpo(app) { return None; }
    let id = if limpo(ns) && limpo(item) { format!("{ns}%3A{item}%3A{app}") } else { app.to_string() };
    Some(Game { name: nome, app_id: 0, target: format!("{EPIC}{id}?action=launch&silent=true"), cover_url: String::new(), store: Store::Vitrine, install_dir: pasta })
}

fn gog() -> Vec<Game> {
    use windows::Win32::System::Registry::HKEY_LOCAL_MACHINE as HKLM;
    const JOGOS: &str = "SOFTWARE\\WOW6432Node\\GOG.com\\Games";
    crate::instalado_onde::filhas(HKLM, JOGOS).into_iter().filter_map(|id| {
        let chave = format!("{JOGOS}\\{id}");
        let t = |c: &str| crate::instalado_onde::ler_texto(HKLM, &chave, c).map(|s| s.trim().to_string()).unwrap_or_default();
        do_registro(&t("gameName"), &t("exe"), &t("path"), &t("dependsOn"), &t("launchParam"))
    }).collect()
}

fn do_registro(nome: &str, exe: &str, pasta: &str, principal: &str, parametros: &str) -> Option<Game> {
    // Um extra depende do jogo; e um clássico do DOSBox não abre sem os parâmetros dele.
    if nome.is_empty() || !principal.is_empty() || !parametros.is_empty() || !crate::installed::is_playable_local_target(exe) { return None; }
    let install_dir = Some(PathBuf::from(pasta)).filter(|p| p.is_dir()).or_else(|| Path::new(exe).parent().map(Path::to_path_buf))?;
    Some(Game { name: nome.into(), app_id: 0, target: exe.into(), cover_url: String::new(), store: Store::Vitrine, install_dir })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn le_os_manifestos_da_epic() {
        let d = std::env::temp_dir().join(format!("vitrine-epic-{}", std::process::id()));
        let jogo = d.join("Hades");
        std::fs::create_dir_all(&jogo).unwrap();
        let item = |nome: &str, app: &str, principal: &str, categoria: &str, incompleto: bool, local: &Path| serde_json::json!({
            "FormatVersion": 0, "bIsIncompleteInstall": incompleto, "bIsApplication": true, "DisplayName": nome, "InstallLocation": local,
            "AppCategories": ["public", categoria, "applications"], "AppName": app, "MainGameAppName": principal,
            "CatalogNamespace": "min", "CatalogItemId": "fb39bac8278a4126989f0fe12e7353af", "LaunchExecutable": "x64/Hades.exe",
        }).to_string();
        for (n, t) in [
            item("Hades™", "Min", "Min", "games", false, &jogo),
            item("Extra", "MinDlc", "Min", "games", false, &jogo),
            item("Unreal Engine", "UE_5.5", "UE_5.5", "engines", false, &jogo),
            item("Baixando", "Outro", "Outro", "games", true, &jogo),
            item("Apagado", "Sumiu", "Sumiu", "games", false, &d.join("nada")),
            item("Endereço torto", "a&b", "a&b", "games", false, &jogo),
            "estragado".into(),
        ].into_iter().enumerate() { std::fs::write(d.join(format!("{n}.item")), t).unwrap(); }
        let v = epic(&d);
        assert_eq!(v.len(), 1, "{v:?}");
        assert_eq!((v[0].name.as_str(), v[0].target.as_str()), ("Hades", "com.epicgames.launcher://apps/min%3Afb39bac8278a4126989f0fe12e7353af%3AMin?action=launch&silent=true"));
        assert!(pelo_cliente(&v[0].target) && crate::launch::e_endereco(&v[0].target));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn as_lojas_que_so_tem_o_registro() {
        let d = std::env::temp_dir().join(format!("vitrine-lojas-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(d.join("__Installer")).unwrap();
        std::fs::write(d.join("__Installer\\installerdata.xml"), "<x><contentIDs><contentID>Origin.OFR.50.0001</contentID><contentID>Origin.OFR.50.0001</contentID><contentID>16425677_sc</contentID><contentID>a&amp;b</contentID></contentIDs></x>").unwrap();
        let p = d.display().to_string();
        let u = |chave: &str, nome: &str, comando: &str| Desinstalavel { chave: chave.into(), nome: nome.into(), pasta: p.clone(), comando: comando.into() };
        let lista = [
            u("Uplay Install 720", "Assassin's Creed® Unity", "\"C:\\Ubi\\UbisoftConnect.exe\" uplay://uninstall/720"),
            u("Rockstar Games Launcher", "Rockstar Games Launcher", "\"C:\\Program Files\\Rockstar Games\\Launcher\\uninstall.exe\" -enableFullMode -uninstall=launcher"),
            u("{1}", "Red Dead Redemption 2", "\"C:\\Program Files\\Rockstar Games\\Launcher\\Launcher.exe\" -enableFullMode -uninstall=rdr2"),
            u("{2}", "Mass Effect™ Legendary Edition", "\"C:\\Program Files\\Common Files\\EAInstaller\\Mass Effect\\Cleanup.exe\" uninstall_game -autologging"),
            u("Hearthstone", "Hearthstone", "\"C:\\ProgramData\\Battle.net\\Agent\\Blizzard Uninstaller.exe\" --lang=ptBR --uid=hs_beta --displayname=\"Hearthstone\""),
            u("Diablo IV", "Diablo IV", "\"C:\\ProgramData\\Battle.net\\Agent\\Blizzard Uninstaller.exe\" --uid=fenris --displayname=\"Diablo IV\""),
            u("Riot Game valorant.live", "VALORANT", "\"C:\\Riot Games\\Riot Client\\RiotClientServices.exe\" --uninstall-product=valorant --uninstall-patchline=live"),
            u("Outro", "Um programa qualquer", "\"C:\\x\\unins000.exe\""),
        ];
        let g = da_ubisoft("720", &p, &lista).unwrap();
        assert_eq!((g.name.as_str(), g.target.as_str()), ("Assassin's Creed Unity", "uplay://launch/720/0"));
        assert!(da_ubisoft("72 0", &p, &lista).is_none() && da_ubisoft("9", "Z:\\nao\\existe", &lista).is_none());
        let alvos = |v: Vec<Game>| v.into_iter().map(|g| g.target).collect::<Vec<_>>();
        assert_eq!(alvos(rockstar(&lista)), ["vitrine-loja:rockstar/rdr2"], "o launcher não é jogo");
        assert_eq!(alvos(ea(&lista)), ["origin2://game/launch?offerIds=Origin.OFR.50.0001,16425677_sc&autoDownload=1"]);
        assert_eq!(alvos(battlenet(&lista)), ["vitrine-loja:battlenet/WTCG", "vitrine-loja:battlenet/Fen"]);
        assert_eq!(alvos(riot(&lista)), ["vitrine-loja:riot/valorant.live"]);
        // Todos são abertos pelo cliente, e nenhum código estranho entra numa linha de comando.
        for a in ["uplay://launch/720/0", "vitrine-loja:rockstar/rdr2", "origin2://game/launch?offerIds=x"] { assert!(pelo_cliente(a), "{a}"); }
        assert!(!pelo_cliente("C:\\Jogos\\a.exe") && !pelo_cliente("steam://rungameid/1"));
        for a in ["vitrine-loja:battlenet/a\" b", "vitrine-loja:outra/x", "vitrine-loja:riot/semponto", "vitrine-loja:rockstar/", "steam://run/1"] { assert!(comando(a).is_none(), "{a}"); }
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn o_jogo_comprado_na_steam_nao_entra_duas_vezes() {
        let g = |nome: &str, alvo: &str, pasta: &str| Game { name: nome.into(), app_id: 0, target: alvo.into(), cover_url: String::new(), store: Store::Vitrine, install_dir: pasta.into() };
        let mut v = vec![g("Far Cry 6", "com.epicgames.launcher://apps/x", "D:\\Epic\\FarCry6")];
        juntar(&mut v, [
            g("Far Cry 6", "uplay://launch/5266/0", "d:/epic/farcry6/"),
            g("Watch Dogs", "uplay://launch/274/0", "C:\\Steam\\steamapps\\common\\Watch_Dogs"),
            g("Anno 1800", "uplay://launch/4553/0", "C:\\Ubisoft\\games\\Anno 1800"),
        ].into_iter());
        assert_eq!(v.iter().map(|g| g.name.as_str()).collect::<Vec<_>>(), ["Far Cry 6", "Anno 1800"]);
    }

    #[test]
    fn gog_so_o_jogo_que_abre_direto() {
        let exe = std::env::temp_dir().join(format!("vitrine-gog-{}.exe", std::process::id()));
        std::fs::write(&exe, b"x").unwrap();
        let e = exe.display().to_string();
        assert_eq!(do_registro("Jogo", &e, "", "", "").unwrap().target, e);
        assert!(do_registro("Extra", &e, "", "123", "").is_none());
        assert!(do_registro("Antigo", &e, "", "", "-conf dosbox.conf").is_none());
        let _ = std::fs::remove_file(&exe);
    }
}
