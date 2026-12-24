//! RenoDX na ficha do jogo: achar o mod do jogo e instalar ReShade + addon na pasta dele.
//!
//! A LÓGICA É A DO DLSS 5 LAUNCHER (`xdzleo/dlss5-launcher`, `CatalogService`, `MatchService`,
//! `ReShadeService`, `AddonService`, `ExeLocator`), portada para cá sem a parte neural:
//!
//! - O CATÁLOGO tem duas camadas: o `games-index.json` do RenoDX (máquina, com o appid da Steam)
//!   e a wiki `Mods.md` (a lista humana completa: mods de fork, os genéricos de Unreal e Unity,
//!   o status). A seção "Deprecated" da wiki vira lista negra.
//! - O CASAMENTO é pelo appid quando há (autoritativo: o RE4 de 2005 não herda o mod do remake)
//!   e senão pelo nome normalizado exato, com ou sem sufixo de edição. Nunca por prefixo:
//!   "Dishonored 2" não pode casar com "Dishonored".
//! - O EXECUTÁVEL é o do ranking do ExeLocator: `-Win64-Shipping` primeiro (a Unreal não mente),
//!   quem fala com a GPU, o nome parecido com o do jogo, 64 bits; utilitários e stubs perdem.
//! - O RESHADE é o build com suporte a addon do reshade.me, tirado do ZIP que vem anexado ao
//!   instalador, com a ASSINATURA conferida antes (o certificado do autor, fixado). O nome do
//!   proxy sai da API do executável (imports e, para quem carrega por LoadLibrary, as strings).
//! - Um proxy que não é ReShade nunca é sobrescrito; um ReShade que não fomos nós que pusemos é
//!   guardado como `.renodx-bak` e volta na remoção. Addons "companheiros" ficam.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::time::Duration;

const GAMES_INDEX_URL: &str = "https://clshortfuse.github.io/renodx/games-index.json";
const GAMES_INDEX_BASE: &str = "https://clshortfuse.github.io/renodx/";
const MODS_MD_URL: &str = "https://raw.githubusercontent.com/wiki/clshortfuse/renodx/Mods.md";
const UNREAL_ADDON: &str = "https://clshortfuse.github.io/renodx/renodx-unrealengine.addon64";
const UNITY_ADDON64: &str = "https://notvoosh.github.io/renodx-unity/renodx-unityengine.addon64";
const UNITY_ADDON32: &str = "https://notvoosh.github.io/renodx-unity/renodx-unityengine.addon32";
const CACHE_HORAS: u64 = 12;
const RESHADE_FIXADO: &str = "6.7.3";
/// SHA-256 do certificado que assina os instaladores do ReShade (CN=ReShade, auto-assinado,
/// 2019–2039). Fixa-se o certificado e não o hash do arquivo, que muda a cada versão.
const RESHADE_CERT_SHA256: &str = "445802BCB04E18E4EE6AADC00FB79AC39A17CB5F57B2B34DD69FED9383395790";
const AGENTE: &str = concat!("Tungsten/", env!("CARGO_PKG_VERSION"), " (+https://github.com/xdzleo/vitrine-ao-metal)");

/// Os addons que moram AO LADO do mod do jogo (outro gancho, não os mesmos shaders).
const COMPANHEIROS: &[&str] = &["renodx-neural", "renodx-dlss5", "renodx-dlssfix", "renodx-ue-extended", "renodx-fpslimiter"];

/// Os nomes em que um ReShade pode estar numa pasta de jogo.
const PROXIES: &[&str] = &[
    "dxgi.dll", "d3d12.dll", "d3d11.dll", "d3d10.dll", "d3d9.dll", "d3d8.dll", "opengl32.dll",
    "ddraw.dll", "dinput8.dll", "version.dll", "winmm.dll", "ReShade64.dll", "ReShade32.dll",
];

// ---------------------------------------------------------------- catálogo

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tipo {
    /// Mod feito para este jogo.
    Dedicado,
    /// O mod genérico de Unreal Engine.
    Unreal,
    /// O mod genérico de Unity.
    Unity,
}

#[derive(Clone, Debug)]
pub struct Entrada {
    pub nome: String,
    pub tipo: Tipo,
    pub slug: String,
    /// O `.addon64`/`.addon32` direto; `None` = só pela página (Nexus, Discord).
    pub url: Option<String>,
    /// 32 ou 64; 0 quando não se sabe.
    pub bits: u8,
    pub steam: Option<u32>,
    /// Marcado como funcionando na wiki (senão: em andamento, quebrado ou descontinuado).
    pub funciona: bool,
    pub pagina: Option<String>,
    pub nota: String,
    nomes: HashSet<String>,
}

/// Normalização agressiva do `MatchService`: minúsculo, sem acento, sem parênteses, `&` → and,
/// sem palavras vazias e sem nada que não seja letra ou número.
pub fn normalizar(nome: &str) -> String {
    let mut s = String::with_capacity(nome.len());
    let mut fundo = 0;
    for c in nome.to_lowercase().chars() {
        match c {
            '(' => { fundo += 1; s.push(' '); }
            ')' => { fundo = (fundo - 1).max(0); s.push(' '); }
            _ if fundo > 0 => {}
            '&' => s.push_str(" and "),
            '+' => s.push_str(" plus "),
            'á' | 'à' | 'â' | 'ã' | 'ä' | 'å' => s.push('a'),
            'é' | 'è' | 'ê' | 'ë' => s.push('e'),
            'í' | 'ì' | 'î' | 'ï' => s.push('i'),
            'ó' | 'ò' | 'ô' | 'õ' | 'ö' | 'ø' => s.push('o'),
            'ú' | 'ù' | 'û' | 'ü' => s.push('u'),
            'ç' => s.push('c'),
            'ñ' => s.push('n'),
            c if c.is_alphanumeric() => s.push(c),
            _ => s.push(' '),
        }
    }
    s.split_whitespace().filter(|p| !matches!(*p, "the" | "a" | "an" | "of" | "and")).collect()
}

/// O nome sem os qualificadores de edição do fim ("GOTY", "Definitive Edition", "Remastered"…).
pub fn sem_edicao(nome: &str) -> String {
    let mut palavras: Vec<String> = nome.split_whitespace().map(str::to_string).collect();
    let tira = |p: &[String]| -> Option<usize> {
        let ult = |k: usize| p.len().checked_sub(k).map(|i| p[i].to_lowercase().trim_matches(|c: char| !c.is_alphanumeric()).to_string());
        let um = ult(1)?;
        let dois = ult(2).unwrap_or_default();
        let tres = ult(3).unwrap_or_default();
        let quatro = ult(4).unwrap_or_default();
        const TIPOS: &[&str] = &["definitive", "enhanced", "complete", "deluxe", "ultimate", "gold", "premium", "legendary", "digital", "anniversary", "special", "standard"];
        // "Game of the Year Edition" (5 palavras) e "Game of the Year" (4).
        let cinco = ult(5).unwrap_or_default();
        if um == "edition" && dois == "year" && tres == "the" && quatro == "of" && cinco == "game" { return Some(5); }
        if um == "year" && dois == "the" && tres == "of" && quatro == "game" { return Some(4); }
        if um == "edition" && (TIPOS.contains(&dois.as_str()) || dois == "goty") { return Some(2); }
        if um == "cut" && (dois == "directors" || dois == "director") { return Some(2); }
        if TIPOS.contains(&um.as_str()) || matches!(um.as_str(), "goty" | "remastered" | "remaster" | "redux" | "hd") { return Some(1); }
        None
    };
    for _ in 0..3 {
        match tira(&palavras) {
            Some(n) if n < palavras.len() => { palavras.truncate(palavras.len() - n); }
            _ => break,
        }
    }
    palavras.join(" ")
}

fn semear_nomes(e: &mut Entrada) {
    e.nomes.insert(normalizar(&e.nome));
    for parte in e.nome.split('·') {
        let p = normalizar(parte);
        if p.len() >= 4 { e.nomes.insert(p); }
    }
    let ed = normalizar(&sem_edicao(&e.nome));
    if ed.len() >= 4 { e.nomes.insert(ed); }
    e.nomes.remove("");
}

/// Todos os destinos de link `](url)` de um trecho de markdown.
fn links(md: &str) -> Vec<String> {
    let mut v = Vec::new();
    let mut resto = md;
    while let Some(i) = resto.find("](") {
        let depois = &resto[i + 2..];
        let fim = depois.find(|c: char| c == ')' || c.is_whitespace() || c == '"').unwrap_or(depois.len());
        let url = &depois[..fim];
        if url.starts_with("http") { v.push(url.to_string()); }
        resto = &depois[fim..];
    }
    v
}

/// `[texto](url)` vira `texto`; imagens, emojis `:x:` e entidades HTML saem.
fn limpar(celula: &str) -> String {
    let mut s = String::new();
    let mut resto = celula;
    loop {
        let Some(a) = resto.find('[') else { s.push_str(resto); break };
        let (antes, depois) = resto.split_at(a);
        let imagem = antes.ends_with('!');
        s.push_str(if imagem { &antes[..antes.len() - 1] } else { antes });
        match depois.find(']') {
            Some(f) => {
                let texto = &depois[1..f];
                let mut seguinte = &depois[f + 1..];
                if seguinte.starts_with('(') {
                    seguinte = seguinte.find(')').map_or("", |k| &seguinte[k + 1..]);
                }
                if !imagem { s.push_str(texto); }
                resto = seguinte;
            }
            None => { s.push_str(depois); break; }
        }
    }
    // :emoji:
    let mut sem_emoji = String::new();
    let mut partes = s.split(':').peekable();
    let mut primeiro = true;
    let mut dentro = false;
    while let Some(p) = partes.next() {
        let parece = !p.is_empty() && p.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_') && partes.peek().is_some();
        if !primeiro && !dentro && parece { dentro = true; continue; }
        if !primeiro && !dentro { sem_emoji.push(':'); }
        dentro = false;
        primeiro = false;
        sem_emoji.push_str(p);
    }
    sem_emoji.replace("&amp;", "&").replace("&#39;", "'").replace("&quot;", "\"").replace("&apos;", "'").replace("&nbsp;", " ").trim().to_string()
}

fn linhas_de_tabela(parte: &str, minimo: usize) -> Vec<Vec<String>> {
    parte.lines().filter_map(|l| {
        let l = l.trim();
        if !l.starts_with('|') || l.contains("---") { return None; }
        let celulas: Vec<String> = l.trim_matches('|').split('|').map(|c| c.trim().to_string()).collect();
        (celulas.len() >= minimo && !celulas[0].eq_ignore_ascii_case("name")).then_some(celulas)
    }).collect()
}

fn status_funciona(s: &str) -> bool { s.contains("white_check_mark") || s.contains('✅') }
fn tem_status(s: &str) -> bool { ["white_check_mark", "construction", "no_entry", "✅", "🚧", "⛔"].iter().any(|t| s.contains(t)) }

/// `renodx-<slug>.addon64` → (slug, 64).
fn arquivo_de_addon(url: &str) -> Option<(String, u8)> {
    let nome = url.rsplit('/').next()?;
    let bits = if nome.ends_with(".addon64") { 64 } else if nome.ends_with(".addon32") { 32 } else { return None };
    let sem = nome.strip_suffix(".addon64").or_else(|| nome.strip_suffix(".addon32"))?;
    let slug = sem.strip_prefix("renodx-")?;
    Some((slug.to_string(), bits))
}

fn descontinuados(md: &str) -> HashSet<String> {
    let Some(i) = md.find("# Deprecated") else { return HashSet::new() };
    links(&md[i..]).iter().filter_map(|u| arquivo_de_addon(u)).map(|(s, _)| s.to_lowercase()).collect()
}

pub fn ler_mods_md(md: &str) -> Vec<Entrada> {
    let md = md.split("# Related Mods").next().unwrap_or(md);
    let ue = md.find("### Unreal Engine");
    let unity = md.find("### Unity Engine");
    let principal = &md[..ue.unwrap_or(md.len())];
    let parte_ue = ue.map_or("", |i| &md[i..unity.filter(|u| *u > i).unwrap_or(md.len())]);
    let parte_unity = unity.map_or("", |i| &md[i..]);
    let mut out = Vec::new();
    for c in linhas_de_tabela(principal, 4) {
        let nome = limpar(&c[0]);
        if nome.is_empty() { continue; }
        let urls = links(&c[2]);
        let addon = urls.iter().find_map(|u| arquivo_de_addon(u).map(|(s, b)| (u.clone(), s, b)));
        let nexus = urls.iter().find(|u| u.contains("nexusmods.com")).cloned();
        let info = urls.iter().find(|u| !u.contains("img.shields.io") && Some(*u) != addon.as_ref().map(|a| &a.0) && Some(*u) != nexus.as_ref()).cloned();
        let status = c.iter().skip(3).rev().find(|x| tem_status(x)).unwrap_or(&c[3]);
        let mut e = Entrada {
            nome,
            tipo: Tipo::Dedicado,
            slug: addon.as_ref().map(|a| a.1.clone()).unwrap_or_default(),
            url: addon.as_ref().map(|a| a.0.clone()),
            bits: addon.as_ref().map_or(0, |a| a.2),
            steam: None,
            funciona: status_funciona(status),
            pagina: nexus.or(info).or_else(|| links(&c[0]).into_iter().next()),
            nota: String::new(),
            nomes: HashSet::new(),
        };
        semear_nomes(&mut e);
        out.push(e);
    }
    for (parte, tipo) in [(parte_ue, Tipo::Unreal), (parte_unity, Tipo::Unity)] {
        for c in linhas_de_tabela(parte, 2) {
            let nome = limpar(&c[0]);
            if nome.is_empty() { continue; }
            let nota = c.get(2).map(|n| limpar(&n.replace("<br>", " ").replace("<br/>", " "))).unwrap_or_default();
            let n32 = { let l = nota.to_lowercase(); l.contains("32 bit") || l.contains("32-bit") || l.contains("32bit") };
            let (url, bits) = match tipo {
                Tipo::Unreal => (UNREAL_ADDON, 64),
                _ if n32 => (UNITY_ADDON32, 32),
                _ => (UNITY_ADDON64, 64),
            };
            let mut e = Entrada {
                nome,
                tipo,
                slug: if tipo == Tipo::Unreal { "unrealengine".into() } else { "unityengine".into() },
                url: Some(url.into()),
                bits,
                steam: None,
                funciona: status_funciona(c.get(1).map_or("", String::as_str)),
                pagina: None,
                nota,
                nomes: HashSet::new(),
            };
            semear_nomes(&mut e);
            out.push(e);
        }
    }
    out
}

/// Junta o `games-index.json`: appid e aliases na linha da wiki com o mesmo nome; o que a wiki
/// não tem vira entrada própria, herdando o status da linha irmã (mesmo slug).
pub fn juntar_indice(entradas: &mut Vec<Entrada>, json: &str, mortos: &HashSet<String>) {
    let Ok(v) = serde_json::from_str::<serde_json::Value>(json) else { return };
    for jogo in v["games"].as_array().into_iter().flatten() {
        let Some(titulo) = jogo["title"].as_str() else { continue };
        let steam = jogo["steam_appid"].as_u64().map(|n| n as u32);
        let apelidos: Vec<String> = jogo["aliases"].as_array().into_iter().flatten().filter_map(|a| a.as_str()).map(normalizar).filter(|a| !a.is_empty()).collect();
        let Some(mods) = jogo["mods"].as_array().filter(|m| !m.is_empty()) else { continue };
        let m = mods.iter().find(|m| m["variant"].is_null()).unwrap_or(&mods[0]);
        let Some(slug) = m["id"].as_str() else { continue };
        let artefatos = m["artifacts"].as_array().cloned().unwrap_or_default();
        let melhor = artefatos.iter().find(|a| a["arch"].as_str() == Some("x64")).or(artefatos.first());
        let url = melhor.and_then(|a| a["name"].as_str()).map(|n| format!("{GAMES_INDEX_BASE}{n}"));
        let bits = url.as_deref().map_or(0, |u| if u.ends_with(".addon32") { 32 } else { 64 });
        let n = normalizar(titulo);
        let irmas: Vec<usize> = (0..entradas.len()).filter(|&i| entradas[i].tipo == Tipo::Dedicado && entradas[i].slug.eq_ignore_ascii_case(slug)).collect();
        if let Some(&i) = irmas.iter().find(|&&i| entradas[i].nomes.contains(&n)) {
            let e = &mut entradas[i];
            e.steam = e.steam.or(steam);
            if e.url.is_none() && url.is_some() { e.url = url; e.bits = bits; }
            e.nomes.extend(apelidos);
        } else if url.is_some() {
            let irma = irmas.first().map(|&i| entradas[i].clone());
            let morto = mortos.contains(&slug.to_lowercase());
            let mut e = Entrada {
                nome: titulo.into(),
                tipo: Tipo::Dedicado,
                slug: slug.into(),
                url,
                bits,
                steam,
                funciona: !morto && irma.as_ref().map_or(true, |i| i.funciona),
                pagina: irma.as_ref().and_then(|i| i.pagina.clone()),
                nota: if morto { "Descontinuado na wiki do RenoDX".into() } else { String::new() },
                nomes: HashSet::new(),
            };
            semear_nomes(&mut e);
            e.nomes.extend(apelidos);
            entradas.push(e);
        }
    }
}

/// O melhor mod para o jogo: pelo appid, senão pelo nome exato (com ou sem edição).
pub fn achar<'a>(catalogo: &'a [Entrada], nome: &str, steam: Option<u32>) -> Option<&'a Entrada> {
    let melhor = |v: Vec<&'a Entrada>| -> Option<&'a Entrada> {
        v.into_iter().min_by_key(|e| (e.tipo != Tipo::Dedicado, !e.funciona, e.url.is_none()))
    };
    if let Some(id) = steam.filter(|i| *i != 0) {
        let v: Vec<_> = catalogo.iter().filter(|e| e.steam == Some(id)).collect();
        if !v.is_empty() { return melhor(v); }
    }
    let n = normalizar(nome);
    if n.is_empty() { return None; }
    let v: Vec<_> = catalogo.iter().filter(|e| e.nomes.contains(&n)).collect();
    if !v.is_empty() { return melhor(v); }
    let ed = normalizar(&sem_edicao(nome));
    if !ed.is_empty() && ed != n {
        let v: Vec<_> = catalogo.iter().filter(|e| e.nomes.contains(&ed)).collect();
        if !v.is_empty() { return melhor(v); }
    }
    None
}

pub(crate) fn pasta_dados() -> PathBuf {
    std::env::var_os("LOCALAPPDATA").map(PathBuf::from).unwrap_or_else(std::env::temp_dir).join("Vitrine").join("renodx")
}

fn cliente() -> Option<rede::Cliente> { rede::Cliente::novo() }

/// Um texto da rede com cache em disco (12 h); sem rede, o cache velho.
fn buscar_com_cache(nome: &str, url: &str) -> Option<String> {
    let caminho = pasta_dados().join(nome);
    let fresco = std::fs::metadata(&caminho).and_then(|m| m.modified()).is_ok_and(|t| t.elapsed().unwrap_or_default() < Duration::from_secs(CACHE_HORAS * 3600));
    if fresco { if let Ok(t) = std::fs::read_to_string(&caminho) { return Some(t); } }
    match cliente().and_then(|c| c.texto(url, None)) {
        Some(t) => {
            let _ = std::fs::create_dir_all(pasta_dados());
            let _ = std::fs::write(&caminho, &t);
            Some(t)
        }
        None => std::fs::read_to_string(&caminho).ok(),
    }
}

pub fn catalogo() -> Result<Vec<Entrada>, String> {
    let md = buscar_com_cache("Mods.md", MODS_MD_URL).ok_or("sem acesso à lista do RenoDX (wiki)")?;
    let mortos = descontinuados(&md);
    let mut v = ler_mods_md(&md);
    if let Some(idx) = buscar_com_cache("games-index.json", GAMES_INDEX_URL) {
        juntar_indice(&mut v, &idx, &mortos);
    }
    Ok(v)
}

// ---------------------------------------------------------------- executável

/// O que se lê de um PE: 64 bits e as DLLs importadas (minúsculas).
#[derive(Clone, Debug, Default)]
pub struct Pe {
    pub x64: bool,
    pub imports: Vec<String>,
}

/// Lê o PE SEM ler o arquivo inteiro: o cabeçalho e, por posição, a tabela de importação e os
/// nomes. Ler o executável inteiro custava minutos numa pasta de jogos (o do Cyberpunk tem
/// centenas de MB, e um jogo tem dezenas de `.exe`).
pub fn ler_pe(caminho: &Path) -> Option<Pe> {
    use std::io::{Read, Seek, SeekFrom};
    let mut f = std::fs::File::open(caminho).ok()?;
    let mut ler = |pos: u64, n: usize| -> Option<Vec<u8>> {
        f.seek(SeekFrom::Start(pos)).ok()?;
        let mut v = vec![0u8; n];
        let lido = f.read(&mut v).ok()?;
        v.truncate(lido);
        Some(v)
    };
    let cab = ler(0, 4096)?;
    ler_pe_com(&cab, &mut ler)
}

fn u16_em(b: &[u8], i: usize) -> Option<u16> { b.get(i..i + 2).map(|s| u16::from_le_bytes([s[0], s[1]])) }
fn u32_em(b: &[u8], i: usize) -> Option<u32> { b.get(i..i + 4).map(|s| u32::from_le_bytes([s[0], s[1], s[2], s[3]])) }

/// O mesmo, com o arquivo inteiro na memória (testes e quem já leu).
pub fn ler_pe_bytes(b: &[u8]) -> Option<Pe> {
    let mut ler = |pos: u64, n: usize| -> Option<Vec<u8>> { let p = pos as usize; b.get(p..(p + n).min(b.len())).map(<[u8]>::to_vec) };
    ler_pe_com(&b[..b.len().min(4096)], &mut ler)
}

fn ler_pe_com(cab: &[u8], ler: &mut dyn FnMut(u64, usize) -> Option<Vec<u8>>) -> Option<Pe> {
    if cab.get(..2)? != b"MZ" { return None; }
    let nt = u32_em(cab, 0x3c)? as usize;
    // Num `.exe` de DOS (ou comprimido pelo PKLITE) o 0x3C é lixo, até 4 GB: lido como tamanho,
    // a leitura pedia memória sem fim e o Tungsten caía. Um PE de verdade põe o cabeçalho perto.
    if nt > 1 << 16 { return None; }
    // Um cabeçalho que não coube nos primeiros 4 KB (raro): lê de onde ele está.
    let cab: Vec<u8> = if nt + 0x400 > cab.len() { ler(0, nt + 0x1000)? } else { cab.to_vec() };
    let b = &cab[..];
    if b.get(nt..nt + 4)? != b"PE\0\0" { return None; }
    let maquina = u16_em(b, nt + 4)?;
    let secoes = u16_em(b, nt + 6)? as usize;
    let tam_opc = u16_em(b, nt + 20)? as usize;
    let opc = nt + 24;
    let magic = u16_em(b, opc)?;
    let x64 = maquina == 0x8664 || magic == 0x20b;
    let dir_import = opc + if magic == 0x20b { 120 } else { 104 };
    let rva_imp = u32_em(b, dir_import)? as usize;
    let tab = opc + tam_opc;
    let mapa = |rva: usize| -> Option<usize> {
        (0..secoes).find_map(|k| {
            let s = tab + k * 40;
            let va = u32_em(b, s + 12)? as usize;
            let tam = (u32_em(b, s + 8)?.max(u32_em(b, s + 16)?)) as usize;
            let raw = u32_em(b, s + 20)? as usize;
            (rva >= va && rva < va + tam).then(|| rva - va + raw)
        })
    };
    let mut imports = Vec::new();
    if rva_imp != 0 {
        if let Some(d) = mapa(rva_imp) {
            // 512 descritores no máximo, de 20 bytes cada.
            let desc = ler(d as u64, 512 * 20)?;
            for k in 0..512 {
                let nome_rva = u32_em(&desc, k * 20 + 12).unwrap_or(0) as usize;
                if nome_rva == 0 { break; }
                if let Some(o) = mapa(nome_rva) {
                    let bruto = ler(o as u64, 260).unwrap_or_default();
                    let fim = bruto.iter().position(|&c| c == 0).unwrap_or(bruto.len());
                    imports.push(String::from_utf8_lossy(&bruto[..fim]).to_ascii_lowercase());
                }
            }
        }
    }
    Some(Pe { x64, imports })
}

/// O binário menciona (ASCII ou UTF-16) uma API moderna, ainda que não a importe.
fn menciona_api_moderna(b: &[u8]) -> bool {
    ["dxgi.dll", "d3d10.dll", "d3d10_1.dll", "d3d11.dll", "d3d12.dll"].iter().any(|n| {
        let ascii = n.as_bytes();
        let largo: Vec<u8> = n.bytes().flat_map(|c| [c, 0]).collect();
        contem_sem_caixa(b, ascii) || contem_sem_caixa(b, &largo)
    })
}

fn contem_sem_caixa(b: &[u8], agulha: &[u8]) -> bool {
    agulha.len() <= b.len() && b.windows(agulha.len()).any(|w| w.eq_ignore_ascii_case(agulha))
}

/// O jogo só desenha em Vulkan? Ali o ReShade não entra por uma DLL na pasta (ver `camada_vulkan`).
pub(crate) fn so_vulkan(exe: &Path) -> bool {
    let Ok(b) = std::fs::read(exe) else { return false };
    let Some(pe) = ler_pe_bytes(&b) else { return false };
    let outra = pe.imports.iter().any(|i| i == "dxgi.dll" || i == "opengl32.dll" || i.starts_with("d3d")) || menciona_api_moderna(&b);
    !outra && (pe.imports.iter().any(|i| i == "vulkan-1.dll") || contem_sem_caixa(&b, b"vulkan-1.dll"))
}

/// O jogo sabe desenhar em Vulkan, entre outras? O Unity guarda isso na DLL dele.
pub(crate) fn fala_vulkan(exe: &Path) -> bool {
    [exe.to_path_buf(), exe.with_file_name("UnityPlayer.dll")].iter().any(|p| std::fs::read(p).is_ok_and(|b| contem_sem_caixa(&b, b"vulkan-1.dll")))
}

/// O nome do proxy do ReShade para este executável (o `PickDllName`).
pub fn nome_do_proxy(exe: &Path) -> String {
    let Ok(bytes) = std::fs::read(exe) else { return "dxgi.dll".into() };
    let Some(pe) = ler_pe_bytes(&bytes) else { return "dxgi.dll".into() };
    let tem = |n: &str| pe.imports.iter().any(|i| i == n);
    // Uma Unreal de shipping importa todas as RHI juntas: d3d9 só é D3D9 sem API moderna junto.
    let mut moderna = pe.imports.iter().any(|i| i == "dxgi.dll" || i.starts_with("d3d1"));
    // O Just Cause 2 importa d3d9 e renderiza em D3D10, carregado por LoadLibrary.
    if !moderna { moderna = menciona_api_moderna(&bytes); }
    if tem("d3d9.dll") && !moderna { return "d3d9.dll".into(); }
    // O mesmo vale para o OpenGL: o Code Vein (Unreal 4) importa opengl32 e roda em D3D11,
    // carregado por LoadLibrary. Só é OpenGL sem D3D importado NEM mencionado.
    if tem("opengl32.dll") && !moderna && !pe.imports.iter().any(|i| i.starts_with("d3d")) { return "opengl32.dll".into(); }
    "dxgi.dll".into()
}

const STUBS: &[&str] = &["launcher", "setup", "unins", "uninstall", "redist", "dxsetup", "vc_redist", "vcredist", "install", "installer", "config", "eac", "easyanticheat", "activation", "support", "benchmark", "updater", "bootstrap", "helper", "cleanup", "touchup"];
const STUBS_COLADOS: &[&str] = &["gamelaunchhelper", "easyanticheat", "vcredist", "dxsetup", "unins000", "crashreport", "crashhandler", "crashpad", "crashsender", "errorreport", "certsupdater", "prereqsetup", "uplifthelper"];
const PASTAS_DE_TERCEIROS: &[&str] = &["redist", "_commonredist", "directx", "dotnet", "vcredist", "support", "easyanticheat", "battleye", "__installer", "_redist", "prereqs", "engine\\extras", "crashreport"];
/// Pastas de conteúdo, grandes e sem executável de jogo: não vale descer nelas.
const PASTAS_DE_CONTEUDO: &[&str] = &["content", "paks", "movies", "videos", "localization", "shadercache", "data", "archive", "sound", "audio", "dlc"];

fn eh_stub(arquivo: &Path, jogo: &str) -> bool {
    let nome = arquivo.file_stem().map(|n| n.to_string_lossy().to_lowercase()).unwrap_or_default();
    let colado: String = nome.chars().filter(|c| c.is_alphanumeric()).collect();
    if STUBS_COLADOS.iter().any(|s| colado.contains(s)) { return true; }
    // A palavra é stub, a não ser que o próprio jogo se chame assim.
    let jogo = jogo.to_lowercase();
    nome.split(|c: char| !c.is_alphanumeric()).any(|p| STUBS.contains(&p) && !jogo.contains(p))
}

fn eh_utilitario(arquivo: &Path) -> bool {
    let n = arquivo.file_stem().map(|n| n.to_string_lossy().to_lowercase()).unwrap_or_default();
    // "trial" e "demo": o bf1Trial.exe ganhava do bf1.exe por ser maior.
    ["settings", "configurator", "configtool", "setupvideo", "options", "editor", "modkit", "server", "dedicated", "trial", "demo", "sampler", "featuretest"].iter().any(|p| n.contains(p))
}

fn pontos_do_nome(arquivo: &Path, jogo: &str) -> i32 {
    let a = normalizar(&arquivo.file_stem().map(|n| n.to_string_lossy().to_string()).unwrap_or_default());
    let j = normalizar(jogo);
    if a.is_empty() || j.is_empty() { return 0; }
    if a == j { 100 } else if j.contains(&a) || a.contains(&j) { 60 } else {
        // Iniciais ("rdr2" para Red Dead Redemption 2): uma letra por palavra.
        let iniciais: String = jogo.split_whitespace().filter_map(|p| p.chars().next()).filter(|c| c.is_alphanumeric()).collect::<String>().to_lowercase();
        if iniciais.len() >= 2 && a.starts_with(&iniciais) { 40 } else { 0 }
    }
}

fn exes(pasta: &Path, fundo: u32, out: &mut Vec<PathBuf>) {
    if fundo == 0 { return; }
    for e in std::fs::read_dir(pasta).into_iter().flatten().flatten() {
        let p = e.path();
        if p.is_dir() {
            let rel = p.to_string_lossy().to_lowercase();
            if PASTAS_DE_TERCEIROS.iter().any(|t| rel.ends_with(t) || rel.contains(&format!("\\{t}\\"))) { continue; }
            let nome = p.file_name().map(|n| n.to_string_lossy().to_lowercase()).unwrap_or_default();
            if PASTAS_DE_CONTEUDO.contains(&nome.as_str()) { continue; }
            exes(&p, fundo - 1, out);
        } else if p.extension().is_some_and(|x| x.eq_ignore_ascii_case("exe")) {
            out.push(p);
        }
    }
}

/// O executável que renderiza (onde o ReShade e o addon vão), pelo ranking do ExeLocator.
pub fn executavel_do_jogo(pasta: &Path, jogo: &str, dica: Option<&Path>) -> Option<PathBuf> {
    let mut todos = Vec::new();
    exes(pasta, 5, &mut todos);
    let mut melhor: Option<(i32, u64, PathBuf)> = None;
    for f in todos {
        if eh_stub(&f, jogo) { continue; }
        let nome = f.file_name().map(|n| n.to_string_lossy().to_lowercase()).unwrap_or_default();
        let mut pontos = 0;
        if nome.ends_with("-win64-shipping.exe") || nome.ends_with("-wingdk-shipping.exe") { pontos += 1000; }
        pontos += pontos_do_nome(&f, jogo) * 3;
        let pe = ler_pe(&f);
        let gpu = pe.as_ref().is_some_and(|p| p.imports.iter().any(|i| i == "dxgi.dll" || i.starts_with("d3d") || i == "opengl32.dll" || i == "vulkan-1.dll"));
        if gpu { pontos += 400; }
        if eh_utilitario(&f) { pontos -= 600; }
        if pe.as_ref().is_some_and(|p| p.x64) { pontos += 120; }
        if dica.is_some_and(|d| d == f) { pontos += 80; }
        let tam = std::fs::metadata(&f).map(|m| m.len()).unwrap_or(0);
        if melhor.as_ref().map_or(true, |(p, t, _)| (pontos, tam) > (*p, *t)) {
            melhor = Some((pontos, tam, f));
        }
    }
    melhor.map(|(_, _, f)| f)
}

// ---------------------------------------------------------------- estado na pasta

/// O que há de RenoDX e ReShade na pasta do executável.
#[derive(Clone, Debug, Default)]
pub struct NaPasta {
    pub addon: Option<PathBuf>,
    pub addon_ligado: bool,
    /// O nome do proxy do primeiro ReShade achado; `camada_vulkan::NOME` se ele entra pela camada.
    pub reshade: Option<String>,
}

fn eh_companheiro(nome: &str) -> bool {
    let n = nome.to_lowercase();
    COMPANHEIROS.iter().any(|p| n.starts_with(p))
}

fn nome_nu(nome: &str) -> &str { nome.strip_suffix(".disabled").unwrap_or(nome) }

fn eh_addon_renodx(nome: &str) -> bool {
    let n = nome_nu(nome).to_lowercase();
    n.starts_with("renodx-") && (n.ends_with(".addon64") || n.ends_with(".addon32"))
}

/// Um arquivo é ReShade? Pelo nome do produto no recurso de versão (UTF-16 "ReShade") e pelo que só
/// ele exporta: o OptiScaler, que ocupa os mesmos nomes, também traz a palavra dentro.
pub fn eh_reshade(caminho: &Path) -> bool {
    let Ok(b) = std::fs::read(caminho) else { return false };
    let alvo: Vec<u8> = "ReShade".bytes().flat_map(|c| [c, 0]).collect();
    let tem = |o_que: &[u8]| memchr::memmem::find(&b, o_que).is_some();
    tem(&alvo) && tem(b"ReShadeVersion")
}

pub fn na_pasta(pasta: &Path) -> NaPasta {
    let mut r = NaPasta::default();
    let mut addons: Vec<PathBuf> = std::fs::read_dir(pasta).into_iter().flatten().flatten().map(|e| e.path())
        .filter(|p| p.file_name().is_some_and(|n| { let n = n.to_string_lossy(); eh_addon_renodx(&n) && !eh_companheiro(nome_nu(&n)) }))
        .collect();
    addons.sort();
    let ligado = addons.iter().find(|p| !p.to_string_lossy().ends_with(".disabled")).cloned();
    r.addon_ligado = ligado.is_some();
    r.addon = ligado.or_else(|| addons.first().cloned());
    r.reshade = PROXIES.iter().find(|n| { let p = pasta.join(n); p.is_file() && eh_reshade(&p) }).map(|n| n.to_string())
        .or_else(|| crate::camada_vulkan::tem(pasta).then(|| crate::camada_vulkan::NOME.to_string()));
    r
}

/// O jogo está aberto? Algum processo com o nome de um `.exe` da pasta.
pub(crate) fn jogo_aberto(pasta: &Path) -> bool {
    let nomes: HashSet<String> = std::fs::read_dir(pasta).into_iter().flatten().flatten()
        .filter_map(|e| e.file_name().into_string().ok())
        .map(|n| n.to_lowercase())
        // O ajudante do DLSS 5 tem o mesmo nome em todo jogo: aberto, pode ser o de outro.
        .filter(|n| n.ends_with(".exe") && n != crate::dlss5::AJUDANTE)
        .collect();
    if nomes.is_empty() { return false; }
    processos().iter().any(|p| nomes.contains(p))
}

fn processos() -> Vec<String> {
    use windows::Win32::System::Diagnostics::ToolHelp::{CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS};
    let mut v = Vec::new();
    unsafe {
        let Ok(snap) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else { return v };
        let mut e = PROCESSENTRY32W { dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
        if Process32FirstW(snap, &mut e).is_ok() {
            loop {
                let fim = e.szExeFile.iter().position(|&c| c == 0).unwrap_or(e.szExeFile.len());
                v.push(String::from_utf16_lossy(&e.szExeFile[..fim]).to_lowercase());
                if Process32NextW(snap, &mut e).is_err() { break; }
            }
        }
        let _ = windows::Win32::Foundation::CloseHandle(snap);
    }
    v
}

// ---------------------------------------------------------------- ReShade

/// Os dois DLLs do ReShade com addon, na biblioteca local; baixa e confere se faltar, ou se o que
/// há é mais velho que `minimo`.
pub(crate) fn reshade_pronto(minimo: &[u32]) -> Result<PathBuf, String> {
    let raiz = pasta_dados().join("reshade");
    // A versão mais nova já preparada por inteiro (as duas DLLs).
    let mut prontas: Vec<(Vec<u32>, PathBuf)> = std::fs::read_dir(&raiz).into_iter().flatten().flatten().map(|e| e.path())
        .filter(|d| d.join("ReShade64.dll").is_file() && d.join("ReShade32.dll").is_file())
        .map(|d| (d.file_name().map(|n| n.to_string_lossy().split('.').filter_map(|x| x.parse().ok()).collect()).unwrap_or_default(), d))
        .collect();
    prontas.sort();
    if let Some((_, d)) = prontas.pop().filter(|(v, _)| v.as_slice() >= minimo) { return Ok(d); }

    let c = cliente().ok_or("sem rede")?;
    let versao = c.texto("https://reshade.me", Some("https://reshade.me"))
        .and_then(|html| versao_no_site(&html))
        .unwrap_or_else(|| RESHADE_FIXADO.into());
    if versao.split('.').filter_map(|x| x.parse().ok()).collect::<Vec<u32>>().as_slice() < minimo { return Err("não deu para baixar o ReShade novo que este jogo pede".into()); }
    let nome = format!("ReShade_Setup_{versao}_Addon.exe");
    let exe = c.bytes(&format!("https://reshade.me/downloads/{nome}"), Some("https://reshade.me"))
        .or_else(|| c.bytes(&format!("https://static.reshade.me/downloads/{nome}"), Some("https://reshade.me")))
        .ok_or("não deu para baixar o ReShade")?;
    if exe.len() < 1024 || &exe[..2] != b"MZ" { return Err("o download do ReShade não é um executável".into()); }

    // A assinatura ANTES de extrair: o ZIP anexado fica antes da tabela de certificado do PE,
    // então a assinatura válida prova também as DLLs de dentro.
    let _ = std::fs::create_dir_all(&raiz);
    let setup = raiz.join(&nome);
    std::fs::write(&setup, &exe).map_err(|e| e.to_string())?;
    let assinado = assinado_por(&setup, RESHADE_CERT_SHA256);
    let _ = std::fs::remove_file(&setup);
    assinado?;

    let base = base_do_zip(&exe).ok_or("o instalador do ReShade não tem o arquivo esperado")?;
    let mut zip = zip::ZipArchive::new(std::io::Cursor::new(&exe[base..])).map_err(|e| e.to_string())?;
    let tmp = raiz.join(format!("{versao}.tmp"));
    let _ = std::fs::remove_dir_all(&tmp);
    std::fs::create_dir_all(&tmp).map_err(|e| e.to_string())?;
    for i in 0..zip.len() {
        let mut f = zip.by_index(i).map_err(|e| e.to_string())?;
        let n = f.name().rsplit('/').next().unwrap_or_default().to_string();
        if n == "ReShade64.dll" || n == "ReShade32.dll" {
            let mut saida = std::fs::File::create(tmp.join(&n)).map_err(|e| e.to_string())?;
            std::io::copy(&mut f, &mut saida).map_err(|e| e.to_string())?;
        }
    }
    for n in ["ReShade64.dll", "ReShade32.dll"] {
        if !eh_reshade(&tmp.join(n)) { return Err(format!("{n} do instalador não é o ReShade")); }
    }
    let fim = raiz.join(&versao);
    let _ = std::fs::remove_dir_all(&fim);
    std::fs::rename(&tmp, &fim).map_err(|e| e.to_string())?;
    Ok(fim)
}

/// A versão do instalador com add-ons na página do ReShade. O link do instalador comum vem antes.
fn versao_no_site(html: &str) -> Option<String> {
    html.split("/downloads/ReShade_Setup_").skip(1).find_map(|r| r.split_once("_Addon.exe").map(|(v, _)| v).filter(|v| !v.is_empty() && v.chars().all(|c| c.is_ascii_digit() || c == '.')).map(String::from))
}

/// O início do ZIP anexado: o registro EOCD (PK\x05\x06) nos últimos 64 KB.
fn base_do_zip(d: &[u8]) -> Option<usize> {
    if d.len() < 22 { return None; }
    let piso = d.len().saturating_sub(0x10000 + 22);
    (piso..=d.len() - 22).rev().find_map(|i| {
        if &d[i..i + 4] != b"PK\x05\x06" { return None; }
        let cd_tam = u32_em(d, i + 12)? as usize;
        let cd_off = u32_em(d, i + 16)? as usize;
        let base = i.checked_sub(cd_tam + cd_off)?;
        (d.get(base..base + 2)? == b"PK").then_some(base)
    })
}

/// O arquivo tem assinatura Authenticode íntegra, feita pelo certificado de SHA-256 `cert`?
/// A cadeia não precisa subir até uma raiz confiável (o certificado do ReShade é auto-assinado);
/// o que se exige é o digesto intacto E a identidade fixada de quem assinou.
fn assinado_por(arquivo: &Path, cert: &str) -> Result<(), String> {
    use windows::core::{GUID, PCWSTR};
    use windows::Win32::Foundation::{HANDLE, HWND};
    use windows::Win32::Security::WinTrust::{
        WinVerifyTrust, WINTRUST_DATA, WINTRUST_DATA_0, WINTRUST_FILE_INFO, WTD_CACHE_ONLY_URL_RETRIEVAL,
        WTD_CHOICE_FILE, WTD_REVOKE_NONE, WTD_STATEACTION_CLOSE, WTD_STATEACTION_VERIFY, WTD_UI_NONE,
    };
    let largo: Vec<u16> = arquivo.as_os_str().encode_wide_z();
    let acao = GUID::from_u128(0x00aac56b_cd44_11d0_8cc2_00c04fc295ee);
    let mut info = WINTRUST_FILE_INFO {
        cbStruct: std::mem::size_of::<WINTRUST_FILE_INFO>() as u32,
        pcwszFilePath: PCWSTR(largo.as_ptr()),
        hFile: HANDLE::default(),
        pgKnownSubject: std::ptr::null_mut(),
    };
    let mut dados = WINTRUST_DATA {
        cbStruct: std::mem::size_of::<WINTRUST_DATA>() as u32,
        dwUIChoice: WTD_UI_NONE,
        fdwRevocationChecks: WTD_REVOKE_NONE,
        dwUnionChoice: WTD_CHOICE_FILE,
        Anonymous: WINTRUST_DATA_0 { pFile: &mut info },
        dwStateAction: WTD_STATEACTION_VERIFY,
        dwProvFlags: WTD_CACHE_ONLY_URL_RETRIEVAL,
        ..Default::default()
    };
    let rc = unsafe { WinVerifyTrust(HWND::default(), &acao as *const GUID as *mut GUID, &mut dados as *mut _ as *mut core::ffi::c_void) } as u32;
    dados.dwStateAction = WTD_STATEACTION_CLOSE;
    unsafe { WinVerifyTrust(HWND::default(), &acao as *const GUID as *mut GUID, &mut dados as *mut _ as *mut core::ffi::c_void) };
    // Raiz não confiável, cadeia incompleta ou vencido: o digesto estava certo. O resto não.
    let intacto = matches!(rc, 0 | 0x800B0109 | 0x800B010A | 0x800B0101 | 0x800B010D);
    if !intacto {
        return Err(match rc {
            0x800B0100 => "o instalador do ReShade não está assinado".into(),
            0x80096010 => "o instalador do ReShade foi alterado depois de assinado".into(),
            _ => format!("a assinatura do ReShade não confere (0x{rc:08X})"),
        });
    }
    let achado = sha256_do_signatario(arquivo).ok_or("não deu para ler o certificado do ReShade")?;
    if !achado.eq_ignore_ascii_case(cert) {
        return Err("o instalador do ReShade foi assinado por outro certificado".into());
    }
    Ok(())
}

/// SHA-256 do certificado de quem assinou (o signatário do PKCS#7 embutido).
fn sha256_do_signatario(arquivo: &Path) -> Option<String> {
    use sha2::Digest;
    use windows::Win32::Security::Cryptography::{
        CertCloseStore, CertFindCertificateInStore, CertFreeCertificateContext, CryptMsgClose, CryptMsgGetParam,
        CryptQueryObject, CERT_FIND_SUBJECT_CERT, CERT_INFO, CERT_QUERY_CONTENT_FLAG_PKCS7_SIGNED_EMBED,
        CERT_QUERY_FORMAT_FLAG_BINARY, CERT_QUERY_OBJECT_FILE, CMSG_SIGNER_CERT_INFO_PARAM, HCERTSTORE,
        PKCS_7_ASN_ENCODING, X509_ASN_ENCODING,
    };
    let largo: Vec<u16> = arquivo.as_os_str().encode_wide_z();
    unsafe {
        let mut loja = HCERTSTORE::default();
        let mut msg: *mut core::ffi::c_void = std::ptr::null_mut();
        CryptQueryObject(
            CERT_QUERY_OBJECT_FILE, largo.as_ptr() as *const _, CERT_QUERY_CONTENT_FLAG_PKCS7_SIGNED_EMBED,
            CERT_QUERY_FORMAT_FLAG_BINARY, 0, None, None, None, Some(&mut loja), Some(&mut msg), None,
        ).ok()?;
        let mut tam = 0u32;
        let _ = CryptMsgGetParam(msg, CMSG_SIGNER_CERT_INFO_PARAM, 0, None, &mut tam);
        let mut buf = vec![0u8; tam as usize];
        let ok = CryptMsgGetParam(msg, CMSG_SIGNER_CERT_INFO_PARAM, 0, Some(buf.as_mut_ptr() as *mut _), &mut tam).is_ok();
        let mut out = None;
        if ok {
            let ctx = CertFindCertificateInStore(loja, X509_ASN_ENCODING | PKCS_7_ASN_ENCODING, 0, CERT_FIND_SUBJECT_CERT, Some(buf.as_ptr() as *const CERT_INFO as *const _), None);
            if !ctx.is_null() {
                let c = &*ctx;
                let der = std::slice::from_raw_parts(c.pbCertEncoded, c.cbCertEncoded as usize);
                out = Some(sha2::Sha256::digest(der).iter().map(|b| format!("{b:02X}")).collect());
                let _ = CertFreeCertificateContext(Some(ctx));
            }
        }
        let _ = CryptMsgClose(Some(msg));
        let _ = CertCloseStore(loja, 0);
        out
    }
}

trait LargoZ { fn encode_wide_z(&self) -> Vec<u16>; }
impl LargoZ for std::ffi::OsStr {
    fn encode_wide_z(&self) -> Vec<u16> {
        use std::os::windows::ffi::OsStrExt;
        self.encode_wide().chain(std::iter::once(0)).collect()
    }
}

/// Algum ReShade que a biblioteca local preparou, byte a byte? (= fomos nós que pusemos)
fn eh_reshade_nosso(caminho: &Path) -> bool {
    let Ok(a) = std::fs::read(caminho) else { return false };
    std::fs::read_dir(pasta_dados().join("reshade")).into_iter().flatten().flatten().any(|d| {
        ["ReShade64.dll", "ReShade32.dll"].iter().any(|n| std::fs::read(d.path().join(n)).is_ok_and(|b| b == a))
    })
}

/// Mexe no `ReShade.ini` pelo texto: `mudar` devolve o texto novo, ou `None` para
/// deixar como está. O arquivo que existe mas não deu para ler (preso por outro
/// programa) ou que não está em UTF-8 (salvo à mão em ANSI, com acento num caminho)
/// fica intocado: lido como vazio, ele seria trocado por uma seção só, e iam junto
/// as pastas de efeitos, as teclas e o resto do que o usuário ajustou.
pub(crate) fn ini_mexer(ini: &Path, mudar: impl FnOnce(&str) -> Option<String>) {
    let texto = match std::fs::read(ini) {
        Ok(b) => match String::from_utf8(b) { Ok(t) => t, Err(_) => return },
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
        Err(_) => return,
    };
    // O BOM do Bloco de Notas fica onde estava; sem tirá-lo, a seção da primeira
    // linha não seria achada e sairia repetida.
    let (bom, corpo) = match texto.strip_prefix('\u{feff}') { Some(c) => ("\u{feff}", c), None => ("", texto.as_str()) };
    if let Some(nova) = mudar(corpo).filter(|n| n != corpo) {
        let _ = std::fs::write(ini, format!("{bom}{nova}"));
    }
}

/// Põe uma chave do `ReShade.ini` num valor, trocando a linha se ela já existir.
pub(crate) fn ini_definir(ini: &Path, secao: &str, chave: &str, valor: &str) {
    ini_mexer(ini, |texto| Some(ini_com(texto, secao, chave, valor)));
}

/// O texto do `.ini` com a chave no valor pedido. Puro, para testar.
pub(crate) fn ini_com(texto: &str, secao: &str, chave: &str, valor: &str) -> String {
    let quebra = if texto.contains("\r\n") { "\r\n" } else { "\n" };
    let mut linhas: Vec<String> = texto.lines().map(str::to_string).collect();
    let cab = format!("[{secao}]");
    let linha = format!("{chave}={valor}");
    match linhas.iter().position(|l| l.trim().eq_ignore_ascii_case(&cab)) {
        Some(i) => {
            let fim = linhas[i + 1..].iter().position(|l| l.trim_start().starts_with('[')).map_or(linhas.len(), |k| i + 1 + k);
            match (i + 1..fim).find(|&k| linhas[k].split('=').next().is_some_and(|n| n.trim().eq_ignore_ascii_case(chave))) {
                Some(k) => linhas[k] = linha,
                None => {
                    // Antes das linhas em branco que fecham a seção.
                    let mut em = fim;
                    while em > i + 1 && linhas[em - 1].trim().is_empty() { em -= 1; }
                    linhas.insert(em, linha);
                }
            }
        }
        None => {
            if linhas.last().is_some_and(|l| !l.trim().is_empty()) { linhas.push(String::new()); }
            linhas.push(cab);
            linhas.push(linha);
        }
    }
    let mut saida = linhas.join(quebra);
    saida.push_str(quebra);
    saida
}

/// A tecla que abre o overlay do ReShade, como o `.ini` guarda: (tecla, Ctrl, Shift, Alt).
/// Sem a linha, é a Home (36), o padrão dele.
pub fn tecla_do_overlay(ini: &str) -> [u16; 4] {
    let valor = ini.lines().find_map(|l| {
        let (chave, valor) = l.split_once('=')?;
        chave.trim().eq_ignore_ascii_case("KeyOverlay").then(|| valor.trim().to_string())
    });
    let mut combo = [36u16, 0, 0, 0];
    if let Some(v) = valor {
        for (k, parte) in v.split(',').take(4).enumerate() {
            combo[k] = parte.trim().parse().unwrap_or(if k == 0 { 36 } else { 0 });
        }
    }
    if combo[0] == 0 || combo[0] > 254 { combo[0] = 36; }
    combo
}

/// O OVERLAY DO JOGO PELO CONTROLE. O RenoDX, o addon de DLSS e os outros moram no
/// menu do ReShade, dentro do jogo. O ReShade sabe andar por esse menu com o controle
/// (direcional, A, B; LB+RB+Start abre e fecha), mas isso vem DESLIGADO
/// (`GamepadNavigation`), e a única porta era a tecla Home do teclado.
///
/// Aqui a navegação por controle é ligada no `ReShade.ini` do jogo, e sai a tecla que
/// abre o menu, para o menu rápido mandá-la. `None`: o jogo não tem ReShade.
/// O `.ini` é lido pelo ReShade quando o jogo abre: a chave ligada com o jogo já
/// aberto vale na próxima abertura (por isso também é ligada na instalação e ao abrir
/// a ficha).
pub fn overlay_do_jogo(j: &Jogo) -> Option<[u16; 4]> {
    let pasta = j.pasta.as_deref()?;
    let exe = j.exe.clone().filter(|e| e.is_file()).or_else(|| executavel_do_jogo(pasta, &j.nome, None))?;
    let dir = exe.parent()?;
    na_pasta(dir).reshade.as_ref()?;
    let ini = dir.join("ReShade.ini");
    ini_definir(&ini, "INPUT", "GamepadNavigation", "1");
    Some(tecla_do_overlay(&String::from_utf8_lossy(&std::fs::read(&ini).unwrap_or_default())))
}

/// Liga uma chave no `ReShade.ini` só se ela ainda não estiver lá.
pub(crate) fn ini_garantir(ini: &Path, secao: &str, chave: &str, valor: &str) {
    ini_mexer(ini, |texto| {
        let mut linhas: Vec<String> = texto.lines().map(str::to_string).collect();
        let cab = format!("[{secao}]");
        let inicio = linhas.iter().position(|l| l.trim().eq_ignore_ascii_case(&cab));
        match inicio {
            Some(i) => {
                let fim = linhas[i + 1..].iter().position(|l| l.trim_start().starts_with('[')).map_or(linhas.len(), |k| i + 1 + k);
                if linhas[i + 1..fim].iter().any(|l| l.split('=').next().is_some_and(|k| k.trim().eq_ignore_ascii_case(chave))) { return None; }
                linhas.insert(fim, format!("{chave}={valor}"));
            }
            None => {
                if linhas.last().is_some_and(|l| !l.trim().is_empty()) { linhas.push(String::new()); }
                linhas.push(cab);
                linhas.push(format!("{chave}={valor}"));
            }
        }
        Some(linhas.join("\r\n") + "\r\n")
    });
}

// ---------------------------------------------------------------- instalar e remover

/// Deixa um ReShade com add-ons na pasta do jogo, se ainda não há. Devolve o nome do arquivo dele.
pub(crate) fn por_reshade(exe: &Path, x64: bool) -> Result<String, String> {
    let pasta = exe.parent().ok_or("executável sem pasta")?;
    let dll = if x64 { "ReShade64.dll" } else { "ReShade32.dll" };
    // O jogo que já se viu rodando em Vulkan, e o que só tem Vulkan.
    let camada = crate::camada_vulkan::tem(pasta);
    if camada || so_vulkan(exe) {
        crate::camada_vulkan::por(pasta, x64, camada)?;
        ini_do_reshade(&pasta.join("ReShade.ini"));
        return Ok(crate::camada_vulkan::NOME.into());
    }
    let mut nome = nome_do_proxy(exe);
    // No OpenGL os add-ons só enxergam a imagem inteira da 6.8 em diante.
    let minimo: &[u32] = if nome == "opengl32.dll" { &[6, 8] } else { &[] };
    if let Some(n) = na_pasta(pasta).reshade {
        let alvo = pasta.join(&n);
        // Só o que saiu daqui é trocado por um mais novo.
        if !minimo.is_empty() && eh_reshade_nosso(&alvo) {
            let novo = std::fs::read(reshade_pronto(minimo)?.join(dll)).map_err(|e| e.to_string())?;
            if std::fs::read(&alvo).ok().as_deref() != Some(&novo[..]) { std::fs::write(&alvo, &novo).map_err(|e| format!("trocar o ReShade: {e}"))?; }
        }
        return Ok(n);
    }
    let mut alvo = pasta.join(&nome);
    if alvo.is_file() {
        /* O OPTISCALER JÁ OCUPA O LUGAR: ele mesmo abre um ReShade64.dll posto ao lado, com a
         * chave ligada no arquivo dele. */
        let opti = pasta.join("OptiScaler.ini");
        let dele = x64 && opti.is_file() && std::fs::read(&alvo).is_ok_and(|b| memchr::memmem::find(&b, b"OptiScaler").is_some());
        if !dele { return Err(format!("já existe um {nome} de outro mod nesta pasta; tire-o antes")); }
        ini_definir(&opti, "Plugins", "LoadReshade", "true");
        nome = dll.into();
        alvo = pasta.join(dll);
    }
    std::fs::copy(reshade_pronto(minimo)?.join(dll), &alvo).map_err(|e| format!("copiar o ReShade: {e}"))?;
    ini_do_reshade(&pasta.join("ReShade.ini"));
    Ok(nome)
}

fn ini_do_reshade(ini: &Path) {
    ini_garantir(ini, "ADDON", "DisabledAddons", "Generic Depth,Effect Runtime Sync");
    ini_garantir(ini, "OVERLAY", "TutorialProgress", "4");
    // O menu do ReShade (onde os mods se ajustam) anda pelo controle.
    ini_definir(ini, "INPUT", "GamepadNavigation", "1");
}

/// O jogo tem DirectX e Vulkan, e o ReShade ficou do lado que ele não usa: passa para o outro.
/// `false`: o que está lá não saiu daqui.
pub(crate) fn trocar_de_lado(exe: &Path, x64: bool) -> Result<bool, String> {
    let pasta = exe.parent().ok_or("executável sem pasta")?;
    let Some(proxy) = na_pasta(pasta).reshade else { return Ok(false) };
    if proxy == crate::camada_vulkan::NOME {
        crate::camada_vulkan::tirar(pasta)?;
        crate::camada_vulkan::devolver_ini(pasta);
        por_reshade(exe, x64)?;
        return Ok(true);
    }
    let caminho = pasta.join(&proxy);
    if !PROXIES[..7].contains(&proxy.as_str()) || pasta.join(format!("{proxy}.renodx-bak")).is_file() || !eh_reshade_nosso(&caminho) { return Ok(false); }
    crate::camada_vulkan::por(pasta, x64, true)?;
    if let Err(e) = std::fs::remove_file(&caminho) {
        // Presa por alguém: fica como estava.
        let _ = crate::camada_vulkan::tirar(pasta);
        crate::camada_vulkan::devolver_ini(pasta);
        return Err(format!("tirar o {proxy}: {e}"));
    }
    Ok(true)
}

/// Tira o ReShade que saiu daqui, se nenhum add-on ficou usando (o de antes volta do `.renodx-bak`).
pub(crate) fn tirar_reshade(pasta: &Path) -> Result<&'static str, String> {
    let addons = crate::dlss5::pasta_dos_addons(pasta);
    let sobrou = [pasta, addons.as_path()].iter().flat_map(|p| std::fs::read_dir(p).into_iter().flatten().flatten()).any(|e| {
        let n = e.file_name().to_string_lossy().to_lowercase();
        // A nossa DLL do submenu do DLSS 5 não é mod de ninguém: não segura o ReShade.
        !crate::dlss5::NOSSAS.contains(&n.as_str()) && (n.ends_with(".addon") || n.ends_with(".addon64") || n.ends_with(".addon32"))
    });
    let Some(proxy) = na_pasta(pasta).reshade.filter(|_| !sobrou) else { return Ok("") };
    if proxy == crate::camada_vulkan::NOME { crate::camada_vulkan::tirar(pasta)?; return Ok(" · ReShade removido"); }
    let caminho = pasta.join(&proxy);
    let bak = pasta.join(format!("{proxy}.renodx-bak"));
    if bak.is_file() {
        std::fs::rename(&bak, &caminho).or_else(|_| std::fs::copy(&bak, &caminho).map(|_| ())).map_err(|e| e.to_string())?;
        return Ok(" · o ReShade de antes voltou");
    }
    if !eh_reshade_nosso(&caminho) { return Ok(""); }
    std::fs::remove_file(&caminho).map_err(|e| e.to_string())?;
    let opti = pasta.join("OptiScaler.ini");
    if proxy == "ReShade64.dll" && opti.is_file() { ini_definir(&opti, "Plugins", "LoadReshade", "auto"); }
    Ok(" · ReShade removido")
}

/// Instala ReShade (se preciso) e o addon do mod na pasta do executável. Devolve a mensagem.
pub fn instalar(entrada: &Entrada, exe: &Path) -> Result<String, String> {
    let pasta = exe.parent().ok_or("executável sem pasta")?;
    let url = entrada.url.as_deref().ok_or("este mod só se instala pela página do autor")?;
    if jogo_aberto(pasta) { return Err("feche o jogo antes de instalar".into()); }
    let pe = ler_pe(exe).ok_or("não deu para ler o executável do jogo")?;
    // O addon tem que ter os bits do jogo; o genérico de Unity tem os dois.
    let url = if entrada.tipo == Tipo::Unity { if pe.x64 { UNITY_ADDON64 } else { UNITY_ADDON32 } } else { url };
    let bits_addon = if url.ends_with(".addon32") { 32 } else { 64 };
    if (bits_addon == 64) != pe.x64 {
        return Err(format!("o mod é de {bits_addon} bits e o jogo é de {} bits", if pe.x64 { 64 } else { 32 }));
    }

    // 1. ReShade
    let proxy = por_reshade(exe, pe.x64)?;

    // 2. O addon (MZ e tamanho conferidos: página de erro e download cortado não passam).
    let arquivo = url.rsplit('/').next().unwrap_or("renodx.addon64").to_string();
    let cache = pasta_dados().join("addons").join(&arquivo);
    let bytes = cliente().and_then(|c| c.bytes(url, None)).or_else(|| std::fs::read(&cache).ok()).ok_or("não deu para baixar o mod")?;
    if bytes.len() < 4096 || &bytes[..2] != b"MZ" { return Err(format!("o download de {arquivo} veio estragado")); }
    let _ = std::fs::create_dir_all(cache.parent().unwrap());
    let _ = std::fs::write(&cache, &bytes);
    // Um mod de jogo por pasta: outro renodx-* (que não seja companheiro nem backup) sai.
    for e in std::fs::read_dir(pasta).into_iter().flatten().flatten() {
        let n = e.file_name().to_string_lossy().to_string();
        if eh_addon_renodx(&n) && !eh_companheiro(nome_nu(&n)) && !nome_nu(&n).eq_ignore_ascii_case(&arquivo) {
            let _ = std::fs::remove_file(e.path());
        }
    }
    let _ = std::fs::remove_file(pasta.join(format!("{arquivo}.disabled")));
    std::fs::write(pasta.join(&arquivo), &bytes).map_err(|e| format!("gravar o mod: {e}"))?;
    Ok(format!("RenoDX instalado ({arquivo}, ReShade como {proxy}) · no jogo, Home abre o menu"))
}

/// Tira o addon; o ReShade sai junto se nenhum outro addon o usa (o de antes volta do `.renodx-bak`).
pub fn remover(exe: &Path) -> Result<String, String> {
    let pasta = exe.parent().ok_or("executável sem pasta")?;
    if jogo_aberto(pasta) { return Err("feche o jogo antes de remover".into()); }
    let mut tirados = 0;
    for e in std::fs::read_dir(pasta).into_iter().flatten().flatten() {
        let n = e.file_name().to_string_lossy().to_string();
        if eh_addon_renodx(&n) && !eh_companheiro(nome_nu(&n)) {
            std::fs::remove_file(e.path()).map_err(|e| e.to_string())?;
            tirados += 1;
        }
    }
    let reshade = tirar_reshade(pasta)?;
    Ok(if tirados == 0 { format!("não havia mod RenoDX nesta pasta{reshade}") } else { format!("RenoDX removido{reshade}") })
}

// ---------------------------------------------------------------- serviço

/// O jogo da ficha, do jeito que o RenoDX precisa.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Jogo {
    pub nome: String,
    pub steam_id: u32,
    /// O alvo da biblioteca (chave da resposta).
    pub alvo: String,
    /// A pasta onde o jogo está instalado.
    pub pasta: Option<PathBuf>,
    /// O executável que a biblioteca abre, se é um.
    pub exe: Option<PathBuf>,
    /// Jogo da loja do Xbox (pacote fechado: não dá para pôr DLL).
    pub loja_xbox: bool,
}

/// O que a ficha mostra.
#[derive(Clone, Debug, Default)]
pub struct Estado {
    pub alvo: String,
    /// Nome do mod achado, se achou.
    pub mod_nome: Option<String>,
    pub tipo: Option<Tipo>,
    pub funciona: bool,
    pub direto: bool,
    pub pagina: Option<String>,
    pub exe: Option<PathBuf>,
    pub instalado: bool,
    /// Por que não dá (sem mod, loja do Xbox, sem executável, erro de rede…).
    pub aviso: String,
    /// O resultado do último instalar/remover.
    pub mensagem: String,
}

pub enum Comando {
    Consultar(Jogo),
    Instalar(Jogo),
    Remover(Jogo),
}

pub struct Servico {
    tx: std::sync::mpsc::Sender<Comando>,
    rx: std::sync::mpsc::Receiver<Estado>,
}

fn consultar(jogo: &Jogo, cat: &Result<Vec<Entrada>, String>) -> (Estado, Option<Entrada>) {
    let mut e = Estado { alvo: jogo.alvo.clone(), ..Default::default() };
    if jogo.loja_xbox {
        e.aviso = "jogo da loja do Xbox: o pacote é fechado e não aceita o ReShade".into();
        return (e, None);
    }
    let cat = match cat { Ok(c) => c, Err(m) => { e.aviso = m.clone(); return (e, None); } };
    /* O APPID DO JOGO BAIXADO sai dos arquivos do crack aqui, na thread do serviço: é varrer
     * a pasta (no GTA VI, centenas de milhares de arquivos de cache), e na thread da tela
     * isso travava a ficha. */
    let steam_id = if jogo.steam_id != 0 { jogo.steam_id } else { jogo.pasta.as_deref().and_then(crate::saves::appid_da_pasta).unwrap_or(0) };
    let achado = achar(cat, &jogo.nome, Some(steam_id)).cloned();
    if let Some(m) = &achado {
        // A fonte da tela não tem ™, ® nem ©: viravam um espaço ("Sekiro : Shadows").
        e.mod_nome = Some(m.nome.chars().filter(|c| !matches!(c, '™' | '®' | '©' | '℠')).collect());
        e.tipo = Some(m.tipo);
        e.funciona = m.funciona;
        e.direto = m.url.is_some();
        e.pagina = m.pagina.clone();
    } else {
        e.aviso = "sem mod RenoDX para este jogo na lista oficial".into();
    }
    let exe = jogo.pasta.as_deref().and_then(|p| executavel_do_jogo(p, &jogo.nome, jogo.exe.as_deref())).or_else(|| jogo.exe.clone().filter(|x| x.is_file()));
    if let Some(x) = &exe {
        e.instalado = x.parent().is_some_and(|p| na_pasta(p).addon.is_some());
    } else if achado.is_some() {
        e.aviso = "não achei o executável do jogo".into();
    }
    e.exe = exe;
    (e, achado)
}

impl Servico {
    pub fn start() -> Self {
        let (tx, entrada) = std::sync::mpsc::channel::<Comando>();
        let (saida, rx) = std::sync::mpsc::channel::<Estado>();
        let _ = std::thread::Builder::new().name("vitrine-renodx".into()).spawn(move || {
            let mut cat: Option<Result<Vec<Entrada>, String>> = None;
            for c in entrada {
                // O catálogo uma vez por sessão (e de novo se a primeira vez falhou).
                if !cat.as_ref().is_some_and(|c| c.is_ok()) { cat = Some(catalogo()); }
                let c_ref = cat.as_ref().unwrap();
                let estado = match c {
                    Comando::Consultar(j) => {
                        // Ficha aberta: se o jogo já tem ReShade, o menu dele anda pelo controle
                        // na próxima abertura do jogo.
                        let _ = overlay_do_jogo(&j);
                        consultar(&j, c_ref).0
                    }
                    Comando::Instalar(j) => {
                        let (mut e, m) = consultar(&j, c_ref);
                        e.mensagem = match (m, e.exe.clone()) {
                            (Some(m), Some(x)) => instalar(&m, &x).unwrap_or_else(|err| format!("RenoDX: {err}")),
                            (None, _) => format!("RenoDX: {}", e.aviso),
                            (_, None) => "RenoDX: não achei o executável do jogo".into(),
                        };
                        e.instalado = e.exe.as_deref().and_then(Path::parent).is_some_and(|p| na_pasta(p).addon.is_some());
                        e
                    }
                    Comando::Remover(j) => {
                        let (mut e, _) = consultar(&j, c_ref);
                        e.mensagem = match e.exe.clone() {
                            Some(x) => remover(&x).unwrap_or_else(|err| format!("RenoDX: {err}")),
                            None => "RenoDX: não achei o executável do jogo".into(),
                        };
                        e.instalado = e.exe.as_deref().and_then(Path::parent).is_some_and(|p| na_pasta(p).addon.is_some());
                        e
                    }
                };
                if saida.send(estado).is_err() { break; }
                crate::wake::notify();
            }
        });
        Self { tx, rx }
    }
    pub fn send(&self, c: Comando) { let _ = self.tx.send(c); }
    pub fn poll(&self) -> Option<Estado> { self.rx.try_recv().ok() }
}

/// Chamadas HTTP bloqueantes num runtime próprio (o resto do app usa reqwest async).
pub(crate) mod rede {
        use std::time::Duration;
        pub struct Cliente { rt: tokio::runtime::Runtime, c: ::reqwest::Client }
        impl Cliente {
            pub fn novo() -> Option<Self> {
                let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().ok()?;
                let c = ::reqwest::Client::builder().timeout(Duration::from_secs(120)).user_agent(super::AGENTE).build().ok()?;
                Some(Self { rt, c })
            }
            fn pedir(&self, url: &str, referer: Option<&str>) -> Option<::reqwest::Response> {
                self.rt.block_on(async {
                    let mut r = self.c.get(url);
                    // O reshade.me recusa download sem Referer (proteção contra hotlink).
                    if let Some(rf) = referer { r = r.header("Referer", rf); }
                    r.send().await.ok()?.error_for_status().ok()
                })
            }
            pub fn texto(&self, url: &str, referer: Option<&str>) -> Option<String> {
                let r = self.pedir(url, referer)?;
                self.rt.block_on(r.text()).ok()
            }
            /// Um arquivo grande, direto para o disco: `passo` recebe o que já veio e o total. Devolve o SHA-256.
            pub fn baixar(&self, url: &str, destino: &std::path::Path, mut passo: impl FnMut(u64, u64)) -> Result<String, String> {
                use sha2::Digest;
                use std::io::Write;
                self.rt.block_on(async {
                    let rede = |_| "a internet caiu no meio do download".to_string();
                    let mut r = self.c.get(url).timeout(Duration::from_secs(3600)).send().await.map_err(rede)?.error_for_status().map_err(|e| format!("o servidor respondeu {}", e.status().map_or(0, |s| s.as_u16())))?;
                    let total = r.content_length().unwrap_or(0);
                    let mut f = std::fs::File::create(destino).map_err(|e| format!("gravar o download: {e}"))?;
                    let (mut soma, mut veio) = (sha2::Sha256::new(), 0u64);
                    // Meio minuto sem chegar nada é internet caída.
                    while let Some(b) = tokio::time::timeout(Duration::from_secs(30), r.chunk()).await.map_err(|_| "a internet parou no meio do download".to_string())?.map_err(rede)? {
                        soma.update(&b);
                        f.write_all(&b).map_err(|e| format!("gravar o download: {e}"))?;
                        veio += b.len() as u64;
                        passo(veio, total);
                    }
                    if total != 0 && veio != total { return Err("o download veio cortado".into()); }
                    Ok(soma.finalize().iter().map(|b| format!("{b:02x}")).collect())
                })
            }
            pub fn bytes(&self, url: &str, referer: Option<&str>) -> Option<Vec<u8>> {
                let r = self.pedir(url, referer)?;
                self.rt.block_on(r.bytes()).ok().map(|b| b.to_vec())
            }
        }
}

#[cfg(test)]
mod tests {
    #[test]
    fn o_overlay_do_reshade_anda_pelo_controle() {
        // Liga onde não havia, troca onde estava desligado, e não mexe no resto.
        let novo = super::ini_com("[GENERAL]\r\nEffectSearchPaths=.\\\r\n\r\n[INPUT]\r\nKeyOverlay=36,0,0,0\r\nGamepadNavigation=0\r\n\r\n[OVERLAY]\r\nTutorialProgress=4\r\n", "INPUT", "GamepadNavigation", "1");
        assert!(novo.contains("[INPUT]\r\nKeyOverlay=36,0,0,0\r\nGamepadNavigation=1\r\n\r\n[OVERLAY]"), "{novo:?}");
        assert!(!novo.contains("GamepadNavigation=0"));
        let novo = super::ini_com("[INPUT]\nKeyOverlay=36,0,0,0\n\n[OVERLAY]\nTutorialProgress=4\n", "INPUT", "GamepadNavigation", "1");
        assert_eq!(novo, "[INPUT]\nKeyOverlay=36,0,0,0\nGamepadNavigation=1\n\n[OVERLAY]\nTutorialProgress=4\n");
        assert_eq!(super::ini_com("", "INPUT", "GamepadNavigation", "1"), "[INPUT]\nGamepadNavigation=1\n");
        assert_eq!(super::ini_com("[OVERLAY]\nTutorialProgress=4\n", "INPUT", "GamepadNavigation", "1"), "[OVERLAY]\nTutorialProgress=4\n\n[INPUT]\nGamepadNavigation=1\n");
        // A tecla do menu: a do .ini, com os modificadores; sem a linha, a Home.
        assert_eq!(super::tecla_do_overlay("[INPUT]\nKeyOverlay=113,1,0,0\n"), [113, 1, 0, 0]);
        assert_eq!(super::tecla_do_overlay("[INPUT]\nKeyScreenshot=44,0,0,0\n"), [36, 0, 0, 0]);
        assert_eq!(super::tecla_do_overlay("KeyOverlay=0,0,0,0"), [36, 0, 0, 0]);
    }

    use super::*;
    use std::path::PathBuf;

    /// O ajudante do DLSS 5 é de 64 bits, e isso conta a favor: num jogo de 32 ele ganhava.
    #[test]
    fn o_ajudante_do_dlss5_nao_e_o_jogo() {
        let d = std::env::temp_dir().join(format!("matrix-renodx-ajudante-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        for (n, tam) in [("g.exe", 64), (crate::dlss5::AJUDANTE, 4096)] { std::fs::write(d.join(n), vec![0u8; tam]).unwrap(); }
        assert_eq!(executavel_do_jogo(&d, "Outro Nome", None), Some(d.join("g.exe")));
        assert!(crate::instalador::nao_e_o_jogo(crate::dlss5::AJUDANTE));
        let _ = std::fs::remove_dir_all(&d);
    }

    /// Um `.exe` de DOS com lixo no 0x3C (até 4 GB) não vira um pedido de memória desse tamanho.
    #[test]
    fn exe_de_dos_com_lixo_no_cabecalho_nao_pede_memoria_sem_fim() {
        let d = std::env::temp_dir().join(format!("vitrine-renodx-dos-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        let mut b = vec![0u8; 2048];
        b[..2].copy_from_slice(b"MZ");
        b[0x3c..0x40].copy_from_slice(&0xF0F0_F0F0u32.to_le_bytes());
        let exe = d.join("JOGO.EXE");
        std::fs::write(&exe, &b).unwrap();
        assert!(ler_pe(&exe).is_none());
        assert!(ler_pe_bytes(&b).is_none());
        assert_eq!(executavel_do_jogo(&d, "Jogo", None), Some(exe));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn normaliza_como_o_launcher() {
        assert_eq!(normalizar("The Witcher® 3: Wild Hunt"), "witcher3wildhunt");
        assert_eq!(normalizar("Ratchet & Clank (2016)"), "ratchetclank");
        assert_eq!(normalizar("Pokémon"), "pokemon");
        assert_eq!(sem_edicao("Mafia Definitive Edition"), "Mafia");
        assert_eq!(sem_edicao("Fallout 4 Game of the Year Edition"), "Fallout 4");
        assert_eq!(sem_edicao("Control Ultimate Edition"), "Control");
    }

    #[test]
    fn le_a_wiki_e_casa_sem_prefixo() {
        let md = "| Name | Maintainer | Links | Status |\n|---|---|---|---|\n\
| Dishonored 2 | ShortFuse | [Snapshot](https://clshortfuse.github.io/renodx/renodx-dishonored2.addon64) | :white_check_mark: |\n\
| Hollow Knight | Foo | [Nexus](https://www.nexusmods.com/hollowknight/mods/1) | :construction: |\n\
### Unreal Engine\n| Name | Status | Notes |\n|---|---|---|\n| Lies of P | :white_check_mark: | ok |\n\
### Unity Engine\n| Name | Status | Notes |\n|---|---|---|\n| Cuphead | :white_check_mark: | 32 bit |\n";
        let cat = ler_mods_md(md);
        let d2 = achar(&cat, "Dishonored 2", None).unwrap();
        assert_eq!((d2.slug.as_str(), d2.bits, d2.funciona), ("dishonored2", 64, true));
        assert!(achar(&cat, "Dishonored", None).is_none(), "prefixo não casa");
        let hk = achar(&cat, "Hollow Knight", None).unwrap();
        assert!(hk.url.is_none() && !hk.funciona && hk.pagina.as_deref().unwrap().contains("nexusmods"));
        assert_eq!(achar(&cat, "Lies of P", None).unwrap().tipo, Tipo::Unreal);
        assert_eq!(achar(&cat, "Cuphead", None).unwrap().bits, 32);
    }

    #[test]
    fn indice_da_o_appid_e_entrada_nova() {
        let md = "| Name | M | Links | S |\n|---|---|---|---|\n| Resident Evil 4 | x | [S](https://clshortfuse.github.io/renodx/renodx-re4remake.addon64) | :white_check_mark: |\n";
        let mut cat = ler_mods_md(md);
        let idx = r#"{"games":[{"title":"Resident Evil 4","steam_appid":2050650,"mods":[{"id":"re4remake","artifacts":[{"name":"renodx-re4remake.addon64","arch":"x64"}]}]},
            {"title":"Silent Hill 2","steam_appid":2124490,"mods":[{"id":"silenthill2","artifacts":[{"name":"renodx-silenthill2.addon64","arch":"x64"}]}]}]}"#;
        juntar_indice(&mut cat, idx, &HashSet::new());
        assert_eq!(achar(&cat, "Resident Evil 4 Remake", Some(2050650)).unwrap().slug, "re4remake");
        assert!(achar(&cat, "Resident Evil 4", Some(254700)).is_some(), "sem appid casa pelo nome");
        assert_eq!(achar(&cat, "SILENT HILL 2", Some(2124490)).unwrap().url.as_deref(), Some("https://clshortfuse.github.io/renodx/renodx-silenthill2.addon64"));
    }

    #[test]
    fn a_versao_do_reshade_e_a_do_instalador_com_addons() {
        assert_eq!(versao_no_site(r#"<a href="/downloads/ReShade_Setup_6.9.1.exe">x</a> <a href="/downloads/ReShade_Setup_6.9.1_Addon.exe">y</a>"#).as_deref(), Some("6.9.1"));
        assert_eq!(versao_no_site(r#"<a href="/downloads/ReShade_Setup_6.9.1.exe">x</a>"#), None);
    }

    #[test]
    fn zip_anexado_e_ini() {
        let mut d = b"MZ............".to_vec();
        let base = d.len();
        let mut z = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
        z.start_file("ReShade64.dll", zip::write::SimpleFileOptions::default()).unwrap();
        std::io::Write::write_all(&mut z, b"x").unwrap();
        d.extend(z.finish().unwrap().into_inner());
        assert_eq!(base_do_zip(&d), Some(base));
        let dir = std::env::temp_dir().join("tungsten-renodx-ini");
        let _ = std::fs::create_dir_all(&dir);
        let ini = dir.join("ReShade.ini");
        std::fs::write(&ini, "[ADDON]\r\nDisabledAddons=Meu\r\n").unwrap();
        ini_garantir(&ini, "ADDON", "DisabledAddons", "Generic Depth");
        ini_garantir(&ini, "OVERLAY", "TutorialProgress", "4");
        let t = std::fs::read_to_string(&ini).unwrap();
        assert!(t.contains("DisabledAddons=Meu") && !t.contains("Generic Depth") && t.contains("[OVERLAY]\r\nTutorialProgress=4"));
    }

    /// Um `ReShade.ini` salvo em ANSI (acento fora de UTF-8) era lido como vazio e
    /// trocado por uma seção só, a cada ficha aberta: sumiam pastas, teclas e presets.
    #[test]
    fn ini_que_nao_e_utf8_nao_e_trocado() {
        let dir = std::env::temp_dir().join(format!("tungsten-renodx-ini-ansi-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let ini = dir.join("ReShade.ini");
        let ansi = b"[GENERAL]\r\nEffectSearchPaths=C:\\Jogos\\A\xe7\xe3o\\shaders\r\nPresetPath=.\\Meu.ini\r\n".to_vec();
        std::fs::write(&ini, &ansi).unwrap();
        ini_definir(&ini, "INPUT", "GamepadNavigation", "1");
        ini_garantir(&ini, "OVERLAY", "TutorialProgress", "4");
        assert_eq!(std::fs::read(&ini).unwrap(), ansi);

        // Com o BOM do Bloco de Notas: a seção da primeira linha é achada, não repetida.
        std::fs::write(&ini, "\u{feff}[INPUT]\r\nKeyOverlay=36,0,0,0\r\n").unwrap();
        ini_definir(&ini, "INPUT", "GamepadNavigation", "1");
        ini_garantir(&ini, "INPUT", "KeyOverlay", "35,0,0,0");
        let t = std::fs::read_to_string(&ini).unwrap();
        assert!(t.starts_with("\u{feff}[INPUT]\r\n"), "{t:?}");
        assert_eq!(t.matches("[INPUT]").count(), 1, "{t:?}");
        assert!(t.contains("KeyOverlay=36,0,0,0\r\nGamepadNavigation=1"), "{t:?}");

        // Sem o arquivo: nasce com a chave.
        let _ = std::fs::remove_file(&ini);
        ini_definir(&ini, "INPUT", "GamepadNavigation", "1");
        assert_eq!(std::fs::read_to_string(&ini).unwrap(), "[INPUT]\nGamepadNavigation=1\n");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// O catálogo de verdade e um jogo conhecido. `-- --ignored catalogo_de_verdade --nocapture`.
    #[test]
    #[ignore = "usa a rede"]
    fn catalogo_de_verdade() {
        let cat = catalogo().unwrap();
        println!("{} entradas", cat.len());
        for (n, id) in [("Cyberpunk 2077", 1091500), ("Lies of P", 1627720), ("Hollow Knight", 367520), ("Elden Ring", 1245620)] {
            let e = achar(&cat, n, Some(id));
            println!("{n}: {:?}", e.map(|e| (&e.nome, e.tipo, e.funciona, &e.url)));
        }
        assert!(cat.len() > 200);
    }

    /// Os jogos da Steam desta máquina: executável, mod e proxy (só lê). `-- --ignored jogos_da_maquina --nocapture`.
    #[test]
    #[ignore = "lê os jogos instalados e usa a rede"]
    fn jogos_da_maquina() {
        let cat = catalogo().unwrap();
        for j in crate::installed::steam_games() {
            let exe = executavel_do_jogo(&j.install_dir, &j.name, None);
            let m = achar(&cat, &j.name, Some(j.app_id));
            println!(
                "{} ({}) → exe {:?} · mod {:?} · proxy {:?}",
                j.name, j.app_id,
                exe.as_ref().and_then(|e| e.strip_prefix(&j.install_dir).ok()),
                m.map(|m| (&m.nome, m.tipo, m.funciona, m.url.is_some())),
                exe.as_deref().map(nome_do_proxy),
            );
        }
    }

    /// Instala e remove de verdade, numa CÓPIA do executável de `VITRINE_RENODX_EXE` (o jogo
    /// não é tocado). `VITRINE_RENODX_JOGO` é o nome para achar o mod.
    #[test]
    #[ignore = "usa a rede e escreve numa pasta temporária"]
    fn instala_e_remove_numa_copia() {
        let exe = PathBuf::from(std::env::var("VITRINE_RENODX_EXE").expect("VITRINE_RENODX_EXE"));
        let nome = std::env::var("VITRINE_RENODX_JOGO").expect("VITRINE_RENODX_JOGO");
        let caixa = std::env::temp_dir().join("tungsten-renodx-copia");
        let _ = std::fs::remove_dir_all(&caixa);
        std::fs::create_dir_all(&caixa).unwrap();
        let copia = caixa.join(exe.file_name().unwrap());
        std::fs::copy(&exe, &copia).unwrap();
        // Um ReShade "do usuário" já no lugar não pode ser perdido.
        let cat = catalogo().unwrap();
        let m = achar(&cat, &nome, None).expect("mod");
        let msg = instalar(m, &copia).unwrap();
        println!("{msg}");
        let estado = na_pasta(&caixa);
        println!("{estado:?}");
        assert!(estado.addon.is_some() && estado.addon_ligado);
        let proxy = estado.reshade.clone().expect("ReShade");
        assert_eq!(proxy, nome_do_proxy(&copia));
        assert!(caixa.join("ReShade.ini").is_file());
        println!("{}", remover(&copia).unwrap());
        let depois = na_pasta(&caixa);
        assert!(depois.addon.is_none() && depois.reshade.is_none(), "{depois:?}");
    }

    /// O ReShade de verdade: baixa, confere a assinatura e extrai. `-- --ignored reshade_de_verdade`.
    #[test]
    #[ignore = "usa a rede"]
    fn reshade_de_verdade() {
        let d = reshade_pronto(&[6, 8]).unwrap();
        println!("{}", d.display());
        assert!(eh_reshade(&d.join("ReShade64.dll")) && eh_reshade(&d.join("ReShade32.dll")));
    }
}
