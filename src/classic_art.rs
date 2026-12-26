//! Installed Classics artwork. Metadata reads happen during discovery, image work
//! in the sources worker. Neither network nor image decoding enters the frame loop.
//! Format offsets were checked against Xenia's xex2_info.h/stfs_xbox.h and
//! disc_image_device.cc; see docs/CLASSICS-ART.md. No fuzzy cross-platform search.

use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};
use serde::{Deserialize, Serialize};
use std::{
    collections::HashSet,
    fs::File,
    io::{Read, Seek, SeekFrom},
    path::{Path, PathBuf},
    time::{Duration, SystemTime, UNIX_EPOCH},
};

const PREFIX: &str = "vitrine-classic-art:v1:";
const MAX_IMAGE: usize = 8 * 1024 * 1024;
const UNITY: &str = "https://xboxunity.net/Resources/Lib";

#[derive(Debug, Serialize, Deserialize)]
enum Artwork {
    Local {
        path: PathBuf,
        bytes: u64,
        modified: u128,
    },
    Xbox360(u32),
    /// Uma imagem pública (GameTDB), só HTTPS.
    Url(String),
    /// Capa do libretro-thumbnails: o nome certo sai da lista do console.
    Libretro { repo: String, name: String },
    /// Switch pelo Title ID do jogo base: Nintendo e GameTDB (ver `switch_cover`).
    Switch(u64),
    /// A caixa do LaunchBox pelo nome, no console dado (ver `launchbox::Consoles`).
    Caixa { console: String, nome: String },
    /// Candidatas em ordem: a primeira que vier é a capa. Nunca aninhado.
    Any(Vec<Artwork>),
}

const LIBRETRO: &str = "https://raw.githubusercontent.com/libretro-thumbnails";
const GAMETDB: &str = "https://art.gametdb.com";

/// O nome do arquivo como o libretro grava: estes caracteres viram `_`.
fn libretro_clean(name: &str) -> String {
    name.chars()
        .map(|c| if "&*/:`<>?\\|\"".contains(c) { '_' } else { c })
        .collect::<String>()
        .trim()
        .to_string()
}

fn percent(text: &str) -> String {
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

fn unpercent(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            let hex = std::str::from_utf8(&bytes[i + 1..i + 3]).ok();
            if let Some(v) = hex.and_then(|h| u8::from_str_radix(h, 16).ok()) {
                out.push(v);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Só letras e números, minúsculos e sem acento: "NiGHTS into Dreams..." == "nights into
/// dreams", "Pokémon" == "Pokemon".
fn loose(text: &str) -> String {
    text.chars().map(crate::sources::sem_acento).filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect()
}

/// O título sem as marcas entre parênteses e colchetes, coladas nele ou não.
fn bare_title(name: &str) -> &str {
    let end = name.char_indices().find(|(i, c)| *i > 0 && matches!(c, '(' | '[')).map_or(name.len(), |(i, _)| i);
    name[..end].trim()
}

/// O título para comparar: o artigo do fim ("Legend of Zelda, The") e o "and"/"&" não contam,
/// porque cada banco os escreve de um jeito.
fn title_key(name: &str) -> String {
    let bare = bare_title(name).replace('_', " ");
    let title = crate::steam::artigo_na_frente(&bare).unwrap_or(bare);
    loose(&title.split_whitespace().filter(|w| !w.eq_ignore_ascii_case("the") && !w.eq_ignore_ascii_case("and")).collect::<Vec<_>>().join(" "))
}

/// O nome sem o número de catálogo da frente ("0037 - Mario Kart DS").
fn without_number(name: &str) -> Option<&str> {
    let (number, rest) = name.split_once(" - ")?;
    ((3..=5).contains(&number.len()) && number.bytes().all(|b| b.is_ascii_digit())).then_some(rest)
}

/// As regiões das marcas de um nome: "(USA, Europe)", e as letras dos conjuntos antigos,
/// "(UE)". Só regiões: o idioma ("En") e a revisão não dizem de onde é a caixa.
fn regions(name: &str) -> Vec<&'static str> {
    const NAMES: [&str; 20] = [
        "usa", "world", "europe", "japan", "asia", "korea", "china", "taiwan", "brazil", "canada", "australia", "germany", "france", "spain", "italy",
        "united kingdom", "netherlands", "sweden", "russia", "scandinavia",
    ];
    let mut out = Vec::new();
    for tag in name[bare_title(name).len()..].split(['(', ')', '[', ']', ',']).map(str::trim).filter(|t| !t.is_empty()) {
        let lower = tag.to_lowercase();
        if let Some(r) = NAMES.iter().find(|n| **n == lower) {
            out.push(*r);
        } else if tag.len() <= 3 && tag.chars().all(|c| "UEJW".contains(c)) {
            out.extend(tag.chars().map(|c| match c { 'U' => "usa", 'E' => "europe", 'J' => "japan", _ => "world" }));
        }
    }
    out
}

/* O NOME DAS ROMS SEGUE O NO-INTRO/REDUMP ("Crash Bandicoot (USA)"), o mesmo do
 * libretro, mas nem sempre letra por letra ("Nights" x "NiGHTS", marcas a mais
 * como "[!]"). Por isso a candidata é o NOME, e o arquivo certo sai da lista
 * do console (`resolve_libretro`). */
fn libretro(repo: &str, name: &str) -> Vec<Artwork> {
    if name.trim().is_empty() {
        return Vec::new();
    }
    vec![Artwork::Libretro { repo: repo.to_string(), name: name.trim().to_string() }]
}

/// O nome que existe no banco para este, ou `None`.
fn resolve_libretro(index: &[String], name: &str) -> Option<String> {
    let clean = libretro_clean(name);
    if let Some(hit) = index.iter().find(|n| **n == clean) {
        return Some(hit.clone());
    }
    let lower = clean.to_lowercase();
    if let Some(hit) = index.iter().find(|n| n.to_lowercase() == lower) {
        return Some(hit.clone());
    }
    let l = loose(&clean);
    if let Some(hit) = index.iter().find(|n| loose(n) == l) {
        return Some(hit.clone());
    }
    by_title(index, &clean).or_else(|| by_title(index, without_number(&clean)?))
}

fn by_title(index: &[String], clean: &str) -> Option<String> {
    /* SÓ O TÍTULO: entre as versões do mesmo jogo, a da região da ROM, depois
     * USA, World, Europe, Japan; e a mais curta (sem Rev, Beta, Demo). */
    let title = title_key(clean);
    if title.is_empty() {
        return None;
    }
    let mine = regions(clean);
    let european = mine.iter().any(|r| ["germany", "france", "spain", "italy", "united kingdom", "netherlands", "sweden", "scandinavia", "russia", "australia"].contains(r));
    let mut options: Vec<&String> = index.iter().filter(|n| title_key(n) == title).collect();
    let rank = |n: &String| -> (usize, usize) {
        let theirs = regions(n);
        let score = if theirs.iter().any(|r| mine.contains(r)) {
            0
        } else if european && theirs.contains(&"europe") {
            1
        } else {
            ["usa", "world", "europe", "japan"].iter().position(|r| theirs.contains(r)).map_or(9, |i| i + 2)
        };
        let tags = n[bare_title(n).len()..].to_lowercase();
        let bad = ["beta", "demo", "proto", "sample", "kiosk"].iter().any(|b| tags.contains(b)) as usize;
        (score + bad * 10, n.len())
    };
    options.sort_by_key(|n| rank(n));
    options.first().map(|n| (*n).clone())
}

/// A lista de capas de um console, do servidor do libretro, guardada uma semana.
async fn libretro_index(client: &reqwest::Client, root: &Path, repo: &str) -> Option<Vec<String>> {
    let file = root.join(format!("libretro-{repo}.txt"));
    let fresh = file
        .metadata()
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| SystemTime::now().duration_since(t).ok())
        .is_some_and(|age| age < Duration::from_secs(7 * 24 * 3600));
    let guardada = || -> Option<Vec<String>> {
        let text = std::fs::read_to_string(&file).ok()?;
        let names: Vec<String> = text.lines().map(str::to_string).collect();
        (!names.is_empty()).then_some(names)
    };
    if fresh {
        if let Some(names) = guardada() {
            return Some(names);
        }
    }
    let folder = repo.replace("_-_", " - ").replace('_', " ");
    let url = format!("{LIBRETRO_INDEX}/{}/Named_Boxarts/", percent(&folder));
    let mut names = match bounded_get(client, url, 32 * 1024 * 1024).await {
        Some(html) => index_html(&String::from_utf8_lossy(&html)),
        None => Vec::new(),
    };
    /* O SERVIDOR DO LIBRETRO às vezes fica fora ou vazio (dez/2026: a raiz sem
     * nenhuma pasta), e sem a lista nenhum jogo clássico acha capa. A mesma lista
     * sai do próprio repositório, pela API do GitHub. */
    if names.is_empty() {
        let url = format!("{GITHUB_TREES}/{repo}/git/trees/master:Named_Boxarts");
        if let Some(json) = bounded_get(client, url, 32 * 1024 * 1024).await {
            names = index_github(&json);
        }
    }
    if names.is_empty() {
        // Os dois fora: a lista velha ainda acerta quase tudo.
        return guardada();
    }
    let _ = std::fs::create_dir_all(root);
    let _ = std::fs::write(&file, names.join("\n"));
    Some(names)
}

/// Os nomes da página de pasta do servidor do libretro.
fn index_html(html: &str) -> Vec<String> {
    html.split("href=\"")
        .skip(1)
        .filter_map(|part| part.split('"').next())
        .filter(|href| href.ends_with(".png") && !href.contains('/'))
        .map(|href| unpercent(href.trim_end_matches(".png")))
        .collect()
}

/// Os nomes da árvore do GitHub. O atalho (modo 120000) entra: é a versão da região que usa
/// a mesma caixa de outra, e `one` segue até a imagem.
fn index_github(json: &[u8]) -> Vec<String> {
    let Ok(doc) = serde_json::from_slice::<serde_json::Value>(json) else { return Vec::new() };
    let Some(tree) = doc["tree"].as_array() else { return Vec::new() };
    tree.iter()
        .filter(|e| e["type"] == "blob")
        .filter_map(|e| e["path"].as_str()?.strip_suffix(".png"))
        .filter(|n| !n.is_empty() && !n.contains('/'))
        .map(str::to_string)
        .collect()
}

const GITHUB_TREES: &str = "https://api.github.com/repos/libretro-thumbnails";

const LIBRETRO_INDEX: &str = "https://thumbnails.libretro.com";

/// Um campo de texto do PARAM.SFO (ex.: `CATEGORY`).
pub fn sfo_campo(path: &Path, chave: &[u8]) -> Option<String> {
    let mut file = File::open(path).ok()?;
    let size = file.metadata().ok()?.len();
    if size > 64 * 1024 {
        return None;
    }
    let data = read_at(&mut file, 0, size as usize, 64 * 1024)?;
    if data.get(..4)? != b"\0PSF" {
        return None;
    }
    let keys = le(&data, 8)? as usize;
    let values = le(&data, 12)? as usize;
    let count = le(&data, 16)? as usize;
    for n in 0..count.min(256) {
        let entry = data.get(20 + n * 16..20 + n * 16 + 16)?;
        let key_at = keys + u16::from_le_bytes([entry[0], entry[1]]) as usize;
        let len = le(entry, 4)? as usize;
        let value_at = values + le(entry, 12)? as usize;
        let key_end = data.get(key_at..)?.iter().position(|&b| b == 0)? + key_at;
        if &data[key_at..key_end] == chave {
            let value = data.get(value_at..value_at.checked_add(len)?)?;
            return Some(String::from_utf8_lossy(value).trim_end_matches('\0').trim().to_string());
        }
    }
    None
}

/// `TITLE_ID` e `TITLE` do PARAM.SFO de um jogo de PS3.
pub(crate) fn param_sfo(path: &Path) -> Option<(String, String)> {
    let mut file = File::open(path).ok()?;
    let size = file.metadata().ok()?.len();
    if size > 64 * 1024 {
        return None;
    }
    let data = read_at(&mut file, 0, size as usize, 64 * 1024)?;
    if data.get(..4)? != b"\0PSF" {
        return None;
    }
    let keys = le(&data, 8)? as usize;
    let values = le(&data, 12)? as usize;
    let count = le(&data, 16)? as usize;
    let (mut id, mut title) = (None, None);
    for n in 0..count.min(256) {
        let entry = data.get(20 + n * 16..20 + n * 16 + 16)?;
        let key_at = keys + u16::from_le_bytes([entry[0], entry[1]]) as usize;
        let len = le(entry, 4)? as usize;
        let value_at = values + le(entry, 12)? as usize;
        let key_end = data.get(key_at..)?.iter().position(|&b| b == 0)? + key_at;
        let value = data.get(value_at..value_at.checked_add(len)?)?;
        let text = String::from_utf8_lossy(value).trim_end_matches('\0').trim().to_string();
        match &data[key_at..key_end] {
            b"TITLE_ID" => id = Some(text),
            b"TITLE" => title = Some(text),
            _ => {}
        }
    }
    let id = id.filter(|i| i.len() == 9 && i.bytes().all(|b| b.is_ascii_alphanumeric()))?;
    Some((id, title.unwrap_or_default()))
}

/// Title ID de um jogo de Switch: o `[0100…]` do nome do arquivo (o padrão de
/// quem distribui) ou, num NSP, o ticket dentro dele (`<rights id>.tik`, cujos
/// 16 primeiros dígitos são o Title ID). Atualização vira o jogo base.
pub(crate) fn switch_title_id(path: &Path) -> Option<u64> {
    let hex16 = |text: &str| -> Option<u64> {
        let bytes = text.as_bytes();
        (0..bytes.len().saturating_sub(15)).find_map(|i| {
            let part = text.get(i..i + 16)?;
            let starts = i == 0 || !bytes[i - 1].is_ascii_hexdigit();
            let ends = bytes.get(i + 16).is_none_or(|b| !b.is_ascii_hexdigit());
            (starts && ends && (part.starts_with("01") || part.starts_with("04")) && part.bytes().all(|b| b.is_ascii_hexdigit()))
                .then(|| u64::from_str_radix(part, 16).ok())
                .flatten()
        })
    };
    let base = |id: u64| id & !0xFFF;
    let name = path.file_name()?.to_string_lossy();
    if let Some(id) = hex16(&name) {
        return Some(base(id));
    }
    let mut file = File::open(path).ok()?;
    let head = read_at(&mut file, 0, 16, 16)?;
    if &head[..4] != b"PFS0" {
        return None;
    }
    let count = le(&head, 4)? as usize;
    let table = le(&head, 8)? as usize;
    if count > 4096 || table > 1024 * 1024 {
        return None;
    }
    let names = read_at(&mut file, 16 + count as u64 * 24, table, 1024 * 1024)?;
    String::from_utf8_lossy(&names)
        .split('\0')
        .filter(|n| n.to_ascii_lowercase().ends_with(".tik") && n.len() == 36)
        .find_map(|n| n.get(..16).and_then(|h| hex16(h)))
        .map(base)
}

/* A CAPA DO SWITCH, na ordem do que é mais bonito e mais certo:
 * 1. a busca oficial da Nintendo Europa pelo Title ID: quando o jogo tem a
 *    foto da caixa ("05_packshots"), é ela — a capa em pé, oficial;
 * 2. o GameTDB pelo código de produto que a própria Nintendo informou
 *    (HAC-P-AAAAA → AAAAA): capa de caixa, e 404 quando não tem;
 * 3. a arte quadrada oficial da Nintendo, encaixada sem cortar.
 * O documento do Switch 2 do mesmo jogo fica por último: a capa é outra. */
async fn switch_cover(client: &reqwest::Client, id: u64) -> Option<Vec<u8>> {
    let query = format!(
        "{NINTENDO_SEARCH}?q=*&fq=application_id_s:{id:016x}%20AND%20type:GAME&rows=8&wt=json"
    );
    let data = bounded_get(client, query, 1024 * 1024).await?;
    let json: serde_json::Value = serde_json::from_slice(&data).ok()?;
    let mut docs: Vec<&serde_json::Value> = json["response"]["docs"].as_array()?.iter().collect();
    docs.sort_by_key(|d| d["system_type"].to_string().contains("nintendoswitch2"));
    let image = |d: &serde_json::Value, field: &str| -> Option<String> {
        d[field].as_str().filter(|u| u.starts_with("https://www.nintendo.com/")).map(str::to_string)
    };
    let picture = |b: Vec<u8>| (b.starts_with(b"\x89PNG") || b.starts_with(&[0xff, 0xd8])).then_some(b);
    for doc in &docs {
        if let Some(url) = image(doc, "image_url").filter(|u| u.contains("/05_packshots/")) {
            if let Some(b) = bounded_get(client, url, MAX_IMAGE).await.and_then(picture) {
                return Some(b);
            }
        }
    }
    for doc in &docs {
        let codes = doc["product_code_txt"].as_array().into_iter().flatten().filter_map(|c| c.as_str());
        for code in codes.filter(|c| c.len() == 9 && c.starts_with("HAC")) {
            let Some(short) = code.get(4..) else { continue };
            if !short.bytes().all(|b| b.is_ascii_alphanumeric()) {
                continue;
            }
            for region in ["US", "EN", "JA"] {
                let url = format!("{GAMETDB}/switch/cover/{region}/{short}.jpg");
                if let Some(b) = bounded_get(client, url, MAX_IMAGE).await.and_then(picture) {
                    return Some(b);
                }
            }
        }
    }
    for doc in &docs {
        for field in ["image_url_sq_s", "image_url"] {
            if let Some(url) = image(doc, field) {
                if let Some(b) = bounded_get(client, url, MAX_IMAGE).await.and_then(picture) {
                    return Some(b);
                }
            }
        }
    }
    None
}

const NINTENDO_SEARCH: &str = "https://searching.nintendo-europe.com/en/select";

/// Só letras e números, minúsculas: "The Legend of Zelda: Ocarina of Time" casa com
/// "the legend of zelda ocarina of time".
fn chave_nome(t: &str) -> String {
    t.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect()
}

/// A capa de um jogo de Switch 2 pelo NOME, na busca da Nintendo (só entradas
/// `nintendoswitch2`). Devolve o endereço da imagem (caixa, senão a quadrada).
/// `Err`: a Nintendo não respondeu. `Ok(None)`: respondeu e não tem o jogo.
pub async fn capa_switch_2_por_nome(titulo: &str) -> Result<Option<String>, ()> {
    let alvo = chave_nome(titulo);
    if alvo.len() < 3 {
        return Ok(None);
    }
    let client = reqwest::Client::builder().timeout(Duration::from_secs(20)).build().map_err(|_| ())?;
    let url = format!(
        "{NINTENDO_SEARCH}?q={}&fq=type:GAME%20AND%20system_type:nintendoswitch2&rows=20&wt=json",
        percent(titulo)
    );
    let data = bounded_get(&client, url, 2 * 1024 * 1024).await.ok_or(())?;
    let json: serde_json::Value = serde_json::from_slice(&data).map_err(|_| ())?;
    let docs: Vec<&serde_json::Value> = json["response"]["docs"].as_array().ok_or(())?.iter().collect();
    let nome = |d: &serde_json::Value| chave_nome(d["title"].as_str().unwrap_or_default());
    // Nome igual primeiro; senão um que contenha o outro (subtítulos, "Edition").
    let doc = docs.iter().find(|d| nome(d) == alvo)
        .or_else(|| docs.iter().find(|d| { let n = nome(d); !n.is_empty() && (n.contains(&alvo) || alvo.contains(&n)) }));
    let Some(doc) = doc else { return Ok(None) };
    let imagem = |campo: &str| doc[campo].as_str().filter(|u| u.starts_with("https://www.nintendo.com/")).map(str::to_string);
    Ok(imagem("image_url").filter(|u| u.contains("/05_packshots/"))
        .or_else(|| imagem("image_url_sq_s"))
        .or_else(|| imagem("image_url")))
}

/// Região do GameTDB pelo prefixo do código do disco.
fn gametdb_region(serial: &str) -> &'static str {
    match serial.as_bytes().get(2..4) {
        Some(b"ES") | Some(b"EM") => "EN",
        Some(b"JS") | Some(b"JM") | Some(b"AS") | Some(b"KS") => "JA",
        _ => "US",
    }
}

pub fn is_key(key: &str) -> bool {
    key.starts_with(PREFIX)
}

fn encode(art: &Artwork) -> String {
    format!(
        "{PREFIX}{}",
        URL_SAFE_NO_PAD.encode(serde_json::to_vec(art).unwrap_or_default())
    )
}

fn decode(key: &str) -> Option<Artwork> {
    if key.len() > 32768 {
        return None;
    }
    serde_json::from_slice(&URL_SAFE_NO_PAD.decode(key.strip_prefix(PREFIX)?).ok()?).ok()
}

fn local(path: &Path) -> Option<Artwork> {
    let meta = path.metadata().ok()?;
    if !meta.is_file() || meta.len() == 0 || meta.len() > MAX_IMAGE as u64 {
        return None;
    }
    Some(Artwork::Local {
        path: path.canonicalize().ok()?,
        bytes: meta.len(),
        modified: meta
            .modified()
            .ok()?
            .duration_since(UNIX_EPOCH)
            .ok()?
            .as_nanos(),
    })
}

/// Sidecars are tied to a ROM basename. Generic cover.jpg is only used beside
/// default.xex / PS3_GAME, never for all ROMs in a shared folder.
pub fn key(game: &crate::emulators::Game) -> String {
    use crate::emulators::System;
    if !game.rom.is_file() {
        return String::new();
    }
    for extension in ["cover.png", "cover.jpg", "cover.jpeg", "png", "jpg", "jpeg"] {
        if let Some(art) = local(&game.rom.with_extension(extension)) {
            return encode(&art);
        }
    }
    let parent = game.rom.parent().unwrap_or(Path::new(""));
    let per_game = match game.system {
        System::Ps3
            if parent
                .file_name()
                .is_some_and(|v| v.eq_ignore_ascii_case("USRDIR")) =>
        {
            parent.parent()
        }
        System::Xbox360
            if game
                .rom
                .file_name()
                .is_some_and(|v| v.eq_ignore_ascii_case("default.xex")) =>
        {
            Some(parent)
        }
        _ => None,
    };
    if let Some(root) = per_game {
        for name in ["cover.png", "cover.jpg", "cover.jpeg"] {
            if let Some(art) = local(&root.join(name)) {
                return encode(&art);
            }
        }
    }
    /* SEM IMAGEM LOCAL, A CAPA OFICIAL DA INTERNET, por código antes de nome:
     * - Xbox 360: XboxUnity pelo Title ID (o mesmo do Aurora), depois libretro;
     * - PS3: GameTDB pelo TITLE_ID do PARAM.SFO, depois libretro, e o ICON0
     *   do próprio jogo só por último (é um ícone deitado, não uma capa);
     * - PS1 e PS2: libretro pelo nome da ROM;
     * - Switch: Nintendo e GameTDB pelo Title ID (ver `switch_cover`). */
    // `EBOOT.PBP` é o nome de todos: o do jogo é o da pasta.
    let stem = crate::download::sem_porcento(&game.rom.file_stem().unwrap_or_default().to_string_lossy());
    let stem = if stem.eq_ignore_ascii_case("eboot") { game.name.clone() } else { stem };
    let mut any = Vec::new();
    match game.system {
        System::Xbox360 => {
            if let Some(id) = title_id(&game.rom) {
                any.push(Artwork::Xbox360(id));
            }
            let name = if per_game.is_some() { game.name.clone() } else { stem };
            any.extend(libretro("Microsoft_-_Xbox_360", &name));
        }
        System::Ps3 => {
            let root = per_game.unwrap_or(parent);
            let sfo = param_sfo(&root.join("PARAM.SFO"));
            if let Some((serial, _)) = &sfo {
                any.push(Artwork::Url(format!(
                    "{GAMETDB}/ps3/cover/{}/{serial}.jpg",
                    gametdb_region(serial)
                )));
            }
            let title = sfo.map(|(_, t)| t).filter(|t| !t.is_empty()).unwrap_or_else(|| game.name.clone());
            any.extend(libretro("Sony_-_PlayStation_3", &title));
            if let Some(icon) = local(&root.join("ICON0.PNG")) {
                any.push(icon);
            }
        }
        System::Ps1 => any.extend(libretro("Sony_-_PlayStation", &stem)),
        System::Ps2 => any.extend(libretro("Sony_-_PlayStation_2", &stem)),
        System::Switch | System::Switch2 => {
            if let Some(id) = switch_title_id(&game.rom) {
                any.push(Artwork::Switch(id));
            }
            // Sem o ID no nome do arquivo (ou sem o jogo na Nintendo), a caixa pelo nome.
            any.push(Artwork::Caixa { console: game.system.label().into(), nome: game.name.clone() });
        }
        // Os retrô: o banco do próprio RetroArch, pelo nome da ROM (No-Intro/Redump).
        retro => {
            if let Some(info) = crate::retro::info(retro) {
                any.extend(libretro(info.thumbnails, &stem));
            }
        }
    }
    match any.len() {
        0 => String::new(),
        1 => encode(&any.remove(0)),
        _ => encode(&Artwork::Any(any)),
    }
}

fn be(bytes: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_be_bytes(
        bytes.get(at..at.checked_add(4)?)?.try_into().ok()?,
    ))
}
fn le(bytes: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(
        bytes.get(at..at.checked_add(4)?)?.try_into().ok()?,
    ))
}
fn valid_id(id: u32) -> Option<u32> {
    (id != 0 && id != u32::MAX).then_some(id)
}

fn read_at(file: &mut File, offset: u64, size: usize, limit: usize) -> Option<Vec<u8>> {
    if size > limit || offset.checked_add(size as u64)? > file.metadata().ok()?.len() {
        return None;
    }
    let mut bytes = vec![0; size];
    file.seek(SeekFrom::Start(offset)).ok()?;
    file.read_exact(&mut bytes).ok()?;
    Some(bytes)
}

fn xex_id(file: &mut File, base: u64, length: u64) -> Option<u32> {
    if length < 24 {
        return None;
    }
    let h = read_at(file, base, 24, 24)?;
    if &h[..3] != b"XEX" || !b"21%-?0".contains(&h[3]) {
        return None;
    }
    let header_size = be(&h, 8)? as u64;
    let count = be(&h, 20)? as usize;
    if count > 4096 || header_size > length || header_size < 24 + count as u64 * 8 {
        return None;
    }
    let entries = read_at(file, base.checked_add(24)?, count * 8, 32768)?;
    for entry in entries.chunks_exact(8) {
        if be(entry, 0)? == 0x0004_0006 {
            let offset = be(entry, 4)? as u64;
            if offset < 24 + count as u64 * 8 || offset.checked_add(24)? > header_size {
                return None;
            }
            return valid_id(be(&read_at(file, base.checked_add(offset)?, 24, 24)?, 12)?);
        }
    }
    None
}

/// Root directory only, iterative and bounded: corrupt links cannot recurse,
/// loop forever, or make an ISO-sized allocation. All extents stay inside file.
fn disc_xex(root: &[u8]) -> Option<(u32, u32)> {
    let mut pending = vec![0usize];
    let mut seen = HashSet::new();
    while let Some(at) = pending.pop() {
        if !seen.insert(at) || seen.len() > 8192 {
            return None;
        }
        let node = root.get(at..at.checked_add(14)?)?;
        let name = root.get(at + 14..at + 14 + node[13] as usize)?;
        if node[12] & 0x10 == 0 && name.eq_ignore_ascii_case(b"default.xex") {
            return Some((le(node, 4)?, le(node, 8)?));
        }
        for field in [0, 2] {
            let ordinal = u16::from_le_bytes([node[field], node[field + 1]]) as usize;
            if ordinal != 0 {
                pending.push(ordinal * 4);
            }
        }
    }
    None
}

pub(crate) fn title_id(path: &Path) -> Option<u32> {
    let mut file = File::open(path).ok()?;
    let size = file.metadata().ok()?.len();
    let magic = read_at(&mut file, 0, 4, 4)?;
    if &magic[..3] == b"XEX" {
        return xex_id(&mut file, 0, size);
    }
    if matches!(magic.as_slice(), b"CON " | b"LIVE" | b"PIRS") {
        // XContentHeader 0x344 + metadata execution info 0x10 + title id 0x0c.
        if size < 0x971a {
            return None;
        }
        return valid_id(be(&read_at(&mut file, 0x360, 4, 4)?, 0)?);
    }
    // XGD2/XGD3 and extracted XDVDFS. Deliberately not original-Xbox XGD1.
    for base in [0u64, 0x0208_0000, 0x0fd9_0000] {
        let Some(desc) = read_at(&mut file, base + 0x10000, 28, 28) else {
            continue;
        };
        if &desc[..20] != b"MICROSOFT*XBOX*MEDIA" {
            continue;
        }
        let start = base.checked_add(le(&desc, 20)? as u64 * 2048)?;
        let root = read_at(&mut file, start, le(&desc, 24)? as usize, 256 * 1024)?;
        let (sector, length) = disc_xex(&root)?;
        let at = base.checked_add(sector as u64 * 2048)?;
        if at.checked_add(length as u64)? > size {
            return None;
        }
        return xex_id(&mut file, at, length as u64);
    }
    None
}

fn number(value: &serde_json::Value) -> Option<f64> {
    value
        .as_f64()
        .or_else(|| value.as_str()?.parse::<f64>().ok())
        .filter(|v| v.is_finite())
}
fn pick_cover(data: &[u8]) -> Option<u32> {
    let value: serde_json::Value = serde_json::from_slice(data).ok()?;
    value
        .get("Covers")?
        .as_array()?
        .iter()
        .filter_map(|item| {
            let id = item
                .get("CoverID")
                .and_then(|v| v.as_u64().or_else(|| v.as_str()?.parse().ok()))?;
            if id == 0 || id > u32::MAX as u64 {
                return None;
            }
            Some((
                id as u32,
                number(&item["Official"]).unwrap_or(0.0) == 1.0,
                number(&item["Rating"]).unwrap_or(0.0),
                item["UploadedDate"].as_str().unwrap_or(""),
            ))
        })
        .max_by(|a, b| {
            a.1.cmp(&b.1)
                .then(a.2.total_cmp(&b.2))
                .then(a.3.cmp(b.3))
                .then(a.0.cmp(&b.0))
        })
        .map(|row| row.0)
}

/* PEDIDOS SEM RESPOSTA CERTA: a rede fora (a Tungsten aberta no login, antes do
 * Wi-Fi), o servidor caído ou o limite da API. A falta de capa só é marcada quando
 * nenhum pedido falhou assim. ANTES, abrir sem rede deixava todos os Clássicos sem
 * capa por um dia inteiro. */
static INCERTOS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

fn incerto() {
    INCERTOS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
}

async fn bounded_get(client: &reqwest::Client, url: String, limit: usize) -> Option<Vec<u8>> {
    // Same courtesy spacing as the existing XboxUnity integration, one request
    // at a time. Timeout includes body reads; no tokens/cookies are involved.
    tokio::time::sleep(Duration::from_millis(350)).await;
    let Ok(mut response) = client.get(url).send().await else {
        incerto();
        return None;
    };
    let status = response.status();
    if status.is_client_error() || status.is_server_error() {
        // 404 é resposta: não tem. Servidor caído, recusa (403) e limite (429) não são.
        if status != reqwest::StatusCode::NOT_FOUND && status != reqwest::StatusCode::GONE {
            incerto();
        }
        return None;
    }
    if response.content_length().is_some_and(|n| n > limit as u64) {
        return None;
    }
    let mut bytes = Vec::new();
    loop {
        let chunk = match response.chunk().await {
            Ok(Some(chunk)) => chunk,
            Ok(None) => break,
            Err(_) => {
                incerto();
                return None;
            }
        };
        if bytes.len().checked_add(chunk.len())? > limit {
            return None;
        }
        bytes.extend_from_slice(&chunk);
    }
    Some(bytes)
}

/// O console do repositório de capas do libretro.
fn console_do_repo(repo: &str) -> Option<&'static str> {
    use crate::emulators::System;
    match repo {
        "Sony_-_PlayStation" => Some(System::Ps1.label()),
        "Sony_-_PlayStation_2" => Some(System::Ps2.label()),
        "Sony_-_PlayStation_3" => Some(System::Ps3.label()),
        "Microsoft_-_Xbox_360" => Some(System::Xbox360.label()),
        _ => System::ALL.into_iter().find(|s| crate::retro::info(*s).is_some_and(|r| r.thumbnails == repo)).map(System::label),
    }
}

/// As candidatas de uma chave, com a caixa do LaunchBox depois da do libretro: a ROM com o
/// nome em português, ou de uma versão que o libretro não tem, ficava sem capa nenhuma. Ela é
/// posta aqui, e não na chave, para as capas que já estão no disco continuarem valendo.
fn candidates(art: Artwork) -> Vec<Artwork> {
    let mut list = match art {
        Artwork::Any(list) => list,
        single => vec![single],
    };
    let extra = list.iter().find_map(|a| match a {
        Artwork::Libretro { repo, name } => {
            let nome = without_number(name).unwrap_or(name).to_string();
            console_do_repo(repo).map(|c| Artwork::Caixa { console: c.into(), nome })
        }
        _ => None,
    });
    if let Some(extra) = extra {
        // O ícone do próprio jogo (PS3) continua por último.
        let at = list.iter().position(|a| matches!(a, Artwork::Local { .. })).unwrap_or(list.len());
        list.insert(at, extra);
    }
    list
}

/// Os bancos já abertos nesta passada.
#[derive(Default)]
struct Banks {
    libretro: std::collections::HashMap<String, Vec<String>>,
    caixas: Option<Option<crate::launchbox::Consoles>>,
}

/// O alvo de um atalho do repositório: o raw dele traz o caminho da imagem, e não a imagem.
fn link_target(bytes: &[u8]) -> Option<String> {
    let text = std::str::from_utf8(bytes.get(..bytes.len().min(512))?).ok()?.trim();
    let name = text.rsplit('/').next()?.strip_suffix(".png")?;
    (bytes.len() < 512 && !name.is_empty() && !name.contains(['\n', '\\'])).then(|| name.to_string())
}

/// Uma candidata: os bytes e se é a capa dobrada do Xbox 360 (frente à direita).
async fn one(
    art: &Artwork,
    client: Option<&reqwest::Client>,
    root: &Path,
    banks: &mut Banks,
) -> Option<(Vec<u8>, bool)> {
    match art {
        Artwork::Libretro { repo, name } => {
            let client = client?;
            if !banks.libretro.contains_key(repo) {
                let list = libretro_index(client, root, repo).await.unwrap_or_default();
                banks.libretro.insert(repo.clone(), list);
            }
            let index = banks.libretro.get(repo)?;
            if index.is_empty() {
                // Sem a lista do console (as duas fontes fora) não se sabe se a capa existe.
                incerto();
                return None;
            }
            let mut exact = resolve_libretro(index, name)?;
            for _ in 0..3 {
                let url = format!("{LIBRETRO}/{repo}/master/Named_Boxarts/{}.png", percent(&exact));
                let bytes = bounded_get(client, url, MAX_IMAGE).await?;
                if bytes.starts_with(b"\x89PNG") {
                    return Some((bytes, false));
                }
                exact = link_target(&bytes)?;
            }
            None
        }
        Artwork::Caixa { console, nome } => {
            let client = client?;
            // `root` é a pasta das capas; os índices ficam ao lado dela.
            let boxes = banks.caixas.get_or_insert_with(|| crate::launchbox::Consoles::load(root.parent()?));
            let url = boxes.as_ref()?.cover(nome, console)?;
            let bytes = bounded_get(client, url, MAX_IMAGE).await?;
            (bytes.starts_with(b"\x89PNG") || bytes.starts_with(&[0xff, 0xd8])).then_some((bytes, false))
        }
        Artwork::Local { path, bytes, modified } => {
            let (path_copy, bytes, modified) = (path.clone(), *bytes, *modified);
            tokio::task::spawn_blocking(move || {
                // Revalidate the stamp: never publish newer bytes under an old key.
                let Artwork::Local { bytes: current, modified: stamp, .. } = local(&path_copy)? else {
                    return None;
                };
                if current != bytes || stamp != modified {
                    return None;
                }
                let mut out = Vec::new();
                File::open(path_copy).ok()?.take(MAX_IMAGE as u64 + 1).read_to_end(&mut out).ok()?;
                (out.len() as u64 == bytes).then_some((out, false))
            })
            .await
            .ok()
            .flatten()
        }
        Artwork::Xbox360(id) => {
            let client = client?;
            let cover = bounded_get(client, format!("{UNITY}/CoverInfo.php?titleid={id:08X}"), 1024 * 1024)
                .await
                .and_then(|b| pick_cover(&b))?;
            bounded_get(client, format!("{UNITY}/Cover.php?size=large&cid={cover}"), MAX_IMAGE)
                .await
                .map(|b| (b, true))
        }
        Artwork::Switch(id) => switch_cover(client?, *id).await.map(|b| (b, false)),
        Artwork::Url(url) if url.starts_with(LIBRETRO) || url.starts_with(GAMETDB) => {
            let bytes = bounded_get(client?, url.clone(), MAX_IMAGE).await?;
            // Só imagem de verdade: PNG ou JPEG pela assinatura.
            (bytes.starts_with(b"\x89PNG") || bytes.starts_with(&[0xff, 0xd8])).then_some((bytes, false))
        }
        _ => None,
    }
}

/// Runs on the sources worker, uses the same raw BC7 cache consumed by DX12 /
/// DirectStorage. Cached items do not create HTTP requests or decode images.
pub async fn fetch<F: FnMut(usize, usize)>(
    keys: &[String],
    root: PathBuf,
    mut progress: F,
) -> usize {
    let cache = crate::covers::Cache::at(root.clone());
    let mut seen = HashSet::new();
    let pending: Vec<_> = keys
        .iter()
        .filter(|k| is_key(k) && seen.insert(k.as_str()) && !cache.has(k))
        .collect();
    if pending.is_empty() { return 0; }
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(20))
        // A API do GitHub recusa pedido sem nome de programa.
        .user_agent(concat!("Vitrine/", env!("CARGO_PKG_VERSION")))
        .redirect(reqwest::redirect::Policy::custom(|attempt| {
            if attempt.previous().len() < 3
                && attempt.url().scheme() == "https"
                && matches!(
                    attempt.url().host_str(),
                    Some("xboxunity.net" | "www.xboxunity.net" | "raw.githubusercontent.com" | "art.gametdb.com" | "thumbnails.libretro.com"
                        | "searching.nintendo-europe.com" | "www.nintendo.com" | "images.launchbox-app.com")
                )
            {
                attempt.follow()
            } else {
                attempt.stop()
            }
        }))
        .build()
        .ok();
    let mut ready = 0;
    let mut banks = Banks::default();
    // Um índice de caixas novo responde o que o de antes não tinha: a falta antiga não vale.
    let indice = root.parent().and_then(|p| crate::launchbox::consoles_path(p).metadata().ok()?.modified().ok());
    for key in &pending {
        let Some(art) = decode(key) else { continue };
        /* A marca mudou de nome com a regra acima: as antigas foram gravadas também
         * quando a rede ou o servidor do libretro estavam fora, e seguravam a capa. */
        let nome = crate::covers::Cache::file_name(key);
        let _ = std::fs::remove_file(root.join(format!("{nome}.unity-retry")));
        let miss = root.join(format!("{nome}.classico-sem-capa"));
        let remote = !matches!(art, Artwork::Local { .. });
        /* A falta de capa também se lembra: 15 minutos para o XboxUnity, que às
         * vezes demora; um dia para os bancos estáticos, onde a falta é falta. */
        let list = candidates(art);
        let wait = if list.iter().any(|a| matches!(a, Artwork::Xbox360(_))) { 15 * 60 } else { 24 * 60 * 60 };
        if remote
            && miss
                .metadata()
                .and_then(|m| m.modified())
                .ok()
                .filter(|t| indice.is_none_or(|i| *t >= i))
                .and_then(|t| SystemTime::now().duration_since(t).ok())
                .is_some_and(|elapsed| elapsed < Duration::from_secs(wait))
        {
            continue;
        }
        let antes = INCERTOS.load(std::sync::atomic::Ordering::Relaxed);
        let mut stored = false;
        /* A IMAGEM QUE NÃO ABRE NÃO ENCERRA A BUSCA: a capa quebrada do primeiro banco
         * deixava o jogo sem capa por um dia, com a dos outros à mão. */
        for candidate in &list {
            let Some((bytes, jacket)) = one(candidate, client.as_ref(), &root, &mut banks).await else { continue };
            let key_owned = (*key).clone();
            let cache_root = root.clone();
            stored = tokio::task::spawn_blocking(move || {
                let _com = crate::covers::ImageCom::new();
                let rgba = crate::covers::decode_fitted(
                    &bytes,
                    crate::covers::COVER_WIDTH,
                    crate::covers::COVER_HEIGHT,
                    jacket,
                )
                .ok()?;
                let blocks = crate::bc7::encode(
                    &rgba,
                    crate::covers::COVER_WIDTH as usize,
                    crate::covers::COVER_HEIGHT as usize,
                );
                crate::covers::Cache::at(cache_root)
                    .put(&key_owned, &blocks)
                    .ok()
            })
            .await
            .ok()
            .flatten()
            .is_some();
            if stored {
                break;
            }
        }
        let certeza = client.is_some() && INCERTOS.load(std::sync::atomic::Ordering::Relaxed) == antes;
        if stored {
            ready += 1;
            let _ = std::fs::remove_file(&miss);
            progress(ready, pending.len());
        } else if remote && certeza {
            crate::covers::marcar_falta(&miss);
        }
    }
    ready
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::emulators::{Game, System};
    struct Temp(PathBuf);
    impl Temp {
        fn new() -> Self {
            static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
            let p = std::env::temp_dir().join(format!(
                "vitrine-classic-art-{}-{}-{}",
                std::process::id(),
                SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .unwrap()
                    .as_nanos(),
                NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
            ));
            std::fs::create_dir_all(&p).unwrap();
            Self(p)
        }
        fn write(&self, name: &str, bytes: &[u8]) -> PathBuf {
            let path = self.0.join(name);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(&path, bytes).unwrap();
            path
        }
    }
    impl Drop for Temp {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }
    fn xex(id: u32) -> Vec<u8> {
        let mut h = vec![0; 128];
        h[..4].copy_from_slice(b"XEX2");
        h[8..12].copy_from_slice(&128u32.to_be_bytes());
        h[20..24].copy_from_slice(&1u32.to_be_bytes());
        h[24..28].copy_from_slice(&0x40006u32.to_be_bytes());
        h[28..32].copy_from_slice(&64u32.to_be_bytes());
        h[76..80].copy_from_slice(&id.to_be_bytes());
        h
    }
    /// Sem imagem local: a chave só aponta para a internet.
    fn remote_only(key: &str) -> bool {
        match decode(key) {
            Some(Artwork::Any(list)) => list.iter().all(|a| matches!(a, Artwork::Url(_) | Artwork::Xbox360(_) | Artwork::Libretro { .. } | Artwork::Caixa { .. })),
            Some(Artwork::Url(_) | Artwork::Xbox360(_) | Artwork::Libretro { .. } | Artwork::Caixa { .. }) => true,
            _ => false,
        }
    }
    fn game(path: PathBuf, system: System) -> Game {
        Game {
            name: "Test title".into(),
            rom: path,
            system,
        }
    }

    #[test]
    fn xex_execution_info_big_endian_and_bounds() {
        let t = Temp::new();
        let mut data = xex(0x4d5307e6);
        let path = t.write("default.xex", &data);
        assert_eq!(title_id(&path), Some(0x4d5307e6));
        data[28..32].copy_from_slice(&0xfffffff0u32.to_be_bytes());
        std::fs::write(&path, &data).unwrap();
        assert_eq!(title_id(&path), None);
        data = xex(0);
        std::fs::write(&path, &data).unwrap();
        assert_eq!(title_id(&path), None);
        for length in 0..128 {
            std::fs::write(&path, &xex(42)[..length]).unwrap();
            assert_eq!(title_id(&path), None);
        }
        data = xex(42);
        data[20..24].copy_from_slice(&u32::MAX.to_be_bytes());
        std::fs::write(&path, &data).unwrap();
        assert_eq!(title_id(&path), None);
    }

    #[test]
    fn god_reads_title_id_from_metadata_not_directory_name() {
        let t = Temp::new();
        let mut data = vec![0; 0x971a];
        data[..4].copy_from_slice(b"LIVE");
        data[0x360..0x364].copy_from_slice(&0x4d5307e6u32.to_be_bytes());
        let path = t.write("12345678/00007000/content", &data);
        assert_eq!(title_id(&path), Some(0x4d5307e6));
        data[..4].copy_from_slice(b"FAKE");
        std::fs::write(path.clone(), &data).unwrap();
        assert_eq!(title_id(&path), None);
    }

    #[test]
    fn iso_walks_root_links_and_validates_xex_extent() {
        let t = Temp::new();
        let mut data = vec![0; 0x13000];
        data[0x10000..0x10014].copy_from_slice(b"MICROSOFT*XBOX*MEDIA");
        data[0x10014..0x10018].copy_from_slice(&34u32.to_le_bytes());
        data[0x10018..0x1001c].copy_from_slice(&128u32.to_le_bytes());
        let root = &mut data[0x11000..0x11080];
        root[2..4].copy_from_slice(&8u16.to_le_bytes());
        root[13] = 1;
        root[14] = b'a';
        root[36..40].copy_from_slice(&36u32.to_le_bytes());
        root[40..44].copy_from_slice(&128u32.to_le_bytes());
        root[45] = 11;
        root[46..57].copy_from_slice(b"default.xex");
        data[0x12000..0x12080].copy_from_slice(&xex(0x4d5307e6));
        let path = t.write("game.iso", &data);
        assert_eq!(title_id(&path), Some(0x4d5307e6));
        data[0x11028..0x1102c].copy_from_slice(&u32::MAX.to_le_bytes());
        std::fs::write(&path, &data).unwrap();
        assert_eq!(title_id(&path), None);
        let mut cycle = vec![0; 64];
        cycle[2] = 8;
        cycle[34] = 8;
        assert_eq!(disc_xex(&cycle), None);
        cycle[2] = 255;
        assert_eq!(disc_xex(&cycle), None);
    }

    #[test]
    fn local_art_is_per_game_and_does_not_change_launch_identity() {
        let t = Temp::new();
        let g = game(t.write("shared/A.chd", b"fixture"), System::Ps2);
        let launch = crate::emulators::target(&g);
        t.write("shared/cover.jpg", b"not for every ROM");
        assert!(remote_only(&key(&g)));
        t.write("shared/A.png", b"first");
        let first = key(&g);
        assert!(is_key(&first));
        t.write("shared/A.png", b"replacement with different size");
        assert_ne!(first, key(&g));
        assert_eq!(launch, crate::emulators::target(&g));
        let other = game(t.write("shared/B.chd", b"fixture"), System::Ps2);
        assert!(remote_only(&key(&other)));
        std::fs::remove_file(&g.rom).unwrap();
        assert!(key(&g).is_empty());
    }

    #[test]
    fn ps3_uses_game_icon_without_parent_directory_leakage() {
        let t = Temp::new();
        let g = game(
            t.write("One/PS3_GAME/USRDIR/EBOOT.BIN", b"fixture"),
            System::Ps3,
        );
        t.write("One/PS3_GAME/ICON0.PNG", b"game icon");
        // O ícone fica por último: antes dele, as capas de verdade da internet.
        let Some(Artwork::Any(list)) = decode(&key(&g)) else { panic!("cadeia") };
        assert!(matches!(list.last(), Some(Artwork::Local { .. })));
        assert!(matches!(list.first(), Some(Artwork::Url(_) | Artwork::Libretro { .. })));
        let other = game(
            t.write("Two/PS3_GAME/USRDIR/EBOOT.BIN", b"fixture"),
            System::Ps3,
        );
        assert!(remote_only(&key(&other)));
    }

    #[test]
    fn malformed_keys_and_cover_metadata_are_rejected() {
        assert!(decode("https://example.org/x.png").is_none());
        assert!(decode(&format!("{PREFIX}{}", "A".repeat(33000))).is_none());
        assert!(pick_cover(b"{\"Covers\":[{\"CoverID\":\"../secret\"}]}").is_none());
        let data = br#"{"Covers":[{"CoverID":"1","Official":"0","Rating":"5"},
            {"CoverID":"2","Official":"1","Rating":null,"UploadedDate":"2026"},
            {"CoverID":"3","Official":"1","Rating":"4","UploadedDate":"2020"}]}"#;
        assert_eq!(pick_cover(data), Some(3));
    }

    #[test]
    fn random_directory_bytes_never_panic() {
        let mut seed = 17u32;
        for length in 0..1024 {
            let bytes: Vec<u8> = (0..length)
                .map(|_| {
                    seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
                    (seed >> 24) as u8
                })
                .collect();
            let _ = disc_xex(&bytes);
            let _ = pick_cover(&bytes);
        }
    }

    #[test]
    fn worker_imports_local_image_once_and_keeps_bc7_cache() {
        let t = Temp::new();
        let g = game(t.write("Game.chd", b"fixture"), System::Ps1);
        t.write("Game.png", &crate::covers::test_bitmap(32, 32));
        let key = key(&g);
        let cache = t.0.join("cache");
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        let mut pulses = 0;
        assert_eq!(
            rt.block_on(fetch(&[key.clone(), key.clone()], cache.clone(), |_, _| {
                pulses += 1
            })),
            1
        );
        assert_eq!(pulses, 1);
        assert_eq!(
            crate::covers::Cache::at(cache.clone())
                .get(&key)
                .unwrap()
                .len(),
            crate::covers::COVER_BYTES
        );
        assert_eq!(
            rt.block_on(fetch(&[key.clone()], cache.clone(), |_, _| panic!(
                "cached image decoded again"
            ))),
            0
        );
        assert_eq!(
            crate::covers::Cache::at(cache).get(&key).unwrap().len(),
            crate::covers::COVER_BYTES
        );
    }

    fn sfo(id: &str, title: &str) -> Vec<u8> {
        // Duas entradas: TITLE_ID e TITLE, chaves e valores logo depois.
        let keys = b"TITLE_ID\0TITLE\0";
        let (key_at, val_at) = (20 + 32, 20 + 32 + keys.len());
        let mut d = vec![0u8; val_at + 16 + 128];
        d[..4].copy_from_slice(b"\0PSF");
        d[8..12].copy_from_slice(&(key_at as u32).to_le_bytes());
        d[12..16].copy_from_slice(&(val_at as u32).to_le_bytes());
        d[16..20].copy_from_slice(&2u32.to_le_bytes());
        d[key_at..val_at].copy_from_slice(keys);
        for (n, (koff, voff, value)) in [(0u16, 0u32, id), (9, 16, title)].into_iter().enumerate() {
            let e = 20 + n * 16;
            d[e..e + 2].copy_from_slice(&koff.to_le_bytes());
            d[e + 4..e + 8].copy_from_slice(&(value.len() as u32 + 1).to_le_bytes());
            d[e + 12..e + 16].copy_from_slice(&voff.to_le_bytes());
            d[val_at + voff as usize..val_at + voff as usize + value.len()].copy_from_slice(value.as_bytes());
        }
        d
    }

    #[test]
    fn param_sfo_gives_serial_and_title() {
        let t = Temp::new();
        let path = t.write("PARAM.SFO", &sfo("BLUS30443", "Demon's Souls"));
        assert_eq!(param_sfo(&path), Some(("BLUS30443".into(), "Demon's Souls".into())));
        assert_eq!(gametdb_region("BLES00932"), "EN");
        assert_eq!(gametdb_region("BLJM60066"), "JA");
    }

    #[test]
    fn libretro_names_resolve_without_exact_spelling() {
        let index: Vec<String> = [
            "NiGHTS into Dreams... (USA)",
            "NiGHTS into Dreams... (Japan)",
            "Christmas NiGHTS into Dreams... (USA)",
            "Sonic The Hedgehog (USA, Europe)",
            "Sonic The Hedgehog (Japan, Korea)",
            "Sonic The Hedgehog (USA, Europe) (Beta)",
            "Pokemon - Emerald Version (USA, Europe)",
        ]
        .map(String::from)
        .to_vec();
        let r = |n: &str| resolve_libretro(&index, n);
        assert_eq!(r("Nights into Dreams... (USA)").as_deref(), Some("NiGHTS into Dreams... (USA)"));
        assert_eq!(r("NiGHTS into Dreams (Japan)").as_deref(), Some("NiGHTS into Dreams... (Japan)"));
        assert_eq!(r("Sonic the Hedgehog").as_deref(), Some("Sonic The Hedgehog (USA, Europe)"));
        assert_eq!(r("Sonic The Hedgehog (Japan) [!]").as_deref(), Some("Sonic The Hedgehog (Japan, Korea)"));
        assert_eq!(r("Pokemon: Emerald Version (USA, Europe)").as_deref(), Some("Pokemon - Emerald Version (USA, Europe)"));
        assert_eq!(unpercent("Pok%C3%A9mon%2"), "Pokémon%2");
        assert_eq!(r("Jogo Que Nao Existe"), None);
        assert_eq!(unpercent("NiGHTS%20into%20Dreams...%20%28USA%29"), "NiGHTS into Dreams... (USA)");
    }

    #[test]
    fn a_capa_e_a_da_regiao_da_rom_e_o_nome_aceita_as_outras_grafias() {
        let index: Vec<String> = [
            "Legend of Zelda, The - A Link to the Past (USA)",
            "Legend of Zelda, The - A Link to the Past (Germany)",
            "Legend of Zelda, The - A Link to the Past (Europe) (En,Fr,De)",
            "Pokemon - Red Version (USA, Europe)",
            "Ratchet _ Clank (USA)",
            "Mario Kart DS (USA, Australia) (En,Fr,De,Es,It)",
            "Mario Kart DS (Europe) (En,Fr,De,Es,It)",
            "Ys (Japan)",
        ].map(String::from).to_vec();
        let r = |n: &str| resolve_libretro(&index, n);
        assert_eq!(r("The Legend of Zelda - A Link to the Past (U) [!]").as_deref(), Some(index[0].as_str()));
        assert_eq!(r("Legend of Zelda, The - A Link to the Past(Germany)").as_deref(), Some(index[1].as_str()));
        // O idioma não é a região: "(En)" em comum não faz da caixa europeia a da ROM americana.
        assert_eq!(r("Legend of Zelda, The - A Link to the Past (USA) (En) (Rev 1)").as_deref(), Some(index[0].as_str()));
        assert_eq!(r("Legend of Zelda, The - A Link to the Past (France)").as_deref(), Some(index[2].as_str()));
        assert_eq!(r("Pokémon - Red Version (UE)").as_deref(), Some(index[3].as_str()));
        assert_eq!(r("Ratchet and Clank").as_deref(), Some(index[4].as_str()));
        assert_eq!(r("0037 - Mario Kart DS (E)").as_deref(), Some(index[6].as_str()));
        assert_eq!(r("Ys").as_deref(), Some(index[7].as_str()));
        assert_eq!(r("(USA)"), None);
    }

    /// Todo banco do libretro tem o console dele no LaunchBox, e a caixa entra antes do
    /// ícone do jogo.
    #[test]
    fn sem_capa_no_libretro_vale_a_do_launchbox() {
        for s in System::ALL {
            let Some(r) = crate::retro::info(s) else { continue };
            assert_eq!(console_do_repo(r.thumbnails), Some(s.label()));
            assert!(crate::launchbox_fichas::plataforma_do_codigo(s.label()).is_some(), "{s:?}");
        }
        let t = Temp::new();
        let g = game(t.write("One/PS3_GAME/USRDIR/EBOOT.BIN", b"x"), System::Ps3);
        t.write("One/PS3_GAME/ICON0.PNG", b"icone");
        let list = candidates(decode(&key(&g)).unwrap());
        assert!(matches!(&list[list.len() - 2], Artwork::Caixa { console, .. } if console == "PlayStation 3"));
        assert!(matches!(list.last(), Some(Artwork::Local { .. })));
        // Switch sem o ID no nome do arquivo não tinha chave nenhuma.
        assert!(is_key(&key(&game(t.write("Celeste.xci", b"x"), System::Switch))));
    }

    /// A primeira candidata baixa mas não abre: vale a seguinte.
    #[test]
    fn imagem_quebrada_nao_encerra_a_busca() {
        let t = Temp::new();
        let ruim = local(&t.write("a.png", b"nao e imagem")).unwrap();
        let boa = local(&t.write("b.png", &crate::covers::test_bitmap(32, 32))).unwrap();
        let key = encode(&Artwork::Any(vec![ruim, boa]));
        let cache = t.0.join("cache");
        let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        assert_eq!(rt.block_on(fetch(&[key.clone()], cache.clone(), |_, _| {})), 1);
        assert!(crate::covers::Cache::at(cache).get(&key).is_some());
    }

    #[test]
    fn a_lista_sai_do_github_quando_o_servidor_cai() {
        let json = br#"{"sha":"a","tree":[
            {"path":"Crash Bandicoot (USA).png","mode":"100644","type":"blob"},
            {"path":"Crash Bandicoot (Alias).png","mode":"120000","type":"blob"},
            {"path":"Pasta","mode":"040000","type":"tree"},
            {"path":"leia.txt","mode":"100644","type":"blob"},
            {"path":".png","mode":"100644","type":"blob"}
        ],"truncated":false}"#;
        assert_eq!(index_github(json), ["Crash Bandicoot (USA)", "Crash Bandicoot (Alias)"]);
        assert_eq!(link_target(b"Crash Bandicoot (USA).png").as_deref(), Some("Crash Bandicoot (USA)"));
        assert_eq!(link_target(b"../Named_Boxarts/Ico.png\n").as_deref(), Some("Ico"));
        assert_eq!(link_target(b"<html>404</html>"), None);
        assert!(index_github(b"<html>404</html>").is_empty());
        assert!(index_github(br#"{"message":"API rate limit exceeded"}"#).is_empty());
        let html = r#"<a href="?C=N;O=D">x</a><a href="Crash%20Bandicoot%20%28USA%29.png">c</a><a href="sub/x.png">s</a>"#;
        assert_eq!(index_html(html), ["Crash Bandicoot (USA)"]);
    }

    /// Baixa de verdade a capa do Ocarina de Switch 2 (ID 04…) da busca da Nintendo.
    /// `-- --ignored capa_switch_2_de_verdade`.
    #[test]
    #[ignore]
    fn capa_switch_2_de_verdade() {
        let t = Temp::new();
        let rom = t.write("The Legend of Zelda Ocarina of Time [0400486024DEC000][v131072].nup", b"x");
        assert_eq!(switch_title_id(&rom), Some(0x0400486024DEC000));
        let jogo = game(rom, System::Switch2);
        assert!(!key(&jogo).is_empty(), "a chave da capa");
        let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        let client = reqwest::Client::new();
        let capa = rt.block_on(switch_cover(&client, 0x0400486024DEC000)).expect("capa");
        println!("{} bytes, png={} jpg={}", capa.len(), capa.starts_with(b"\x89PNG"), capa.starts_with(&[0xff, 0xd8]));
        std::fs::write(std::env::temp_dir().join("vitrine-capa-ocarina-ns2.jpg"), &capa).unwrap();
    }

    #[test]
    fn switch_title_id_from_name_or_ticket() {
        let t = Temp::new();
        let named = t.write("Zelda BotW [01007EF00011E800][v1.6.0].nsp", b"x");
        assert_eq!(switch_title_id(&named), Some(0x01007EF00011E000));
        assert_eq!(switch_title_id(&t.write("Jogo sem id.xci", b"x")), None);
        // NSP: cabeçalho PFS0 com um .tik na tabela de nomes.
        let names = b"abc.nca\x000100225000FEE0000000000000000000.tik\x00";
        let mut nsp = Vec::new();
        nsp.extend_from_slice(b"PFS0");
        nsp.extend_from_slice(&2u32.to_le_bytes());
        nsp.extend_from_slice(&(names.len() as u32).to_le_bytes());
        nsp.extend_from_slice(&0u32.to_le_bytes());
        nsp.extend_from_slice(&[0u8; 48]);
        nsp.extend_from_slice(names);
        assert_eq!(switch_title_id(&t.write("Blaster.nsp", &nsp)), Some(0x0100225000FEE000));
        // Nunca um hexadecimal no meio de outro maior.
        assert_eq!(switch_title_id(&t.write("x 0100225000FEE000AB.nsp", b"x")), None);
    }

    /// Rede de verdade: `VITRINE_CAPAS_REAL=1`.
    /// A imagem que cada nome de ROM traz, com o banco de onde veio: `VITRINE_CAPAS_REAL` é a
    /// pasta que tem o índice do LaunchBox (só lida), `VITRINE_CAPAS_SAIDA` a das imagens.
    #[test]
    #[ignore = "busca capas reais, por nome de ROM"]
    fn a_capa_de_cada_nome_de_rom() {
        let raiz = PathBuf::from(std::env::var_os("VITRINE_CAPAS_REAL").unwrap()).join("capas");
        let saida = PathBuf::from(std::env::var_os("VITRINE_CAPAS_SAIDA").unwrap());
        std::fs::create_dir_all(&saida).unwrap();
        let t = Temp::new();
        let nomes = [
            (System::Snes, "The Legend of Zelda - A Link to the Past (U) [!].sfc"),
            (System::Snes, "Super Mario World (Europe) (Rev 1).sfc"),
            (System::Snes, "Chrono Trigger (PT-BR).smc"),
            (System::Nes, "Castlevania III - Dracula's Curse (USA).nes"),
            (System::N64, "Zelda - Ocarina of Time.z64"),
            (System::N64, "Legend of Zelda, The - Majora's Mask (Germany).z64"),
            (System::GameBoyAdvance, "Pokémon - Emerald Version (UE).gba"),
            (System::GameBoyAdvance, "1234 - Metroid Fusion (U).gba"),
            (System::Genesis, "Sonic The Hedgehog 2 (World) (Rev A).md"),
            (System::Genesis, "Streets of Rage 2.gen"),
            (System::Ps1, "Final Fantasy VII (USA) (Disc 1).cue"),
            (System::Ps1, "Castlevania - Symphony of the Night (USA).chd"),
            (System::Ps1, "Pepsiman (Traduzido PT-BR).chd"),
            (System::Ps2, "God of War (Europe, Australia) (En,Fr,De,Es,It).iso"),
            (System::Ps2, "Ratchet and Clank (USA).iso"),
            (System::Switch, "Celeste.xci"),
            (System::Switch, "Jogo Que Não Existe Mesmo.xci"),
        ];
        let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        let client = reqwest::Client::builder().user_agent("Vitrine/teste").build().unwrap();
        let mut banks = Banks::default();
        for (n, (system, nome)) in nomes.iter().enumerate() {
            let mut g = game(t.write(nome, b"x"), *system);
            g.name = g.rom.file_stem().unwrap().to_string_lossy().into_owned();
            let achada = decode(&key(&g)).map(candidates).unwrap_or_default().into_iter()
                .find_map(|c| rt.block_on(one(&c, Some(&client), &raiz, &mut banks)).map(|(b, _)| (c, b)));
            match achada {
                Some((c, b)) => {
                    let banco = match c { Artwork::Libretro { .. } => "libretro", Artwork::Caixa { .. } => "launchbox", _ => "outro" };
                    eprintln!("{n:02} {system:?} {nome} -> {banco} {} bytes", b.len());
                    std::fs::write(saida.join(format!("{n:02}.png")), b).unwrap();
                }
                None => eprintln!("{n:02} {system:?} {nome} -> SEM CAPA"),
            }
        }
    }

    #[test]
    #[ignore = "busca capas reais no libretro e no GameTDB"]
    fn real_covers_for_each_system() {
        assert!(std::env::var_os("VITRINE_CAPAS_REAL").is_some());
        let t = Temp::new();
        let mut cases = vec![
            game(t.write("Crash Bandicoot (USA).chd", b"x"), System::Ps1),
            game(t.write("Crash Bandicoot (USA) (Rev 1) [!].cue", b"x"), System::Ps1),
            game(t.write("Shadow of the Colossus (USA).iso", b"x"), System::Ps2),
            game(t.write("Shadow of the Colossus.chd", b"x"), System::Ps2),
        ];
        let ps3 = game(t.write("Demons/PS3_GAME/USRDIR/EBOOT.BIN", b"x"), System::Ps3);
        t.write("Demons/PS3_GAME/PARAM.SFO", &sfo("BLUS30443", "Demon's Souls"));
        cases.push(ps3);
        // Switch: com caixa na Nintendo (BotW), pelo GameTDB (Blaster Master
        // Zero) e só com a arte quadrada (Tears of the Kingdom).
        cases.push(game(t.write("BotW [01007EF00011E000].nsp", b"x"), System::Switch));
        cases.push(game(t.write("Blaster Master Zero [0100225000FEE000].nsp", b"x"), System::Switch));
        cases.push(game(t.write("TotK [0100F2C0115B6000].xci", b"x"), System::Switch));
        let keys: Vec<String> = cases.iter().map(key).collect();
        for (g, k) in cases.iter().zip(&keys) {
            eprintln!("{:?} {} -> {}", g.system, g.rom.display(), match decode(k) { Some(Artwork::Any(l)) => l.len(), Some(_) => 1, None => 0 });
        }
        let cache = t.0.join("cache");
        let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        let got = runtime.block_on(fetch(&keys, cache.clone(), |a, b| eprintln!("capa {a}/{b}")));
        for (g, k) in cases.iter().zip(&keys) {
            eprintln!("{} : {}", g.rom.display(), if crate::covers::Cache::at(cache.clone()).get(k).is_some() { "CAPA" } else { "sem capa" });
        }
        assert_eq!(got, keys.len());
    }
}
