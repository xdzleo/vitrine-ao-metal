//! Conquistas fora da Steam e do Xbox, em tempo real: repacks e RetroAchievements.
//!
//! REPACKS: o jogo crackeado roda com um emulador da Steam (CODEX, RUNE,
//! OnlineFix, Goldberg/GSE, RLD!, EMPRESS, SKIDROW, CreamAPI, SmartSteamEmu,
//! Razor1911) que grava as conquistas num arquivo próprio, numa pasta por
//! appid. Os caminhos e os formatos são os do Hydra
//! (`services/achievements/find-achievement-files.ts` e
//! `parse-achievement-formats.ts`). Enquanto há jogo aberto, a Vitrine olha a
//! data desses arquivos a cada 1,5 s; mudou, relê, e o que apareceu de novo
//! vira notificação. O que já estava lá na abertura é a linha de base: nunca
//! se notifica o histórico.
//!
//! O NOME, A DESCRIÇÃO E O ÍCONE vêm da página pública de conquistas da
//! comunidade Steam, que traz embutido o `api_name` (o mesmo que o emulador
//! grava) para qualquer jogo, comprado ou não; em português quando há.
//!
//! RETROACHIEVEMENTS: quem conquista é o próprio RetroArch (rcheevos), com a
//! conta da pessoa. Ele escreve no log `[RCHEEVOS] Game N loaded` e
//! `[RCHEEVOS] Achievement N awarded` (texto do `rc_client.c`) assim que o
//! servidor confirma; a Vitrine lê o log em tempo real e busca título,
//! descrição e emblema no servidor do RetroAchievements com o token da conta.
use crate::achievement_watch::Earned;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc,
};
use std::time::{Duration, SystemTime};

pub(crate) fn http_get(url: &str) -> Option<Vec<u8>> {
    http_get_com(url, &[])
}

/// `http_get` com cabeçalhos a mais (o cookie do idioma da Steam).
fn http_get_com(url: &str, cabecalhos: &[(&str, &str)]) -> Option<Vec<u8>> {
    let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build().ok()?;
    runtime.block_on(async {
        let client = reqwest::Client::builder()
            .user_agent(USER_AGENT)
            .timeout(Duration::from_secs(20))
            .build()
            .ok()?;
        let mut pedido = client.get(url);
        for (nome, valor) in cabecalhos {
            pedido = pedido.header(*nome, *valor);
        }
        let response = pedido.send().await.ok()?.error_for_status().ok()?;
        response.bytes().await.ok().map(|b| b.to_vec())
    })
}

const USER_AGENT: &str = concat!("Vitrine/", env!("CARGO_PKG_VERSION"), " (Windows; rcheevos)");

pub(crate) fn percent(text: &str) -> String {
    let mut out = String::new();
    for b in text.as_bytes() {
        if b.is_ascii_alphanumeric() || b"-._~".contains(b) {
            out.push(*b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

fn dir() -> PathBuf {
    crate::emulators::directory().join("conquistas-dados")
}

/* ------------------------------------------------------------------ */
/* Repacks: onde cada emulador grava                                  */
/* ------------------------------------------------------------------ */

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Format {
    /// `[NOME] Achieved=1` (CODEX, RUNE, SmartSteamEmu).
    Default,
    OnlineFix,
    /// JSON: `{"NOME":{"earned":true}}` ou `[{"name":..,"earned":true}]`.
    Goldberg,
    /// `State=` em hexadecimal little-endian.
    Rld,
    /// `[Achievements] NOME=1@...`.
    Skidrow,
    CreamApi,
    /// Linhas `NOME 1 tempo`.
    Razor,
}

/// No lugar desta parte do caminho vai o appid de novo.
const APPID: &str = "<appid>";

/// (pasta-base, partes do caminho depois do appid, formato).
fn locations() -> Vec<(PathBuf, &'static [&'static str], Format)> {
    let env = |k: &str| std::env::var_os(k).map(PathBuf::from).unwrap_or_default();
    let appdata = env("APPDATA");
    let local = env("LOCALAPPDATA");
    let programdata = std::env::var_os("PROGRAMDATA").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("C:\\ProgramData"));
    let public = std::env::var_os("PUBLIC").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("C:\\Users\\Public")).join("Documents");
    let documents = env("USERPROFILE").join("Documents");
    use Format::*;
    vec![
        (public.join("Steam").join("CODEX"), &["achievements.ini"], Default),
        (appdata.join("Steam").join("CODEX"), &["achievements.ini"], Default),
        (public.join("Steam").join("RUNE"), &["achievements.ini"], Default),
        (public.join("OnlineFix"), &["Stats", "Achievements.ini"], OnlineFix),
        (public.join("OnlineFix"), &["Achievements.ini"], OnlineFix),
        (appdata.join("Goldberg SteamEmu Saves"), &["achievements.json"], Goldberg),
        (appdata.join("GSE Saves"), &["achievements.json"], Goldberg),
        (programdata.join("RLD!"), &["achievements.ini"], Rld),
        (programdata.join("Steam").join("Player"), &["stats", "achievements.ini"], Rld),
        (programdata.join("Steam").join("RLD!"), &["stats", "achievements.ini"], Rld),
        (programdata.join("Steam").join("dodi"), &["stats", "achievements.ini"], Rld),
        (appdata.join("EMPRESS").join("remote"), &["achievements.json"], Goldberg),
        // O EMPRESS que grava na pasta pública: o appid aparece duas vezes no caminho.
        (public.join("EMPRESS"), &["remote", APPID, "achievements.json"], Goldberg),
        (documents.join("SKIDROW"), &["SteamEmu", "UserStats", "achiev.ini"], Skidrow),
        (documents.join("Player"), &["SteamEmu", "UserStats", "achiev.ini"], Skidrow),
        (local.join("SKIDROW"), &["SteamEmu", "UserStats", "achiev.ini"], Skidrow),
        (appdata.join("CreamAPI"), &["stats", "CreamAPI.Achievements.cfg"], CreamApi),
        (appdata.join("SmartSteamEmu"), &["User", "Achievements.ini"], Default),
        (appdata.join(".1911"), &["achievement"], Razor),
    ]
}

/// Todos os arquivos de conquistas que existem agora: (caminho, appid, formato).
fn achievement_files() -> Vec<(PathBuf, u32, Format)> {
    arquivos_em(locations())
}

fn arquivos_em(lugares: Vec<(PathBuf, &'static [&'static str], Format)>) -> Vec<(PathBuf, u32, Format)> {
    let mut out = Vec::new();
    for (base, rest, format) in lugares {
        let Ok(entries) = std::fs::read_dir(&base) else { continue };
        for entry in entries.flatten().take(2000) {
            let Some(appid) = entry.file_name().to_str().and_then(|n| n.parse::<u32>().ok()) else { continue };
            let mut path = entry.path();
            for part in rest {
                if *part == APPID { path.push(entry.file_name()) } else { path.push(part) }
            }
            if path.is_file() {
                out.push((path, appid, format));
            }
        }
    }
    out
}

fn ini(text: &str) -> HashMap<String, HashMap<String, String>> {
    let mut out: HashMap<String, HashMap<String, String>> = HashMap::new();
    let mut section = String::new();
    for line in text.trim_start_matches('\u{feff}').lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') || line.starts_with(';') {
            continue;
        }
        if line.starts_with('[') && line.ends_with(']') {
            section = line[1..line.len() - 1].to_string();
            out.entry(section.clone()).or_default();
            continue;
        }
        if let Some((k, v)) = line.split_once('=') {
            out.entry(section.clone()).or_default().insert(k.trim().to_string(), v.trim().to_string());
        }
    }
    out
}

fn hex_le_u32(text: &str) -> Option<u32> {
    let text = text.trim();
    if text.len() < 8 {
        return None;
    }
    let mut bytes = [0u8; 4];
    for (i, b) in bytes.iter_mut().enumerate() {
        *b = u8::from_str_radix(text.get(i * 2..i * 2 + 2)?, 16).ok()?;
    }
    Some(u32::from_le_bytes(bytes))
}

/// Os nomes (api_name) das conquistas obtidas no arquivo.
fn unlocked(path: &Path, format: Format) -> HashSet<String> {
    ler_obtidas(path, format).unwrap_or_default()
}

/// As conquistas obtidas que o arquivo lista, ou `None` quando ele NÃO PÔDE SER LIDO
/// (trancado pelo jogo que está gravando, grande demais). "Não li" e "li e está vazio"
/// são coisas diferentes para quem vigia: ver `Base::novas`.
fn ler_obtidas(path: &Path, format: Format) -> Option<HashSet<String>> {
    let bytes = std::fs::read(path).ok()?;
    if bytes.len() > 8 * 1024 * 1024 {
        return None;
    }
    let text = String::from_utf8_lossy(&bytes);
    /* O ARQUIVO PEGO NO MEIO DA GRAVAÇÃO (o emulador trunca e escreve): vazio, ou um
     * JSON pela metade. Isso é "não li". Como "li e está vazio", virava a linha de
     * base quando acontecia na abertura do jogo, e a leitura seguinte devolvia TODAS
     * as conquistas antigas como novas: aviso na tela e desbloqueio no Xbox. */
    if text.trim_start_matches('\u{feff}').trim().is_empty() {
        return None;
    }
    if format == Format::Goldberg && serde_json::from_str::<serde_json::Value>(text.trim_start_matches('\u{feff}')).is_err() {
        return None;
    }
    Some(obtidas_do_texto(&text, format))
}

/// A leitura que vale como LINHA DE BASE: duas iguais, com a mesma data, com um
/// intervalo no meio. Um `.ini` lido pela metade é texto válido (só faltam seções), e
/// como linha de base faria as conquistas que faltavam saírem como novas. Fora da
/// linha de base não precisa: o que já foi visto obtido nunca mais é novidade.
fn ler_estavel(path: &Path, format: Format) -> Option<(Option<SystemTime>, HashSet<String>)> {
    let data = |p: &Path| p.metadata().and_then(|m| m.modified()).ok();
    let antes = data(path);
    let primeira = ler_obtidas(path, format)?;
    std::thread::sleep(Duration::from_millis(120));
    let depois = data(path);
    let segunda = ler_obtidas(path, format)?;
    (antes == depois && antes.is_some() && primeira == segunda).then_some((depois, segunda))
}

fn obtidas_do_texto(text: &str, format: Format) -> HashSet<String> {
    let text = text.to_string();
    let truthy = |v: Option<&String>| v.is_some_and(|v| v.eq_ignore_ascii_case("true") || v == "1");
    let mut out = HashSet::new();
    match format {
        Format::Default => {
            for (name, keys) in ini(&text) {
                if name != "Steam" && keys.get("Achieved").is_some_and(|v| v == "1") {
                    out.insert(name);
                }
            }
        }
        Format::OnlineFix | Format::CreamApi => {
            for (name, keys) in ini(&text) {
                if truthy(keys.get("achieved")) || truthy(keys.get("Achieved")) {
                    out.insert(name);
                }
            }
        }
        Format::Rld => {
            for (name, keys) in ini(&text) {
                if name != "Steam" && keys.get("State").and_then(|s| hex_le_u32(s)) == Some(1) {
                    out.insert(name);
                }
            }
        }
        Format::Skidrow => {
            if let Some(keys) = ini(&text).remove("Achievements") {
                for (name, value) in keys {
                    if value.split('@').next() == Some("1") {
                        out.insert(name);
                    }
                }
            }
        }
        Format::Goldberg => {
            let Ok(value) = serde_json::from_str::<serde_json::Value>(text.trim_start_matches('\u{feff}')) else {
                return out;
            };
            let earned = |v: &serde_json::Value| v["earned"].as_bool().unwrap_or(false) || v["earned"].as_i64() == Some(1);
            if let Some(list) = value.as_array() {
                for a in list {
                    if earned(a) {
                        if let Some(n) = a["name"].as_str() {
                            out.insert(n.to_string());
                        }
                    }
                }
            } else if let Some(map) = value.as_object() {
                for (n, a) in map {
                    if earned(a) {
                        out.insert(n.clone());
                    }
                }
            }
        }
        Format::Razor => {
            for line in text.lines() {
                let mut parts = line.split(' ');
                if let (Some(n), Some("1")) = (parts.next(), parts.next()) {
                    out.insert(n.to_string());
                }
            }
        }
    }
    out.retain(|n| !n.trim().is_empty());
    out
}

/* ------------------------------------------------------------------ */
/* Nome, descrição e ícone: a página da comunidade Steam              */
/* ------------------------------------------------------------------ */

#[derive(Clone, Debug, Default, serde::Serialize, serde::Deserialize)]
pub struct Info {
    pub title: String,
    pub description: String,
    pub icon: String,
    #[serde(default)]
    pub hidden: bool,
}

/// Lê um valor de string JSON escapado dentro do HTML (`\"chave\":\"valor\"`).
fn escaped_field(chunk: &str, key: &str) -> Option<String> {
    let start = chunk.find(&format!("\\\"{key}\\\":\\\""))? + key.len() + 7;
    let rest = &chunk[start..];
    /* O VALOR TERMINA NA ASPA PRECEDIDA POR UMA SEQUÊNCIA DE BARRAS COM RESTO 1
     * NA DIVISÃO POR 4: dois níveis de escape (JSON dentro de uma string
     * JavaScript). `\"` fecha; `\\\"` é uma aspa dentro do texto. */
    let bytes = rest.as_bytes();
    let mut end = None;
    for (i, &b) in bytes.iter().enumerate() {
        if b != b'"' {
            continue;
        }
        let run = bytes[..i].iter().rev().take_while(|&&c| c == b'\\').count();
        if run % 4 == 1 {
            end = Some(i - 1);
            break;
        }
    }
    let raw = &rest[..end?];
    // Dois níveis de escape: o do JSON dentro da string JavaScript.
    let once = raw.replace("\\\\", "\u{0}").replace("\\\"", "\"").replace('\u{0}', "\\");
    serde_json::from_str::<String>(&format!("\"{once}\"")).ok().or(Some(once))
}

#[cfg(test)]
pub(crate) fn parse_community_publico(html: &str) -> usize {
    parse_community(1, html).len()
}

/// Um nome de arquivo de ícone que pode ir no fim do endereço do CDN da Steam.
fn icone_valido(nome: &str) -> bool {
    !nome.is_empty() && !nome.contains(['/', '\\', '%']) && !nome.trim_matches('.').is_empty()
}

/// `api_name` → informação, para o jogo inteiro.
fn parse_community(appid: u32, html: &str) -> HashMap<String, Info> {
    let mut out = HashMap::new();
    for chunk in html.split("\\\"api_name\\\":").skip(1) {
        let chunk = format!("\\\"api_name\\\":{chunk}");
        // Corte numa fronteira de letra: a página vem traduzida, com acentos.
        let mut fim = chunk.len().min(4000);
        while !chunk.is_char_boundary(fim) {
            fim -= 1;
        }
        let chunk = &chunk[..fim];
        let Some(api) = escaped_field(chunk, "api_name") else { continue };
        let title = escaped_field(chunk, "name").unwrap_or_default();
        let description = escaped_field(chunk, "description").unwrap_or_default();
        /* O NOME DO ÍCONE NEM SEMPRE É UM HASH: nos jogos mais antigos é um nome escolhido
         * (`SURVIVE_CONTAINER_RIDE.jpg`, no Portal 2), e o filtro que aceitava só letras,
         * números e ponto descartava 43 dos 51 ícones dele. Vale qualquer nome de arquivo;
         * só barra, `%` e "." / ".." ficam de fora, e o resto vai codificado no endereço. */
        let icon = escaped_field(chunk, "icon_achieved")
            .filter(|h| icone_valido(h))
            .map(|h| format!("https://shared.fastly.steamstatic.com/community_assets/images/apps/{appid}/{}", percent(&h)))
            .unwrap_or_default();
        let hidden = chunk
            .find("\\\"hidden\\\":")
            .is_some_and(|i| chunk[i + 11..].starts_with("true"));
        out.entry(api).or_insert(Info { title, description, icon, hidden });
    }
    out
}

/// A página pública de conquistas de um appid, no idioma pedido (`brazilian`, `english`).
///
/// O ENDEREÇO ANTIGO PERDIA O IDIOMA: `/stats/{appid}/achievements/?l=brazilian` passou a
/// redirecionar para `/achievements/{appid}` sem o `l=`, e a página vinha no idioma padrão
/// (inglês, para quem não manda `Accept-Language`): avisos, listas dos repacks e a lista
/// do Goldberg saíam todos em inglês. O idioma vai no endereço novo e no cookie
/// `Steam_Language`, que a Steam respeita em qualquer endereço e que segue num
/// redirecionamento dentro do mesmo site.
fn pagina_de_conquistas(appid: u32, lang: &str) -> Option<String> {
    let lang: String = lang.chars().filter(char::is_ascii_alphanumeric).collect();
    let cookie = format!("Steam_Language={lang}");
    http_get_com(&format!("https://steamcommunity.com/achievements/{appid}?l={lang}"), &[("Cookie", cookie.as_str())])
        .map(|html| String::from_utf8_lossy(&html).into_owned())
}

/// A página respondeu, e o jogo não tem conquistas na Steam (`"groups":[]` nos dados dele).
/// Diferente de uma página de erro, que também não traz nenhuma.
fn pagina_sem_conquistas(appid: u32, html: &str) -> bool {
    html.contains(&format!("\\\"appid\\\":{appid},")) && html.contains("\\\"groups\\\":[]")
}

/// As conquistas de um appid num idioma da Steam, direto da página (sem cache).
pub fn steam_schema_lang(appid: u32, lang: &str) -> HashMap<String, Info> {
    pagina_de_conquistas(appid, lang).map(|html| parse_community(appid, &html)).unwrap_or_default()
}

/// As conquistas de um appid, em português quando há, guardadas no disco por uma semana.
pub fn steam_schema(appid: u32) -> HashMap<String, Info> {
    steam_schema_em(&dir(), appid, |appid| pagina_de_conquistas(appid, "brazilian"))
}

/// `steam_schema` com a pasta e a busca da página à parte (para o teste).
///
/// - `steam-{appid}.pt.json`: o nome novo. Os guardados antes (`steam-{appid}.json`) vieram
///   em inglês e sem os ícones com "_", e não valem como "da semana".
/// - SEM REDE, A LISTA GUARDADA: depois de uma semana a lista era jogada fora na primeira
///   falha da rede, e quem jogava desconectado perdia nomes, descrições e ícones nos avisos
///   e na lista; a guardada (mesmo velha, mesmo a antiga em inglês) vale até a rede voltar.
/// - JOGO SEM CONQUISTAS TAMBÉM FICA GUARDADO, quando a página diz isso com todas as letras:
///   antes cada ficha aberta dele (e cada aviso) buscava a página de novo. Página de erro ou
///   de outro formato não apaga o que havia.
fn steam_schema_em(pasta: &Path, appid: u32, buscar: impl FnOnce(u32) -> Option<String>) -> HashMap<String, Info> {
    let file = pasta.join(format!("steam-{appid}.pt.json"));
    let antigo = pasta.join(format!("steam-{appid}.json"));
    let ler = |f: &Path| -> Option<HashMap<String, Info>> { serde_json::from_slice(&std::fs::read(f).ok()?).ok() };
    let fresh = file
        .metadata()
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| SystemTime::now().duration_since(t).ok())
        .is_some_and(|age| age < Duration::from_secs(7 * 24 * 3600));
    if fresh {
        if let Some(map) = ler(&file) {
            return map;
        }
    }
    let guardada = || ler(&file).or_else(|| ler(&antigo)).unwrap_or_default();
    let Some(html) = buscar(appid) else { return guardada() };
    let map = parse_community(appid, &html);
    if map.is_empty() && !pagina_sem_conquistas(appid, &html) {
        return guardada();
    }
    let _ = std::fs::create_dir_all(pasta);
    if std::fs::write(&file, serde_json::to_vec(&map).unwrap_or_default()).is_ok() {
        let _ = std::fs::remove_file(&antigo);
    }
    map
}

/// A conquista pelo nome interno, sem ligar para maiúsculas: a Steam não as distingue
/// (`ach_win` e `ACH_WIN` são a mesma), e o emulador grava como o jogo pediu. Com outra caixa
/// ela saía com o nome interno na tela, aparecia trancada na lista e não achava o par no Xbox.
pub(crate) fn info_de<'a>(esquema: &'a HashMap<String, Info>, api: &str) -> Option<&'a Info> {
    esquema.get(api).or_else(|| esquema.iter().find(|(nome, _)| nome.eq_ignore_ascii_case(api)).map(|(_, i)| i))
}

/// "ACH_FIRST_ARREST" → "First arrest", quando a Steam não diz o nome.
fn pretty(api: &str) -> String {
    let words: Vec<String> = api
        .trim_start_matches("ACHIEVEMENT_")
        .trim_start_matches("ACH_")
        .split(['_', '-'])
        .filter(|w| !w.is_empty())
        .map(|w| w.to_lowercase())
        .collect();
    let mut text = words.join(" ");
    if let Some(first) = text.get(..1) {
        text = first.to_uppercase() + &text[1..];
    }
    text
}

/* ------------------------------------------------------------------ */
/* Goldberg sem lista de conquistas                                   */
/* ------------------------------------------------------------------ */

/* O GOLDBERG SÓ CONQUISTA O QUE ESTÁ NA LISTA: `SetAchievement` casa o nome
 * pedido pelo jogo com `steam_settings/achievements.json`; sem o arquivo, nada
 * desbloqueia, e muitos repacks vêm sem ele. Antes de abrir o jogo, a Vitrine
 * escreve a lista com os nomes da Steam. Regras do Hydra-xbox-steam
 * (`emu-schema/goldberg-*`):
 * - só quando a DLL da Steam ao lado do jogo é mesmo o Goldberg (as marcas
 *   "GSE Saves"/"Goldberg SteamEmu Saves"/"GseSavePath" dentro dela);
 * - nunca por cima de uma lista que já existe;
 * - `hidden` é TEXTO ("0"/"1"): o emulador lê como string e um booleano
 *   derrubaria o processo do jogo;
 * - ícone vazio: lá é caminho relativo, não URL, e só o overlay do emulador o usa. */

const GOLDBERG_MARKERS: [&[u8]; 3] = [b"GSE Saves", b"Goldberg SteamEmu Saves", b"GseSavePath"];

fn is_goldberg(dll: &Path) -> bool {
    use std::io::Read;
    let Ok(mut file) = std::fs::File::open(dll) else { return false };
    let mut buffer = vec![0u8; 1024 * 1024 + 32];
    let mut carried = 0usize;
    let mut total = 0usize;
    while total < 128 * 1024 * 1024 {
        let Ok(n) = file.read(&mut buffer[carried..carried + 1024 * 1024]) else { return false };
        if n == 0 {
            return false;
        }
        let filled = carried + n;
        if GOLDBERG_MARKERS.iter().any(|m| buffer[..filled].windows(m.len()).any(|w| w == *m)) {
            return true;
        }
        let tail = filled.min(32);
        buffer.copy_within(filled - tail..filled, 0);
        carried = tail;
        total += n;
    }
    false
}

/// A pasta da DLL da Steam do jogo: a do executável, a mais rasa abaixo dela, ou a pasta
/// de cima (o executável em `bin\`), sem descer nas vizinhas.
///
/// NUNCA NAS PASTAS VIZINHAS: com o executável na raiz do jogo (`C:\Jogos\Foo\Foo.exe`, o
/// lançador do Unreal), a pasta de cima é a de todos os jogos. A busca descia nelas e
/// pegava a DLL de OUTRO jogo: a lista de conquistas errada no menu rápido e a lista do
/// Goldberg escrita na pasta do outro.
fn steam_api_dir(exe: &Path) -> Option<PathBuf> {
    let has_dll = |dir: &Path| -> Option<PathBuf> {
        std::fs::read_dir(dir).ok()?.flatten().map(|e| e.path()).find(|p| {
            p.file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|n| n.eq_ignore_ascii_case("steam_api64.dll") || n.eq_ignore_ascii_case("steam_api.dll"))
        })
    };
    let dir = exe.parent()?;
    // Em largura, a mais rasa primeiro. Unreal: `Foo.exe` na raiz e a DLL em `Foo\Binaries\Win64`.
    let mut fila = std::collections::VecDeque::from([(dir.to_path_buf(), 0)]);
    while let Some((d, depth)) = fila.pop_front() {
        if let Some(dll) = has_dll(&d) {
            return Some(dll);
        }
        if depth < 4 {
            // Uma pasta sem acesso não encerra a busca; atalho de pasta não é seguido.
            let Ok(entradas) = std::fs::read_dir(&d) else { continue };
            // O limite é de PASTAS: com 200 arquivos soltos na frente, nenhuma era olhada.
            for e in entradas.flatten().filter(|e| e.file_type().is_ok_and(|t| t.is_dir())).take(200) {
                fila.push_back((e.path(), depth + 1));
            }
        }
    }
    dir.parent().and_then(has_dll)
}

fn read_appid(file: &Path) -> Option<u32> {
    let text = std::fs::read_to_string(file).ok()?;
    let digits: String = text.trim_start_matches('\u{feff}').chars().skip_while(|c| !c.is_ascii_digit()).take_while(|c| c.is_ascii_digit()).collect();
    digits.parse().ok().filter(|&n| n > 0)
}

/// Spacewar, o appid emprestado do OnlineFix e de muito crack: nunca é o do jogo.
const SPACEWAR: u32 = 480;

/// O appid do emulador da Steam desta pasta (a da DLL): o `steam_appid.txt`, ou o `.ini` do
/// emulador. SÓ O TXT ERA OLHADO: CODEX, RUNE, OnlineFix e CreamAPI dizem o jogo num `.ini`, e
/// o menu respondia "o emulador da Steam deste jogo não diz qual jogo ele é".
fn appid_ao_lado(dir: &Path) -> Option<u32> {
    [dir.join("steam_settings").join("steam_appid.txt"), dir.join("steam_appid.txt")]
        .iter()
        .find_map(|p| read_appid(p).filter(|n| *n != SPACEWAR))
        .or_else(|| crate::saves::appid_da_pasta(dir))
        .filter(|n| *n != SPACEWAR)
}

/// A lista no formato que o Goldberg lê.
fn goldberg_schema_json(schema: &HashMap<String, Info>) -> String {
    let mut names: Vec<&String> = schema.keys().collect();
    names.sort();
    let list: Vec<serde_json::Value> = names
        .into_iter()
        .map(|name| {
            let i = &schema[name];
            serde_json::json!({
                "name": name,
                "displayName": i.title,
                "description": i.description,
                "hidden": if i.hidden { "1" } else { "0" },
                "icon": "",
                "icongray": "",
            })
        })
        .collect();
    serde_json::to_string_pretty(&list).unwrap_or_else(|_| "[]".into())
}

/// Antes de abrir um jogo do PC: se é um repack com Goldberg sem a lista de
/// conquistas, escreve a lista. Devolve o caminho escrito, quando escreveu.
pub fn prepare_goldberg(exe: &Path) -> Option<PathBuf> {
    let dll = steam_api_dir(exe)?;
    let dir = dll.parent()?.to_path_buf();
    let settings = dir.join("steam_settings");
    let target = settings.join("achievements.json");
    if target.metadata().is_ok_and(|m| m.len() > 2) {
        return None;
    }
    /* GSE COM A DLL COMPRIMIDA: as marcas não aparecem nos bytes (visto no crack do
     * Phantom Blade Zero), mas os `configs.*.ini` do gbe_fork em `steam_settings`
     * dizem quem é. Sem a lista, o emulador ignora todo desbloqueio do jogo. */
    let gse_pelos_ini = ["configs.main.ini", "configs.user.ini", "configs.app.ini"].iter().any(|n| settings.join(n).is_file());
    if !gse_pelos_ini && !is_goldberg(&dll) {
        return None;
    }
    let appid = appid_ao_lado(&dir)?;
    let schema = steam_schema(appid);
    if schema.is_empty() {
        return None;
    }
    std::fs::create_dir_all(&settings).ok()?;
    if target.is_file() {
        let _ = std::fs::copy(&target, settings.join("achievements.json.vitrine-backup"));
    }
    std::fs::write(&target, goldberg_schema_json(&schema)).ok()?;
    Some(target)
}

/// Uma conquista de um repack, para a lista do menu rápido.
#[derive(Clone, Debug, Default)]
pub struct Linha {
    pub titulo: String,
    pub descricao: String,
    pub icone: String,
    pub secreta: bool,
    pub obtida: bool,
}

/// As conquistas deste jogo funcionam agora? `Err` traz o motivo, para o menu rápido
/// dizer em vez de abrir uma página vazia. Lê arquivos (a DLL inteira, no pior caso):
/// rodar fora do laço da tela.
pub fn conquistas_funcionam(alvo: &str, nome: &str, steam_id: u32, xbox: bool) -> Result<(), String> {
    if steam_id != 0 || xbox {
        return Ok(());
    }
    if alvo.starts_with(crate::emulators::PREFIX) {
        let system = crate::emulators::system_of(alvo).ok_or("o emulador deste jogo não está configurado")?;
        return match crate::conquistas_retro::fonte(system.label()) {
            "" => Err(format!("ninguém fez conquistas para {}", system.label())),
            "RetroAchievements" if ra_session().is_none() => Err("entre no RetroAchievements em Configurações > Emuladores".into()),
            "TrophyNX" if crate::trofeus_switch::titulo_pelo_nome(&[nome.to_string()]).is_none() => {
                Err("o TrophyNX ainda não tem uma lista para este jogo".into())
            }
            _ => Ok(()),
        };
    }
    if crate::conquistas_gta6::arquivo_de(alvo).is_some() {
        return Ok(());
    }
    let exe = Path::new(alvo);
    let Some(dll) = steam_api_dir(exe) else { return Err("este jogo não tem emulador da Steam".into()) };
    let dir = dll.parent().unwrap_or(Path::new("."));
    let settings = dir.join("steam_settings");
    if appid_ao_lado(dir).is_none() {
        return Err("o emulador da Steam deste jogo não diz qual jogo ele é".into());
    }
    let gse = ["configs.main.ini", "configs.user.ini", "configs.app.ini"].iter().any(|n| settings.join(n).is_file()) || is_goldberg(&dll);
    let lista = settings.join("achievements.json").metadata().is_ok_and(|m| m.len() > 2);
    if gse && !lista {
        return Err("falta a lista do emulador; abra o jogo pelo Matrix".into());
    }
    Ok(())
}

/// A lista do jogo aberto que não é da Steam nem do Xbox, para o menu rápido. `Err` diz por
/// que não há uma. Lê o disco e a rede: fora do laço da tela.
pub fn lista_do_aberto(alvo: &str, nome: &str, tempo: crate::trofeus_switch::Tempo) -> Result<Vec<crate::layout::AchievementRow>, String> {
    use crate::conquistas_retro::Estado;
    if let Some(system) = crate::emulators::system_of(alvo) {
        let r = crate::conquistas_retro::buscar(&crate::emulators::directory(), String::new(), system.label(), &[nome.to_string()], tempo);
        return match r.estado {
            Estado::Pronto => Ok(r.linhas),
            Estado::SemConquistas => Err("Não achei a lista de conquistas deste jogo.".into()),
            _ => Err("Não foi possível ler as conquistas agora.".into()),
        };
    }
    if let Some(arquivo) = crate::conquistas_gta6::arquivo_de(alvo) {
        return Ok(crate::conquistas_gta6::linhas(&arquivo));
    }
    let (_, linhas) = lista_do_repack(Path::new(alvo))
        .ok_or("Não achei o emulador da Steam deste jogo, então não sei quais conquistas ele tem.")?;
    if linhas.is_empty() {
        return Err("A Steam não lista conquistas para este jogo (ou está sem conexão).".into());
    }
    Ok(linhas
        .into_iter()
        .map(|l| crate::layout::AchievementRow {
            name: l.titulo,
            description: l.descricao,
            unlocked: l.obtida,
            secret: l.secreta,
            icon_url: l.icone,
            icon: -1,
            ..Default::default()
        })
        .collect())
}

/// O appid de um repack: o que o emulador ao lado da DLL da Steam diz.
pub fn appid_do_repack(exe: &Path) -> Option<u32> {
    appid_ao_lado(steam_api_dir(exe)?.parent()?)
}

/// A lista inteira de conquistas de um repack (a da Steam) com as já obtidas
/// marcadas (as que algum emulador gravou para esse appid). Obtidas primeiro, as
/// secretas por último. Lê a rede só na primeira vez da semana (`steam_schema`).
pub fn lista_do_repack(exe: &Path) -> Option<(u32, Vec<Linha>)> {
    let appid = appid_do_repack(exe)?;
    let mut obtidas = HashSet::new();
    for (path, id, format) in achievement_files() {
        if id == appid {
            obtidas.extend(unlocked(&path, format));
        }
    }
    Some((appid, juntar(&steam_schema(appid), &obtidas)))
}

/// Quando cada conquista foi obtida (segundos desde 1970), nos formatos que guardam a hora.
/// Só serve junto de `obtidas_do_texto`: uma hora sozinha não diz que a conquista saiu.
fn horas_do_texto(text: &str, format: Format) -> HashMap<String, u64> {
    let mut out = HashMap::new();
    let mut por = |nome: &str, hora: Option<u64>| {
        // Antes de 2003 não havia Steam: é zero, ou lixo.
        if let Some(h) = hora.filter(|h| (1_041_379_200..4_102_444_800).contains(h)) { out.insert(nome.to_string(), h); }
    };
    match format {
        Format::Goldberg => {
            let v: serde_json::Value = serde_json::from_str(text.trim_start_matches('\u{feff}')).unwrap_or_default();
            for a in v.as_array().into_iter().flatten() { por(a["name"].as_str().unwrap_or(""), a["earned_time"].as_u64()); }
            for (n, a) in v.as_object().into_iter().flatten() { por(n, a["earned_time"].as_u64()); }
        }
        Format::Default | Format::OnlineFix => {
            for (nome, chaves) in ini(text) {
                let hora = ["UnlockTime", "Time", "timestamp", "unlock_time"].iter().find_map(|k| chaves.get(*k)).and_then(|v| v.trim().parse().ok());
                por(&nome, hora);
            }
        }
        Format::Razor => for l in text.lines() {
            let p: Vec<&str> = l.split(' ').collect();
            if let [nome, "1", hora, ..] = p[..] { por(nome, hora.trim().parse().ok()); }
        },
        _ => {}
    }
    out
}

/// Uma conquista de um repack com o nome interno e a hora: (nome interno, ficha dela, obtida).
/// Obtida `Some(0)`: saiu, e não se sabe quando.
pub type ComHora = (String, Info, Option<u64>);

/// A lista da Steam deste repack com as obtidas e a hora de cada uma, na ordem dos nomes
/// internos (sempre a mesma, para quem compara com a leitura anterior).
pub fn repack_com_hora(exe: &Path) -> Option<(u32, Vec<ComHora>)> {
    let appid = appid_do_repack(exe)?;
    let mut obtidas: HashMap<String, u64> = HashMap::new();
    for (path, id, format) in achievement_files() {
        if id != appid { continue; }
        let nomes = unlocked(&path, format);
        let horas = if nomes.is_empty() { HashMap::new() } else { std::fs::read(&path).map(|b| horas_do_texto(&String::from_utf8_lossy(&b), format)).unwrap_or_default() };
        for n in nomes {
            let hora = horas.get(&n).copied().unwrap_or(0);
            let guardada = obtidas.entry(n.to_ascii_lowercase()).or_insert(hora);
            // Dois emuladores com a mesma conquista: a primeira vez que se sabe.
            if *guardada == 0 || (hora != 0 && hora < *guardada) { *guardada = hora; }
        }
    }
    let mut lista: Vec<ComHora> = steam_schema(appid).into_iter().map(|(api, mut i)| {
        if i.title.is_empty() { i.title = pretty(&api); }
        let quando = obtidas.get(&api.to_ascii_lowercase()).copied();
        (api, i, quando)
    }).collect();
    lista.sort_by(|a, b| a.0.cmp(&b.0));
    Some((appid, lista))
}

/// A lista da Steam com as obtidas marcadas (ver `lista_do_repack`).
fn juntar(esquema: &HashMap<String, Info>, obtidas: &HashSet<String>) -> Vec<Linha> {
    let mut linhas: Vec<Linha> = esquema
        .iter()
        .map(|(api, i)| Linha {
            titulo: if i.title.is_empty() { pretty(api) } else { i.title.clone() },
            descricao: i.description.clone(),
            icone: i.icon.clone(),
            secreta: i.hidden,
            obtida: obtidas.iter().any(|o| o.eq_ignore_ascii_case(api)),
        })
        .collect();
    // Obtida que a Steam não lista (esquema sem rede): entra pelo nome interno.
    for api in obtidas.iter().filter(|a| info_de(esquema, a).is_none()) {
        linhas.push(Linha { titulo: pretty(api), obtida: true, ..Default::default() });
    }
    linhas.sort_by(|a, b| b.obtida.cmp(&a.obtida).then(a.secreta.cmp(&b.secreta)).then_with(|| a.titulo.to_lowercase().cmp(&b.titulo.to_lowercase())));
    linhas
}

/* ------------------------------------------------------------------ */
/* O observador dos repacks                                           */
/* ------------------------------------------------------------------ */

/// O que se sabe de um arquivo de conquistas enquanto o jogo roda.
#[derive(Default)]
struct Base {
    stamp: Option<SystemTime>,
    /// Tudo o que já foi visto como obtido. SÓ CRESCE: ver `novas`.
    obtidas: HashSet<String>,
    /// A linha de base foi lida de verdade. Um arquivo que existia e não pôde ser lido
    /// na abertura ainda não tem linha de base.
    lida: bool,
}

impl Base {
    /// As conquistas que apareceram agora. `lido`: o que o arquivo lista, ou `None` se
    /// não deu para ler.
    ///
    /// TRÊS JEITOS DE UMA CONQUISTA VELHA VIRAR "NOVA", e os três acabavam em aviso na
    /// tela e em DESBLOQUEIO NO XBOX, que não tem desfazer:
    /// - o arquivo estava trancado quando o jogo abriu: a linha de base ficava vazia, e
    ///   na primeira conquista de verdade TODAS as antigas saíam como novas;
    /// - o arquivo lido no meio da gravação (o emulador trunca e escreve): a leitura
    ///   curta apagava a memória, e a seguinte devolvia as que "faltavam";
    /// - o arquivo regravado sem uma conquista e depois com ela de volta.
    /// Por isso: sem leitura não se muda nada (a data fica a antiga, e a próxima volta
    /// tenta de novo); a primeira leitura boa de um arquivo que já existia é a linha
    /// de base; e o que já foi visto obtido nunca mais é novidade.
    fn novas(&mut self, stamp: Option<SystemTime>, lido: Option<HashSet<String>>) -> Vec<String> {
        let Some(agora) = lido else { return Vec::new() };
        self.stamp = stamp;
        if !self.lida {
            self.lida = true;
            self.obtidas = agora;
            return Vec::new();
        }
        let mut novas: Vec<String> = agora.difference(&self.obtidas).cloned().collect();
        novas.sort();
        self.obtidas.extend(agora);
        novas
    }
}

pub struct RepackWatch {
    /// A conquista e se o aviso é silencioso (o GTA VI com o mod mostrando o dele).
    rx: mpsc::Receiver<(Earned, bool)>,
    stop: Arc<AtomicBool>,
}

impl RepackWatch {
    pub fn start() -> Self {
        let (tx, rx) = mpsc::channel();
        let stop = Arc::new(AtomicBool::new(false));
        let quit = stop.clone();
        let _ = std::thread::Builder::new().name("vitrine-conquistas-repack".into()).spawn(move || {
            // A linha de base: o que já estava obtido quando o jogo abriu.
            let mut known: HashMap<PathBuf, Base> = HashMap::new();
            for (path, _, format) in achievement_files() {
                // Sem leitura firme, a data fica vazia: a próxima volta tenta de novo.
                let base = match ler_estavel(&path, format) {
                    Some((stamp, obtidas)) => Base { stamp, lida: true, obtidas },
                    None => Base::default(),
                };
                known.insert(path.clone(), base);
            }
            let mut schemas: HashMap<u32, HashMap<String, Info>> = HashMap::new();
            while !quit.load(Ordering::Relaxed) {
                std::thread::sleep(Duration::from_millis(1500));
                for (path, appid, format) in achievement_files() {
                    let stamp = path.metadata().and_then(|m| m.modified()).ok();
                    // Arquivo que surgiu depois da abertura: tudo nele é novo.
                    let entry = known.entry(path.clone()).or_insert(Base { lida: true, ..Default::default() });
                    if entry.stamp == stamp && stamp.is_some() {
                        continue;
                    }
                    // Ainda sem linha de base (não deu para ler na abertura): só uma leitura firme serve.
                    if !entry.lida {
                        if let Some((stamp, obtidas)) = ler_estavel(&path, format) {
                            entry.novas(stamp, Some(obtidas));
                        }
                        continue;
                    }
                    let fresh = entry.novas(stamp, ler_obtidas(&path, format));
                    for api in fresh {
                        if schemas.get(&appid).and_then(|m| info_de(m, &api)).is_none() {
                            schemas.insert(appid, steam_schema(appid));
                        }
                        let info = schemas.get(&appid).and_then(|m| info_de(m, &api)).cloned().unwrap_or_default();
                        let event = Earned {
                            key: format!("repack:{appid}:{api}"),
                            title: if info.title.is_empty() { pretty(&api) } else { info.title },
                            description: info.description,
                            icon_url: info.icon,
                            xbox_title: None,
                            xbox_account: String::new(),
                            xbox_confirmed: false,
                            gamerscore: 0,
                        };
                        if tx.send((event, false)).is_err() {
                            return;
                        }
                        crate::wake::notify();
                    }
                }
            }
        });
        Self { rx, stop }
    }
    /// O GTA VI num emulador de PC: o progresso do mod Local Achievements (ver `conquistas_gta6`).
    pub fn gta6(arquivos: Vec<PathBuf>) -> Self {
        let (rx, stop) = crate::conquistas_gta6::vigiar(arquivos);
        Self { rx, stop }
    }
    /// A próxima conquista, e se o aviso dela é silencioso (só registro e celular).
    pub fn poll(&self) -> Option<(Earned, bool)> {
        self.rx.try_recv().ok()
    }
}

impl Drop for RepackWatch {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

/* ------------------------------------------------------------------ */
/* RetroAchievements                                                  */
/* ------------------------------------------------------------------ */

pub(crate) const RA: &str = "https://retroachievements.org/dorequest.php";

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct RaSession {
    pub user: String,
    pub token: String,
}

fn ra_file() -> PathBuf {
    crate::emulators::directory().join("retroachievements.dpapi")
}

/// A conta guardada (protegida pelo Windows), se houver.
pub fn ra_session() -> Option<RaSession> {
    let text = crate::secrets::load(&ra_file()).ok()?;
    serde_json::from_str(&text).ok()
}

/// Entra com usuário e senha: guarda só o token, nunca a senha.
pub fn ra_login(user: &str, password: &str) -> Result<RaSession, String> {
    let user = user.trim();
    if user.is_empty() || password.is_empty() {
        return Err("Informe o usuário e a senha do RetroAchievements".into());
    }
    let body = format!("r=login2&u={}&p={}", percent(user), percent(password));
    let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build().map_err(|e| e.to_string())?;
    let bytes = runtime.block_on(async {
        let client = reqwest::Client::builder()
            .user_agent(USER_AGENT)
            .timeout(Duration::from_secs(20))
            .build()
            .map_err(|e| e.to_string())?;
        let response = client
            .post(RA)
            .header("Content-Type", "application/x-www-form-urlencoded")
            .body(body)
            .send()
            .await
            .map_err(|_| "Sem conexão com o RetroAchievements".to_string())?;
        response.bytes().await.map(|b| b.to_vec()).map_err(|e| e.to_string())
    })?;
    let json: serde_json::Value = serde_json::from_slice(&bytes).map_err(|_| "Resposta inesperada do RetroAchievements")?;
    if json["Success"].as_bool() != Some(true) {
        let why = if json["Code"].as_str() == Some("invalid_credentials") {
            "usuário ou senha incorretos"
        } else {
            json["Error"].as_str().unwrap_or("usuário ou senha incorretos")
        };
        return Err(format!("RetroAchievements: {why}"));
    }
    let token = json["Token"].as_str().filter(|t| !t.is_empty()).ok_or("RetroAchievements não devolveu o token")?;
    let session = RaSession { user: json["User"].as_str().unwrap_or(user).to_string(), token: token.to_string() };
    crate::secrets::save_account(&ra_file(), &serde_json::to_string(&session).map_err(|e| e.to_string())?)?;
    Ok(session)
}

pub fn ra_logout() {
    let _ = std::fs::remove_file(ra_file());
}

/// Liga as conquistas e o log no retroarch.cfg, com a conta (se houver).
pub fn configure_retroarch(retroarch: &Path) {
    let Some(dir) = retroarch.parent() else { return };
    let cfg = dir.join("retroarch.cfg");
    let set = |k: &str, v: &str| crate::emu_baixar::set_cfg(&cfg, k, v);
    // O log é o canal das conquistas para a Vitrine: um arquivo só, refeito a cada abertura.
    set("log_to_file", "true");
    set("log_to_file_timestamp", "false");
    set("log_verbosity", "true");
    set("frontend_log_level", "1");
    match ra_session() {
        Some(s) => {
            set("cheevos_enable", "true");
            set("cheevos_username", &s.user);
            set("cheevos_token", &s.token);
            set("cheevos_password", "");
        }
        None => {
            set("cheevos_enable", "false");
            set("cheevos_token", "");
        }
    }
}

#[derive(Clone, Debug)]
struct RaAchievement {
    title: String,
    description: String,
    badge: String,
    points: u32,
}

fn ra_game(session: &RaSession, game: u32) -> HashMap<u32, RaAchievement> {
    let url = format!("{RA}?r=patch&u={}&t={}&g={game}", percent(&session.user), percent(&session.token));
    let Some(json) = http_get(&url).and_then(|b| serde_json::from_slice::<serde_json::Value>(&b).ok()) else {
        return HashMap::new();
    };
    json["PatchData"]["Achievements"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|a| {
            Some((
                a["ID"].as_u64()? as u32,
                RaAchievement {
                    title: a["Title"].as_str().unwrap_or("").to_string(),
                    description: a["Description"].as_str().unwrap_or("").to_string(),
                    badge: a["BadgeName"].as_str().unwrap_or("").to_string(),
                    points: a["Points"].as_u64().unwrap_or(0) as u32,
                },
            ))
        })
        .collect()
}

/// O número logo depois de `prefix` e antes de `suffix`, na linha.
fn number_between(line: &str, prefix: &str, suffix: &str) -> Option<u32> {
    let start = line.find(prefix)? + prefix.len();
    let rest = &line[start..];
    let digits: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
    if digits.is_empty() || !rest[digits.len()..].starts_with(suffix) {
        return None;
    }
    digits.parse().ok()
}

/// O que uma linha do log diz: jogo carregado ou conquista confirmada.
#[derive(Debug, PartialEq, Eq)]
enum RaLine {
    Game(u32),
    /// A conquista, o jogo dela (0: a linha não diz) e o nome ("": idem).
    Award(u32, u32, String),
}

/// As três falas: `[RCHEEVOS] Achievement 12 awarded` (RetroArch), `Achievement 12 (Nome)
/// for game 34 unlocked` (DuckStation) e `Achievement Nome (12) for game 34 unlocked` (PCSX2).
fn ra_line(line: &str) -> Option<RaLine> {
    ra_fala(line).filter(|l| !matches!(l, RaLine::Award(id, ..) if *id >= RECADO_DO_RA))
}

fn ra_fala(line: &str) -> Option<RaLine> {
    if let Some((antes, depois)) = line.rsplit_once(") for game ") {
        let jogo = depois.trim_end().strip_suffix(" unlocked")?.parse().ok()?;
        let (_, dita) = antes.split_once("Achievement ")?;
        // O número vem na frente (DuckStation) ou no fim (PCSX2); o nome pode ter parênteses.
        let frente = dita.split_once(" (").and_then(|(n, nome)| Some((n.parse().ok()?, nome)));
        let (id, nome) = match dita.rsplit_once(" (").and_then(|(nome, n)| Some((n.parse().ok()?, nome))) {
            Some(fim) if frente.is_none() => fim,
            _ => frente?,
        };
        return Some(RaLine::Award(id, jogo, nome.to_string()));
    }
    if line.contains("Game loaded: '") {
        return number_between(line, "(ID: ", ",").map(RaLine::Game);
    }
    if !line.contains("RCHEEVOS") {
        return None;
    }
    if let Some(id) = number_between(line, "Game ", " loaded") {
        return Some(RaLine::Game(id));
    }
    number_between(line, "Achievement ", " awarded").map(|id| RaLine::Award(id, 0, String::new()))
}

/// Daqui para cima o número não é de conquista: é o RECADO do serviço ("Warning: Unknown
/// Emulator"), que os emuladores registram como uma conquista ganha.
pub(crate) const RECADO_DO_RA: u32 = 101_000_000;

/// O que um log já escrito diz: o último jogo carregado e as conquistas dele já dadas.
fn ra_estado(texto: &str) -> (u32, HashSet<u32>) {
    let (mut jogo, mut dadas) = (0, HashSet::new());
    for linha in texto.lines() {
        match ra_line(linha) {
            Some(RaLine::Game(id)) => { jogo = id; dadas.clear(); }
            Some(RaLine::Award(id, do_jogo, _)) => {
                if do_jogo != 0 { jogo = do_jogo; }
                dadas.insert(id);
            }
            None => {}
        }
    }
    (jogo, dadas)
}

/// Junta os pedaços lidos do log em linhas inteiras.
///
/// EM BYTES ATÉ A LINHA FECHAR: uma letra acentuada (o nome da conquista no log do
/// DuckStation e do PCSX2) cortada entre duas leituras virava "�" nas duas metades,
/// quando cada pedaço era convertido para texto sozinho.
#[derive(Default)]
struct Linhas(Vec<u8>);

impl Linhas {
    /// As linhas que fecharam com este pedaço; o resto espera o próximo.
    fn alimentar(&mut self, pedaco: &[u8]) -> Vec<String> {
        self.0.extend_from_slice(pedaco);
        let fim = self.0.iter().rposition(|&b| b == b'\n').map_or(0, |i| i + 1);
        let linhas = String::from_utf8_lossy(&self.0[..fim]).lines().map(str::to_string).collect();
        self.0.drain(..fim);
        linhas
    }
    fn limpar(&mut self) {
        self.0.clear();
    }
}

pub struct RetroWatch {
    rx: mpsc::Receiver<Earned>,
    stop: Arc<AtomicBool>,
}

impl RetroWatch {
    /// Quem vigia o jogo deste emulador: o log (RetroArch, DuckStation, PCSX2) ou os
    /// arquivos de troféu (RPCS3, Xenia). No Switch, os saves, com as listas do TrophyNX.
    /// `nome` e `tempo` são do jogo aberto, para as listas do Switch.
    /// `ja_aberto`: o jogo já rodava quando o vigia começou (adotado, ou a Vitrine que
    /// reiniciou com ele aberto); o que o log já tem é passado, por mais novo que seja.
    pub fn start(system: crate::emulators::System, exe: &Path, nome: &str, tempo: crate::trofeus_switch::Tempo, ja_aberto: bool) -> Option<Self> {
        use crate::emulators::System;
        if matches!(system, System::Switch | System::Switch2) {
            return Some(Self::switch(system, exe.parent()?.to_path_buf(), nome.to_string(), tempo));
        }
        if matches!(system, System::Ps3 | System::Xbox360) {
            return Some(Self::por_arquivo(system, exe.parent()?.to_path_buf()));
        }
        let log = crate::emu_config::log_de_conquistas(system, exe)?;
        /* SEM CONTA NO TUNGSTEN, quem entrou pelo próprio DuckStation ou PCSX2 ainda tem o
         * aviso: o nome vem na linha do log, sem a descrição nem o emblema. */
        let session = ra_session();
        if session.is_none() && system.is_retro() {
            return None;
        }
        let lista_de = move |game: u32| session.as_ref().map(|s| ra_game(s, game)).unwrap_or_default();
        let (tx, rx) = mpsc::channel();
        let stop = Arc::new(AtomicBool::new(false));
        let quit = stop.clone();
        let started = SystemTime::now();
        let _ = std::thread::Builder::new().name("vitrine-conquistas-retro".into()).spawn(move || {
            use std::io::{Read, Seek, SeekFrom};
            /* O LOG DA SESSÃO ANTERIOR NÃO CONTA: se o arquivo é de antes desta
             * abertura, começa do fim; o RetroArch o refaz ao abrir, e aí o
             * tamanho cai e a leitura volta para o começo.
             * O JOGO QUE JÁ RODAVA TAMBÉM NÃO: adotado (ou a Vitrine que reiniciou no meio
             * do jogo), o log é desta mesma sessão e está sendo escrito (o PCSX2 escreve a
             * cada mudança do "rich presence"). Pela data ele parecia novo, a leitura
             * começava do zero, e TODA conquista já ganha na sessão saía de novo na tela. */
            let old = ja_aberto
                || log
                    .metadata()
                    .and_then(|m| m.modified())
                    .is_ok_and(|t| t + Duration::from_secs(2) < started);
            let mut pos = if old { log.metadata().map(|m| m.len()).unwrap_or(0) } else { 0 };
            let mut pending = Linhas::default();
            let mut game = 0u32;
            let mut list: HashMap<u32, RaAchievement> = HashMap::new();
            let mut seen = HashSet::new();
            /* COMEÇANDO DO FIM, O JOGO JÁ CARREGADO FICAVA DESCONHECIDO: com o RetroArch
             * aberto antes de o vigia começar (jogo adotado, ou a janela que demorou), a
             * linha "Game N loaded" já tinha passado, e toda conquista saía como
             * "Conquista desbloqueada", sem nome nem emblema. O que já está no log diz
             * qual é o jogo e o que já foi avisado; nada disso vira aviso agora. */
            if old {
                if let Ok(bytes) = std::fs::read(&log) {
                    let (jogo, ja) = ra_estado(&String::from_utf8_lossy(&bytes[..bytes.len().min(pos as usize)]));
                    game = jogo;
                    seen = ja;
                    if game != 0 { list = lista_de(game); }
                }
            }
            while !quit.load(Ordering::Relaxed) {
                std::thread::sleep(Duration::from_millis(700));
                let Ok(len) = log.metadata().map(|m| m.len()) else { continue };
                if len < pos {
                    pos = 0;
                    pending.limpar();
                }
                if len == pos {
                    continue;
                }
                let Ok(mut file) = std::fs::File::open(&log) else { continue };
                if file.seek(SeekFrom::Start(pos)).is_err() {
                    continue;
                }
                let mut chunk = Vec::new();
                if file.take(4 * 1024 * 1024).read_to_end(&mut chunk).is_err() {
                    continue;
                }
                pos += chunk.len() as u64;
                for line in pending.alimentar(&chunk) {
                    match ra_line(&line) {
                        Some(RaLine::Game(id)) => {
                            game = id;
                            list = lista_de(id);
                        }
                        Some(RaLine::Award(id, do_jogo, nome)) => {
                            if !seen.insert(id) {
                                continue;
                            }
                            if do_jogo != 0 && do_jogo != game {
                                game = do_jogo;
                                list = lista_de(game);
                            }
                            if !list.contains_key(&id) && game != 0 {
                                list = lista_de(game);
                            }
                            let a = list.get(&id).cloned();
                            let event = Earned {
                                key: format!("ra:{id}"),
                                title: a.as_ref().map(|a| a.title.clone()).unwrap_or_else(|| {
                                    if nome.is_empty() { "Conquista desbloqueada".into() } else { nome }
                                }),
                                description: a
                                    .as_ref()
                                    .map(|a| {
                                        if a.points > 0 {
                                            format!("{} · {} pontos", a.description, a.points)
                                        } else {
                                            a.description.clone()
                                        }
                                    })
                                    .unwrap_or_default(),
                                icon_url: a
                                    .as_ref()
                                    .filter(|a| !a.badge.is_empty())
                                    .map(|a| format!("https://media.retroachievements.org/Badge/{}.png", a.badge))
                                    .unwrap_or_default(),
                                xbox_title: None,
                                xbox_account: String::new(),
                                xbox_confirmed: false,
                                gamerscore: 0,
                            };
                            if tx.send(event).is_err() {
                                return;
                            }
                            crate::wake::notify();
                        }
                        None => {}
                    }
                }
            }
        });
        Some(Self { rx, stop })
    }
    pub fn poll(&self) -> Option<Earned> {
        self.rx.try_recv().ok()
    }
}

impl RetroWatch {
    fn switch(system: crate::emulators::System, dir: PathBuf, nome: String, tempo: crate::trofeus_switch::Tempo) -> Self {
        let (tx, rx) = mpsc::channel();
        let stop = Arc::new(AtomicBool::new(false));
        let quit = stop.clone();
        let _ = std::thread::Builder::new().name("vitrine-conquistas-switch".into()).spawn(move || {
            let mut vigia = crate::trofeus_switch::Vigia::abrir(system, dir, &[nome], tempo);
            // Fechou o jogo: mais uma olhada, que o save de saída é gravado ali.
            let mut resta = 3;
            while resta > 0 {
                std::thread::sleep(Duration::from_secs(2));
                if quit.load(Ordering::Relaxed) {
                    resta -= 1;
                }
                for e in vigia.volta() {
                    let _ = tx.send(e);
                    crate::wake::notify();
                }
            }
            crate::trofeus_switch::atualizar_listas();
        });
        Self { rx, stop }
    }
    /// O RPCS3 e o Xenia gravam o arquivo do jogo na hora em que a conquista sai.
    fn por_arquivo(system: crate::emulators::System, dir: PathBuf) -> Self {
        use crate::conquistas_emu::{arquivos, aviso, ganhas};
        let (tx, rx) = mpsc::channel();
        let stop = Arc::new(AtomicBool::new(false));
        let quit = stop.clone();
        let data = |p: &Path| p.metadata().and_then(|m| m.modified()).ok();
        // Antes de devolver: o que já estava ganho é a linha de base.
        let mut known: HashMap<PathBuf, Base> = HashMap::new();
        for p in arquivos(system, &dir) {
            let mut base = Base::default();
            base.novas(data(&p), ganhas(system, &p));
            known.insert(p, base);
        }
        let _ = std::thread::Builder::new().name("vitrine-conquistas-emu".into()).spawn(move || {
            while !quit.load(Ordering::Relaxed) {
                std::thread::sleep(Duration::from_millis(1500));
                for p in arquivos(system, &dir) {
                    let stamp = data(&p);
                    // Jogo aberto pela primeira vez: o arquivo surge agora, e tudo nele é novo.
                    let base = known.entry(p.clone()).or_insert_with(|| Base { lida: true, ..Default::default() });
                    if stamp.is_some() && base.stamp == stamp {
                        continue;
                    }
                    for id in base.novas(stamp, ganhas(system, &p)) {
                        if tx.send(aviso(system, &p, &id)).is_err() {
                            return;
                        }
                        crate::wake::notify();
                    }
                }
            }
        });
        Self { rx, stop }
    }
}

impl Drop for RetroWatch {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn linhas_do_duckstation_e_do_pcsx2() {
        let l = |id, g, n: &str| Some(RaLine::Award(id, g, n.to_string()));
        assert_eq!(ra_line("[  12.3] V(UnlockAchievement): Achievement 12 (Boss Rush (Hard)) for game 34 unlocked"), l(12, 34, "Boss Rush (Hard)"));
        assert_eq!(ra_line("[   12.3] Achievements: Achievement Boss Rush (Hard) (12) for game 34 unlocked"), l(12, 34, "Boss Rush (Hard)"));
        // Um nome que é só número, dos dois jeitos.
        assert_eq!(ra_line("Achievement 12 (100) for game 34 unlocked"), l(12, 34, "100"));
        assert_eq!(ra_line("I/Achievements: Game loaded: 'Crash' (ID: 11, Achievements: 40)"), Some(RaLine::Game(11)));
        assert_eq!(ra_line("Achievement 12 (X) for game 34 locked"), None);
        assert_eq!(ra_line("Loading for game 34"), None);
        assert_eq!(ra_estado("Achievement 12 (X) for game 34 unlocked\n"), (34, HashSet::from([12])));
    }

    /// O arquivo pego no meio da gravação não é linha de base nem "sem conquistas".
    #[test]
    fn arquivo_pela_metade_nao_e_lido() {
        let dir = std::env::temp_dir().join(format!("tungsten-meio-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let json = dir.join("achievements.json");
        std::fs::write(&json, b"").unwrap();
        assert_eq!(ler_obtidas(&json, Format::Goldberg), None, "truncado e ainda vazio");
        std::fs::write(&json, br#"{"ACH_A":{"earned":true},"ACH_B":{"ear"#).unwrap();
        assert_eq!(ler_obtidas(&json, Format::Goldberg), None, "JSON pela metade");
        std::fs::write(&json, br#"{"ACH_A":{"earned":true},"ACH_B":{"earned":false}}"#).unwrap();
        assert_eq!(ler_obtidas(&json, Format::Goldberg), Some(HashSet::from(["ACH_A".to_string()])));
        assert_eq!(ler_estavel(&json, Format::Goldberg).map(|(_, o)| o.len()), Some(1), "parado, vale como linha de base");
        let ini = dir.join("achievements.ini");
        std::fs::write(&ini, b"   \r\n").unwrap();
        assert_eq!(ler_obtidas(&ini, Format::Default), None);
        // O defeito inteiro: a linha de base vazia fazia as antigas saírem como novas.
        let mut base = Base::default();
        assert!(base.novas(None, ler_obtidas(&ini, Format::Default)).is_empty());
        assert!(!base.lida, "sem leitura, sem linha de base");
        std::fs::write(&ini, b"[ACH_VELHA]\nAchieved=1\n").unwrap();
        assert!(base.novas(None, ler_obtidas(&ini, Format::Default)).is_empty(), "a primeira leitura boa é a linha de base");
        std::fs::write(&ini, b"[ACH_VELHA]\nAchieved=1\n[ACH_NOVA]\nAchieved=1\n").unwrap();
        assert_eq!(base.novas(None, ler_obtidas(&ini, Format::Default)), vec!["ACH_NOVA"]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn o_log_ja_escrito_diz_o_jogo_e_o_que_ja_foi_dado() {
        let log = "[INFO] [RCHEEVOS] Game 111 loaded\n[INFO] [RCHEEVOS] Achievement 5 awarded\n\
                   [INFO] [RCHEEVOS] Game 228 loaded\n[INFO] outra coisa\n[INFO] [RCHEEVOS] Achievement 9 awarded\n";
        assert_eq!(ra_estado(log), (228, HashSet::from([9])));
        assert_eq!(ra_estado("nada aqui"), (0, HashSet::new()));
    }

    /// GSE com a DLL comprimida: reconhecido pelos `configs.*.ini`, e a lista entra.
    /// Lê o esquema do cache (ou da Steam); o appid é o do Phantom Blade Zero.
    #[test]
    #[ignore]
    fn gse_comprimido_ganha_a_lista() {
        let raiz = std::env::temp_dir().join(format!("tungsten-gse-{}", std::process::id()));
        let st = raiz.join("steam_settings");
        std::fs::create_dir_all(&st).unwrap();
        std::fs::write(raiz.join("steam_api64.dll"), b"MZ comprimida, sem marcas").unwrap();
        std::fs::write(raiz.join("Jogo.exe"), b"MZ").unwrap();
        std::fs::write(st.join("steam_appid.txt"), "4115450").unwrap();
        assert_eq!(prepare_goldberg(&raiz.join("Jogo.exe")), None, "sem configs.*.ini e sem marca: não é Goldberg");
        std::fs::write(st.join("configs.main.ini"), "[main::connectivity]\noffline=1\n").unwrap();
        let lista = prepare_goldberg(&raiz.join("Jogo.exe")).expect("escreve a lista");
        assert!(std::fs::read_to_string(lista).unwrap().contains("\"name\""));
        let _ = std::fs::remove_dir_all(&raiz);
    }

    #[test]
    fn diz_quando_as_conquistas_nao_funcionam() {
        assert!(conquistas_funcionam("steam://rungameid/1", "", 1, false).is_ok());
        assert!(conquistas_funcionam(r"C:\x\jogo.exe", "", 0, true).is_ok(), "Xbox vem da conta");
        // Uma pasta abaixo: sem a DLL ao lado do jogo, a busca desce a partir da pasta de cima.
        let base = std::env::temp_dir().join(format!("tungsten-ok-{}", std::process::id()));
        let raiz = base.join("Jogo");
        let st = raiz.join("steam_settings");
        std::fs::create_dir_all(&st).unwrap();
        std::fs::write(raiz.join("Jogo.exe"), b"MZ").unwrap();
        let exe = raiz.join("Jogo.exe").to_string_lossy().into_owned();
        assert!(conquistas_funcionam(&exe, "", 0, false).unwrap_err().contains("não tem emulador"));
        std::fs::write(raiz.join("steam_api64.dll"), b"MZ").unwrap();
        assert!(conquistas_funcionam(&exe, "", 0, false).unwrap_err().contains("qual jogo"));
        std::fs::write(st.join("steam_appid.txt"), "4115450").unwrap();
        std::fs::write(st.join("configs.main.ini"), "x").unwrap();
        assert!(conquistas_funcionam(&exe, "", 0, false).unwrap_err().contains("falta a lista"));
        std::fs::write(st.join("achievements.json"), "[{\"name\":\"A\"}]").unwrap();
        assert!(conquistas_funcionam(&exe, "", 0, false).is_ok());
        let _ = std::fs::remove_dir_all(&base);
    }

    /// Escreve a lista no crack do Phantom Blade Zero instalado (de propósito).
    #[test]
    #[ignore]
    fn lista_no_phantom_blade() {
        let exe = Path::new(r"C:\Vitrine\Phantom Blade Zero [06d508e5]\Phantom.Blade.Zero-InsaneRamZes\platform\steam\PBZ.exe");
        println!("ESCRITA: {:?}", prepare_goldberg(exe));
    }

    fn temp(name: &str) -> PathBuf {
        let p = std::env::temp_dir().join(format!("vitrine-conq-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&p);
        std::fs::create_dir_all(&p).unwrap();
        p
    }

    /// A pasta de jogos deste PC: Burnout (EA, sem DLL da Steam) ao lado do Attack on
    /// Titan 2 (com a DLL na raiz). A busca subia para a pasta de jogos e devolvia a DLL
    /// do vizinho; o DRIVE Rally tem a dele três pastas abaixo do executável.
    #[test]
    fn a_dll_da_steam_nunca_vem_do_jogo_vizinho() {
        let jogos = temp("vizinho");
        let burnout = jogos.join("Burnout Paradise Remastered");
        let aot = jogos.join("Attack on Titan 2 - A.O.T.2");
        let drive = jogos.join("DRIVE Rally [bd60da20]").join("DRIVE Rally.SteamGG.NET");
        let plugins = drive.join("DRIVERally_Data").join("Plugins").join("x86_64");
        for p in [&burnout, &aot, &plugins] {
            std::fs::create_dir_all(p).unwrap();
        }
        std::fs::write(burnout.join("BurnoutPR.exe"), b"MZ").unwrap();
        std::fs::write(aot.join("AOT2_EU.exe"), b"MZ").unwrap();
        std::fs::write(aot.join("steam_api64.dll"), b"MZ").unwrap();
        std::fs::write(drive.join("DRIVERally.exe"), b"MZ").unwrap();
        std::fs::write(plugins.join("steam_api64.dll"), b"MZ").unwrap();
        assert_eq!(steam_api_dir(&burnout.join("BurnoutPR.exe")), None, "a DLL do Attack on Titan não é do Burnout");
        assert_eq!(steam_api_dir(&aot.join("AOT2_EU.exe")), Some(aot.join("steam_api64.dll")));
        assert_eq!(steam_api_dir(&drive.join("DRIVERally.exe")), Some(plugins.join("steam_api64.dll")));
        // O executável em `bin\` e a DLL na raiz do jogo: um nível acima vale.
        let raiz = jogos.join("Outro");
        std::fs::create_dir_all(raiz.join("bin")).unwrap();
        std::fs::write(raiz.join("steam_api64.dll"), b"MZ").unwrap();
        assert_eq!(steam_api_dir(&raiz.join("bin").join("jogo.exe")), Some(raiz.join("steam_api64.dll")));
        let _ = std::fs::remove_dir_all(&jogos);
    }

    #[test]
    fn conquista_antiga_nunca_vira_nova() {
        let set = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<HashSet<String>>();
        let t = |n: u64| Some(SystemTime::UNIX_EPOCH + Duration::from_secs(n));
        // O arquivo existia e estava trancado na abertura: sem linha de base.
        let mut b = Base::default();
        assert!(b.novas(t(1), None).is_empty(), "sem leitura, nada muda");
        assert_eq!(b.stamp, None, "a data fica a antiga: a proxima volta tenta de novo");
        // A primeira leitura boa é a linha de base, e não vinte conquistas novas.
        assert!(b.novas(t(2), Some(set(&["A", "B", "C"]))).is_empty());
        assert_eq!(b.novas(t(3), Some(set(&["A", "B", "C", "D"]))), vec!["D"]);
        // Lido no meio da gravação (curto), e depois inteiro: nada volta como novo.
        assert!(b.novas(t(4), Some(set(&["A"]))).is_empty());
        assert!(b.novas(t(5), Some(set(&["A", "B", "C", "D"]))).is_empty());
        assert!(b.novas(t(6), None).is_empty());
        assert_eq!(b.novas(t(7), Some(set(&["A", "B", "C", "D", "E"]))), vec!["E"]);
        // Arquivo que surgiu depois de o jogo abrir: o que há nele é novo.
        let mut novo = Base { lida: true, ..Default::default() };
        assert_eq!(novo.novas(t(1), Some(set(&["A"]))), vec!["A"]);
    }

    #[test]
    fn each_cracker_format_lists_only_unlocked() {
        let d = temp("formats");
        let w = |n: &str, t: &str| {
            let p = d.join(n);
            std::fs::write(&p, t).unwrap();
            p
        };
        let set = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<HashSet<_>>();
        assert_eq!(
            unlocked(&w("codex.ini", "\u{feff}[Steam]\nAppId=1\n[ACH_A]\nAchieved=1\nUnlockTime=1\n[ACH_B]\nAchieved=0\n"), Format::Default),
            set(&["ACH_A"])
        );
        assert_eq!(unlocked(&w("of.ini", "[A]\nachieved=true\n[B]\nAchieved=true\n[C]\nachieved=false\n"), Format::OnlineFix), set(&["A", "B"]));
        assert_eq!(unlocked(&w("gb.json", r#"{"A":{"earned":true,"earned_time":1},"B":{"earned":false}}"#), Format::Goldberg), set(&["A"]));
        assert_eq!(unlocked(&w("gb2.json", r#"[{"name":"A","earned":true},{"name":"B","earned":false}]"#), Format::Goldberg), set(&["A"]));
        assert_eq!(unlocked(&w("rld.ini", "[Steam]\nx=1\n[A]\nState=0101000000\nTime=00000000\n[B]\nState=00000000\n"), Format::Rld), set(&[]));
        assert_eq!(unlocked(&w("rld2.ini", "[A]\nState=01000000\n[B]\nState=00000000\n"), Format::Rld), set(&["A"]));
        assert_eq!(unlocked(&w("sk.ini", "[Achievements]\nA=1@0@0@123\nB=0@0@0@0\n"), Format::Skidrow), set(&["A"]));
        assert_eq!(unlocked(&w("cr.cfg", "[A]\nachieved=true\n[B]\nachieved=false\n"), Format::CreamApi), set(&["A"]));
        assert_eq!(unlocked(&w("rz", "A 1 100\nB 0 0\n"), Format::Razor), set(&["A"]));
        let _ = std::fs::remove_dir_all(&d);
    }

    /// O último pedaço da página passa de 4000 bytes; o corte não pode cair no meio
    /// de uma letra acentuada.
    #[test]
    fn community_page_corta_em_fronteira_de_letra() {
        let cabeca = r#"\"api_name\":\"A\",\"name\":\"Á\""#;
        for desloca in 0..3 {
            let html = format!("x{cabeca}{}{}", "a".repeat(4000 - cabeca.len() - 1 + desloca), "é".repeat(50));
            let _ = parse_community(1, &html);
        }
    }

    #[test]
    fn community_page_gives_name_description_and_icon() {
        let html = r#"x data-props="{\"achievements\":[{\"internal_key\":1,\"api_name\":\"ACH_FIRST_ARREST\",\"name\":\"Primeira prisão\",\"description\":\"Prenda um \\\"suspeito\\\" \\u00e9 isso\",\"hidden\":false,\"icon_achieved\":\"0003116331dc9fa164a519f692d30d12fec3dde9.jpg\",\"icon_unachieved\":\"x.jpg\"},{\"internal_key\":2,\"api_name\":\"B\",\"name\":\"Bê\",\"description\":\"\",\"icon_achieved\":\"b.jpg\"}]}""#;
        let map = parse_community(1144200, html);
        let a = &map["ACH_FIRST_ARREST"];
        assert_eq!(a.title, "Primeira prisão");
        assert_eq!(a.description, "Prenda um \"suspeito\" é isso");
        assert!(a.icon.ends_with("/apps/1144200/0003116331dc9fa164a519f692d30d12fec3dde9.jpg"));
        assert_eq!(map["B"].title, "Bê");
        assert_eq!(pretty("ACH_FIRST_ARREST"), "First arrest");
    }

    /// O Portal 2 (e tantos jogos antigos): o ícone tem nome, com "_". Visto na página real:
    /// 43 dos 51 ícones dele ficavam de fora.
    #[test]
    fn icone_com_nome_e_sublinhado_vale() {
        let html = r#"x{\"internal_key\":1,\"api_name\":\"ACH.SURVIVE_CONTAINER_RIDE\",\"name\":\"Bom Dia, Flor do Dia\",\"description\":\"d\",\"hidden\":false,\"archived\":false,\"icon_achieved\":\"SURVIVE_CONTAINER_RIDE.jpg\",\"icon_unachieved\":\"SURVIVE_CONTAINER_RIDE_BW.jpg\",\"groupid\":2},{\"internal_key\":2,\"api_name\":\"B\",\"name\":\"Bê\",\"icon_achieved\":\"..\"},{\"internal_key\":3,\"api_name\":\"C\",\"name\":\"Cê\",\"icon_achieved\":\"a b-c.jpg\"}"#;
        let map = parse_community(620, html);
        assert_eq!(map["ACH.SURVIVE_CONTAINER_RIDE"].icon, "https://shared.fastly.steamstatic.com/community_assets/images/apps/620/SURVIVE_CONTAINER_RIDE.jpg");
        assert_eq!(map["ACH.SURVIVE_CONTAINER_RIDE"].title, "Bom Dia, Flor do Dia");
        assert_eq!(map["B"].icon, "", "\"..\" não é arquivo");
        assert!(map["C"].icon.ends_with("/apps/620/a%20b-c.jpg"), "{}", map["C"].icon);
        for ruim in ["", ".", "..", "a/b.jpg", "a\\b.jpg", "a%2Fb.jpg"] {
            assert!(!icone_valido(ruim), "{ruim}");
        }
    }

    /// A lista guardada: da semana, velha quando a rede falta, e "sem conquistas" também.
    #[test]
    fn a_lista_da_steam_guardada_vale_sem_rede() {
        let pasta = temp("schema");
        let pagina = |nome: &str| -> Option<String> {
            Some(format!(r#"{{\"appid\":7,\"language\":\"brazilian\",\"groups\":[{{\"achievements\":[{{\"internal_key\":1,\"api_name\":\"A\",\"name\":\"{nome}\",\"icon_achieved\":\"a.jpg\"}}]}}]}}"#))
        };
        // Primeira vez: da rede, guardada com o nome novo.
        assert_eq!(steam_schema_em(&pasta, 7, |_| pagina("Primeira"))["A"].title, "Primeira");
        assert!(pasta.join("steam-7.pt.json").is_file());
        // Da semana: nem chama a rede.
        assert_eq!(steam_schema_em(&pasta, 7, |_| panic!("não era para buscar"))["A"].title, "Primeira");
        // Velha e sem rede: a guardada vale.
        let velho = SystemTime::now() - Duration::from_secs(8 * 24 * 3600);
        std::fs::File::options().write(true).open(pasta.join("steam-7.pt.json")).unwrap().set_modified(velho).unwrap();
        assert_eq!(steam_schema_em(&pasta, 7, |_| None)["A"].title, "Primeira", "sem rede, a guardada");
        // Velha, e a Steam devolve uma página de erro: a guardada também.
        assert_eq!(steam_schema_em(&pasta, 7, |_| Some("<title>Erro</title>".into()))["A"].title, "Primeira");
        // Velha e com rede: a nova.
        assert_eq!(steam_schema_em(&pasta, 7, |_| pagina("Segunda"))["A"].title, "Segunda");
        // Só a antiga (em inglês, do endereço velho) e sem rede: ela vale; com rede, some.
        std::fs::write(pasta.join("steam-8.json"), r#"{"X":{"title":"Old","description":"","icon":""}}"#).unwrap();
        assert_eq!(steam_schema_em(&pasta, 8, |_| None)["X"].title, "Old");
        let vazia = || Some(r#"{\"appid\":8,\"language\":\"brazilian\",\"groups\":[],\"schema_hash\":0}"#.to_string());
        assert!(steam_schema_em(&pasta, 8, |_| vazia()).is_empty(), "a página diz: sem conquistas");
        assert!(!pasta.join("steam-8.json").exists(), "a antiga sai quando a nova é gravada");
        // O jogo sem conquistas fica guardado: a próxima vez não busca.
        assert!(steam_schema_em(&pasta, 8, |_| panic!("não era para buscar")).is_empty());
        // Página de erro de um jogo nunca visto: nada guardado, tenta de novo depois.
        assert!(steam_schema_em(&pasta, 9, |_| Some("<title>Erro</title>".into())).is_empty());
        assert!(!pasta.join("steam-9.pt.json").exists());
        let _ = std::fs::remove_dir_all(&pasta);
    }

    /// O nome da conquista com acento, cortado entre duas leituras do log.
    #[test]
    fn linha_do_log_cortada_no_meio_da_letra() {
        let linha = "Achievement 12 (Olá, Missão) for game 34 unlocked\n".as_bytes();
        let corte = linha.iter().position(|&b| b >= 0x80).unwrap() + 1;
        let mut l = Linhas::default();
        assert!(l.alimentar(&linha[..corte]).is_empty(), "a linha ainda não fechou");
        let lidas = l.alimentar(&linha[corte..]);
        assert_eq!(lidas, vec!["Achievement 12 (Olá, Missão) for game 34 unlocked".to_string()]);
        assert_eq!(ra_line(&lidas[0]), Some(RaLine::Award(12, 34, "Olá, Missão".into())));
        // Duas linhas num pedaço, a terceira pela metade; o log refeito descarta o resto.
        assert_eq!(l.alimentar(b"a\r\nb\nc").len(), 2);
        l.limpar();
        assert_eq!(l.alimentar(b"d\n"), vec!["d".to_string()]);
    }

    #[test]
    fn goldberg_gets_a_schema_only_when_missing_and_only_for_goldberg() {
        let d = temp("goldberg");
        let game = d.join("Jogo");
        std::fs::create_dir_all(&game).unwrap();
        let exe = game.join("Game.exe");
        std::fs::write(&exe, b"MZ").unwrap();
        // DLL da Steam de verdade (sem as marcas): não mexe.
        std::fs::write(game.join("steam_api64.dll"), b"MZ steam original").unwrap();
        std::fs::write(game.join("steam_appid.txt"), "\u{feff}413150\n").unwrap();
        assert_eq!(steam_api_dir(&exe), Some(game.join("steam_api64.dll")));
        assert!(!is_goldberg(&game.join("steam_api64.dll")));
        assert!(prepare_goldberg(&exe).is_none());
        // Goldberg: a marca dentro da DLL.
        let mut dll = vec![0u8; 3 * 1024 * 1024];
        dll[1024 * 1024 - 4..1024 * 1024 + 5].copy_from_slice(b"GSE Saves");
        std::fs::write(game.join("steam_api64.dll"), &dll).unwrap();
        assert!(is_goldberg(&game.join("steam_api64.dll")), "marca na divisa entre blocos");
        assert_eq!(read_appid(&game.join("steam_appid.txt")), Some(413150));
        let mut schema = HashMap::new();
        schema.insert("ACH_A".to_string(), Info { title: "Á".into(), description: "d".into(), icon: "https://x/y.jpg".into(), hidden: true });
        let json: serde_json::Value = serde_json::from_str(&goldberg_schema_json(&schema)).unwrap();
        assert_eq!(json[0]["name"], "ACH_A");
        assert_eq!(json[0]["displayName"], "Á");
        assert_eq!(json[0]["hidden"], "1", "hidden é texto, nunca booleano");
        assert_eq!(json[0]["icon"], "");
        // Lista existente nunca é trocada.
        std::fs::create_dir_all(game.join("steam_settings")).unwrap();
        std::fs::write(game.join("steam_settings/achievements.json"), "[{\"name\":\"X\"}]").unwrap();
        assert!(prepare_goldberg(&exe).is_none());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn recado_do_retroachievements_nao_e_conquista() {
        assert_eq!(ra_line("[RCHEEVOS] Achievement 101000001 awarded"), None);
        assert_eq!(ra_line("Achievement Warning: Unknown Emulator (101000001) for game 34 unlocked"), None);
        assert_eq!(ra_line("[INFO] [RCHEEVOS] Achievement 12 awarded"), Some(RaLine::Award(12, 0, String::new())));
    }

    /// CODEX, RUNE e OnlineFix dizem o jogo num `.ini`; o 480 do OnlineFix é emprestado.
    #[test]
    fn appid_do_ini_do_emulador() {
        let dir = temp("appid-ini");
        let em = |nome: &str, arquivos: &[(&str, &str)]| {
            let d = dir.join(nome);
            for (n, t) in arquivos {
                let p = d.join(n);
                std::fs::create_dir_all(p.parent().unwrap()).unwrap();
                std::fs::write(p, t).unwrap();
            }
            appid_ao_lado(&d)
        };
        assert_eq!(em("codex", &[("steam_emu.ini", "[Settings]\r\nAppId=1245620\r\n")]), Some(1245620));
        assert_eq!(em("online", &[("steam_appid.txt", "480"), ("OnlineFix.ini", "[Main]\nRealAppId=1966720\nFakeAppId=480\n")]), Some(1966720));
        assert_eq!(em("gse", &[("steam_settings/steam_appid.txt", "413150"), ("steam_emu.ini", "AppId=1\n")]), Some(413150));
        assert_eq!(em("so480", &[("steam_appid.txt", "480")]), None, "o jogo não é o Spacewar");
        assert_eq!(em("nada", &[("leia.txt", "x")]), None);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn nome_interno_em_outra_caixa_e_a_mesma_conquista() {
        let info = |t: &str| Info { title: t.into(), ..Default::default() };
        let esquema = HashMap::from([("ACH_WIN".to_string(), info("Vitória")), ("ach_b".to_string(), info("B"))]);
        assert_eq!(info_de(&esquema, "ach_win").map(|i| i.title.as_str()), Some("Vitória"));
        let l = juntar(&esquema, &HashSet::from(["ach_win".to_string(), "Fora_Da_Lista".to_string()]));
        assert_eq!(l.iter().map(|l| (l.titulo.as_str(), l.obtida)).collect::<Vec<_>>(), [("Fora da lista", true), ("Vitória", true), ("B", false)]);
    }

    #[test]
    fn empress_com_o_appid_duas_vezes_no_caminho() {
        let dir = temp("empress");
        let arquivo = dir.join("1196590").join("remote").join("1196590").join("achievements.json");
        std::fs::create_dir_all(arquivo.parent().unwrap()).unwrap();
        std::fs::write(&arquivo, r#"{"A":{"earned":true}}"#).unwrap();
        assert_eq!(arquivos_em(vec![(dir.clone(), &["remote", APPID, "achievements.json"], Format::Goldberg)]), vec![(arquivo, 1196590, Format::Goldberg)]);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn muitos_arquivos_nao_escondem_a_pasta_da_dll() {
        let dir = temp("muitos");
        for i in 0..260 {
            std::fs::write(dir.join(format!("a{i:03}.dat")), b"").unwrap();
        }
        let fundo = dir.join("zz");
        std::fs::create_dir_all(&fundo).unwrap();
        std::fs::write(fundo.join("steam_api64.dll"), b"").unwrap();
        assert_eq!(steam_api_dir(&dir.join("jogo.exe")), Some(fundo.join("steam_api64.dll")));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn retroarch_log_lines_from_rc_client() {
        assert_eq!(ra_line("[INFO] [RCHEEVOS] Game 1446 loaded, hardcore enabled"), Some(RaLine::Game(1446)));
        assert_eq!(ra_line("[INFO] [RCHEEVOS] Achievement 9001 awarded, new score: 120"), Some(RaLine::Award(9001, 0, String::new())));
        assert_eq!(ra_line("[INFO] [RCHEEVOS] Achievement 9001 awarded after 2 attempts, new score: 5"), Some(RaLine::Award(9001, 0, String::new())));
        assert_eq!(ra_line("[INFO] [RCHEEVOS] Error awarding achievement 5: x"), None);
        assert_eq!(ra_line("[INFO] Game 5 loaded"), None);
    }

    /// `VITRINE_CONQ_REAL=1 APPDATA=<pasta descartável> LOCALAPPDATA=<outra>`.
    #[test]
    #[ignore = "imita um repack com Goldberg e busca os nomes na Steam"]
    fn repack_watch_notifies_only_new_unlocks() {
        assert!(std::env::var_os("VITRINE_CONQ_REAL").is_some());
        let saves = PathBuf::from(std::env::var_os("APPDATA").unwrap()).join("GSE Saves");
        let ready = saves.join("1144200");
        std::fs::create_dir_all(&ready).unwrap();
        std::fs::write(ready.join("achievements.json"), r#"{"ACHIEVEMENT_A1":{"earned":true,"earned_time":1}}"#).unwrap();
        let watch = RepackWatch::start();
        std::thread::sleep(Duration::from_millis(2000));
        assert!(watch.poll().is_none(), "o histórico não pode virar notificação");
        std::fs::write(
            ready.join("achievements.json"),
            r#"{"ACHIEVEMENT_A1":{"earned":true,"earned_time":1},"ACH_FIRST_ARREST":{"earned":true,"earned_time":2}}"#,
        )
        .unwrap();
        let other = saves.join("413150");
        std::fs::create_dir_all(&other).unwrap();
        std::fs::write(other.join("achievements.json"), r#"[{"name":"ACH_UNKNOWN_THING","earned":true}]"#).unwrap();
        let mut got = Vec::new();
        let until = std::time::Instant::now() + Duration::from_secs(20);
        while got.len() < 2 && std::time::Instant::now() < until {
            if let Some((e, _)) = watch.poll() {
                eprintln!("NOTIFICACAO {} | {} | {} | {}", e.key, e.title, e.description, e.icon_url);
                got.push(e);
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        assert_eq!(got.len(), 2);
        let arrest = got.iter().find(|e| e.key.ends_with("ACH_FIRST_ARREST")).unwrap();
        assert_ne!(arrest.title, pretty("ACH_FIRST_ARREST"), "o nome veio da Steam");
        assert!(arrest.icon_url.ends_with(".jpg"));
    }

    /// Rede de verdade: `VITRINE_CONQ_REAL=1`.
    #[test]
    #[ignore = "lê a página de conquistas real da comunidade Steam"]
    fn real_community_schema() {
        assert!(std::env::var_os("VITRINE_CONQ_REAL").is_some());
        let html = pagina_de_conquistas(1144200, "brazilian").unwrap();
        let map = parse_community(1144200, &html);
        eprintln!("{} conquistas; ACH_FIRST_ARREST = {:?}; chaves {:?}", map.len(), map.get("ACH_FIRST_ARREST"), map.keys().take(4).collect::<Vec<_>>());
        assert!(map.len() > 20);
        assert!(!map["ACH_FIRST_ARREST"].icon.is_empty());
        let icon = http_get(&map["ACH_FIRST_ARREST"].icon).unwrap();
        assert!(icon.starts_with(&[0xff, 0xd8]));
    }
}

#[cfg(test)]
mod nomes_por_idioma {
    /// Só lê a página pública da Steam. `-- --ignored nomes_em_ingles_e_portugues --nocapture`.
    #[test]
    #[ignore = "usa a rede"]
    fn nomes_em_ingles_e_portugues() {
        let en = super::steam_schema_lang(1091500, "english");
        let pt = super::steam_schema_lang(1091500, "brazilian");
        println!("{} em inglês, {} em português", en.len(), pt.len());
        let mut ids: Vec<_> = en.keys().cloned().collect();
        ids.sort();
        for id in ids.iter().take(4) {
            println!("{id}: {:?} / {:?}", en[id].title, pt.get(id).map(|i| i.title.clone()));
        }
        assert!(!en.is_empty() && en.len() == pt.len());
        // O endereço antigo perdia o idioma: tudo vinha em inglês.
        assert_eq!(en["TheFool"].title, "The Fool");
        assert_eq!(pt["TheFool"].title, "O Louco");
        // O Portal 2: ícones com nome, e em português.
        let portal = super::steam_schema_lang(620, "brazilian");
        assert!(portal.values().all(|i| !i.icon.is_empty()), "todo ícone tem endereço");
        assert_eq!(portal["ACH.SURVIVE_CONTAINER_RIDE"].title, "Bom Dia, Flor do Dia");
    }
}
