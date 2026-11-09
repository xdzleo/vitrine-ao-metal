//! Saves: escolher, antes de jogar, se o save vem do Xbox (nuvem) ou do PC (Steam, Hydra), e
//! sincronizar as outras origens quando o jogo fecha.
//!
//! AS ORIGENS DE UM JOGO:
//! - **Xbox**: a nuvem do Xbox (Connected Storage), lida e escrita pelo `xodus-cli
//!   native-social cloud-save`. Contêineres com blobs nomeados.
//! - **PC**: as pastas onde a versão de PC grava, pelo manifesto do Ludusavi (o mesmo que o
//!   Hydra usa para os saves dele) e pelos perfis conferidos abaixo. Steam e Hydra costumam
//!   gravar no mesmo lugar (`%APPDATA%\Jogo`), e aí são uma origem só.
//! - **Steam**: a nuvem local da Steam (`Steam\userdata\<id>\<appid>\remote`), dos jogos que
//!   só gravam ali.
//! - **Hydra**: a pasta do emulador de Steam do crack ou repack (Goldberg, CODEX, OnlineFix…),
//!   para os mesmos jogos.
//!
//! A CONVERSÃO É PELO NOME: cada blob do Xbox casa com o arquivo do PC de mesmo nome (com ou
//! sem extensão; o Cuphead grava `cuphead_player_data_v1_slot_0` no Xbox e
//! `cuphead_player_data_v1_slot_0.sav` no PC, com o mesmo JSON dentro). Sem nenhum nome em
//! comum e sem perfil, o save do Xbox não serve no PC (e vice-versa): é o caso dos jogos que
//! cifram o save com chaves diferentes em cada loja, e a origem nem aparece na escolha.
//!
//! NADA SE PERDE: antes de sobrescrever qualquer origem, o que estava nela vai para
//! `%LOCALAPPDATA%\Vitrine\saves-backup\<jogo>\<data>\<origem>`.

use std::collections::HashMap;
use std::io::Write;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// O jogo, como a ficha o conhece.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Jogo {
    pub nome: String,
    /// O alvo que a sessão de jogo abre: `steam://…`, `xbox-jogar:…`, um executável…
    pub alvo: String,
    pub steam_id: u32,
    /// O título do Xbox, quando o jogo tem par na conta.
    pub xbox_title: Option<u64>,
    /// A pasta do jogo instalado (o `<base>` do Ludusavi).
    pub pasta: Option<PathBuf>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Origem {
    Xbox,
    Pc,
    Steam,
    Hydra,
}

impl Origem {
    pub fn rotulo(self) -> &'static str {
        match self {
            Origem::Xbox => "Xbox",
            Origem::Pc => "PC",
            Origem::Steam => "Steam",
            Origem::Hydra => "Hydra",
        }
    }
}

/// Uma origem de save com dados (ou o destino vazio da versão que vai abrir).
#[derive(Clone, Debug)]
pub struct Fonte {
    pub origem: Origem,
    /// "Xbox · 28/07/2024", "PC · hoje"…
    pub rotulo: String,
    pub quando: Option<SystemTime>,
    pub arquivos: usize,
    /// PC/Steam/Hydra: as pastas-raiz e os arquivos dentro delas.
    raizes: Vec<PathBuf>,
    pc_arquivos: Vec<PathBuf>,
    /// Hydra/Steam ainda vazios: onde gravar.
    pasta_nova: Option<PathBuf>,
}

/// O que se sabe dos saves de um jogo agora.
#[derive(Clone, Debug, Default)]
pub struct Levantamento {
    pub jogo: Jogo,
    /// As origens com save, a mais recente primeiro. Só as que servem na versão que abre.
    pub fontes: Vec<Fonte>,
    /// Qual origem a versão que abre lê. Pode não estar em `fontes` (ainda vazia).
    pub destino: Option<Origem>,
    /// Por que o Xbox ficou de fora, quando ficou.
    pub aviso: String,
    xbox: Option<XboxTitulo>,
    destino_fonte: Option<Fonte>,
}

impl Levantamento {
    /// O índice da origem que a escolha começa marcando: a mais recente.
    pub fn sugerida(&self) -> usize {
        0
    }
    /// Precisa perguntar? Só com duas origens ou mais.
    pub fn tem_escolha(&self) -> bool {
        self.fontes.len() >= 2
    }
}

// ---------------------------------------------------------------- perfis conferidos

/// Um jogo cujo save foi conferido nos dois lados.
struct Perfil {
    /// Pedaços do nome (minúsculo, sem acento) que identificam o jogo.
    nomes: &'static [&'static str],
    /// A pasta do PC, com `%APPDATA%`, `%LOCALAPPDATA%`, `%USERPROFILE%`.
    pasta_pc: &'static str,
    /// O contêiner do Xbox onde os blobs moram.
    conteiner: &'static str,
    /// A extensão dos arquivos do PC (o blob do Xbox não tem).
    extensao: &'static str,
}

const PERFIS: &[Perfil] = &[
    // Conferido: blobs `cuphead_player_data_v1_slot_N` e `cuphead_settings_data_v1` no Xbox,
    // `%APPDATA%\Cuphead\*.sav` no PC, o mesmo JSON nos dois.
    Perfil { nomes: &["cuphead"], pasta_pc: "%APPDATA%\\Cuphead", conteiner: "GameSaveContainer", extensao: ".sav" },
];

fn normalizar(nome: &str) -> String {
    nome.to_lowercase()
        .chars()
        .map(|c| match c {
            'á' | 'à' | 'â' | 'ã' => 'a',
            'é' | 'ê' => 'e',
            'í' => 'i',
            'ó' | 'ô' | 'õ' => 'o',
            'ú' => 'u',
            'ç' => 'c',
            c if c.is_alphanumeric() => c,
            _ => ' ',
        })
        .collect::<String>()
        .split_whitespace()
        .filter(|p| !matches!(*p, "tm" | "r" | "the" | "edition" | "for" | "windows" | "pc" | "xbox"))
        .collect::<Vec<_>>()
        .join(" ")
}

fn perfil(nome: &str) -> Option<&'static Perfil> {
    let n = normalizar(nome);
    PERFIS.iter().find(|p| p.nomes.iter().any(|x| n.contains(x)))
}

fn expandir(caminho: &str) -> PathBuf {
    let mut s = caminho.to_string();
    for var in ["APPDATA", "LOCALAPPDATA", "USERPROFILE", "PUBLIC", "PROGRAMDATA"] {
        if let Some(v) = std::env::var_os(var) {
            s = s.replace(&format!("%{var}%"), &v.to_string_lossy());
        }
    }
    PathBuf::from(s)
}

// ---------------------------------------------------------------- Ludusavi

/// O manifesto do Ludusavi reduzido ao que serve aqui: pastas de save no Windows por jogo.
#[derive(serde::Serialize, serde::Deserialize, Default)]
struct Manifesto {
    jogos: HashMap<String, EntradaLudusavi>,
}

#[derive(serde::Serialize, serde::Deserialize, Default, Clone)]
struct EntradaLudusavi {
    steam: u32,
    caminhos: Vec<String>,
}

const MANIFESTO_URL: &str = "https://raw.githubusercontent.com/mtkennerly/ludusavi-manifest/master/data/manifest.yaml";

fn raiz_vitrine() -> PathBuf {
    std::env::var_os("LOCALAPPDATA").map(PathBuf::from).unwrap_or_else(std::env::temp_dir).join("Vitrine")
}

/// O manifesto reduzido, do disco; baixado e reduzido de novo a cada sete dias.
fn manifesto() -> Manifesto {
    let cache = raiz_vitrine().join("ludusavi-saves.json");
    let velho = std::fs::metadata(&cache)
        .and_then(|m| m.modified())
        .map_or(true, |t| t.elapsed().unwrap_or_default() > Duration::from_secs(7 * 24 * 3600));
    if velho {
        if let Some(m) = baixar_manifesto() {
            if let Ok(json) = serde_json::to_vec(&m) {
                let _ = std::fs::create_dir_all(raiz_vitrine());
                let _ = std::fs::write(&cache, json);
            }
            return m;
        }
    }
    std::fs::read(&cache).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
}

fn baixar_manifesto() -> Option<Manifesto> {
    let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().ok()?;
    let texto = rt.block_on(async {
        let c = reqwest::Client::builder().timeout(Duration::from_secs(120)).build().ok()?;
        c.get(MANIFESTO_URL).send().await.ok()?.error_for_status().ok()?.text().await.ok()
    })?;
    let bruto: serde_yaml::Value = serde_yaml::from_str(&texto).ok()?;
    let mut jogos = HashMap::new();
    for (nome, dados) in bruto.as_mapping()? {
        let Some(nome) = nome.as_str() else { continue };
        let steam = dados.get("steam").and_then(|s| s.get("id")).and_then(|i| i.as_u64()).unwrap_or(0) as u32;
        let mut caminhos = Vec::new();
        if let Some(files) = dados.get("files").and_then(|f| f.as_mapping()) {
            for (caminho, regra) in files {
                let Some(caminho) = caminho.as_str() else { continue };
                let tags: Vec<&str> = regra.get("tags").and_then(|t| t.as_sequence()).into_iter().flatten().filter_map(|t| t.as_str()).collect();
                if !tags.is_empty() && !tags.contains(&"save") { continue; }
                // Só o que vale no Windows (ou sem restrição de sistema).
                let quando = regra.get("when").and_then(|w| w.as_sequence());
                let windows = quando.map_or(true, |q| q.iter().any(|w| w.get("os").and_then(|o| o.as_str()).map_or(true, |o| o == "windows")));
                if windows { caminhos.push(caminho.to_string()); }
            }
        }
        if !caminhos.is_empty() {
            jogos.insert(normalizar(nome), EntradaLudusavi { steam, caminhos });
        }
    }
    Some(Manifesto { jogos })
}

fn entrada<'a>(m: &'a Manifesto, jogo: &Jogo) -> Option<&'a EntradaLudusavi> {
    if jogo.steam_id != 0 {
        if let Some(e) = m.jogos.values().find(|e| e.steam == jogo.steam_id) { return Some(e); }
    }
    m.jogos.get(&normalizar(&jogo.nome))
}

/// Um caminho do Ludusavi com os marcadores do Windows trocados; `*` onde não se sabe.
fn resolver(caminho: &str, jogo: &Jogo) -> Option<String> {
    let env = |v: &str| std::env::var(v).unwrap_or_default();
    let home = env("USERPROFILE");
    let base = jogo.pasta.as_ref().map(|p| p.to_string_lossy().to_string());
    let mut s = caminho.to_string();
    if s.contains("<base>") { s = s.replace("<base>", base.as_deref()?); }
    if s.contains("<game>") {
        let nome = jogo.pasta.as_ref().and_then(|p| p.file_name()).map(|n| n.to_string_lossy().to_string());
        s = s.replace("<game>", nome.as_deref()?);
    }
    if s.contains("<root>") {
        s = s.replace("<root>", &steam_raiz()?.to_string_lossy());
    }
    for (marca, valor) in [
        ("<home>", home.clone()),
        ("<winAppData>", env("APPDATA")),
        ("<winLocalAppData>", env("LOCALAPPDATA")),
        ("<winLocalAppDataLow>", format!("{home}\\AppData\\LocalLow")),
        ("<winDocuments>", format!("{home}\\Documents")),
        ("<winPublic>", env("PUBLIC")),
        ("<winProgramData>", env("PROGRAMDATA")),
        ("<winDir>", env("WINDIR")),
        ("<osUserName>", env("USERNAME")),
        ("<storeUserId>", "*".to_string()),
        ("<storeGameId>", jogo.steam_id.to_string()),
    ] {
        s = s.replace(marca, &valor);
    }
    if s.contains('<') { return None; }
    Some(s.replace('/', "\\"))
}

fn steam_raiz() -> Option<PathBuf> {
    ["C:\\Program Files (x86)\\Steam", "C:\\Program Files\\Steam"].iter().map(PathBuf::from).find(|p| p.join("steam.exe").exists())
}

/// Os arquivos que casam com um caminho com `*`, `?` e `**`.
fn glob(padrao: &str) -> Vec<PathBuf> {
    let partes: Vec<&str> = padrao.split('\\').filter(|p| !p.is_empty()).collect();
    let Some((primeira, resto)) = partes.split_first() else { return Vec::new() };
    let mut atuais = vec![PathBuf::from(format!("{primeira}\\"))];
    for parte in resto {
        let mut proximos = Vec::new();
        for atual in &atuais {
            if *parte == "**" {
                proximos.extend(descendentes(atual, 6));
                proximos.push(atual.clone());
            } else if parte.contains('*') || parte.contains('?') {
                for e in std::fs::read_dir(atual).into_iter().flatten().flatten() {
                    if casa(parte, &e.file_name().to_string_lossy()) { proximos.push(e.path()); }
                }
            } else {
                let p = atual.join(parte);
                if p.exists() { proximos.push(p); }
            }
        }
        atuais = proximos;
        if atuais.is_empty() { break; }
    }
    atuais
}

fn descendentes(dir: &Path, fundo: u32) -> Vec<PathBuf> {
    let mut v = Vec::new();
    if fundo == 0 { return v; }
    for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let p = e.path();
        if p.is_dir() { v.extend(descendentes(&p, fundo - 1)); v.push(p); }
    }
    v
}

fn casa(padrao: &str, nome: &str) -> bool {
    fn ir(p: &[char], n: &[char]) -> bool {
        match (p.first(), n.first()) {
            (None, None) => true,
            (Some('*'), _) => ir(&p[1..], n) || (!n.is_empty() && ir(p, &n[1..])),
            (Some('?'), Some(_)) => ir(&p[1..], &n[1..]),
            (Some(a), Some(b)) if a.eq_ignore_ascii_case(b) => ir(&p[1..], &n[1..]),
            _ => false,
        }
    }
    let p: Vec<char> = padrao.chars().collect();
    let n: Vec<char> = nome.chars().collect();
    ir(&p, &n)
}

/// Todos os arquivos sob um caminho (arquivo ou pasta), sem os da própria Steam.
fn arquivos_de(p: &Path) -> Vec<PathBuf> {
    if p.is_file() { return vec![p.to_path_buf()]; }
    let mut v = Vec::new();
    for d in descendentes(p, 6).into_iter().chain(std::iter::once(p.to_path_buf())) {
        for e in std::fs::read_dir(&d).into_iter().flatten().flatten() {
            let f = e.path();
            let nome = f.file_name().map(|n| n.to_string_lossy().to_lowercase()).unwrap_or_default();
            // Os controles da própria Steam não são save do jogo.
            if f.is_file() && !matches!(nome.as_str(), "steam_autocloud.vdf" | "remotecache.vdf" | "desktop.ini") { v.push(f); }
        }
    }
    v.sort();
    v.dedup();
    v
}

// ---------------------------------------------------------------- Hydra (emuladores de Steam)

/// As pastas dos emuladores de Steam que cracks e repacks usam, por appid.
fn pastas_hydra(appid: u32) -> Vec<(&'static str, PathBuf)> {
    if appid == 0 { return Vec::new(); }
    [
        ("Goldberg", format!("%APPDATA%\\Goldberg SteamEmu Saves\\{appid}")),
        ("GSE", format!("%APPDATA%\\GSE Saves\\{appid}")),
        ("CODEX", format!("%PUBLIC%\\Documents\\Steam\\CODEX\\{appid}")),
        ("RUNE", format!("%PUBLIC%\\Documents\\Steam\\RUNE\\{appid}")),
        ("CODEX", format!("%APPDATA%\\Steam\\CODEX\\{appid}")),
        ("OnlineFix", format!("%PUBLIC%\\Documents\\OnlineFix\\{appid}")),
        ("EMPRESS", format!("%APPDATA%\\EMPRESS\\{appid}")),
        ("SKIDROW", format!("%LOCALAPPDATA%\\SKIDROW\\{appid}")),
    ]
    .into_iter()
    .map(|(n, p)| (n, expandir(&p)))
    .collect()
}

/// O emulador que o jogo instalado usa, pelos arquivos dele na pasta.
fn emulador_do_jogo(pasta: &Path) -> Option<&'static str> {
    let tem = |n: &str| pasta.join(n).exists() || descendentes(pasta, 2).iter().any(|d| d.join(n).exists());
    if tem("OnlineFix.ini") || tem("OnlineFix64.dll") { return Some("OnlineFix"); }
    if tem("steam_settings") || tem("steam_emu.ini") || tem("steam_interfaces.txt") { return Some("Goldberg"); }
    if tem("codex.ini") || tem("steam_emu.ini") { return Some("CODEX"); }
    if tem("rune.ini") { return Some("RUNE"); }
    if tem("EMPRESS.ini") || tem("empress.ini") { return Some("EMPRESS"); }
    None
}

// ---------------------------------------------------------------- Xbox (xodus-cli)

#[derive(Clone, Debug)]
struct XboxTitulo {
    scid: String,
    pfn: String,
    nome: String,
}

/// Fala com o `xodus-cli native-social cloud-save`.
struct Nuvem {
    cli: PathBuf,
    conta: String,
    titulos: Vec<serde_json::Value>,
}

impl Nuvem {
    fn abrir() -> Option<Self> {
        let cli = std::env::var_os("VITRINE_XODUS_CLI").map(PathBuf::from).or_else(crate::xbox_loja::ferramenta)?;
        let saida = comando(&cli).args(["native-social", "profile", "me"]).output().ok()?;
        let conta = ultima_linha_json(&saida.stdout)?["account"].as_str()?.to_string();
        let mut n = Nuvem { cli, conta, titulos: Vec::new() };
        let v = n.pedir(serde_json::json!({"op": "titles"})).ok()?;
        n.titulos = v["items"].as_array().cloned().unwrap_or_default();
        Some(n)
    }

    fn pedir(&self, mut pedido: serde_json::Value) -> Result<serde_json::Value, String> {
        pedido["account"] = serde_json::json!(self.conta);
        let mut filho = comando(&self.cli)
            .args(["native-social", "cloud-save"])
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::piped())
            .spawn()
            .map_err(|e| e.to_string())?;
        if let Some(mut entrada) = filho.stdin.take() {
            let _ = entrada.write_all(pedido.to_string().as_bytes());
        }
        let saida = filho.wait_with_output().map_err(|e| e.to_string())?;
        match ultima_linha_json(&saida.stdout) {
            Some(v) if saida.status.success() => Ok(v),
            _ => {
                let erro = String::from_utf8_lossy(&saida.stderr);
                let linhas: Vec<&str> = erro.lines().map(str::trim)
                    .filter(|l| !l.is_empty() && !l.contains("DIAGNOSTIC") && !l.starts_with("note:")).collect();
                Err(if linhas.is_empty() { "a nuvem do Xbox não respondeu".into() } else { linhas[linhas.len().saturating_sub(3)..].join(" | ") })
            }
        }
    }

    /// O título do Xbox do jogo: pelo número, senão pelo nome.
    fn titulo(&self, jogo: &Jogo) -> Option<XboxTitulo> {
        let alvo = normalizar(&jogo.nome);
        let achado = self.titulos.iter().find(|t| {
            jogo.xbox_title.is_some_and(|id| t["titleId"].as_str().and_then(|s| s.parse::<u64>().ok()) == Some(id))
        }).or_else(|| self.titulos.iter().find(|t| t["name"].as_str().is_some_and(|n| normalizar(n) == alvo)))?;
        Some(XboxTitulo {
            scid: achado["scid"].as_str()?.to_string(),
            pfn: achado["pfn"].as_str().filter(|p| !p.is_empty())?.to_string(),
            nome: achado["name"].as_str().unwrap_or_default().to_string(),
        })
    }

    /// Baixa todos os contêineres para `dir` (com `index.json`).
    fn baixar(&self, t: &XboxTitulo, dir: &Path) -> Result<serde_json::Value, String> {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        self.pedir(serde_json::json!({"op": "download", "scid": t.scid, "pfn": t.pfn, "dir": dir}))?;
        let index = std::fs::read(dir.join("index.json")).map_err(|e| e.to_string())?;
        serde_json::from_slice(&index).map_err(|e| e.to_string())
    }

    fn enviar(&self, t: &XboxTitulo, dir: &Path, conteiner: &str) -> Result<(), String> {
        self.pedir(serde_json::json!({"op": "upload", "scid": t.scid, "pfn": t.pfn, "dir": dir, "container": conteiner})).map(|_| ())
    }
}

fn comando(cli: &Path) -> std::process::Command {
    let mut c = std::process::Command::new(cli);
    c.creation_flags(CREATE_NO_WINDOW).stdin(std::process::Stdio::null()).stderr(std::process::Stdio::piped());
    c
}

fn ultima_linha_json(bytes: &[u8]) -> Option<serde_json::Value> {
    String::from_utf8_lossy(bytes).lines().rev().find(|l| l.trim_start().starts_with('{')).and_then(|l| serde_json::from_str(l).ok())
}

/// Os blobs de um download do Xbox: (contêiner, blob, arquivo no disco).
fn blobs(index: &serde_json::Value, dir: &Path) -> Vec<(String, String, PathBuf)> {
    let mut v = Vec::new();
    for c in index["containers"].as_array().into_iter().flatten() {
        let nome = c["name"].as_str().unwrap_or_default().to_string();
        let pasta = dir.join(c["folder"].as_str().unwrap_or_default());
        for b in c["blobs"].as_array().into_iter().flatten() {
            v.push((nome.clone(), b["name"].as_str().unwrap_or_default().to_string(), pasta.join(b["file"].as_str().unwrap_or_default())));
        }
    }
    v
}

fn quando_xbox(index: &serde_json::Value) -> Option<SystemTime> {
    index["containers"].as_array()?.iter().filter_map(|c| c["clientFileTime"].as_str()).filter_map(data_iso).max()
}

/// `2024-07-28T21:48:53.94Z` → instante.
fn data_iso(s: &str) -> Option<SystemTime> {
    let n = |a: usize, b: usize| s.get(a..b)?.parse::<i64>().ok();
    let (y, m, d, h, mi, se) = (n(0, 4)?, n(5, 7)?, n(8, 10)?, n(11, 13)?, n(14, 16)?, n(17, 19)?);
    let dias = dias_desde_epoca(y, m, d);
    let seg = dias * 86400 + h * 3600 + mi * 60 + se;
    (seg >= 0).then(|| UNIX_EPOCH + Duration::from_secs(seg as u64))
}

fn dias_desde_epoca(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = (m + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146097 + doe - 719468
}

fn data_curta(t: SystemTime) -> String {
    let seg = t.duration_since(UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0);
    let agora = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0);
    let dias = (agora - seg) / 86400;
    match dias {
        0 => "hoje".into(),
        1 => "ontem".into(),
        2..=6 => format!("há {dias} dias"),
        _ => {
            // Civil a partir dos dias (Howard Hinnant).
            let z = seg.div_euclid(86400) + 719468;
            let era = z.div_euclid(146097);
            let doe = z - era * 146097;
            let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
            let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
            let mp = (5 * doy + 2) / 153;
            let d = doy - (153 * mp + 2) / 5 + 1;
            let m = if mp < 10 { mp + 3 } else { mp - 9 };
            let y = yoe + era * 400 + i64::from(m <= 2);
            format!("{d:02}/{m:02}/{y}")
        }
    }
}

// ---------------------------------------------------------------- casamento Xbox ↔ PC

fn sem_extensao(nome: &str) -> &str {
    nome.rsplit_once('.').map_or(nome, |(a, _)| a)
}

/// Para cada blob do Xbox, o arquivo do PC que é ele: mesmo nome, ou mesmo nome sem extensão.
fn casar(blobs: &[(String, String, PathBuf)], pc: &[PathBuf]) -> Vec<(usize, PathBuf)> {
    let mut v = Vec::new();
    for (i, (_, blob, _)) in blobs.iter().enumerate() {
        let b = blob.to_lowercase();
        let achado = pc.iter().find(|f| f.file_name().is_some_and(|n| n.to_string_lossy().to_lowercase() == b))
            .or_else(|| pc.iter().find(|f| f.file_name().is_some_and(|n| sem_extensao(&n.to_string_lossy()).to_lowercase() == b)));
        if let Some(f) = achado { v.push((i, f.clone())); }
    }
    v
}

// ---------------------------------------------------------------- levantar

fn nova_fonte(origem: Origem, raizes: Vec<PathBuf>, detalhe: &str) -> Fonte {
    let pc_arquivos: Vec<PathBuf> = raizes.iter().flat_map(|r| arquivos_de(r)).collect();
    let quando = pc_arquivos.iter().filter_map(|f| std::fs::metadata(f).and_then(|m| m.modified()).ok()).max();
    let nome = if detalhe.is_empty() { origem.rotulo().to_string() } else { format!("{} ({detalhe})", origem.rotulo()) };
    Fonte {
        origem,
        rotulo: match quando { Some(t) => format!("{nome} · {}", data_curta(t)), None => format!("{nome} · vazio") },
        quando,
        arquivos: pc_arquivos.len(),
        raizes,
        pc_arquivos,
        pasta_nova: None,
    }
}

/// Lê todas as origens de save do jogo. Faz rede (manifesto, nuvem do Xbox): fora do quadro.
pub fn levantar(jogo: &Jogo) -> Levantamento {
    let mut lev = Levantamento { jogo: jogo.clone(), ..Default::default() };
    let perfil = perfil(&jogo.nome);
    let man = manifesto();

    // PC e Steam: o Ludusavi (e o perfil).
    let mut pc_raizes = Vec::new();
    let mut steam_raizes = Vec::new();
    if let Some(p) = perfil { pc_raizes.push(expandir(p.pasta_pc)); }
    if let Some(e) = entrada(&man, jogo) {
        for c in &e.caminhos {
            let Some(r) = resolver(c, jogo) else { continue };
            for achado in glob(&r) {
                let minusculo = achado.to_string_lossy().to_lowercase();
                // O cache local da versão da loja (`Packages\…\wgs`) é do Xbox, não do PC.
                if minusculo.contains("\\appdata\\local\\packages\\") { continue; }
                let em_userdata = minusculo.contains("\\steam\\userdata\\");
                if em_userdata { steam_raizes.push(achado) } else { pc_raizes.push(achado) }
            }
        }
    }
    pc_raizes.sort();
    pc_raizes.dedup();
    let pc = nova_fonte(Origem::Pc, pc_raizes.clone(), "");
    let steam = nova_fonte(Origem::Steam, steam_raizes, "");

    // Hydra: as pastas dos emuladores de Steam.
    let emulador_instalado = jogo.pasta.as_deref().and_then(emulador_do_jogo);
    let mut hydra: Option<Fonte> = None;
    for (emu, pasta) in pastas_hydra(jogo.steam_id) {
        if pasta.exists() && !arquivos_de(&pasta).is_empty() {
            hydra = Some(nova_fonte(Origem::Hydra, vec![pasta], emu));
            break;
        }
    }
    if hydra.is_none() {
        if let Some(emu) = emulador_instalado {
            if let Some((_, pasta)) = pastas_hydra(jogo.steam_id).into_iter().find(|(n, _)| *n == emu) {
                let mut f = nova_fonte(Origem::Hydra, vec![pasta.clone()], emu);
                f.pasta_nova = Some(pasta);
                hydra = Some(f);
            }
        }
    }

    // O destino: o que a versão que vai abrir lê.
    let alvo = jogo.alvo.to_lowercase();
    let destino = if alvo.starts_with(crate::xbox_loja::JOGAR) || alvo.starts_with(crate::xbox_loja::PREFIXO) {
        Origem::Xbox
    } else if alvo.starts_with("steam:") {
        if steam.arquivos > 0 && pc.arquivos == 0 { Origem::Steam } else { Origem::Pc }
    } else if hydra.is_some() && pc.arquivos == 0 {
        Origem::Hydra
    } else {
        Origem::Pc
    };
    lev.destino = Some(destino);

    // Xbox: a nuvem, se o jogo tem par e o formato casa com o do PC.
    let mut xbox_fonte = None;
    if let Some(nuvem) = Nuvem::abrir() {
        if let Some(t) = nuvem.titulo(jogo) {
            let dir = std::env::temp_dir().join("vitrine-saves").join(format!("{}-levantar", t.scid));
            let _ = std::fs::remove_dir_all(&dir);
            match nuvem.baixar(&t, &dir) {
                Ok(index) => {
                    let bl = blobs(&index, &dir);
                    let pc_todos: Vec<PathBuf> = [&pc, &steam].iter().flat_map(|f| f.pc_arquivos.clone())
                        .chain(hydra.iter().flat_map(|f| f.pc_arquivos.clone())).collect();
                    let casam = !casar(&bl, &pc_todos).is_empty() || perfil.is_some();
                    if bl.is_empty() {
                        lev.aviso = format!("{}: nenhum save na nuvem do Xbox", t.nome);
                    } else if casam || destino == Origem::Xbox {
                        let quando = quando_xbox(&index);
                        xbox_fonte = Some(Fonte {
                            origem: Origem::Xbox,
                            rotulo: format!("Xbox · {}", quando.map_or("sem data".into(), data_curta)),
                            quando,
                            arquivos: bl.len(),
                            raizes: vec![dir.clone()],
                            pc_arquivos: Vec::new(),
                            pasta_nova: None,
                        });
                    } else {
                        lev.aviso = "o save do Xbox deste jogo tem outro formato e não serve no PC".into();
                    }
                    lev.xbox = Some(t);
                }
                Err(e) => lev.aviso = format!("nuvem do Xbox: {e}"),
            }
        }
    }

    let mut fontes: Vec<Fonte> = Vec::new();
    if let Some(x) = xbox_fonte { fontes.push(x); }
    for f in [Some(pc), Some(steam), hydra].into_iter().flatten() {
        if f.origem == destino { lev.destino_fonte = Some(f.clone()); }
        if f.arquivos > 0 { fontes.push(f); }
    }
    if destino == Origem::Xbox {
        lev.destino_fonte = fontes.iter().find(|f| f.origem == Origem::Xbox).cloned();
        // Na versão da loja, só serve um save do PC que casa com o do Xbox.
        if lev.xbox.is_none() { fontes.retain(|f| f.origem == Origem::Xbox); }
    }
    fontes.sort_by(|a, b| b.quando.cmp(&a.quando));
    lev.fontes = fontes;
    lev
}

// ---------------------------------------------------------------- aplicar e sincronizar

fn pasta_backup(jogo: &Jogo, origem: Origem) -> PathBuf {
    let agora = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    let nome: String = jogo.nome.chars().map(|c| if c.is_alphanumeric() || c == ' ' { c } else { '_' }).collect();
    raiz_vitrine().join("saves-backup").join(nome.trim()).join(agora.to_string()).join(origem.rotulo())
}

fn copiar_para_backup(arquivos: &[PathBuf], raizes: &[PathBuf], destino: &Path) -> std::io::Result<()> {
    for f in arquivos {
        let relativo = raizes.iter().find_map(|r| f.strip_prefix(r).ok()).map(Path::to_path_buf)
            .unwrap_or_else(|| PathBuf::from(f.file_name().unwrap_or_default()));
        let alvo = destino.join(relativo);
        if let Some(p) = alvo.parent() { std::fs::create_dir_all(p)?; }
        std::fs::copy(f, alvo)?;
    }
    Ok(())
}

/// Copia o save da origem `de` para a origem `para` do levantamento, com backup de `para`.
fn transferir(lev: &Levantamento, de: &Fonte, para: &Fonte, nuvem: Option<&Nuvem>) -> Result<String, String> {
    let perfil = perfil(&lev.jogo.nome);
    match (de.origem, para.origem) {
        (a, b) if a == b => Ok(String::new()),
        (Origem::Xbox, _) => {
            // Xbox → PC: cada blob que casa vira o arquivo do PC.
            let dir = de.raizes.first().ok_or("sem o save do Xbox")?;
            let index: serde_json::Value = serde_json::from_slice(&std::fs::read(dir.join("index.json")).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
            let bl = blobs(&index, dir);
            let mut pares = casar(&bl, &para.pc_arquivos);
            if pares.is_empty() {
                // Destino vazio: só com perfil se sabe a pasta e a extensão.
                let p = perfil.ok_or("o save do Xbox não casa com os arquivos do PC")?;
                let raiz = expandir(p.pasta_pc);
                pares = bl.iter().enumerate().filter(|(_, (c, b, _))| c == p.conteiner && !b.contains('|'))
                    .map(|(i, (_, b, _))| (i, raiz.join(format!("{b}{}", p.extensao)))).collect();
            }
            if pares.is_empty() { return Err("nada do save do Xbox serve no PC".into()); }
            let backup = pasta_backup(&lev.jogo, para.origem);
            copiar_para_backup(&para.pc_arquivos, &para.raizes, &backup).map_err(|e| format!("backup: {e}"))?;
            for (i, arquivo) in &pares {
                if let Some(p) = arquivo.parent() { std::fs::create_dir_all(p).map_err(|e| e.to_string())?; }
                std::fs::copy(&bl[*i].2, arquivo).map_err(|e| e.to_string())?;
            }
            Ok(format!("{} arquivos do Xbox no {}", pares.len(), para.origem.rotulo()))
        }
        (_, Origem::Xbox) => {
            // PC → Xbox: troca nos contêineres os blobs que casam e envia.
            let nuvem = nuvem.ok_or("sem acesso à nuvem do Xbox")?;
            let t = lev.xbox.as_ref().ok_or("este jogo não tem par na conta do Xbox")?;
            let dir = std::env::temp_dir().join("vitrine-saves").join(format!("{}-enviar", t.scid));
            let _ = std::fs::remove_dir_all(&dir);
            let index = nuvem.baixar(t, &dir)?;
            // O backup do Xbox é o que estava na nuvem.
            let backup = pasta_backup(&lev.jogo, Origem::Xbox);
            copiar_para_backup(&arquivos_de(&dir), std::slice::from_ref(&dir), &backup).map_err(|e| format!("backup: {e}"))?;
            let bl = blobs(&index, &dir);
            let pares = casar(&bl, &de.pc_arquivos);
            if pares.is_empty() { return Err("o save do PC não casa com o do Xbox (sem contêiner para gravar)".into()); }
            let mut conteineres: Vec<String> = Vec::new();
            for (i, arquivo) in &pares {
                std::fs::copy(arquivo, &bl[*i].2).map_err(|e| e.to_string())?;
                if !conteineres.contains(&bl[*i].0) { conteineres.push(bl[*i].0.clone()); }
            }
            for c in &conteineres { nuvem.enviar(t, &dir, c)?; }
            Ok(format!("{} arquivos do {} na nuvem do Xbox", pares.len(), de.origem.rotulo()))
        }
        _ => {
            // PC ↔ Steam ↔ Hydra: mesmo nome, mesmo lugar relativo.
            let raiz = para.raizes.first().cloned().or_else(|| para.pasta_nova.clone()).ok_or("sem pasta de destino")?;
            let backup = pasta_backup(&lev.jogo, para.origem);
            copiar_para_backup(&para.pc_arquivos, &para.raizes, &backup).map_err(|e| format!("backup: {e}"))?;
            let mut n = 0;
            for f in &de.pc_arquivos {
                let nome = f.file_name().unwrap_or_default();
                let alvo = para.pc_arquivos.iter().find(|g| g.file_name() == Some(nome)).cloned().unwrap_or_else(|| {
                    let rel = de.raizes.iter().find_map(|r| f.strip_prefix(r).ok()).map(Path::to_path_buf).unwrap_or_else(|| PathBuf::from(nome));
                    raiz.join(rel)
                });
                if let Some(p) = alvo.parent() { std::fs::create_dir_all(p).map_err(|e| e.to_string())?; }
                std::fs::copy(f, &alvo).map_err(|e| e.to_string())?;
                n += 1;
            }
            Ok(format!("{n} arquivos do {} no {}", de.origem.rotulo(), para.origem.rotulo()))
        }
    }
}

/// Antes de jogar: põe o save escolhido onde a versão que abre lê.
pub fn aplicar(lev: &Levantamento, escolha: usize) -> Result<String, String> {
    let de = lev.fontes.get(escolha).ok_or("escolha inválida")?;
    let destino = lev.destino.ok_or("sem destino")?;
    if de.origem == destino { return Ok(String::new()); }
    let para = lev.destino_fonte.clone().unwrap_or_else(|| Fonte {
        origem: destino, rotulo: String::new(), quando: None, arquivos: 0,
        raizes: Vec::new(), pc_arquivos: Vec::new(), pasta_nova: None,
    });
    let nuvem = if destino == Origem::Xbox { Nuvem::abrir() } else { None };
    transferir(lev, de, &para, nuvem.as_ref())
}

/// Depois de jogar: o save da versão jogada vai para as outras origens que já tinham save.
pub fn sincronizar(jogo: &Jogo) -> Result<String, String> {
    // A versão da loja manda o save para a nuvem ao fechar: dá tempo a ela.
    if jogo.alvo.starts_with(crate::xbox_loja::JOGAR) { std::thread::sleep(Duration::from_secs(8)); }
    let lev = levantar(jogo);
    let destino = lev.destino.ok_or("sem destino")?;
    let de = lev.fontes.iter().find(|f| f.origem == destino).cloned().ok_or("o jogo não deixou save")?;
    let nuvem = Nuvem::abrir();
    let mut feitos = Vec::new();
    for para in lev.fontes.iter().filter(|f| f.origem != destino) {
        match transferir(&lev, &de, para, nuvem.as_ref()) {
            Ok(m) if !m.is_empty() => feitos.push(m),
            Ok(_) => {}
            Err(e) => feitos.push(format!("{}: {e}", para.origem.rotulo())),
        }
    }
    Ok(feitos.join(" · "))
}

// ---------------------------------------------------------------- baixar todos

/// Onde o "baixar todos" guarda: uma pasta por jogo, mais o `relatorio.txt`.
pub fn pasta_todos() -> PathBuf {
    std::env::var_os("USERPROFILE").map(PathBuf::from).unwrap_or_else(raiz_vitrine)
        .join("Documents").join("Saves da nuvem Xbox")
}

/// Andamento do "baixar todos os saves" da conta Xbox ativa.
#[derive(Clone, Debug, Default)]
pub struct Lote {
    pub total: usize,
    pub feitos: usize,
    pub com_save: usize,
    pub vazios: usize,
    /// Títulos sem versão de PC/Windows (360, só console): a nuvem não entrega.
    pub pulados: usize,
    pub falhas: usize,
    pub atual: String,
    pub terminou: bool,
    pub pasta: PathBuf,
    /// O lote nem começou (sem conta, sem `xodus-cli`).
    pub erro: String,
}

/// Quantos títulos ao mesmo tempo: mais que isso a Microsoft passa a recusar.
const LOTE_PARALELO: usize = 6;

fn nome_de_pasta(nome: &str) -> String {
    let s: String = nome.chars().map(|c| if "<>:\"/\\|?*".contains(c) || c.is_control() { '_' } else { c }).collect();
    s.trim().trim_end_matches('.').trim().to_string()
}

/// Baixa o save da nuvem de todos os títulos da conta para `pasta_todos()`.
/// O que já tem `index.json` na pasta não é baixado de novo; o que falhou, sim.
/// `avisar` recebe o andamento a cada título.
pub fn baixar_todos(avisar: &(dyn Fn(Lote) + Sync)) -> Lote {
    let pasta = pasta_todos();
    let mut lote = Lote { pasta: pasta.clone(), ..Default::default() };
    let Some(nuvem) = Nuvem::abrir() else {
        lote.erro = "sem acesso à nuvem do Xbox: conecte a conta".into();
        lote.terminou = true;
        return lote;
    };
    if let Err(e) = std::fs::create_dir_all(&pasta) {
        lote.erro = format!("não deu para criar {}: {e}", pasta.display());
        lote.terminou = true;
        return lote;
    }
    lote.total = nuvem.titulos.len();
    avisar(lote.clone());
    let estado = std::sync::Mutex::new((lote, Vec::<String>::new()));
    let proximo = std::sync::atomic::AtomicUsize::new(0);
    std::thread::scope(|escopo| {
        for _ in 0..LOTE_PARALELO {
            escopo.spawn(|| loop {
                let i = proximo.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                let Some(t) = nuvem.titulos.get(i) else { break };
                let nome = t["name"].as_str().filter(|n| !n.is_empty()).or(t["scid"].as_str()).unwrap_or("?").to_string();
                let scid = t["scid"].as_str().unwrap_or_default();
                let pfn = t["pfn"].as_str().unwrap_or_default();
                let dir = pasta.join(nome_de_pasta(&nome));
                let resultado: Result<(), String> = if scid.is_empty() || pfn.is_empty() {
                    Err(String::new())
                } else if dir.join("index.json").is_file() {
                    Ok(())
                } else {
                    let titulo = XboxTitulo { scid: scid.into(), pfn: pfn.into(), nome: nome.clone() };
                    match nuvem.baixar(&titulo, &dir) {
                        Ok(_) => Ok(()),
                        Err(e) => {
                            // Pasta vazia de uma falha: some, para a próxima vez tentar de novo.
                            if std::fs::read_dir(&dir).map(|mut d| d.next().is_none()).unwrap_or(false) { let _ = std::fs::remove_dir(&dir); }
                            Err(if e.is_empty() { "falhou".into() } else { e })
                        }
                    }
                };
                let mut g = estado.lock().unwrap();
                let (l, rel) = &mut *g;
                l.feitos += 1;
                l.atual = nome.clone();
                match &resultado {
                    Err(e) if e.is_empty() => { l.pulados += 1; rel.push(format!("{nome}\tsem versão de PC/Windows")); }
                    Err(e) => { l.falhas += 1; rel.push(format!("{nome}\terro: {e}")); }
                    // Já baixado antes ou agora: conta pelo que está na pasta.
                    Ok(_) if arquivos_de(&dir).len() > 1 => {
                        l.com_save += 1;
                        rel.push(format!("{nome}\t{} arquivos", arquivos_de(&dir).len() - 1));
                    }
                    Ok(_) => { l.vazios += 1; rel.push(format!("{nome}\tnuvem vazia")); }
                }
                let copia = l.clone();
                drop(g);
                avisar(copia);
            });
        }
    });
    let (mut lote, mut rel) = estado.into_inner().unwrap();
    rel.sort();
    let cabeca = format!(
        "Conta: {}\n{} títulos · {} com save · {} vazios · {} sem versão de PC · {} falharam\n\n",
        nuvem.conta, lote.total, lote.com_save, lote.vazios, lote.pulados, lote.falhas
    );
    let _ = std::fs::write(pasta.join("relatorio.txt"), cabeca + &rel.join("\n") + "\n");
    lote.terminou = true;
    lote.atual.clear();
    lote
}

// ---------------------------------------------------------------- serviço

pub enum Comando {
    /// Lê as origens do jogo (ao abrir a ficha).
    Levantar(Jogo),
    /// Aplica a escolha e responde `Evento::Pronto` (a sessão abre o jogo depois).
    Aplicar { jogo: Jogo, escolha: usize },
    /// O jogo fechou: sincroniza as outras origens.
    Sincronizar(Jogo),
    /// Baixa o save da nuvem de todos os jogos da conta (num fio à parte).
    BaixarTodos,
}

pub enum Evento {
    Levantado(Levantamento),
    Pronto { alvo: String, mensagem: Result<String, String> },
    Sincronizado(Result<String, String>),
    /// Andamento do `BaixarTodos`; o último vem com `terminou`.
    Lote(Lote),
}

pub struct Servico {
    tx: std::sync::mpsc::Sender<Comando>,
    rx: std::sync::mpsc::Receiver<Evento>,
}

impl Servico {
    pub fn start() -> Self {
        let (tx, entrada) = std::sync::mpsc::channel::<Comando>();
        let (saida, rx) = std::sync::mpsc::channel::<Evento>();
        let _ = std::thread::Builder::new().name("vitrine-saves".into()).spawn(move || {
            let mut ultimo: Option<Levantamento> = None;
            let lote_rodando = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
            for c in entrada {
                if let Comando::BaixarTodos = c {
                    // Leva minutos: fora deste fio, para a ficha do jogo seguir respondendo.
                    if !lote_rodando.swap(true, std::sync::atomic::Ordering::SeqCst) {
                        let (saida, rodando) = (saida.clone(), lote_rodando.clone());
                        let _ = std::thread::Builder::new().name("vitrine-saves-todos".into()).spawn(move || {
                            let ultimo_aviso = std::sync::Mutex::new(std::time::Instant::now() - Duration::from_secs(1));
                            let fim = baixar_todos(&|l| {
                                // No máximo ~8 avisos por segundo: a barra não precisa de mais.
                                let mut t = ultimo_aviso.lock().unwrap();
                                if t.elapsed() >= Duration::from_millis(120) {
                                    *t = std::time::Instant::now();
                                    let _ = saida.send(Evento::Lote(l));
                                    crate::wake::notify();
                                }
                            });
                            rodando.store(false, std::sync::atomic::Ordering::SeqCst);
                            let _ = saida.send(Evento::Lote(fim));
                            crate::wake::notify();
                        });
                    }
                    continue;
                }
                let evento = match c {
                    Comando::Levantar(jogo) => {
                        let lev = levantar(&jogo);
                        ultimo = Some(lev.clone());
                        Evento::Levantado(lev)
                    }
                    Comando::Aplicar { jogo, escolha } => {
                        let lev = match ultimo.take().filter(|l| l.jogo == jogo) { Some(l) => l, None => levantar(&jogo) };
                        let mensagem = aplicar(&lev, escolha);
                        Evento::Pronto { alvo: jogo.alvo, mensagem }
                    }
                    Comando::Sincronizar(jogo) => Evento::Sincronizado(sincronizar(&jogo)),
                    Comando::BaixarTodos => continue,
                };
                if saida.send(evento).is_err() { break; }
                crate::wake::notify();
            }
        });
        Self { tx, rx }
    }
    pub fn send(&self, c: Comando) {
        let _ = self.tx.send(c);
    }
    pub fn poll(&self) -> Option<Evento> {
        self.rx.try_recv().ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn casa_blob_do_xbox_com_arquivo_do_pc_com_ou_sem_extensao() {
        let bl = vec![
            ("GameSaveContainer".into(), "cuphead_player_data_v1_slot_0".into(), PathBuf::from("x0")),
            ("GameSaveContainer".into(), "r2|0|1|0|abc".into(), PathBuf::from("x1")),
        ];
        let pc = vec![PathBuf::from("C:\\a\\cuphead_player_data_v1_slot_0.sav"), PathBuf::from("C:\\a\\outro.sav")];
        let pares = casar(&bl, &pc);
        assert_eq!(pares.len(), 1);
        assert_eq!(pares[0].0, 0);
    }

    /// Com a conta de verdade: as origens do Cuphead (só lê, não aplica nada).
    #[test]
    #[ignore = "usa a rede, o manifesto do Ludusavi e a nuvem do Xbox da conta"]
    fn levanta_o_cuphead_de_verdade() {
        let jogo = Jogo { nome: "Cuphead".into(), alvo: "steam://rungameid/268910".into(), steam_id: 268910, ..Default::default() };
        let lev = levantar(&jogo);
        println!("destino: {:?} · aviso: {}", lev.destino, lev.aviso);
        for f in &lev.fontes { println!("  {} ({} arquivos) {:?}", f.rotulo, f.arquivos, f.raizes); }
        assert!(lev.fontes.iter().any(|f| f.origem == Origem::Pc));
    }

    /// Xbox → PC numa CÓPIA da pasta do PC: os arquivos convertidos têm os bytes dos blobs.
    #[test]
    #[ignore = "usa a nuvem do Xbox da conta"]
    fn converte_o_cuphead_do_xbox_numa_copia_do_pc() {
        let jogo = Jogo { nome: "Cuphead".into(), alvo: "steam://rungameid/268910".into(), steam_id: 268910, ..Default::default() };
        let lev = levantar(&jogo);
        let xbox = lev.fontes.iter().find(|f| f.origem == Origem::Xbox).expect("sem save do Xbox").clone();
        let pc = lev.fontes.iter().find(|f| f.origem == Origem::Pc).expect("sem save do PC").clone();
        let caixa = std::env::temp_dir().join("vitrine-saves-teste");
        let _ = std::fs::remove_dir_all(&caixa);
        let raiz = pc.raizes.iter().find(|r| r.ends_with("Cuphead") && r.to_string_lossy().contains("Roaming")).unwrap();
        for f in arquivos_de(raiz) { std::fs::create_dir_all(&caixa).unwrap(); std::fs::copy(&f, caixa.join(f.file_name().unwrap())).unwrap(); }
        let copia = nova_fonte(Origem::Pc, vec![caixa.clone()], "");
        let msg = transferir(&lev, &xbox, &copia, None).unwrap();
        println!("{msg}");
        let dir = &xbox.raizes[0];
        let index: serde_json::Value = serde_json::from_slice(&std::fs::read(dir.join("index.json")).unwrap()).unwrap();
        let blob = blobs(&index, dir).into_iter().find(|b| b.1 == "cuphead_player_data_v1_slot_0").unwrap();
        assert_eq!(std::fs::read(caixa.join("cuphead_player_data_v1_slot_0.sav")).unwrap(), std::fs::read(&blob.2).unwrap());
    }

    /// Baixa (só lê) o save da nuvem de um jogo pelo nome exato do título:
    /// `VITRINE_JOGO="..." -- --ignored baixa_o_save_da_nuvem`. Vai para
    /// `%LOCALAPPDATA%\Vitrine\saves-nuvem\<nome>`.
    #[test]
    #[ignore = "usa a nuvem do Xbox da conta"]
    fn baixa_o_save_da_nuvem() {
        let nome = std::env::var("VITRINE_JOGO").expect("VITRINE_JOGO");
        let nuvem = Nuvem::abrir().expect("sem nuvem");
        let alvo = nuvem.titulos.iter().find(|t| t["name"].as_str() == Some(nome.as_str()) && t["pfn"].as_str().is_some_and(|p| !p.is_empty())).expect("título não está na conta");
        let t = XboxTitulo {
            scid: alvo["scid"].as_str().unwrap().to_string(),
            pfn: alvo["pfn"].as_str().unwrap_or_default().to_string(),
            nome: nome.clone(),
        };
        let seguro: String = nome.chars().map(|c| if c.is_alphanumeric() || c == ' ' { c } else { '_' }).collect();
        let dir = crate::emulators::directory().join("saves-nuvem").join(seguro.trim());
        let _ = std::fs::remove_dir_all(&dir);
        let index = nuvem.baixar(&t, &dir).expect("baixar");
        let bl = blobs(&index, &dir);
        println!("{} · salvo em {:?} · {} blobs em {}", nome, quando_xbox(&index), bl.len(), dir.display());
        for (c, b, caminho) in &bl {
            println!("  {c}/{b}: {} bytes", std::fs::metadata(caminho).map(|m| m.len()).unwrap_or(0));
        }
    }

    /// Envia para a nuvem o conteúdo de uma pasta baixada (mesmo formato do `baixar`),
    /// pelo nome exato do título, e baixa de novo para conferir byte a byte.
    /// `VITRINE_JOGO="..." VITRINE_PASTA="..." -- --ignored envia_pasta_para_a_nuvem`.
    #[test]
    #[ignore = "ESCREVE na nuvem do Xbox da conta"]
    fn envia_pasta_para_a_nuvem() {
        let nome = std::env::var("VITRINE_JOGO").expect("VITRINE_JOGO");
        let pasta = PathBuf::from(std::env::var("VITRINE_PASTA").expect("VITRINE_PASTA"));
        let nuvem = Nuvem::abrir().expect("sem nuvem");
        let alvo = nuvem.titulos.iter().find(|t| t["name"].as_str() == Some(nome.as_str())).expect("título não está na conta");
        let t = XboxTitulo { scid: alvo["scid"].as_str().unwrap().into(), pfn: alvo["pfn"].as_str().unwrap_or_default().into(), nome: nome.clone() };
        let index: serde_json::Value = serde_json::from_slice(&std::fs::read(pasta.join("index.json")).unwrap()).unwrap();
        let enviar = blobs(&index, &pasta);
        let mut conteineres: Vec<String> = enviar.iter().map(|b| b.0.clone()).collect();
        conteineres.dedup();
        for c in &conteineres { nuvem.enviar(&t, &pasta, c).expect("enviar"); println!("enviado: {c}"); }
        let volta = std::env::temp_dir().join("vitrine-saves-conferir");
        let _ = std::fs::remove_dir_all(&volta);
        let depois = nuvem.baixar(&t, &volta).unwrap();
        let bd = blobs(&depois, &volta);
        for (c, b, p) in &enviar {
            let na_nuvem = bd.iter().find(|x| &x.0 == c && &x.1 == b).map(|x| std::fs::read(&x.2).unwrap());
            assert_eq!(na_nuvem.as_deref(), Some(std::fs::read(p).unwrap().as_slice()), "{c}/{b} difere na nuvem");
            println!("  {c}/{b}: igual na nuvem");
        }
        println!("nuvem agora: {:?}", quando_xbox(&depois));
    }

    #[test]
    fn nome_de_pasta_tira_o_que_o_windows_recusa() {
        assert_eq!(nome_de_pasta("Call of Duty®: WWII"), "Call of Duty®_ WWII");
        assert_eq!(nome_de_pasta("Watch Dogs?2 ."), "Watch Dogs_2");
        assert_eq!(nome_de_pasta(r"A|B/C\D"), "A_B_C_D");
    }

    /// O "baixar todos" de verdade, para `pasta_todos()` (só lê a nuvem).
    /// `-- --ignored baixa_todos_os_saves --nocapture`.
    #[test]
    #[ignore = "usa a nuvem do Xbox da conta e escreve em Documentos"]
    fn baixa_todos_os_saves() {
        let fim = baixar_todos(&|l| println!("{}/{} · {} com save · {} falhas · {}", l.feitos, l.total, l.com_save, l.falhas, l.atual));
        println!("FIM {fim:?}");
        assert!(fim.erro.is_empty(), "{}", fim.erro);
        assert_eq!(fim.feitos, fim.total);
        assert!(fim.pasta.join("relatorio.txt").is_file());
    }

    /// Lista os títulos com save na nuvem do Xbox da conta (só lê).
    /// `-- --ignored lista_a_nuvem_do_xbox`.
    #[test]
    #[ignore = "usa a nuvem do Xbox da conta"]
    fn lista_a_nuvem_do_xbox() {
        let nuvem = Nuvem::abrir().expect("sem nuvem");
        println!("{} títulos", nuvem.titulos.len());
        for t in &nuvem.titulos {
            println!("TITULO {}", t);
        }
    }

    /// PC (o save da Steam) → nuvem do Xbox, de verdade, e confere baixando de novo: cada
    /// blob que casa tem que ter os bytes do arquivo do PC. `-- --ignored envia_o_save_do_pc_do_cuphead`.
    #[test]
    #[ignore = "SOBRESCREVE o save do Cuphead na nuvem do Xbox (com backup antes)"]
    fn envia_o_save_do_pc_do_cuphead() {
        let jogo = Jogo { nome: "Cuphead".into(), alvo: "steam://rungameid/268910".into(), steam_id: 268910, ..Default::default() };
        let lev = levantar(&jogo);
        for f in &lev.fontes { println!("origem: {} ({} arquivos) {:?}", f.rotulo, f.arquivos, f.raizes); }
        let pc = lev.fontes.iter().find(|f| f.origem == Origem::Pc).or_else(|| lev.fontes.iter().find(|f| f.origem == Origem::Steam)).expect("sem save do PC/Steam").clone();
        let xbox = lev.fontes.iter().find(|f| f.origem == Origem::Xbox).expect("sem save do Xbox na nuvem").clone();
        let nuvem = Nuvem::abrir().expect("sem nuvem");
        let t = lev.xbox.clone().expect("sem título do Xbox");
        // Antes: o que a nuvem tinha, para dizer o que mudou.
        let antes_dir = std::env::temp_dir().join("vitrine-saves-antes");
        let _ = std::fs::remove_dir_all(&antes_dir);
        let antes = nuvem.baixar(&t, &antes_dir).unwrap();
        let msg = transferir(&lev, &pc, &xbox, Some(&nuvem)).expect("envio");
        println!("{msg}");
        let depois_dir = std::env::temp_dir().join("vitrine-saves-depois");
        let _ = std::fs::remove_dir_all(&depois_dir);
        let depois = nuvem.baixar(&t, &depois_dir).unwrap();
        let (ba, bd) = (blobs(&antes, &antes_dir), blobs(&depois, &depois_dir));
        let pares = casar(&bd, &pc.pc_arquivos);
        assert!(!pares.is_empty());
        let mut mudaram = 0;
        for (i, arquivo) in &pares {
            let (c, nome, caminho) = &bd[*i];
            let novo = std::fs::read(caminho).unwrap();
            assert_eq!(novo, std::fs::read(arquivo).unwrap(), "{c}/{nome} na nuvem difere do PC");
            let velho = ba.iter().find(|b| &b.0 == c && &b.1 == nome).map(|b| std::fs::read(&b.2).unwrap());
            let mudou = velho.as_ref() != Some(&novo);
            mudaram += mudou as usize;
            println!("  {c}/{nome}: {} bytes, igual ao PC{}", novo.len(), if mudou { ", MUDOU na nuvem" } else { ", já era igual" });
        }
        println!("nuvem antes {:?}, depois {:?} · {mudaram} de {} blobs mudaram", quando_xbox(&antes), quando_xbox(&depois), pares.len());
    }

    /// O envio para a nuvem, sem mudar o save: baixa e manda o MESMO contêiner de volta.
    #[test]
    #[ignore = "escreve na nuvem do Xbox da conta (o mesmo conteúdo que já está lá)"]
    fn reenvia_o_cuphead_sem_mudar_nada() {
        let nuvem = Nuvem::abrir().expect("sem nuvem");
        let jogo = Jogo { nome: "Cuphead".into(), ..Default::default() };
        let t = nuvem.titulo(&jogo).expect("sem título");
        let dir = std::env::temp_dir().join("vitrine-saves-reenvio");
        let _ = std::fs::remove_dir_all(&dir);
        let antes = nuvem.baixar(&t, &dir).unwrap();
        nuvem.enviar(&t, &dir, "GameSaveContainer").unwrap();
        let dir2 = std::env::temp_dir().join("vitrine-saves-reenvio-2");
        let _ = std::fs::remove_dir_all(&dir2);
        let depois = nuvem.baixar(&t, &dir2).unwrap();
        let (a, b) = (blobs(&antes, &dir), blobs(&depois, &dir2));
        assert_eq!(a.len(), b.len());
        for (x, y) in a.iter().zip(&b) {
            assert_eq!(x.1, y.1);
            assert_eq!(std::fs::read(&x.2).unwrap(), std::fs::read(&y.2).unwrap(), "{}", x.1);
        }
        println!("{} blobs reenviados, conteúdo igual; antes {:?}, depois {:?}", a.len(), quando_xbox(&antes), quando_xbox(&depois));
    }

    #[test]
    fn coringa_e_datas() {
        assert!(casa("*.sav", "slot_0.SAV"));
        assert!(casa("save??", "save01"));
        assert!(!casa("*.sav", "slot.dat"));
        let t = data_iso("2024-07-28T21:48:53.94Z").unwrap();
        assert_eq!(t.duration_since(UNIX_EPOCH).unwrap().as_secs(), 1722203333);
        assert!(perfil("Cuphead").is_some());
        assert_eq!(normalizar("DRAGON BALL XENOVERSE 2™"), "dragon ball xenoverse 2");
    }
}
