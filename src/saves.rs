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

#[path = "saves_nuvem.rs"]
mod nuvem_saves;
#[path = "saves_emuladores.rs"]
mod saves_emuladores;

pub use nuvem_saves::LoteNuvem;

const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// O jogo, como a ficha o conhece.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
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

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum Origem {
    Xbox,
    Pc,
    Steam,
    Hydra,
    /// A nuvem da pessoa (Google Drive e os outros de `nuvem.rs`).
    Nuvem,
}

impl Origem {
    pub fn rotulo(self) -> &'static str {
        match self {
            Origem::Xbox => "Xbox",
            Origem::Pc => "PC",
            Origem::Steam => "Steam",
            Origem::Hydra => "Hydra",
            Origem::Nuvem => "Nuvem",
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
    /// O retrato do save (nomes, tamanhos e datas): mudou o save, mudou a marca.
    marca: String,
}

/// O que a pessoa tinha à vista quando escolheu um save na ficha: cada origem e a marca dela.
/// Só isso autoriza trocar um save que nunca esteve ligado ao outro (ver `Ligados`).
pub type Vistos = Vec<(Origem, String)>;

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
    /// Só o que está neste PC (inclusive o save do Xbox já baixado): a nuvem ainda vem.
    pub parcial: bool,
    /// Há saves diferentes que nunca foram ligados: quem escolhe é a pessoa, e nada é trocado
    /// sozinho até lá.
    pub conflito: bool,
    /// Em que pé está o save deste jogo na nuvem da pessoa. Vazio: sem conta conectada.
    pub nuvem: String,
    xbox: Option<XboxTitulo>,
    destino_fonte: Option<Fonte>,
    sugestao: usize,
    /// A conta do Xbox desta leitura.
    conta: String,
    /// O save do Xbox é o da cópia baixada antes: a nuvem não respondeu agora.
    xbox_velho: bool,
    /// A sessão guardada é de outra conta (ou venceu): a leitura é refeita com uma nova.
    conta_errada: bool,
}

impl Levantamento {
    /// O índice da origem que a escolha começa marcando: a mais recente, ou a da própria
    /// versão quando os saves são diferentes e ninguém disse ainda qual vale (`conflito`).
    pub fn sugerida(&self) -> usize {
        self.sugestao
    }
    /// As origens à vista agora, para autorizar a troca de uma escolha feita à mão.
    pub fn vistos(&self) -> Vistos {
        self.fontes.iter().map(|f| (f.origem, f.marca.clone())).collect()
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
/// `com_rede` falso (o levantamento "na hora" da ficha): só o do disco. Baixar ali (dezenas
/// de MB de YAML, até 2 minutos) prendia o fio dos saves e a ficha ficava em "Procurando os
/// saves…" a cada semana, e a cada ficha aberta enquanto a rede não respondia; a passada
/// com rede, que vem logo depois, é quem renova.
fn manifesto(com_rede: bool) -> Manifesto {
    let cache = raiz_vitrine().join("ludusavi-saves.json");
    let velho = std::fs::metadata(&cache)
        .and_then(|m| m.modified())
        .map_or(true, |t| t.elapsed().unwrap_or_default() > Duration::from_secs(7 * 24 * 3600));
    if velho && com_rede {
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
    // O nome da ficha, o mesmo sem o ruído de repack ("v1.2", "DODI", "[FitGirl]") e o nome
    // da pasta do jogo: o primeiro que o Ludusavi conhece.
    let pasta = jogo.pasta.as_ref().and_then(|p| p.file_name()).map(|n| n.to_string_lossy().to_string());
    [Some(jogo.nome.clone()), Some(crate::steam::strip_repack_noise(&jogo.nome)), pasta.map(|p| crate::steam::strip_repack_noise(&p))]
        .into_iter().flatten()
        .find_map(|n| m.jogos.get(&normalizar(&n)))
}

/// O jogo com a raiz da pasta e, sem appid, o appid achado nos arquivos do crack.
fn com_pasta_e_appid(jogo: &Jogo) -> Jogo {
    let mut j = jogo.clone();
    if !j.alvo.starts_with(crate::xbox_loja::PREFIXO) {
        j.pasta = j.pasta.as_deref().map(raiz_do_jogo);
    }
    if j.steam_id == 0 {
        if let Some(id) = j.pasta.as_deref().and_then(appid_da_pasta) { j.steam_id = id; }
    }
    j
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
        // Onde o Windows diz que fica: com o OneDrive, Documentos não é `%USERPROFILE%\Documents`.
        ("<winDocuments>", crate::conquistas_emu::documentos().map_or_else(|| format!("{home}\\Documents"), |d| d.to_string_lossy().to_string())),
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
    // A do registro: a Steam pode estar em outro disco.
    crate::installed::steam_root().filter(|p| p.is_dir()).map(|p| PathBuf::from(p.to_string_lossy().replace('/', "\\"))).or_else(|| ["C:\\Program Files (x86)\\Steam", "C:\\Program Files\\Steam"].iter().map(PathBuf::from).find(|p| p.join("steam.exe").exists()))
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
        // O tipo vem na própria listagem: perguntar arquivo por arquivo levava meio minuto num
        // jogo de meio milhão de arquivos. Só um atalho de pasta precisa da pergunta.
        let Ok(tipo) = e.file_type() else { continue };
        if !tipo.is_dir() && !(tipo.is_symlink() && e.path().is_dir()) { continue; }
        let p = e.path();
        v.extend(descendentes(&p, fundo - 1));
        v.push(p);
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
        ("CODEX", format!("%APPDATA%\\Steam\\CODEX\\{appid}")),
        ("CODEX", format!("%USERPROFILE%\\Documents\\Steam\\CODEX\\{appid}")),
        ("RUNE", format!("%PUBLIC%\\Documents\\Steam\\RUNE\\{appid}")),
        ("RUNE", format!("%APPDATA%\\Steam\\RUNE\\{appid}")),
        ("OnlineFix", format!("%PUBLIC%\\Documents\\OnlineFix\\{appid}")),
        ("EMPRESS", format!("%APPDATA%\\EMPRESS\\{appid}")),
        ("EMPRESS", format!("%PUBLIC%\\Documents\\EMPRESS\\{appid}")),
        ("SKIDROW", format!("%LOCALAPPDATA%\\SKIDROW\\{appid}")),
        ("RLD!", format!("%PROGRAMDATA%\\RLD!\\{appid}")),
        ("RLD!", format!("%PROGRAMDATA%\\Steam\\RLD!\\{appid}")),
        ("SmartSteamEmu", format!("%APPDATA%\\SmartSteamEmu\\{appid}")),
        ("CPY", format!("%PUBLIC%\\Documents\\CPY_SAVES\\{appid}")),
    ]
    .into_iter()
    .map(|(n, p)| (n, expandir(&p)))
    .collect()
}

/* O SAVE DENTRO DA PASTA DO JOGO. O Goldberg com `local_save.txt` ao lado da DLL grava em
 * `<pasta da DLL>\<nome escrito no arquivo>\<appid>`; o GSE (o fork atual do Goldberg) tem o
 * mesmo em `steam_settings\\configs.user.ini` (`local_save_path`) e ainda pode trocar o nome da
 * pasta global (`saves_folder_name`, em %APPDATA%). Nenhum dos dois aparece nas pastas fixas. */
fn pastas_hydra_locais(raiz: &Path, appid: u32) -> Vec<(&'static str, PathBuf)> {
    let mut v = Vec::new();
    let mut dirs = descendentes(raiz, 4);
    dirs.push(raiz.to_path_buf());
    for d in dirs {
        if let Ok(t) = std::fs::read_to_string(d.join("local_save.txt")) {
            let nome = t.lines().next().unwrap_or("").trim();
            let base = d.join(if nome.is_empty() { "SAVE" } else { nome });
            if appid != 0 { v.push(("Goldberg", base.join(appid.to_string()))); }
            v.push(("Goldberg", base));
        }
        if d.file_name().is_some_and(|n| n.eq_ignore_ascii_case("steam_settings")) {
            if let Ok(t) = std::fs::read_to_string(d.join("configs.user.ini")) {
                for linha in t.lines() {
                    let Some((k, val)) = linha.split_once('=') else { continue };
                    let val = val.trim().trim_matches('"');
                    if val.is_empty() { continue; }
                    match k.trim().to_ascii_lowercase().as_str() {
                        "local_save_path" => {
                            let base = d.parent().unwrap_or(&d).join(val.trim_start_matches("./").trim_start_matches(".\\"));
                            if appid != 0 { v.push(("GSE", base.join(appid.to_string()))); }
                            v.push(("GSE", base));
                        }
                        "saves_folder_name" if appid != 0 => v.push(("GSE", expandir(&format!("%APPDATA%\\{val}\\{appid}")))),
                        _ => {}
                    }
                }
            }
        }
    }
    v
}

/// Os saves que moram dentro da pasta do jogo, para guardar antes de apagá-la: os que os
/// emuladores de Steam dizem, as pastas com nome de save e os arquivos de cartucho.
pub fn dentro_da_pasta(raiz: &Path) -> Vec<PathBuf> {
    const PASTAS: [&str; 8] = ["save", "saves", "saved", "savedata", "savegame", "savegames", "save games", "saved games"];
    const ARQUIVOS: [&str; 5] = ["sav", "srm", "eep", "sra", "mpk"];
    let dirs = descendentes(raiz, 4);
    let mut v: Vec<PathBuf> = pastas_hydra_locais(raiz, 0).into_iter().map(|(_, p)| p)
        .filter(|p| p != raiz && p.starts_with(raiz) && !p.components().any(|c| c == std::path::Component::ParentDir) && p.is_dir()).collect();
    // Uma pasta enorme com esse nome é conteúdo do jogo, e não o progresso de ninguém.
    v.extend(dirs.iter().filter(|d| d.file_name().is_some_and(|n| PASTAS.iter().any(|p| n.eq_ignore_ascii_case(p))) && crate::download::ocupado_em(d) <= 2 << 30).cloned());
    for d in dirs.iter().map(PathBuf::as_path).chain([raiz]) {
        for e in std::fs::read_dir(d).into_iter().flatten().flatten() {
            let p = e.path();
            if p.extension().is_some_and(|x| ARQUIVOS.iter().any(|a| x.eq_ignore_ascii_case(a))) && e.metadata().is_ok_and(|m| m.is_file() && m.len() <= 64 << 20) { v.push(p); }
        }
    }
    v.sort();
    let mut fora: Vec<PathBuf> = Vec::new();
    // O que já vai dentro de outra pasta da lista não vai de novo; e pasta vazia não é save.
    for p in v { if !fora.iter().any(|f| p.starts_with(f)) && (p.is_file() || std::fs::read_dir(&p).is_ok_and(|mut d| d.next().is_some())) { fora.push(p); } }
    fora
}

/// O emulador que o jogo instalado usa, pelos arquivos dele na pasta.
fn emulador_do_jogo(pasta: &Path) -> Option<&'static str> {
    let dentro = descendentes(pasta, 3);
    let tem = |n: &str| pasta.join(n).exists() || dentro.iter().any(|d| d.join(n).exists());
    if tem("OnlineFix.ini") || tem("OnlineFix64.dll") { return Some("OnlineFix"); }
    if tem("steam_settings") || tem("local_save.txt") || tem("steam_interfaces.txt") { return Some("Goldberg"); }
    if tem("codex.ini") || tem("steam_emu.ini") { return Some("CODEX"); }
    if tem("rune.ini") { return Some("RUNE"); }
    if tem("EMPRESS.ini") || tem("empress.ini") { return Some("EMPRESS"); }
    if tem("SmartSteamEmu.ini") { return Some("SmartSteamEmu"); }
    None
}

/// A pasta de cima do jogo baixado: a que tem o `vitrine.jogo` (o `<base>` do Ludusavi). O
/// executável costuma estar mais fundo (`Binaries\\Win64`, `bin\\x64`).
pub(crate) fn raiz_do_jogo(pasta: &Path) -> PathBuf {
    let mut atual = Some(pasta);
    for _ in 0..6 {
        let Some(d) = atual else { break };
        if d.join("vitrine.jogo").is_file() { return d.to_path_buf(); }
        atual = d.parent();
    }
    // Sem marcador: sobe enquanto a pasta é uma das de binário.
    let mut d = pasta.to_path_buf();
    while d.file_name().is_some_and(|n| matches!(n.to_string_lossy().to_ascii_lowercase().as_str(), "win64" | "win32" | "x64" | "x86" | "bin" | "binaries" | "binaries_x64" | "retail" | "game")) {
        match d.parent() { Some(p) => d = p.to_path_buf(), None => break }
    }
    d
}

/* O APPID DE UM JOGO BAIXADO. Sem ele, nenhuma pasta de emulador é procurada e o Ludusavi
 * só casa pelo nome. Ele está nos arquivos que o crack deixa: `steam_appid.txt` e os `.ini`
 * dos emuladores. O 480 (Spacewar) é o appid emprestado do OnlineFix e de muito crack: só vale
 * se não houver outro. */
pub(crate) fn appid_da_pasta(raiz: &Path) -> Option<u32> {
    let mut dirs = descendentes(raiz, 4);
    dirs.push(raiz.to_path_buf());
    let mut achados: Vec<(u8, u32)> = Vec::new();
    let num = |s: &str| s.trim().trim_matches('"').parse::<u32>().ok().filter(|n| *n > 0);
    for d in &dirs {
        for e in std::fs::read_dir(d).into_iter().flatten().flatten() {
            let nome = e.file_name().to_string_lossy().to_ascii_lowercase();
            let caminho = e.path();
            if nome == "steam_appid.txt" {
                if let Some(n) = std::fs::read_to_string(&caminho).ok().and_then(|t| t.lines().next().and_then(num)) { achados.push((1, n)); }
                continue;
            }
            const INIS: &[&str] = &["onlinefix.ini", "steam_emu.ini", "codex.ini", "rune.ini", "empress.ini", "cream_api.ini", "ali213.ini", "smartsteamemu.ini", "cpy.ini", "3dmgame.ini", "steam_api.ini", "valve.ini", "tenoke.ini", "configs.app.ini"];
            if !INIS.contains(&nome.as_str()) { continue; }
            let Ok(bytes) = std::fs::read(&caminho) else { continue };
            let texto = String::from_utf8_lossy(&bytes);
            for linha in texto.lines() {
                let Some((k, v)) = linha.split_once('=') else { continue };
                let k = k.trim().to_ascii_lowercase();
                let Some(n) = num(v.split(';').next().unwrap_or("")) else { continue };
                // O RealAppId do OnlineFix é o do jogo; o FakeAppId é o 480 emprestado.
                let prioridade = match k.as_str() {
                    "realappid" => 0,
                    "appid" | "app_id" | "gameid" => 2,
                    "id" if nome == "tenoke.ini" => 2,
                    _ => continue,
                };
                achados.push((prioridade, n));
            }
        }
    }
    achados.sort();
    achados.iter().find(|(_, n)| *n != 480).or(achados.first()).map(|(_, n)| *n)
}

// ---------------------------------------------------------------- Xbox (xodus-cli)

#[derive(Clone, Debug)]
struct XboxTitulo {
    scid: String,
    pfn: String,
    nome: String,
}

/* A SESSÃO DA NUVEM GUARDADA. Abrir a nuvem (`profile me` e a lista de títulos da conta)
 * custa ~9 s medidos, e era refeito a cada ficha aberta, mesmo para jogo que nem existe no
 * Xbox. A conta e os títulos mudam pouco: ficam na memória e no disco (cifrados, 12 h). */
const SESSAO_VALE: Duration = Duration::from_secs(12 * 3600);
/// Jogo fora da lista guardada: a lista é buscada de novo se tiver mais que isso.
const SESSAO_REVER: Duration = Duration::from_secs(30 * 60);
/// A cópia baixada do save do Xbox mais nova que isso não é baixada de novo.
/// Curto: conferir é um pedido só, e jogar no console por uns minutos já muda o save.
const COPIA_FRESCA: Duration = Duration::from_secs(2 * 60);

#[derive(serde::Serialize, serde::Deserialize)]
struct SessaoGuardada {
    quando: u64,
    conta: String,
    titulos: Vec<serde_json::Value>,
}

static SESSAO: std::sync::Mutex<Option<(SystemTime, Nuvem)>> = std::sync::Mutex::new(None);
/// Título (scid) cujo download falhou, e quando: não se tenta de novo antes de `PAUSA_FALHA`.
static FALHOU: std::sync::Mutex<Vec<(String, std::time::Instant)>> = std::sync::Mutex::new(Vec::new());
/// Meia hora prendia a ficha no save velho por causa de uma queda de um minuto.
const PAUSA_FALHA: Duration = Duration::from_secs(3 * 60);

fn falhou_ha_pouco(scid: &str) -> bool {
    FALHOU.lock().unwrap_or_else(|e| e.into_inner()).iter().any(|(s, t)| s == scid && t.elapsed() < PAUSA_FALHA)
}

/// Anota a falha (ou o acerto, que apaga a anotação) da nuvem deste título.
fn anotar_nuvem(scid: &str, falhou: bool) {
    let mut v = FALHOU.lock().unwrap_or_else(|e| e.into_inner());
    v.retain(|(s, t)| s != scid && t.elapsed() < PAUSA_FALHA);
    if falhou { v.push((scid.to_string(), std::time::Instant::now())); }
}

fn arquivo_sessao() -> PathBuf {
    raiz_vitrine().join("xbox-titulos.dpapi")
}

fn agora_s() -> u64 {
    SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

/// A sessão sem ir à rede: a da memória ou a do disco.
fn sessao_guardada() -> Option<(SystemTime, Nuvem)> {
    if let Some(s) = SESSAO.lock().unwrap_or_else(|e| e.into_inner()).clone() {
        if s.0.elapsed().unwrap_or_default() < SESSAO_VALE {
            return Some(s);
        }
    }
    let cli = std::env::var_os("VITRINE_XODUS_CLI").map(PathBuf::from).or_else(crate::xbox_loja::ferramenta)?;
    let g: SessaoGuardada = crate::secrets::load_large(&arquivo_sessao()).ok().and_then(|b| serde_json::from_slice(&b).ok())?;
    let quando = SystemTime::UNIX_EPOCH + Duration::from_secs(g.quando);
    if g.conta.is_empty() || quando.elapsed().unwrap_or(SESSAO_VALE) >= SESSAO_VALE {
        return None;
    }
    let s = (quando, Nuvem { cli, conta: g.conta, titulos: g.titulos, cancelar: None, andamento: None });
    *SESSAO.lock().unwrap_or_else(|e| e.into_inner()) = Some(s.clone());
    Some(s)
}

/// Abre a nuvem de verdade e guarda a sessão.
fn sessao_nova() -> Option<Nuvem> {
    let n = Nuvem::abrir()?;
    let g = SessaoGuardada { quando: agora_s(), conta: n.conta.clone(), titulos: n.titulos.clone() };
    if let Ok(json) = serde_json::to_vec(&g) {
        let _ = crate::secrets::save_large(&arquivo_sessao(), &json);
    }
    *SESSAO.lock().unwrap_or_else(|e| e.into_inner()) = Some((SystemTime::now(), n.clone()));
    Some(n)
}

/// A guardada, senão uma nova.
fn sessao() -> Option<Nuvem> {
    sessao_guardada().map(|s| s.1).or_else(sessao_nova)
}

/// O bilhete de entrada negado: quase sempre só daquela vez.
fn recusa_passageira(erro: &str) -> bool {
    erro.contains("ticket-interaction-required")
}

/// O erro é da conta (trocada, ou login vencido), e não da rede nem deste jogo? Um 403 é do
/// jogo: derrubar a sessão por ele refazia o login (~9 s) a cada ficha daquele título.
fn erro_de_conta(erro: &str) -> bool {
    let e = erro.to_lowercase();
    e.contains("account-changed") || e.contains("sign-in") || e.contains("401") || recusa_passageira(&e)
}

/// A conta do Xbox foi trocada no Tungsten: a lista de jogos guardada (12 h) é da outra.
pub fn trocou_de_conta() {
    esquecer_sessao();
}

/// A conta mudou ou a sessão parou de valer: a próxima vez abre de novo.
fn esquecer_sessao() {
    *SESSAO.lock().unwrap_or_else(|e| e.into_inner()) = None;
    let _ = std::fs::remove_file(arquivo_sessao());
}

/// Fala com o `xodus-cli native-social cloud-save`.
#[derive(Clone)]
struct Nuvem {
    cli: PathBuf,
    conta: String,
    titulos: Vec<serde_json::Value>,
    /// Levantada por quem pediu quando a resposta deixou de interessar (a pessoa já está em
    /// outra ficha): o `xodus-cli` em andamento é encerrado na hora. Só nas leituras.
    cancelar: Option<Cancelar>,
    /// Avisado a cada contêiner baixado: (bytes prontos, bytes do save inteiro).
    andamento: Option<Andamento>,
}

type Cancelar = std::sync::Arc<std::sync::atomic::AtomicBool>;
type Andamento = std::sync::Arc<dyn Fn(u64, u64) + Send + Sync>;
/// A linha que o `xodus-cli` escreve no erro padrão a cada contêiner pronto.
const MARCA_ANDAMENTO: &str = "NEXUS_CLOUD_SAVE_ANDAMENTO ";
/// O erro de um pedido interrompido de propósito: não é falha da nuvem.
const CANCELADO: &str = "pedido interrompido";

fn cancelado(c: &Option<Cancelar>) -> bool {
    c.as_ref().is_some_and(|c| c.load(std::sync::atomic::Ordering::SeqCst))
}

/// Uma rede por vez: dois levantamentos ao mesmo tempo baixariam para a mesma pasta, e a
/// Microsoft recusa pedidos demais da mesma conta. Quem espera e foi cancelado sai sem rede.
static REDE: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// O que o `xodus-cli` devolve em inglês e em código, dito para quem está no sofá.
fn explicar(erro: &str) -> String {
    let e = erro.to_lowercase();
    let frase = if e.contains(CANCELADO) { CANCELADO }
        else if e.contains("sign-in-required") { "o login do Xbox expirou: reconecte a conta em Configurações › Xbox" }
        else if recusa_passageira(&e) { "a Microsoft pediu para entrar de novo: reconecte a conta em Configurações › Xbox" }
        else if e.contains("account-changed") { "a conta do Xbox estava sendo trocada; abra a ficha de novo" }
        else if e.contains("cloud-save-blob-too-large") { "o save tem um arquivo maior que 256 MB, que não cabe na nuvem do Xbox" }
        else if e.contains("cloud-save-lock") { "o save está em uso em outro aparelho (feche o jogo no console ou no outro PC)" }
        else if e.contains("cloud-save-request") || e.contains("cloud-save-response") || e.contains("chat-") { "a nuvem do Xbox não respondeu (rede ou serviço fora do ar)" }
        else if e.contains("cloud-save-http") { "a nuvem do Xbox recusou este jogo" }
        else if e.contains("cloud-save-write") { "não deu para gravar o save baixado no disco" }
        else if e.contains("timed out") || e.contains("timeout") { "a nuvem do Xbox demorou demais" }
        else { return erro.split(" | ").last().unwrap_or(erro).trim().to_string() };
    frase.to_string()
}

fn texto<'a>(v: &'a serde_json::Value, campo: &str) -> &'a str {
    v[campo].as_str().unwrap_or_default()
}

/// O `<TitleId>` (hexadecimal) e o `<StoreId>` que o pacote da loja declara em
/// `MicrosoftGame.Config`: as chaves exatas de um jogo baixado pela conta.
fn ids_do_pacote(pasta: &Path) -> (Option<u64>, Option<String>) {
    let Ok(t) = std::fs::read_to_string(pasta.join("MicrosoftGame.Config")) else { return (None, None) };
    let entre = |abre: &str| { let d = &t[t.find(abre)? + abre.len()..]; Some(d[..d.find('<')?].trim().to_string()) };
    (
        entre("<TitleId>").and_then(|h| u64::from_str_radix(&h, 16).ok()).filter(|n| *n != 0),
        entre("<StoreId>").filter(|s| !s.is_empty()),
    )
}

/// Palavras que só dizem a edição ou a plataforma, e não mudam o jogo nem o save.
const SOBRAS: &[&str] = &[
    "series", "x", "s", "one", "10", "11", "win10", "game", "preview", "standard", "deluxe", "ultimate",
    "definitive", "complete", "gold", "goty", "premium", "digital", "bundle", "console", "microsoft",
    "store", "steam", "version", "and",
];

/* O MESMO JOGO COM OUTRO SOBRENOME. A Steam e os repacks dizem "Hollow Knight"; a conta do
 * Xbox diz "Hollow Knight: Voidheart Edition" ou "DRAGON BALL FIGHTERZ (Xbox Series X|S)". Um
 * nome é o começo do outro, e o que sobra é só edição ou plataforma (`SOBRAS`), ou o nome mais
 * comprido termina em "Edition". "Hollow Knight: Silksong" sobra "silksong": é outro jogo.
 * Devolve quantas palavras sobraram (0 = o mesmo nome). */
fn sobra_do_nome(a: &str, b: &str) -> Option<usize> {
    let (na, nb) = (normalizar(a), normalizar(b));
    let pa: Vec<&str> = na.split(' ').filter(|p| !p.is_empty()).collect();
    let pb: Vec<&str> = nb.split(' ').filter(|p| !p.is_empty()).collect();
    let (curto, longo, cru) = if pa.len() <= pb.len() { (&pa, &pb, b) } else { (&pb, &pa, a) };
    if curto.is_empty() || longo[..curto.len()] != curto[..] { return None; }
    let sobra = &longo[curto.len()..];
    /* "X", "ONE", "11" SÓ SÃO PLATAFORMA COM O NOME DELA JUNTO. Sozinhos, são outro jogo:
     * "Final Fantasy X" e "Mega Man 11" passavam por "Final Fantasy" e "Mega Man". */
    let cru_minusculo = cru.to_lowercase();
    let (xbox, windows) = (cru_minusculo.contains("xbox"), cru_minusculo.contains("windows") || cru_minusculo.contains("win10"));
    if sobra.iter().any(|p| match *p { "x" | "s" | "one" | "series" => !xbox, "10" | "11" => !windows, _ => false }) { return None; }
    let sem_parenteses = cru.split('(').next().unwrap_or(cru).trim().trim_end_matches(|c: char| !c.is_alphanumeric()).to_lowercase();
    (sobra.iter().all(|p| SOBRAS.contains(p)) || sem_parenteses.ends_with("edition")).then_some(sobra.len())
}

impl Nuvem {
    /// Três tentativas: com o Tungsten abrindo, os outros serviços do Xbox chamam o mesmo
    /// cofre de conta ao mesmo tempo e a primeira leitura pode falhar. Uma falha aqui some
    /// com a origem Xbox de TODOS os jogos, sem aviso nenhum.
    fn abrir() -> Option<Self> {
        let cli = std::env::var_os("VITRINE_XODUS_CLI").map(PathBuf::from).or_else(crate::xbox_loja::ferramenta)?;
        for tentativa in 0..3 {
            if tentativa > 0 { std::thread::sleep(Duration::from_millis(1500)); }
            let Ok(saida) = comando(&cli).args(["native-social", "profile", "me"]).output() else { continue };
            let Some(conta) = ultima_linha_json(&saida.stdout).and_then(|v| v["account"].as_str().map(str::to_string)) else {
                if std::env::var_os("TUNGSTEN_DEPURA_SAVES").is_some() { eprintln!("SAVES profile me falhou: {}", String::from_utf8_lossy(&saida.stderr).lines().filter(|l| !l.contains("DIAGNOSTIC")).last().unwrap_or("")); }
                continue;
            };
            let mut n = Nuvem { cli: cli.clone(), conta, titulos: Vec::new(), cancelar: None, andamento: None };
            match n.pedir(serde_json::json!({"op": "titles"})) {
                Ok(v) => {
                    n.titulos = v["items"].as_array().cloned().unwrap_or_default();
                    return Some(n);
                }
                Err(e) => if std::env::var_os("TUNGSTEN_DEPURA_SAVES").is_some() { eprintln!("SAVES titles falhou: {e}"); },
            }
        }
        None
    }

    fn pedir(&self, pedido: serde_json::Value) -> Result<serde_json::Value, String> {
        let mut vez = 0;
        loop {
            let r = self.pedir_com(&["native-social", "cloud-save"], pedido.clone());
            /* A Microsoft às vezes nega UM bilhete de entrada e dá o seguinte: isso parava um
             * envio no meio e mandava reconectar a conta à toa. A recusa vem antes de qualquer
             * leitura ou gravação, então repetir o pedido inteiro não faz nada duas vezes. */
            if vez == 2 || !r.as_ref().is_err_and(|e| recusa_passageira(e)) { return r; }
            vez += 1;
            for _ in 0..40 {
                if cancelado(&self.cancelar) { return Err(CANCELADO.into()); }
                std::thread::sleep(Duration::from_millis(100));
            }
        }
    }

    fn pedir_com(&self, argumentos: &[&str], mut pedido: serde_json::Value) -> Result<serde_json::Value, String> {
        pedido["account"] = serde_json::json!(self.conta);
        let mut filho = comando(&self.cli)
            .args(argumentos)
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::piped())
            .spawn()
            .map_err(|e| e.to_string())?;
        if let Some(mut entrada) = filho.stdin.take() {
            let _ = entrada.write_all(pedido.to_string().as_bytes());
        }
        // Os dois canos são lidos por fora: assim dá para vigiar o cancelamento sem o filho
        // travar com o cano cheio (um download grande escreve uma linha por pedido).
        fn ler(cano: Option<impl std::io::Read + Send + 'static>) -> std::thread::JoinHandle<Vec<u8>> {
            std::thread::spawn(move || {
                let mut v = Vec::new();
                if let Some(mut c) = cano { let _ = c.read_to_end(&mut v); }
                v
            })
        }
        // O erro padrão é lido linha a linha: no meio dele vem o andamento do download.
        let (cano_erro, avisar) = (filho.stderr.take(), self.andamento.clone());
        let fio_erro = std::thread::spawn(move || {
            use std::io::BufRead;
            let mut tudo = Vec::new();
            let Some(cano) = cano_erro else { return tudo };
            let mut leitor = std::io::BufReader::new(cano);
            let mut linha = Vec::new();
            while leitor.read_until(b'\n', &mut linha).is_ok_and(|n| n > 0) {
                if let (Some(avisar), Some(resto)) = (&avisar, std::str::from_utf8(&linha).ok().and_then(|l| l.trim().strip_prefix(MARCA_ANDAMENTO))) {
                    let mut n = resto.split(' ').filter_map(|x| x.parse::<u64>().ok());
                    if let (Some(feito), Some(total)) = (n.next(), n.next()) { avisar(feito, total); }
                }
                tudo.append(&mut linha);
            }
            tudo
        });
        let fio_saida = ler(filho.stdout.take());
        let status = loop {
            match filho.try_wait() {
                Ok(Some(s)) => break s,
                Ok(None) => {}
                Err(e) => return Err(e.to_string()),
            }
            if cancelado(&self.cancelar) {
                let _ = filho.kill();
                let _ = filho.wait();
                return Err(CANCELADO.into());
            }
            std::thread::sleep(Duration::from_millis(30));
        };
        let (stdout, stderr) = (fio_saida.join().unwrap_or_default(), fio_erro.join().unwrap_or_default());
        match ultima_linha_json(&stdout) {
            Some(v) if status.success() => Ok(v),
            _ => {
                let erro = String::from_utf8_lossy(&stderr);
                let linhas: Vec<&str> = erro.lines().map(str::trim)
                    .filter(|l| !l.is_empty() && !l.contains("DIAGNOSTIC") && !l.starts_with("note:") && !l.starts_with("NEXUS_CLOUD_SAVE_")).collect();
                Err(if linhas.is_empty() { "a nuvem do Xbox não respondeu".into() } else { linhas[linhas.len().saturating_sub(3)..].join(" | ") })
            }
        }
    }

    /* O TÍTULO DO XBOX DESTE JOGO.
     *
     * Só os títulos com versão que a nuvem entrega (pfn e scid): a conta tem o mesmo jogo
     * duas vezes (o de console antigo, sem save que dê para baixar, e o de PC), e achar o de
     * console primeiro fazia o Cyberpunk, o Code Vein e o Guardians ficarem sem o Xbox.
     *
     * JOGO BAIXADO PELA CONTA: só pelas chaves exatas — o produto da loja (`xbox-loja:<id>`), e
     * o `<StoreId>` e o `<TitleId>` que o pacote declara. Nunca pelo nome: "ACA NEOGEO METAL
     * SLUG" (Xbox One) casava com "… for Windows", que é OUTRO título, e a ficha mostrava (e
     * enviaria) o save de um jogo no lugar do outro.
     *
     * OS OUTROS (Steam, repack): o número, se a ficha o sabe; o nome igual; e por fim o mesmo
     * nome com sobrenome de edição ou plataforma (`sobra_do_nome`). Aqui um par errado não
     * estraga nada: o save do Xbox só entra na escolha se os arquivos casarem com os do PC. */
    fn titulo(&self, jogo: &Jogo) -> Option<XboxTitulo> {
        type V = serde_json::Value;
        let validos: Vec<&V> = self.titulos.iter().filter(|t| !texto(t, "pfn").is_empty() && !texto(t, "scid").is_empty()).collect();
        fn no_pc(t: &V) -> bool { t["devices"].as_array().is_some_and(|d| d.iter().any(|x| x.as_str() == Some("PC"))) }
        fn numero(t: &V) -> Option<u64> { texto(t, "titleId").parse::<u64>().ok() }
        // Entre os que valem igual, o de PC primeiro.
        fn melhor<'a>(c: Vec<&'a V>) -> Option<&'a V> { c.iter().find(|t| no_pc(t)).or(c.first()).copied() }
        let loja = jogo.alvo.strip_prefix(crate::xbox_loja::PREFIXO);
        let achado: &V = if loja.is_some() || jogo.alvo.starts_with(crate::xbox_loja::JOGAR) {
            let pasta = jogo.pasta.clone().or_else(|| {
                jogo.alvo.strip_prefix(crate::xbox_loja::JOGAR).and_then(|exe| Path::new(exe).parent().map(Path::to_path_buf))
            });
            let (titulo_pacote, loja_pacote) = pasta.as_deref().map(ids_do_pacote).unwrap_or_default();
            let produtos: Vec<&str> = loja.into_iter().chain(loja_pacote.as_deref()).collect();
            melhor(validos.iter().copied().filter(|t| titulo_pacote.is_some() && numero(t) == titulo_pacote).collect())
                .or_else(|| melhor(validos.iter().copied().filter(|t| produtos.iter().any(|p| p.eq_ignore_ascii_case(texto(t, "productId")))).collect()))?
        } else {
            let nomes = [jogo.nome.clone(), crate::steam::strip_repack_noise(&jogo.nome)];
            let sobra = |t: &V| nomes.iter().filter(|n| !n.trim().is_empty()).filter_map(|n| sobra_do_nome(n, texto(t, "name"))).min();
            melhor(validos.iter().copied().filter(|t| jogo.xbox_title.is_some() && numero(t) == jogo.xbox_title).collect())
                .or_else(|| melhor(validos.iter().copied().filter(|t| sobra(t) == Some(0)).collect()))
                .or_else(|| {
                    // O sobrenome mais curto; empate entre títulos diferentes, o de PC.
                    let menor = validos.iter().filter_map(|t| sobra(t)).min()?;
                    melhor(validos.iter().copied().filter(|t| sobra(t) == Some(menor)).collect())
                })?
        };
        Some(XboxTitulo { scid: texto(achado, "scid").to_string(), pfn: texto(achado, "pfn").to_string(), nome: texto(achado, "name").to_string() })
    }

    /// O jogo está na conta, mas só em versões sem save na nuvem (sem pfn)?
    fn so_conquistas(&self, jogo: &Jogo) -> bool {
        let nomes = [jogo.nome.clone(), crate::steam::strip_repack_noise(&jogo.nome)];
        self.titulos.iter().any(|t| nomes.iter().any(|n| !n.trim().is_empty() && sobra_do_nome(n, texto(t, "name")).is_some()))
    }

    /* A NUVEM MUDOU DESDE A CÓPIA BAIXADA? Uma listagem (um pedido) no lugar de baixar tudo de
     * novo: o save do Gears levava 97 s a cada ficha aberta, mesmo igual ao que já estava no
     * disco. Compara os contêineres da nuvem com os do `index.json` pela data de gravação (e
     * pelo etag, quando a cópia o guardou). */
    fn mudou(&self, t: &XboxTitulo, dir: &Path) -> Result<bool, String> {
        let index: serde_json::Value = std::fs::read(dir.join("index.json")).ok().and_then(|b| serde_json::from_slice(&b).ok()).ok_or("cópia ilegível")?;
        let lista = self.pedir(serde_json::json!({"op": "list", "scid": t.scid, "pfn": t.pfn}))?;
        Ok(lista_mudou(&index, &lista))
    }

    /// Baixa todos os contêineres para `dir` (com `index.json`).
    fn baixar(&self, t: &XboxTitulo, dir: &Path) -> Result<serde_json::Value, String> {
        self.baixar_sobre(t, dir, None)
    }

    /// Como `baixar`, mas o que não mudou desde a cópia em `anterior` é copiado dela em vez de
    /// vir da rede (o `xodus-cli` novo confere contêiner por contêiner; o antigo ignora o campo).
    fn baixar_sobre(&self, t: &XboxTitulo, dir: &Path, anterior: Option<&Path>) -> Result<serde_json::Value, String> {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        let mut pedido = serde_json::json!({"op": "download", "scid": t.scid, "pfn": t.pfn, "dir": dir});
        if let Some(a) = anterior.filter(|a| a.join("index.json").is_file()) { pedido["reuse"] = serde_json::json!(a); }
        self.pedir(pedido)?;
        let index = std::fs::read(dir.join("index.json")).map_err(|e| e.to_string())?;
        serde_json::from_slice(&index).map_err(|e| e.to_string())
    }

    fn enviar(&self, t: &XboxTitulo, dir: &Path, conteiner: &str) -> Result<(), String> {
        self.pedir(serde_json::json!({"op": "upload", "scid": t.scid, "pfn": t.pfn, "dir": dir, "container": conteiner})).map(|_| ())
    }
}

/// A listagem da nuvem (`op: list`) difere dos contêineres do `index.json` baixado?
fn lista_mudou(index: &serde_json::Value, lista: &serde_json::Value) -> bool {
    let guardados = index["containers"].as_array().cloned().unwrap_or_default();
    // O etag só entra na conta se a cópia inteira o tem (as baixadas antes não têm).
    let com_etag = !guardados.is_empty() && guardados.iter().all(|c| !texto(c, "etag").is_empty());
    let chave = |nome: &str, v: &serde_json::Value| (nome.to_string(), texto(v, "clientFileTime").to_string(), if com_etag { texto(v, "etag").to_string() } else { String::new() });
    let mut daqui: Vec<_> = guardados.iter().map(|c| chave(texto(c, "name"), c)).collect();
    let mut de_la: Vec<_> = lista["items"].as_array().into_iter().flatten()
        .filter_map(|c| texto(c, "fileName").strip_suffix(",savedgame").map(|n| chave(n, c))).collect();
    daqui.sort();
    de_la.sort();
    daqui != de_la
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
    /* O DIA É O DO CALENDÁRIO DAQUI. Por blocos de 24 horas em UTC, o save de ontem à noite
     * dizia "hoje", e o de depois das 21h aparecia com a data do dia seguinte. */
    let local = |s: i64| {
        let texto = crate::perfil::dia_br(s.max(0) as u64);
        let n: Vec<i64> = texto.split('/').filter_map(|p| p.parse().ok()).collect();
        if let [d, m, y] = n[..] { dias_desde_epoca(y, m, d) } else { s.div_euclid(86400) }
    };
    let dias = local(agora) - local(seg);
    match dias {
        0 => "hoje".into(),
        1 => "ontem".into(),
        2..=6 => format!("há {dias} dias"),
        _ => {
            // Civil a partir dos dias (Howard Hinnant).
            let z = local(seg) + 719468;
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

/// Só letras e números, minúsculos: "Save-AutoSave-3" e "Um Nautiloide - 0h" comparam pelo miolo.
fn miolo(s: &str) -> String {
    s.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect()
}

/// O último pedaço do nome do contêiner ("Savegames/Story/Tav-1__AutoSave_0" → "Tav-1__AutoSave_0").
fn ultimo(conteiner: &str) -> &str {
    conteiner.rsplit(['/', '\\']).next().unwrap_or(conteiner)
}

fn nome(f: &Path) -> String { f.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default() }
fn pasta_de(f: &Path) -> String { f.parent().and_then(|p| p.file_name()).map(|n| n.to_string_lossy().to_string()).unwrap_or_default() }

/// O contêiner do Xbox é esta pasta do PC? Igual pelo miolo, ou com um prefixo na frente
/// ("Save-AutoSave-3" é a pasta "AutoSave-3" do Cyberpunk).
fn conteiner_e_pasta(conteiner: &str, pasta: &str) -> bool {
    let (c, p) = (miolo(ultimo(conteiner)), miolo(pasta));
    !p.is_empty() && (c == p || c.ends_with(&p) && c.len() - p.len() <= 8)
}

/// O contêiner termina no número da conta ("PlayerProfiles/2535425183097761") e o arquivo do
/// PC está numa pasta irmã de outro nome ("PlayerProfiles\\Public"): é o perfil do Baldur's
/// Gate 3, que no Xbox leva o número da conta e no PC se chama `Public`.
fn pasta_da_conta(conteiner: &str, f: &Path) -> bool {
    let mut pedacos = conteiner.rsplit(['/', '\\']);
    let (conta, mae) = (pedacos.next().unwrap_or(""), pedacos.next().unwrap_or(""));
    conta.len() >= 8 && conta.chars().all(|c| c.is_ascii_digit()) && !mae.is_empty()
        && f.parent().and_then(Path::parent).and_then(Path::file_name).is_some_and(|n| miolo(&n.to_string_lossy()) == miolo(mae))
}

/* PARA CADA BLOB DO XBOX, O ARQUIVO DO PC QUE É ELE.
 *
 * 1. Pelo nome (igual, ou igual sem a extensão: "GameData_Slot0v011" é o `.sav` do Code Vein).
 *    Com mais de um arquivo do mesmo nome (todo save do Cyberpunk tem um `metadata.9.json`),
 *    vale o que está na pasta do contêiner; sem pasta que case, é ambíguo e fica de fora.
 * 2. Na pasta do contêiner, o que sobrou: um arquivo só e um blob com o nome da pasta (ou um
 *    blob só) são o mesmo — é o `sav.dat` do Cyberpunk, que no Xbox se chama `AutoSave-3`. */
fn casar(blobs: &[(String, String, PathBuf)], pc: &[PathBuf]) -> Vec<(usize, PathBuf)> {
    let mut v: Vec<(usize, PathBuf)> = Vec::new();
    let mut usados: std::collections::HashSet<PathBuf> = std::collections::HashSet::new();
    let mut vezes: HashMap<String, usize> = HashMap::new();
    for (_, blob, _) in blobs { *vezes.entry(blob.to_lowercase()).or_default() += 1; }
    for (i, (c, blob, _)) in blobs.iter().enumerate() {
        let b = blob.to_lowercase();
        /* O MESMO NOME EM VÁRIOS CONTÊINERES ("metadata.9.json" em cada save do Cyberpunk) com
         * um arquivo só no PC: valia o primeiro contêiner da lista, que podia ser o de outro
         * save. Agora só o da mesma pasta; sem pasta que case, ninguém sabe de quem ele é. */
        let repetido = vezes.get(&b).copied().unwrap_or(0) > 1;
        let mut por_nome: Vec<&PathBuf> = pc.iter().filter(|f| nome(f).to_lowercase() == b).collect();
        if por_nome.is_empty() {
            por_nome = pc.iter().filter(|f| sem_extensao(&nome(f)).to_lowercase() == b).collect();
        }
        // Contêiner que é um caminho de pastas ("Savegames/Story/<save>", Baldur's Gate 3): só
        // vale o arquivo da MESMA pasta. Sem isso, o AutoSave_0 de outro personagem sobrescrevia
        // o único AutoSave_0 do PC só por ter o mesmo nome.
        let caminho = c.contains('/') || c.contains('\\');
        let achado = match por_nome.len() {
            0 => None,
            1 if !(caminho || repetido) || conteiner_e_pasta(c, &pasta_de(por_nome[0])) || pasta_da_conta(c, por_nome[0]) => Some(por_nome[0]),
            1 => None,
            _ => {
                let na_pasta: Vec<&&PathBuf> = por_nome.iter().filter(|f| conteiner_e_pasta(c, &pasta_de(f)) || pasta_da_conta(c, f)).collect();
                (na_pasta.len() == 1).then(|| *na_pasta[0])
            }
        };
        if let Some(f) = achado.filter(|f| !usados.contains(*f)) {
            usados.insert(f.clone());
            v.push((i, f.clone()));
        }
    }
    // 1b. O contêiner É o arquivo: um blob só, de nome genérico ("Data"), num contêiner com o
    // nome do arquivo do PC. É o Code Vein: contêiner `GameData_Slot0v011`, arquivo
    // `GameData_Slot0v011.sav`, o mesmo GVAS dos dois lados.
    for (i, (c, _, _)) in blobs.iter().enumerate() {
        if v.iter().any(|(k, _)| *k == i) || blobs.iter().filter(|b| &b.0 == c).count() != 1 { continue; }
        let alvo = ultimo(c).to_lowercase();
        /* O NÚMERO NA FRENTE DO CONTÊINER NÃO É DO NOME. O Lies of P grava no Xbox
         * `2909053857SaveData-1_Character_1` e no PC `SaveData-1_Character_1.sav`, o mesmo
         * arquivo (conferido: o mesmo cabeçalho GVAS dos dois lados). Sem tirar o número,
         * nada casava e a ficha dizia "outro formato". */
        let sem_numero = alvo.trim_start_matches(|ch: char| ch.is_ascii_digit());
        let sem_numero = if alvo.len() - sem_numero.len() >= 6 && !sem_numero.is_empty() { sem_numero } else { alvo.as_str() };
        let e_ele = |n: &str| n == alvo || n == sem_numero;
        let candidatos: Vec<&PathBuf> = pc.iter()
            .filter(|f| !usados.contains(*f) && (e_ele(&nome(f).to_lowercase()) || e_ele(&sem_extensao(&nome(f)).to_lowercase()))).collect();
        if let [f] = candidatos[..] {
            usados.insert(f.clone());
            v.push((i, f.clone()));
        }
    }
    // 2. O que sobrou dentro da pasta de cada contêiner.
    let mut conteineres: Vec<&str> = blobs.iter().map(|b| b.0.as_str()).collect();
    conteineres.dedup();
    for c in conteineres {
        let pasta: Option<PathBuf> = v.iter().find(|(i, _)| blobs[*i].0 == c).and_then(|(_, f)| f.parent().map(Path::to_path_buf))
            .or_else(|| {
                let mut ps: Vec<PathBuf> = pc.iter().filter(|f| conteiner_e_pasta(c, &pasta_de(f))).filter_map(|f| f.parent().map(Path::to_path_buf)).collect();
                ps.dedup();
                (ps.len() == 1).then(|| ps.remove(0))
            });
        // Só na pasta que É a do contêiner: num contêiner genérico ("GameSaveContainer") o que
        // sobra na pasta não tem relação nenhuma com o que sobra no Xbox.
        let Some(pasta) = pasta.filter(|p| conteiner_e_pasta(c, &nome(p))) else { continue };
        let sobra_pc: Vec<&PathBuf> = pc.iter().filter(|f| f.parent() == Some(pasta.as_path()) && !usados.contains(*f)).collect();
        let sobra_bl: Vec<usize> = (0..blobs.len()).filter(|&i| blobs[i].0 == c && !v.iter().any(|(k, _)| *k == i)).collect();
        if sobra_pc.len() != 1 || sobra_bl.is_empty() { continue; }
        let pasta_miolo = miolo(&nome(&pasta));
        let escolhido = if sobra_bl.len() == 1 { Some(sobra_bl[0]) } else {
            let com_nome: Vec<usize> = sobra_bl.iter().copied().filter(|&i| miolo(&blobs[i].1) == pasta_miolo).collect();
            (com_nome.len() == 1).then(|| com_nome[0])
        };
        if let Some(i) = escolhido {
            usados.insert(sobra_pc[0].clone());
            v.push((i, sobra_pc[0].clone()));
        }
    }
    v.sort_by_key(|(i, _)| *i);
    v
}

/* CONTÊINERES QUE SÃO CAMINHOS ("Savegames/Story/<save>", Baldur's Gate 3) e não têm par:
 * viram uma pasta nova dentro da raiz do PC que termina no mesmo caminho ("…\Savegames\Story").
 * O nome da pasta é o do blob `.dir` vazio que o jogo grava junto (o nome exato, com os espaços
 * que o Xbox troca por hífen); sem ele, o último pedaço do contêiner. Nada é sobrescrito: são
 * saves a mais, ao lado dos do PC. */
fn completar_por_caminho(blobs: &[(String, String, PathBuf)], pares: &[(usize, PathBuf)], raizes: &[PathBuf]) -> Vec<(usize, PathBuf)> {
    let com_par: std::collections::HashSet<&str> = pares.iter().map(|(i, _)| blobs[*i].0.as_str()).collect();
    let mut v = Vec::new();
    let mut conteineres: Vec<&str> = blobs.iter().map(|b| b.0.as_str()).filter(|c| c.contains('/') && !com_par.contains(c)).collect();
    conteineres.dedup();
    for c in conteineres {
        let (mae, _) = c.rsplit_once('/').unwrap();
        let mae_win = mae.replace('/', "\\").to_lowercase();
        let Some(raiz) = raizes.iter().find(|r| r.is_dir() && r.to_string_lossy().to_lowercase().ends_with(&mae_win)) else { continue };
        let dele: Vec<usize> = (0..blobs.len()).filter(|&i| blobs[i].0 == c).collect();
        let pasta = dele.iter().find_map(|&i| blobs[i].1.strip_suffix(".dir").map(str::to_string)).unwrap_or_else(|| ultimo(c).to_string());
        if pasta.contains(['\\', '/', ':']) || raiz.join(&pasta).exists() { continue; }
        for i in dele {
            let n = &blobs[i].1;
            if n.ends_with(".dir") || n.contains(['\\', '/', ':', '|']) { continue; }
            v.push((i, raiz.join(&pasta).join(n)));
        }
    }
    v
}

/* OS SAVES QUE SÓ EXISTEM NO XBOX. Dos pares achados se aprende o padrão: o prefixo do
 * contêiner ("Save-"), a pasta-mãe e o nome do arquivo principal ("sav.dat"). Um contêiner sem
 * par que segue o prefixo vira uma pasta nova ao lado das outras, com o blob do nome da pasta
 * no arquivo principal e os de nome conhecido com o mesmo nome. O que não se sabe (o
 * "reserved" do Cyberpunk, que não existe no PC) fica de fora. Sem padrão claro, nada. */
fn completar(blobs: &[(String, String, PathBuf)], pares: &[(usize, PathBuf)]) -> Vec<(usize, PathBuf)> {
    let mut prefixos = std::collections::HashSet::new();
    let mut maes = std::collections::HashSet::new();
    let mut principal = std::collections::HashSet::new();
    let mut conhecidos = std::collections::HashSet::new();
    let mut com_par = std::collections::HashSet::new();
    let mut aprendidos = 0;
    for (i, _) in pares { com_par.insert(blobs[*i].0.as_str()); }
    for (i, f) in pares {
        let (c, blob, _) = &blobs[*i];
        let pasta = pasta_de(f);
        let u = ultimo(c);
        // Só aprende de quem segue o padrão "prefixo + pasta"; os outros (configurações) não contam.
        if pasta.is_empty() || !u.to_lowercase().ends_with(&pasta.to_lowercase()) { continue; }
        // Minúscula Unicode pode mudar o tamanho da letra: sem fronteira, não aprende.
        let Some(prefixo) = u.get(..u.len().saturating_sub(pasta.len())) else { continue };
        aprendidos += 1;
        prefixos.insert(prefixo.to_string());
        if let Some(m) = f.parent().and_then(Path::parent) { maes.insert(m.to_path_buf()); }
        if miolo(blob) == miolo(&pasta) { principal.insert(nome(f)); } else if nome(f).eq_ignore_ascii_case(blob) { conhecidos.insert(blob.to_lowercase()); }
    }
    if aprendidos < 2 || prefixos.len() != 1 || maes.len() != 1 || principal.len() > 1 { return Vec::new(); }
    let prefixo = prefixos.into_iter().next().unwrap();
    let mae = maes.into_iter().next().unwrap();
    let principal = principal.into_iter().next();
    let mut v = Vec::new();
    for (i, (c, blob, _)) in blobs.iter().enumerate() {
        if com_par.contains(c.as_str()) { continue; }
        let u = ultimo(c);
        let Some(pasta) = u.strip_prefix(prefixo.as_str()).filter(|p| !p.is_empty()) else { continue };
        let alvo = if miolo(blob) == miolo(pasta) {
            principal.as_ref().map(|p| mae.join(pasta).join(p))
        } else if conhecidos.contains(&blob.to_lowercase()) {
            Some(mae.join(pasta).join(blob))
        } else {
            None
        };
        if let Some(a) = alvo { v.push((i, a)); }
    }
    v
}

// ---------------------------------------------------------------- levantar

fn nova_fonte(origem: Origem, raizes: Vec<PathBuf>, detalhe: &str) -> Fonte {
    // O Ludusavi lista a pasta E os arquivos dela, e o mesmo caminho com outras maiúsculas: o
    // mesmo arquivo duas vezes parecia "dois com o mesmo nome" e não casava com o do Xbox.
    let mut vistos = std::collections::HashSet::new();
    let pc_arquivos: Vec<PathBuf> = raizes.iter().flat_map(|r| arquivos_de(r)).filter(|f| vistos.insert(f.to_string_lossy().to_lowercase())).collect();
    let quando = pc_arquivos.iter().filter_map(|f| std::fs::metadata(f).and_then(|m| m.modified()).ok()).max();
    let nome = if detalhe.is_empty() { origem.rotulo().to_string() } else { format!("{} ({detalhe})", origem.rotulo()) };
    Fonte {
        origem,
        rotulo: match quando { Some(t) => format!("{nome} · {}", data_curta(t)), None => format!("{nome} · vazio") },
        quando,
        arquivos: pc_arquivos.len(),
        marca: marca_pc(&pc_arquivos),
        raizes,
        pc_arquivos,
        pasta_nova: None,
    }
}

fn resumo(mut linhas: Vec<String>) -> String {
    use sha2::Digest;
    if linhas.is_empty() { return String::new(); }
    linhas.sort();
    sha2::Sha256::digest(linhas.join("\n").as_bytes())[..16].iter().map(|b| format!("{b:02x}")).collect()
}

/// A marca de um save do PC: cada arquivo com o tamanho e a data.
fn marca_pc(arquivos: &[PathBuf]) -> String {
    resumo(arquivos.iter().map(|f| {
        let m = std::fs::metadata(f).ok();
        let data = m.as_ref().and_then(|m| m.modified().ok()).and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map_or(0, |d| d.as_nanos());
        format!("{}|{}|{data}", f.to_string_lossy().to_lowercase(), m.map_or(0, |m| m.len()))
    }).collect())
}

/// A marca do save do Xbox: cada contêiner com a data de gravação que a nuvem diz.
fn marca_xbox(index: &serde_json::Value) -> String {
    resumo(index["containers"].as_array().into_iter().flatten().map(|c| format!("{}|{}", texto(c, "name"), texto(c, "clientFileTime"))).collect())
}

/// A mesma marca, tirada da listagem da nuvem (`op: list`).
fn marca_da_lista(lista: &serde_json::Value) -> String {
    resumo(lista["items"].as_array().into_iter().flatten()
        .filter_map(|c| texto(c, "fileName").strip_suffix(",savedgame").map(|n| format!("{n}|{}", texto(c, "clientFileTime")))).collect())
}

// ---------------------------------------------------------------- saves ligados

/* DOIS SAVES SÓ SE TROCAM SOZINHOS DEPOIS DE LIGADOS. A sincronização mandava o save da versão
 * jogada para as outras origens olhando só a data. Começar o jogo do zero no PC e fechar punha
 * esse começo por cima das horas do console na nuvem; e o save do console feito enquanto se
 * jogava no PC sumia do mesmo jeito. Aqui fica o retrato de cada origem na última vez em que
 * elas estiveram iguais: a troca automática só passa por cima de um save que ainda é aquele.
 * Se ele mudou por fora, ou nunca foi ligado, quem decide é a pessoa, na ficha. */
#[derive(serde::Serialize, serde::Deserialize, Default)]
struct Ligados(HashMap<String, HashMap<String, String>>);

static LIGADOS: std::sync::Mutex<()> = std::sync::Mutex::new(());

fn arquivo_ligados() -> PathBuf {
    raiz_vitrine().join("saves-ligados.json")
}

impl Ligados {
    fn ler(arquivo: &Path) -> Self {
        std::fs::read(arquivo).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
    }
    /// A origem está como estava quando foi ligada? Vazia, não há o que perder.
    fn ligada(&self, alvo: &str, chave: &str, marca: &str) -> bool {
        marca.is_empty() || self.0.get(alvo).and_then(|j| j.get(chave)).is_some_and(|m| m == marca)
    }
}

/// A chave da origem no registro: a do Xbox é de uma conta.
fn chave_ligado(origem: Origem, conta: &str) -> String {
    if origem == Origem::Xbox { format!("Xbox {}", conta.trim().to_lowercase()) } else { origem.rotulo().to_string() }
}

fn ligar(arquivo: &Path, alvo: &str, marcas: &[(String, String)]) {
    let _um = LIGADOS.lock().unwrap_or_else(|e| e.into_inner());
    let mut l = Ligados::ler(arquivo);
    let jogo = l.0.entry(alvo.to_string()).or_default();
    if marcas.iter().all(|(c, m)| jogo.get(c) == Some(m)) { return; }
    jogo.extend(marcas.iter().cloned());
    let Ok(json) = serde_json::to_vec(&l) else { return };
    if let Some(p) = arquivo.parent() { let _ = std::fs::create_dir_all(p); }
    let _ = crate::update_store::atomic(arquivo, &json);
}

/// As duas origens guardam o mesmo save (tudo o que tem par é igual byte a byte)?
fn mesmo_save(a: &Fonte, b: &Fonte) -> bool {
    let (xbox, pc) = match (a.origem, b.origem) {
        (Origem::Xbox, _) => (a, b),
        (_, Origem::Xbox) => (b, a),
        _ => {
            let Some(raiz) = b.raizes.first() else { return false };
            let pares = pares_do_pc(a, b, raiz);
            return !pares.is_empty() && pares.iter().all(|(x, y)| iguais(x, y));
        }
    };
    let Some(dir) = xbox.raizes.first() else { return false };
    let Some(index) = ler_index(dir) else { return false };
    let bl = blobs(&index, dir);
    let pares = casar(&bl, &pc.pc_arquivos);
    !pares.is_empty() && pares.iter().all(|(i, f)| iguais(&bl[*i].2, f))
}

fn ler_index(dir: &Path) -> Option<serde_json::Value> {
    std::fs::read(dir.join("index.json")).ok().and_then(|b| serde_json::from_slice(&b).ok())
}

/// Lê todas as origens de save do jogo. Faz rede (manifesto, nuvem do Xbox): fora do quadro.
/// Até onde o levantamento vai para achar o save do Xbox.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ModoXbox {
    /// Sem rede: só a sessão guardada e o save do Xbox já baixado. É o que a ficha mostra na hora.
    Local,
    /// A sessão guardada e a cópia baixada se for recente; senão baixa (para a pasta dos saves).
    Rede,
    /// Sempre baixa a versão da nuvem (depois de jogar, a nuvem acabou de mudar).
    Fresco,
}

pub fn levantar(jogo_ficha: &Jogo) -> Levantamento {
    levantar_com(jogo_ficha, ModoXbox::Rede)
}

pub fn levantar_com(jogo_ficha: &Jogo, modo: ModoXbox) -> Levantamento {
    levantar_cancelavel(jogo_ficha, modo, None, None)
}

/// `cancelar`: levantada por quem pediu quando a resposta não interessa mais; o levantamento
/// larga a rede na hora e devolve o que tinha (marcado `parcial`).
fn levantar_cancelavel(jogo_ficha: &Jogo, modo: ModoXbox, cancelar: Option<Cancelar>, andamento: Option<Andamento>) -> Levantamento {
    // O save de um emulador não tem versão do Xbox nem da Steam: é ele e o da nuvem.
    if saves_emuladores::e_emulador(&jogo_ficha.alvo) {
        let mut lev = nuvem_saves::de_emulador(jogo_ficha, modo == ModoXbox::Local);
        if modo == ModoXbox::Rede && !cancelado(&cancelar) { nuvem_saves::juntar(&mut lev); }
        return lev;
    }
    let rede = (modo != ModoXbox::Local).then(|| REDE.lock().unwrap_or_else(|e| e.into_inner()));
    if cancelado(&cancelar) {
        return Levantamento { jogo: jogo_ficha.clone(), parcial: true, ..Default::default() };
    }
    let mut lev = levantar_uma_vez(jogo_ficha, modo, &cancelar, andamento.clone());
    /* A SESSÃO GUARDADA ERA DE OUTRA CONTA. O erro só derrubava a sessão quando não havia cópia
     * baixada; com ela (o caso de quem usou o "baixar todos"), a ficha ficava até 12 h nos
     * saves da conta anterior. Agora abre a conta certa e lê de novo, na mesma hora. */
    if lev.conta_errada && modo != ModoXbox::Local && !cancelado(&cancelar) {
        esquecer_sessao();
        lev = levantar_uma_vez(jogo_ficha, modo, &cancelar, andamento);
        if lev.conta_errada { esquecer_sessao(); }
    }
    drop(rede);
    // Só na ficha: a sincronização de depois da partida tem a vez dela na nuvem.
    if modo == ModoXbox::Rede && !cancelado(&cancelar) { nuvem_saves::juntar(&mut lev); }
    lev
}

/// Os saves de um jogo de PC neste computador, sem rede nenhuma.
struct NoPc {
    pc: Fonte,
    steam: Fonte,
    hydra: Option<Fonte>,
    /// Os caminhos do Ludusavi e do perfil, já resolvidos aqui (podem ter `*`).
    padroes: Vec<String>,
    /// A pasta do jogo, quando se sabe.
    pasta: Option<PathBuf>,
}

/// `jogo`: já com a pasta de cima e o appid (`com_pasta_e_appid`).
fn origens_do_pc(jogo: &Jogo, man: &Manifesto) -> NoPc {
    // PC e Steam: o Ludusavi (e o perfil).
    let mut pc_raizes = Vec::new();
    let mut steam_raizes = Vec::new();
    let mut padroes = Vec::new();
    let mut com_base = jogo.clone();
    if let Some(p) = perfil(&jogo.nome) {
        pc_raizes.push(expandir(p.pasta_pc));
        padroes.push(expandir(p.pasta_pc).to_string_lossy().into_owned());
    }
    if let Some(e) = entrada(man, jogo) {
        let raiz_steam = steam_raiz().map(|r| r.join("userdata").to_string_lossy().to_lowercase());
        // Jogo da Steam não traz a pasta (o alvo é `steam://`): sem ela, os saves que ficam
        // dentro da pasta do jogo (`<base>`) não eram achados.
        if com_base.pasta.is_none() && e.caminhos.iter().any(|c| c.contains("<base>") || c.contains("<game>")) {
            com_base.pasta = crate::installed::steam_game_by_id(jogo.steam_id).map(|g| g.install_dir);
        }
        for c in &e.caminhos {
            let Some(r) = resolver(c, &com_base) else { continue };
            padroes.push(r.clone());
            for achado in glob(&r) {
                let minusculo = achado.to_string_lossy().to_lowercase();
                // O cache local da versão da loja (`Packages\…\wgs`) é do Xbox, não do PC.
                if minusculo.contains("\\appdata\\local\\packages\\") { continue; }
                let em_userdata = minusculo.contains("\\steam\\userdata\\") || raiz_steam.as_ref().is_some_and(|r| minusculo.starts_with(r));
                if em_userdata { steam_raizes.push(achado) } else { pc_raizes.push(achado) }
            }
        }
    }
    pc_raizes.sort();
    pc_raizes.dedup();
    let pc = nova_fonte(Origem::Pc, pc_raizes, "");
    let steam = nova_fonte(Origem::Steam, steam_raizes, "");

    // Hydra: as pastas dos emuladores de Steam (as fixas e as de dentro da pasta do jogo).
    // Mais de uma com save: vale a mais recente, que é a que o jogo usou por último.
    let emulador_instalado = jogo.pasta.as_deref().and_then(emulador_do_jogo);
    let mut candidatas = jogo.pasta.as_deref().map(|r| pastas_hydra_locais(r, jogo.steam_id)).unwrap_or_default();
    // O emulador que manda gravar dentro da pasta do jogo não olha a de fora.
    let local = candidatas.first().cloned();
    candidatas.extend(pastas_hydra(jogo.steam_id));
    let mut hydra: Option<Fonte> = candidatas.into_iter()
        .filter(|(_, p)| p.is_dir() && !arquivos_de(p).is_empty())
        // Uma pasta local sem o appid (`SAVE\`) só conta se nada mais específico existir.
        .map(|(emu, p)| nova_fonte(Origem::Hydra, vec![p], emu))
        // Empate na data: fica a primeira, que é a mais específica (com o appid no caminho).
        .fold(None, |melhor: Option<Fonte>, f| if melhor.as_ref().map_or(true, |m| f.quando > m.quando) { Some(f) } else { melhor });
    if hydra.is_none() {
        if let Some(emu) = emulador_instalado {
            if let Some((emu, pasta)) = local.or_else(|| pastas_hydra(jogo.steam_id).into_iter().find(|(n, _)| *n == emu)) {
                let mut f = nova_fonte(Origem::Hydra, vec![pasta.clone()], emu);
                f.pasta_nova = Some(pasta);
                hydra = Some(f);
            }
        }
    }
    NoPc { pc, steam, hydra, padroes, pasta: com_base.pasta }
}

fn levantar_uma_vez(jogo_ficha: &Jogo, modo: ModoXbox, cancelar: &Option<Cancelar>, andamento: Option<Andamento>) -> Levantamento {
    let mut lev = Levantamento { jogo: jogo_ficha.clone(), parcial: modo == ModoXbox::Local, ..Default::default() };
    // O jogo como os saves o veem: a pasta de cima (o `<base>` do Ludusavi) e, num jogo baixado,
    // o appid tirado dos arquivos do crack. A ficha continua com o original (é a chave dela).
    let jogo = &com_pasta_e_appid(jogo_ficha);
    let perfil = perfil(&jogo.nome);
    let man = manifesto(modo != ModoXbox::Local);
    let NoPc { pc, steam, hydra, .. } = origens_do_pc(jogo, &man);

    // O destino: o que a versão que vai abrir lê.
    let alvo = jogo.alvo.to_lowercase();
    let mut destino = if alvo.starts_with(crate::xbox_loja::JOGAR) || alvo.starts_with(crate::xbox_loja::PREFIXO) {
        Origem::Xbox
    } else if alvo.starts_with("steam:") {
        if steam.arquivos > 0 && pc.arquivos == 0 { Origem::Steam } else { Origem::Pc }
    } else if hydra.is_some() && pc.arquivos == 0 {
        Origem::Hydra
    } else {
        Origem::Pc
    };

    // Xbox: a nuvem, se o jogo tem par e o formato casa com o do PC.
    let mut xbox_fonte = None;
    let mut nuvem_aberta = match modo {
        ModoXbox::Local => sessao_guardada(),
        _ => sessao_guardada().or_else(|| sessao_nova().map(|n| (SystemTime::now(), n))),
    };
    // Jogo fora da lista guardada (comprado depois?): a lista é revista, sem exagero.
    if modo != ModoXbox::Local {
        if let Some((quando, n)) = &nuvem_aberta {
            if n.titulo(jogo).is_none() && quando.elapsed().unwrap_or_default() >= SESSAO_REVER {
                if let Some(nova) = sessao_nova() { nuvem_aberta = Some((SystemTime::now(), nova)); }
            }
        }
    }
    if let Some((_, n)) = nuvem_aberta.as_mut() { n.cancelar = cancelar.clone(); n.andamento = andamento; }
    let nuvem = nuvem_aberta.as_ref().map(|(_, n)| n);
    lev.conta = nuvem.map(|n| n.conta.clone()).unwrap_or_default();
    // As origens do PC que casam com o save do Xbox (na versão da loja, só elas servem).
    let mut casam_com: Vec<Origem> = Vec::new();
    let da_loja = alvo.starts_with(crate::xbox_loja::JOGAR) || alvo.starts_with(crate::xbox_loja::PREFIXO);
    // Sem sessão guardada, na hora: a pasta já baixada com o nome do jogo (sem rede não dá
    // para saber o título, mas a cópia do "baixar todos" tem o nome dele).
    let titulo = nuvem.and_then(|n| n.titulo(jogo)).or_else(|| {
        // Só sem sessão, e nunca num jogo da loja: com a lista de títulos na mão, "sem par" é
        // a resposta, e o nome parecido de outra pasta mostraria o save de outro jogo.
        (modo == ModoXbox::Local && nuvem.is_none() && !da_loja).then(|| pasta_baixada_pelo_nome(jogo)).flatten()
            .map(|nome| XboxTitulo { scid: String::new(), pfn: String::new(), nome })
    });
    let sem_par = titulo.is_none();
    {
        if let Some(t) = titulo {
            /* O SAVE DO XBOX JÁ BAIXADO VALE: é a mesma pasta do "baixar todos". Baixar de
             * novo só fora do modo local, e só se a cópia não for recente; o novo vai para a
             * mesma pasta, e a próxima ficha já abre com ele. */
            let dir = pasta_da_copia(&pasta_todos(), &t.nome, &t.scid);
            /* A CÓPIA BAIXADA É DE UMA CONTA. A pasta leva só o nome do jogo: depois de trocar
             * de conta do Xbox, o save da conta anterior aparecia como o desta e, com a nuvem
             * fora do ar, era o que ia para o PC. A cópia de outra conta não conta como cópia. */
            let de_outra_conta = nuvem.is_some_and(|n| !copia_da_conta(&dir, &n.conta));
            let idade = std::fs::metadata(dir.join("index.json")).and_then(|m| m.modified()).ok().map(|m| m.elapsed().unwrap_or_default()).filter(|_| !de_outra_conta && copia_inteira(&dir));
            let tem_copia = idade.is_some();
            let falhou_agora = falhou_ha_pouco(&t.scid);
            let consultar = match modo {
                ModoXbox::Local => false,
                // A nuvem deste jogo falhou há pouco: vale a cópia, sem esperar de novo.
                ModoXbox::Rede => idade.is_none_or(|i| i >= COPIA_FRESCA) && !(tem_copia && falhou_agora),
                ModoXbox::Fresco => true,
            };
            let copia = || std::fs::read(dir.join("index.json")).map_err(|e| e.to_string())
                .and_then(|b| serde_json::from_slice::<serde_json::Value>(&b).map_err(|e| e.to_string()))
                .map(|i| (i, dir.clone()));
            let resposta = if consultar {
                let da_nuvem = nuvem.ok_or_else(|| "sem a sessão do Xbox".to_string()).and_then(|n| {
                    // Com cópia: primeiro só a listagem. Igual à nuvem, a cópia é a resposta
                    // (e fica carimbada de agora, para as próximas fichas nem perguntarem).
                    if tem_copia && !n.mudou(&t, &dir)? {
                        let _ = std::fs::File::options().write(true).open(dir.join("index.json")).and_then(|f| f.set_modified(SystemTime::now()));
                        carimbar_conta(&dir, &n.conta);
                        return copia();
                    }
                    let baixado = baixar_na_copia(n, &t, &dir)?;
                    carimbar_conta(&baixado.1, &n.conta);
                    Ok(baixado)
                });
                if da_nuvem.is_ok() { anotar_nuvem(&t.scid, false); }
                match da_nuvem {
                    // A nuvem falhou, mas há a cópia baixada antes: ela continua valendo.
                    Err(e) if tem_copia => {
                        lev.xbox_velho = true;
                        if erro_de_conta(&e) { lev.conta_errada = true; }
                        if !cancelado(cancelar) {
                            anotar_nuvem(&t.scid, true);
                            lev.aviso = format!("vale o save baixado antes: {}", explicar(&e));
                        }
                        copia()
                    }
                    r => r,
                }
            } else if tem_copia {
                if modo == ModoXbox::Rede && falhou_agora {
                    lev.xbox_velho = true;
                    lev.aviso = "vale o save baixado antes: a nuvem do Xbox falhou há pouco".into();
                }
                copia()
            } else {
                Err(String::new())
            };
            let dir = resposta.as_ref().map(|(_, d)| d.clone()).unwrap_or(dir);
            match resposta.map(|(i, _)| i) {
                Ok(index) => {
                    let bl = blobs(&index, &dir);
                    /* CASA COM QUEM VAI RECEBER. Bastava um arquivo de qualquer origem casar, e o
                     * Xbox entrava na escolha mesmo sem par nenhum na pasta da versão que abre:
                     * escolhê-lo dava "não casa com os arquivos do PC" em toda partida. */
                    let serve = |f: &Fonte| !casar(&bl, &f.pc_arquivos).is_empty() || !completar_por_caminho(&bl, &[], &f.raizes).is_empty();
                    if alvo.starts_with("steam:") && destino == Origem::Pc && !serve(&pc) && steam.arquivos > 0 && serve(&steam) {
                        // Na pasta do PC só há configuração; o save desta versão mora na da Steam.
                        destino = Origem::Steam;
                    }
                    let recebe = match destino { Origem::Steam => Some(&steam), Origem::Hydra => hydra.as_ref(), _ => Some(&pc) };
                    let casam = perfil.is_some() || recebe.is_some_and(serve);
                    casam_com = [Some(&pc), Some(&steam), hydra.as_ref()].into_iter().flatten()
                        .filter(|f| f.arquivos > 0 && !casar(&bl, &f.pc_arquivos).is_empty()).map(|f| f.origem).collect();
                    if bl.is_empty() {
                        lev.aviso = format!("{} está na conta, mas sem nenhum save na nuvem do Xbox", t.nome);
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
                            marca: marca_xbox(&index),
                        });
                    } else if recebe.is_none_or(|f| f.arquivos == 0) {
                        // Sem arquivo do PC para comparar, não se sabe onde nem com que nome gravar.
                        lev.aviso = format!("há save de {} no Xbox, mas o jogo ainda não gravou nada neste PC: jogue uma vez e ele entra na escolha", t.nome);
                    } else {
                        lev.aviso = format!("o save de {} no Xbox tem outro formato (nenhum arquivo casa com os do PC) e não serve aqui", t.nome);
                    }
                    // Achado só pelo nome (sem o título): aplicar refaz com a sessão.
                    if !t.scid.is_empty() { lev.xbox = Some(t); }
                }
                // Modo local sem cópia baixada: a nuvem vem na segunda passada.
                Err(e) if e.is_empty() => {}
                // Interrompido de propósito: quem pediu já não quer a resposta.
                Err(_) if cancelado(cancelar) => {}
                Err(e) => {
                    // Só um erro de conta derruba a sessão guardada; falha de rede, não.
                    if erro_de_conta(&e) { lev.conta_errada = true; }
                    lev.aviso = explicar(&e);
                }
            }
        }
    }

    /* O XBOX FICOU DE FORA SEM NINGUÉM DIZER POR QUÊ: era o caso mais comum (jogo sem par na
     * conta, conta desconectada) e a ficha só mostrava as outras origens, como se o Xbox não
     * existisse. Agora sempre há um motivo escrito. */
    if cancelado(cancelar) {
        lev.parcial = true;
    } else if modo != ModoXbox::Local && xbox_fonte.is_none() && lev.aviso.is_empty() {
        lev.aviso = match nuvem {
            None if std::env::var_os("VITRINE_XODUS_CLI").is_none() && crate::xbox_loja::ferramenta().is_none() =>
                "o xodus-cli não está ao lado do Matrix: reinstale para ter os saves do Xbox".into(),
            None => "sem conta do Xbox conectada (ou ela não respondeu): entre em Configurações › Xbox".into(),
            Some(n) if sem_par && da_loja => format!("este jogo ainda não tem save na nuvem da conta {}: o primeiro save feito aqui sobe sozinho", n.conta),
            // Na conta, mas só como título de conquistas (jogo de PC de fora da loja, ou de 360).
            Some(n) if sem_par && n.so_conquistas(jogo) => format!("na conta {}, {} só tem conquistas: esta versão não guarda save na nuvem do Xbox", n.conta, jogo.nome),
            Some(n) if sem_par => format!("{} não está entre os jogos da conta {}", jogo.nome, n.conta),
            Some(_) => String::new(),
        };
    }

    lev.destino = Some(destino);
    let mut fontes: Vec<Fonte> = Vec::new();
    if let Some(x) = xbox_fonte { fontes.push(x); }
    for f in [Some(pc), Some(steam), hydra].into_iter().flatten() {
        if f.origem == destino { lev.destino_fonte = Some(f.clone()); }
        if f.arquivos > 0 { fontes.push(f); }
    }
    if destino == Origem::Xbox {
        lev.destino_fonte = fontes.iter().find(|f| f.origem == Origem::Xbox).cloned();
        // Na versão da loja, só serve um save do PC que casa com o do Xbox.
        fontes.retain(|f| f.origem == Origem::Xbox || lev.xbox.is_some() && casam_com.contains(&f.origem));
    }
    fontes.sort_by(|a, b| b.quando.cmp(&a.quando));
    lev.fontes = fontes;
    let registro = arquivo_ligados();
    if !lev.parcial { ligar_iguais(&lev, &registro); }
    sugerir(&mut lev, &Ligados::ler(&registro));
    lev
}

/// Os saves que já são o mesmo dos dois lados ficam ligados: é o caso de quem já sincronizava.
fn ligar_iguais(lev: &Levantamento, registro: &Path) {
    let Some(d) = lev.fontes.iter().find(|f| Some(f.origem) == lev.destino) else { return };
    for o in lev.fontes.iter().filter(|f| f.origem != d.origem) {
        // O Xbox lido da cópia antiga não diz como a nuvem está agora.
        if lev.xbox_velho && (o.origem == Origem::Xbox || d.origem == Origem::Xbox) { continue; }
        if mesmo_save(d, o) {
            ligar(registro, &lev.jogo.alvo, &[d, o].map(|f| (chave_ligado(f.origem, &lev.conta), f.marca.clone())));
        }
    }
}

/* QUAL VEM MARCADA. A mais recente, como sempre, desde que o save que ela vai substituir seja um
 * que o Tungsten já ligou. Sem isso, as horas de um save de PC davam lugar, sem ninguém pedir,
 * a um começo de jogo mais recente do console: vem marcada a da própria versão, e a ficha avisa. */
fn sugerir(lev: &mut Levantamento, ligados: &Ligados) {
    lev.sugestao = 0;
    let Some(d) = lev.fontes.iter().position(|f| Some(f.origem) == lev.destino) else { return };
    if d == 0 { return; }
    let (topo, atual) = (&lev.fontes[0], &lev.fontes[d]);
    if ligados.ligada(&lev.jogo.alvo, &chave_ligado(atual.origem, &lev.conta), &atual.marca) {
        // Os dois iguais e a nuvem conferida: não há o que trazer antes de abrir.
        if !lev.parcial && mesmo_save(topo, atual) { lev.sugestao = d; }
        return;
    }
    let diferentes = !mesmo_save(topo, atual);
    lev.sugestao = d;
    lev.conflito = diferentes;
}

/// A pasta do save do Xbox já baixado (`pasta_todos`) com o nome deste jogo.
fn pasta_baixada_pelo_nome(jogo: &Jogo) -> Option<String> {
    let alvos: Vec<String> = [jogo.nome.clone(), crate::steam::strip_repack_noise(&jogo.nome)]
        .iter().map(|n| normalizar(n)).filter(|n| !n.is_empty()).collect();
    std::fs::read_dir(pasta_todos()).ok()?.flatten()
        .filter(|e| e.path().join("index.json").is_file())
        .map(|e| e.file_name().to_string_lossy().to_string())
        .find(|n| alvos.contains(&normalizar(n)))
}

/// O arquivo que diz de que conta do Xbox é a cópia baixada numa pasta.
const MARCA_CONTA: &str = "conta.vitrine";

fn carimbar_conta(dir: &Path, conta: &str) {
    let _ = std::fs::write(dir.join(MARCA_CONTA), conta.trim());
}

/// A cópia baixada em `dir` é desta conta? Sem a marca (baixada antes de ela existir), vale.
fn copia_da_conta(dir: &Path, conta: &str) -> bool {
    std::fs::read_to_string(dir.join(MARCA_CONTA)).map_or(true, |c| c.trim().eq_ignore_ascii_case(conta.trim()))
}

/// Todos os arquivos que o índice da cópia lista estão lá, com o tamanho certo? Uma pasta
/// apagada pela metade ainda tem índice, e passava por save bom.
fn copia_inteira(dir: &Path) -> bool {
    ler_index(dir).is_some_and(|i| i["containers"].as_array().into_iter().flatten().all(|c| {
        let pasta = dir.join(texto(c, "folder"));
        c["blobs"].as_array().into_iter().flatten().all(|b| {
            std::fs::metadata(pasta.join(texto(b, "file"))).is_ok_and(|m| m.is_file() && b["size"].as_u64().is_none_or(|n| n == m.len()))
        })
    }))
}

/// Uma cópia por vez em cada pasta: a ficha e o "baixar todos" mexem nas mesmas.
struct Reserva(PathBuf);
static RESERVAS: std::sync::Mutex<Vec<PathBuf>> = std::sync::Mutex::new(Vec::new());

fn reservar(dir: &Path) -> Reserva {
    loop {
        {
            let mut v = RESERVAS.lock().unwrap_or_else(|e| e.into_inner());
            if !v.iter().any(|d| d == dir) { v.push(dir.to_path_buf()); return Reserva(dir.to_path_buf()); }
        }
        std::thread::sleep(Duration::from_millis(50));
    }
}

impl Drop for Reserva {
    fn drop(&mut self) {
        RESERVAS.lock().unwrap_or_else(|e| e.into_inner()).retain(|d| d != &self.0);
    }
}

/// Os dois arquivos têm os mesmos bytes.
fn iguais(a: &Path, b: &Path) -> bool {
    let tamanho = |p: &Path| std::fs::metadata(p).ok().filter(|m| m.is_file()).map(|m| m.len());
    match (tamanho(a), tamanho(b)) {
        (Some(x), Some(y)) if x == y => std::fs::read(a).ok().zip(std::fs::read(b).ok()).is_some_and(|(x, y)| x == y),
        _ => false,
    }
}

/// Baixa o save do título para a pasta dos saves baixados, trocando a cópia anterior só quando
/// o download deu certo. Devolve o índice e a pasta onde o save ficou.
fn baixar_na_copia(nuvem: &Nuvem, t: &XboxTitulo, dir: &Path) -> Result<(serde_json::Value, PathBuf), String> {
    // O sufixo vai no fim do nome: `with_extension` trocaria o que vem depois do último
    // ponto ("S.T.A.L.K.E.R. 2" virava "S.T.A.L.K.E.R.baixando").
    let _uma = reservar(dir);
    let vizinha = |fim: &str| { let mut n = dir.as_os_str().to_os_string(); n.push(fim); PathBuf::from(n) };
    let (novo, antiga) = (vizinha(".baixando"), vizinha(".antiga"));
    // Fechado no meio da troca: a cópia que saiu de lado volta para o lugar.
    if !dir.exists() && antiga.is_dir() { let _ = std::fs::rename(&antiga, dir); }
    let _ = std::fs::remove_dir_all(&antiga);
    let _ = std::fs::remove_dir_all(&novo);
    let index = match nuvem.baixar_sobre(t, &novo, Some(dir)) {
        Ok(i) => i,
        Err(e) => {
            // Uma falha no meio não deixa pasta pela metade ao lado das baixadas.
            let _ = std::fs::remove_dir_all(&novo);
            return Err(e);
        }
    };
    // A antiga sai de lado inteira e só some depois: apagada no lugar, com um arquivo preso
    // em outro programa, ficava pela metade e com o índice de quem está inteira.
    if dir.exists() && std::fs::rename(dir, &antiga).is_err() {
        // Presa: vale a nova onde está.
        return Ok((index, novo));
    }
    if std::fs::rename(&novo, dir).is_err() {
        let _ = std::fs::rename(&antiga, dir);
        return Ok((index, novo));
    }
    let _ = std::fs::remove_dir_all(&antiga);
    Ok((index, dir.to_path_buf()))
}

// ---------------------------------------------------------------- aplicar e sincronizar

fn pasta_backup(jogo: &Jogo, origem: Origem) -> PathBuf {
    let agora = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    let nome: String = jogo.nome.chars().map(|c| if c.is_alphanumeric() || c == ' ' { c } else { '_' }).collect();
    raiz_vitrine().join("saves-backup").join(nome.trim()).join(agora.to_string()).join(origem.rotulo())
}

fn copiar_para_backup(arquivos: &[PathBuf], raizes: &[PathBuf], destino: &Path) -> std::io::Result<()> {
    for f in arquivos {
        // A raiz pode ser o próprio arquivo ("*.sav" do Ludusavi): o caminho relativo sai
        // vazio, a cópia ia para a pasta em si, falhava, e com ela a troca inteira.
        let relativo = raizes.iter().filter_map(|r| f.strip_prefix(r).ok()).find(|r| !r.as_os_str().is_empty()).map(Path::to_path_buf)
            .unwrap_or_else(|| PathBuf::from(f.file_name().unwrap_or_default()));
        // Dois arquivos de raízes diferentes com o mesmo nome: um não pode cobrir o outro.
        let mut alvo = destino.join(&relativo);
        let mut n = 2;
        while alvo.exists() { alvo = destino.join(format!("outra pasta {n}")).join(&relativo); n += 1; }
        if let Some(p) = alvo.parent() { std::fs::create_dir_all(p)?; }
        std::fs::copy(f, alvo)?;
    }
    Ok(())
}

/* TROCA TUDO OU NADA. Cada arquivo era copiado direto por cima: um preso no meio (o jogo ainda
 * aberto, o disco cheio) deixava o save metade de um e metade do outro, e a tela dizia "abrindo
 * com o que já estava". Agora todos são escritos ao lado e só trocam se nenhum está em uso.
 * A data é a de agora: com a do arquivo de origem, o Steam Cloud acharia a nuvem dele mais nova
 * e desfaria a troca. */
fn gravar(pares: &[(PathBuf, PathBuf)]) -> Result<usize, String> {
    let mut vistos = std::collections::HashSet::new();
    let pares: Vec<&(PathBuf, PathBuf)> = pares.iter().filter(|(_, d)| vistos.insert(d.to_string_lossy().to_lowercase())).collect();
    let novo_de = |d: &Path| { let mut n = d.as_os_str().to_os_string(); n.push(".tungsten-novo"); PathBuf::from(n) };
    let limpar = || for (_, d) in &pares { let _ = std::fs::remove_file(novo_de(d)); };
    let escrever = || -> std::io::Result<()> {
        for (de, d) in &pares {
            if let Some(p) = d.parent() { std::fs::create_dir_all(p)?; }
            std::fs::copy(de, novo_de(d))?;
            let _ = std::fs::File::options().write(true).open(novo_de(d)).and_then(|f| f.set_modified(SystemTime::now()));
        }
        Ok(())
    };
    if let Err(e) = escrever() { limpar(); return Err(format!("nada foi trocado: {e}")); }
    if let Some((_, d)) = pares.iter().find(|(_, d)| d.is_file() && std::fs::OpenOptions::new().write(true).open(d).is_err()) {
        limpar();
        return Err(format!("{} está em uso ou protegido; nada foi trocado", nome(d)));
    }
    for (n, (_, d)) in pares.iter().enumerate() {
        if let Err(e) = std::fs::rename(novo_de(d), d) {
            limpar();
            return Err(format!("{n} de {} arquivos trocados e parou ({e}); o que havia está no backup", pares.len()));
        }
    }
    Ok(pares.len())
}

/// O maior arquivo que o `xodus-cli` envia (acima de 4 MB ele manda em blocos): o espaço que o
/// Xbox dá para um jogo inteiro.
const MAIOR_ENVIO: u64 = 256 * 1024 * 1024;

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
            // Os saves que só existem no Xbox viram pastas novas, pelo padrão dos que casaram.
            let novos = completar(&bl, &pares);
            let por_caminho = completar_por_caminho(&bl, &pares, &para.raizes);
            pares.extend(novos);
            pares.extend(por_caminho);
            if pares.is_empty() {
                // Destino vazio: só com perfil se sabe a pasta e a extensão.
                let p = perfil.ok_or("o save do Xbox não casa com os arquivos do PC")?;
                let raiz = expandir(p.pasta_pc);
                pares = bl.iter().enumerate().filter(|(_, (c, b, _))| c == p.conteiner && !b.contains('|'))
                    .map(|(i, (_, b, _))| (i, raiz.join(format!("{b}{}", p.extensao)))).collect();
            }
            if pares.is_empty() { return Err("nada do save do Xbox serve no PC".into()); }
            /* SÓ O QUE MUDOU. Tudo era copiado de novo a cada vez, e cada cópia ganha a data
             * de agora: o save do PC passava a parecer mais novo que o da nuvem mesmo sem
             * ninguém ter jogado, e o Steam Cloud via "mudança" em arquivo igual. */
            pares.retain(|(i, arquivo)| !iguais(&bl[*i].2, arquivo));
            if pares.is_empty() { return Ok(String::new()); }
            let backup = pasta_backup(&lev.jogo, para.origem);
            copiar_para_backup(&para.pc_arquivos, &para.raizes, &backup).map_err(|e| format!("backup: {e}"))?;
            gravar(&pares.iter().map(|(i, arquivo)| (bl[*i].2.clone(), arquivo.clone())).collect::<Vec<_>>())?;
            Ok(format!("{} arquivos do Xbox no {}", pares.len(), para.origem.rotulo()))
        }
        (_, Origem::Xbox) => {
            // PC → Xbox: troca nos contêineres os blobs que casam e envia.
            let nuvem = nuvem.ok_or("sem acesso à nuvem do Xbox")?;
            let t = lev.xbox.as_ref().ok_or("este jogo não tem par na conta do Xbox")?;
            let dir = std::env::temp_dir().join("vitrine-saves").join(format!("{}-enviar", t.scid));
            let _ = std::fs::remove_dir_all(&dir);
            // A pasta de trabalho tem o save inteiro da conta: não fica no disco depois.
            let limpar = |r: Result<String, String>| { let _ = std::fs::remove_dir_all(&dir); r };
            // O que não mudou vem da cópia já baixada: o save inteiro vinha da rede a cada partida.
            let copia = pasta_da_copia(&pasta_todos(), &t.nome, &t.scid);
            let index = match nuvem.baixar_sobre(t, &dir, Some(copia.as_path()).filter(|c| copia_da_conta(c, &nuvem.conta))) {
                Ok(i) => i,
                Err(e) => return limpar(Err(e)),
            };
            // O console salvou depois da leitura que a pessoa viu: não é esse save que ia ser trocado.
            if !para.marca.is_empty() && marca_xbox(&index) != para.marca {
                envelhecer_copia(&copia);
                return limpar(Err("o save da nuvem do Xbox mudou agora há pouco e foi mantido; abra a ficha de novo e escolha".into()));
            }
            let bl = blobs(&index, &dir);
            let mut pares = casar(&bl, &de.pc_arquivos);
            if pares.is_empty() { return limpar(Err("o save do PC não casa com o do Xbox (sem contêiner para gravar)".into())); }
            /* SÓ OS CONTÊINERES QUE MUDARAM. Antes todos os que casavam eram enviados de novo
             * a cada jogo fechado (dezenas, num Cyberpunk), iguais ou não: minutos de envio e
             * a data de TODOS os saves da nuvem trocada pela de agora. */
            pares.retain(|(i, arquivo)| !iguais(arquivo, &bl[*i].2));
            if pares.is_empty() { return limpar(Ok(String::new())); }
            // Antes de mandar a primeira parte: um arquivo que não vai passar no meio deixava a
            // nuvem com metade de cada save.
            let mandar: std::collections::HashSet<&str> = pares.iter().map(|(i, _)| bl[*i].0.as_str()).collect();
            let grande = |p: &Path| std::fs::metadata(p).is_ok_and(|m| m.len() > MAIOR_ENVIO);
            let trocado: HashMap<usize, &PathBuf> = pares.iter().map(|(i, f)| (*i, f)).collect();
            if bl.iter().enumerate().any(|(i, b)| mandar.contains(b.0.as_str()) && grande(trocado.get(&i).copied().unwrap_or(&b.2))) {
                return limpar(Err("cloud-save-blob-too-large".into()));
            }
            // O backup do Xbox é o que estava na nuvem.
            let backup = pasta_backup(&lev.jogo, Origem::Xbox);
            if let Err(e) = copiar_para_backup(&arquivos_de(&dir), std::slice::from_ref(&dir), &backup) { return limpar(Err(format!("backup: {e}"))); }
            let mut conteineres: Vec<String> = Vec::new();
            for (i, arquivo) in &pares {
                if let Err(e) = std::fs::copy(arquivo, &bl[*i].2) { return limpar(Err(e.to_string())); }
                if !conteineres.contains(&bl[*i].0) { conteineres.push(bl[*i].0.clone()); }
            }
            // A nuvem vai mudar: a cópia baixada deixa de ser a resposta, dando certo ou não. Sem
            // isso, a ficha aberta em seguida ainda oferecia o save do Xbox de antes do envio.
            envelhecer_copia(&copia);
            for (n, c) in conteineres.iter().enumerate() {
                let mut r = nuvem.enviar(t, &dir, c);
                for _ in 0..2 {
                    let Err(e) = &r else { break };
                    if !["cloud-save-request", "cloud-save-response", "chat-", "timeout"].iter().any(|x| e.contains(x)) { break; }
                    std::thread::sleep(Duration::from_secs(3));
                    r = nuvem.enviar(t, &dir, c);
                }
                if let Err(e) = r {
                    // Parte já subiu: quem lê precisa saber que a nuvem ficou com uma mistura.
                    return limpar(Err(if n == 0 { e } else { format!("{n} de {} partes do save subiram e o envio parou ({}); o que estava na nuvem ficou guardado em {}", conteineres.len(), explicar(&e), backup.display()) }));
                }
            }
            limpar(Ok(format!("{} arquivos do {} na nuvem do Xbox", pares.len(), de.origem.rotulo())))
        }
        _ => {
            // PC ↔ Steam ↔ Hydra: mesmo nome, mesmo lugar relativo.
            let raiz = para.raizes.first().cloned().or_else(|| para.pasta_nova.clone()).ok_or("sem pasta de destino")?;
            let mut pares = pares_do_pc(de, para, &raiz);
            pares.retain(|(f, alvo)| !iguais(f, alvo));
            if pares.is_empty() { return Ok(String::new()); }
            let backup = pasta_backup(&lev.jogo, para.origem);
            copiar_para_backup(&para.pc_arquivos, &para.raizes, &backup).map_err(|e| format!("backup: {e}"))?;
            let n = gravar(&pares)?;
            Ok(format!("{n} arquivos do {} no {}", de.origem.rotulo(), para.origem.rotulo()))
        }
    }
}

/* ENTRE DUAS PASTAS DO PC, O ARQUIVO VAI PARA O MESMO LUGAR. Antes valia o primeiro arquivo
 * de mesmo NOME no destino: num jogo com uma pasta por save e o mesmo nome em todas (o
 * `sav.dat` do Cyberpunk), todos os saves iam parar em cima de um só. Agora: o mesmo caminho
 * relativo; o nome sozinho só quando ele é único dos dois lados; senão, um arquivo novo. */
fn pares_do_pc(de: &Fonte, para: &Fonte, raiz: &Path) -> Vec<(PathBuf, PathBuf)> {
    let nome_de = |p: &Path| p.file_name().map(|n| n.to_string_lossy().to_lowercase()).unwrap_or_default();
    let unico = |lista: &[PathBuf], nome: &str| lista.iter().filter(|g| nome_de(g) == nome).count() == 1;
    de.pc_arquivos.iter().map(|f| {
        let rel = de.raizes.iter().find_map(|r| f.strip_prefix(r).ok()).filter(|r| !r.as_os_str().is_empty()).map(Path::to_path_buf)
            .unwrap_or_else(|| PathBuf::from(f.file_name().unwrap_or_default()));
        let nome = nome_de(f);
        let no_lugar = para.raizes.iter().map(|r| r.join(&rel)).find(|a| para.pc_arquivos.contains(a));
        let pelo_nome = || (unico(&de.pc_arquivos, &nome) && unico(&para.pc_arquivos, &nome)).then(|| para.pc_arquivos.iter().find(|g| nome_de(g) == nome).cloned()).flatten();
        (f.clone(), no_lugar.or_else(pelo_nome).unwrap_or_else(|| raiz.join(&rel)))
    }).collect()
}

/// Antes de jogar: põe o save escolhido onde a versão que abre lê.
pub fn aplicar(lev: &Levantamento, escolha: usize) -> Result<String, String> {
    let de = lev.fontes.get(escolha).ok_or("escolha inválida")?;
    let destino = lev.destino.ok_or("sem destino")?;
    if de.origem == destino { return Ok(String::new()); }
    if de.origem == Origem::Nuvem { return nuvem_saves::trazer(&lev.jogo); }
    let para = lev.destino_fonte.clone().unwrap_or_else(|| Fonte {
        origem: destino, rotulo: String::new(), quando: None, arquivos: 0,
        raizes: Vec::new(), pc_arquivos: Vec::new(), pasta_nova: None, marca: String::new(),
    });
    let nuvem = if destino == Origem::Xbox { sessao() } else { None };
    let r = transferir(lev, de, &para, nuvem.as_ref());
    match &r {
        Ok(_) => ligar_trocados(lev, de, &para, nuvem.as_ref(), &arquivo_ligados()),
        Err(e) if erro_de_conta(e) => esquecer_sessao(),
        Err(_) => {}
    }
    r.map_err(|e| if destino == Origem::Xbox { explicar(&e) } else { e })
}

/// Depois de uma troca que deu certo, as duas origens estão iguais: ficam ligadas como estão agora.
fn ligar_trocados(lev: &Levantamento, de: &Fonte, para: &Fonte, nuvem: Option<&Nuvem>, registro: &Path) {
    let marca = if para.origem == Origem::Xbox {
        let (Some(n), Some(t)) = (nuvem, lev.xbox.as_ref()) else { return };
        let Ok(lista) = n.pedir(serde_json::json!({"op": "list", "scid": t.scid, "pfn": t.pfn})) else { return };
        marca_da_lista(&lista)
    } else {
        let mut raizes = para.raizes.clone();
        if raizes.is_empty() { raizes.extend(para.pasta_nova.clone()); }
        nova_fonte(para.origem, raizes, "").marca
    };
    ligar(registro, &lev.jogo.alvo, &[(chave_ligado(de.origem, &lev.conta), de.marca.clone()), (chave_ligado(para.origem, &lev.conta), marca)]);
}

/// A cópia baixada parece velha: a próxima ficha confere com a nuvem.
fn envelhecer_copia(dir: &Path) {
    let _ = std::fs::File::options().write(true).open(dir.join("index.json")).and_then(|f| f.set_modified(SystemTime::now() - Duration::from_secs(24 * 3600)));
}

/// O índice da origem marcada na tela, na lista de agora. Se ela não está mais lá, é erro: usar
/// o número antigo aplicava o save de OUTRA origem, que ocupou o lugar.
fn indice_da_escolha(lev: &Levantamento, escolha: usize, origem: Option<Origem>) -> Result<usize, String> {
    let Some(o) = origem else { return Ok(escolha) };
    lev.fontes.iter().position(|f| f.origem == o).ok_or_else(|| {
        if lev.aviso.is_empty() { format!("o save do {} não está mais disponível", o.rotulo()) } else { lev.aviso.clone() }
    })
}

/// `a` é de depois de `b`? Sem data de um dos lados não se sabe, e a troca segue.
fn mais_novo(a: Option<SystemTime>, b: Option<SystemTime>) -> bool {
    matches!((a, b), (Some(a), Some(b)) if a > b)
}

/// Depois de jogar: o save da versão jogada vai para as outras origens que já tinham save.
/// `vistos`: as origens que estavam na tela quando a pessoa escolheu um save à mão (vazio: não
/// escolheu, e só as já ligadas são trocadas).
pub fn sincronizar(jogo: &Jogo, vistos: &Vistos) -> Result<String, String> {
    /* A VERSÃO DA LOJA MANDA O SAVE PARA A NUVEM AO FECHAR, e um save grande leva mais que os
     * 8 segundos de antes: a nuvem ainda antiga era lida, e o progresso não chegava ao PC.
     * Agora confere de novo até ela mudar, por menos de um minuto. */
    let loja = jogo.alvo.starts_with(crate::xbox_loja::JOGAR) || jogo.alvo.starts_with(crate::xbox_loja::PREFIXO);
    let marca = |l: &Levantamento| l.fontes.iter().find(|f| f.origem == Origem::Xbox).map(|f| f.marca.clone());
    let antes = if loja { marca(&levantar_com(jogo, ModoXbox::Local)) } else { None };
    if loja { std::thread::sleep(Duration::from_secs(8)); }
    let mut lev = levantar_com(jogo, ModoXbox::Fresco);
    for _ in 0..3 {
        if !loja || lev.fontes.len() < 2 || marca(&lev) != antes { break; }
        std::thread::sleep(Duration::from_secs(12));
        lev = levantar_com(jogo, ModoXbox::Fresco);
    }
    // Uma origem só: não há com quem sincronizar.
    if lev.fontes.len() < 2 { return Ok(String::new()); }
    sincronizar_com(&lev, vistos, sessao().as_ref(), &arquivo_ligados())
}

fn sincronizar_com(lev: &Levantamento, vistos: &Vistos, nuvem: Option<&Nuvem>, registro: &Path) -> Result<String, String> {
    let destino = lev.destino.ok_or("sem destino")?;
    let de = lev.fontes.iter().find(|f| f.origem == destino).cloned().ok_or("o jogo não deixou save")?;
    if destino == Origem::Xbox && lev.xbox_velho {
        return Err("a nuvem do Xbox não respondeu; o save desta partida não foi levado para o PC".into());
    }
    let ligados = Ligados::ler(registro);
    let mut feitos = Vec::new();
    for para in lev.fontes.iter().filter(|f| f.origem != destino) {
        // Já são o mesmo save: nada a fazer, e nada a avisar.
        if mesmo_save(&de, para) { continue; }
        // Entre pastas do PC, sem nenhum arquivo em comum são saves de formatos diferentes.
        if de.origem != Origem::Xbox && para.origem != Origem::Xbox {
            let Some(raiz) = para.raizes.first() else { continue };
            if !pares_do_pc(&de, para, raiz).iter().any(|(_, d)| para.pc_arquivos.contains(d)) { continue; }
        }
        /* O MAIS NOVO NÃO É TROCADO PELO MAIS VELHO. O save da versão jogada ia para as outras
         * origens sem olhar a data: abrir o jogo no PC e fechar sem salvar mandava o save
         * velho do PC por cima do progresso feito no console; e na versão da loja, que sobe
         * o save sozinha depois de fechar, a nuvem ainda antiga descia por cima do PC. */
        if mais_novo(para.quando, de.quando) {
            feitos.push(format!("{}: mantido, o save de lá é mais novo que o desta versão", para.origem.rotulo()));
            continue;
        }
        let escolhido = vistos.iter().any(|(o, m)| *o == para.origem && *m == para.marca);
        if !escolhido && !ligados.ligada(&lev.jogo.alvo, &chave_ligado(para.origem, &lev.conta), &para.marca) {
            feitos.push(format!("{}: mantido, lá há outro save; escolha qual vale nos Ajustes do jogo", para.origem.rotulo()));
            continue;
        }
        match transferir(lev, &de, para, nuvem) {
            Ok(m) => {
                ligar_trocados(lev, &de, para, nuvem, registro);
                if !m.is_empty() { feitos.push(m); }
            }
            Err(e) => feitos.push(format!("{}: {}", para.origem.rotulo(), if para.origem == Origem::Xbox { explicar(&e) } else { e })),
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

/* A PASTA DA CÓPIA DE UM TÍTULO, NUNCA A DE TODOS. Um título sem nome na lista da conta
 * (acontece: o "baixar todos" já usava o scid no lugar) dava `pasta_todos().join("")`, a
 * própria "Saves da nuvem Xbox". O jogo da loja casa pelo TitleId, não pelo nome, e o
 * download seguinte trocava essa pasta pela nova (`baixar_na_copia` apaga a antiga):
 * sumiam as cópias de todos os jogos e o relatório. Sem nome que sirva, vale o scid. */
fn pasta_do_titulo(raiz: &Path, nome: &str, scid: &str) -> PathBuf {
    let n = [nome, scid].into_iter().map(nome_de_pasta).find(|n| !n.is_empty()).unwrap_or_else(|| "_".into());
    raiz.join(n)
}

/* DOIS JOGOS COM O MESMO NOME. A conta tem o Code Vein, o Hellblade e mais uma dúzia em duas
 * versões (a de PC e a de console, cada uma com o seu save), e as duas usavam a mesma pasta: a
 * segunda nunca era baixada pelo "baixar todos", e a ficha de uma mostrava o save da outra. A
 * pasta que já é de outro título ganha uma vizinha, com o fim do scid no nome. */
fn pasta_da_copia(raiz: &Path, nome: &str, scid: &str) -> PathBuf {
    let base = pasta_do_titulo(raiz, nome, scid);
    if scid.is_empty() { return base; }
    let propria = pasta_com_scid(&base, scid);
    if propria.join("index.json").is_file() { return propria; }
    let dona = ler_index(&base).map(|i| texto(&i, "scid").to_string()).filter(|s| !s.is_empty());
    if dona.is_some_and(|d| !d.eq_ignore_ascii_case(scid)) { propria } else { base }
}

fn pasta_com_scid(base: &Path, scid: &str) -> PathBuf {
    let fim: String = scid.chars().rev().take(8).collect::<Vec<_>>().into_iter().rev().collect();
    base.with_file_name(format!("{} [{fim}]", nome(base)))
}

/// Quantos arquivos de save a cópia baixada tem (pelo índice; a marca da conta não conta).
fn n_blobs(dir: &Path) -> usize {
    std::fs::read(dir.join("index.json")).ok().and_then(|b| serde_json::from_slice::<serde_json::Value>(&b).ok()).map_or(0, |i| blobs(&i, dir).len())
}

/// Baixa o save da nuvem de todos os títulos da conta para `pasta_todos()`.
/// O que já está na pasta é conferido com a nuvem, e só o que mudou lá é baixado de novo.
/// `avisar` recebe o andamento a cada título.
pub fn baixar_todos(avisar: &(dyn Fn(Lote) + Sync)) -> Lote {
    let pasta = pasta_todos();
    let mut lote = Lote { pasta: pasta.clone(), ..Default::default() };
    let Some(nuvem) = sessao_nova() else {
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
    // As pastas são decididas antes, em ordem: dois títulos de mesmo nome não disputam uma.
    let mut tomadas = std::collections::HashSet::new();
    let pastas: Vec<PathBuf> = nuvem.titulos.iter().map(|t| {
        let scid = texto(t, "scid");
        let nome = Some(texto(t, "name")).filter(|n| !n.is_empty()).unwrap_or(scid);
        let dir = pasta_da_copia(&pasta, nome, scid);
        if scid.is_empty() || texto(t, "pfn").is_empty() || tomadas.insert(dir.to_string_lossy().to_lowercase()) { return dir; }
        pasta_com_scid(&pasta_do_titulo(&pasta, nome, scid), scid)
    }).collect();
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
                let dir = pastas[i].clone();
                let resultado: Result<(), String> = if scid.is_empty() || pfn.is_empty() {
                    Err(String::new())
                } else {
                    let titulo = XboxTitulo { scid: scid.into(), pfn: pfn.into(), nome: nome.clone() };
                    /* O JÁ BAIXADO É CONFERIDO. A cópia de meses atrás contava como feita, e apertar
                     * de novo depois de jogar não trazia o save novo. */
                    let igual = copia_da_conta(&dir, &nuvem.conta) && copia_inteira(&dir) && matches!(nuvem.mudou(&titulo, &dir), Ok(false));
                    if igual { Ok(()) } else {
                        match baixar_na_copia(&nuvem, &titulo, &dir) {
                            Ok((_, onde)) => { carimbar_conta(&onde, &nuvem.conta); Ok(()) }
                            Err(e) => Err(if e.is_empty() { "falhou".into() } else { explicar(&e) }),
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
                    Ok(_) if n_blobs(&dir) > 0 => {
                        l.com_save += 1;
                        rel.push(format!("{nome}\t{} arquivos", n_blobs(&dir)));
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
    /// Aplica a escolha e responde `Evento::Pronto` (a sessão abre o jogo depois). `origem`
    /// é a da linha escolhida: a lista pode ter mudado de ordem com a resposta da nuvem.
    /// `a_mao`: foi a pessoa que marcou, e a nuvem não troca a escolha dela.
    Aplicar { jogo: Jogo, escolha: usize, origem: Option<Origem>, a_mao: bool },
    /// O jogo vai abrir sem escolha de save: só confere a nuvem da pessoa. Responde `Pronto`.
    Preparar { jogo: Jogo },
    /// O jogo fechou: sincroniza as outras origens (`vistos`: ver `sincronizar`) e a nuvem.
    Sincronizar { jogo: Jogo, vistos: Vistos },
    /// Sincroniza este jogo com a nuvem da pessoa agora. `origem`: a linha marcada por ela.
    NuvemAgora { jogo: Jogo, vistos: Vistos, origem: Option<Origem> },
    /// Sincroniza a biblioteca inteira com a nuvem da pessoa (num fio à parte).
    NuvemTodos(Vec<Jogo>),
    /// Baixa o save da nuvem de todos os jogos da conta (num fio à parte).
    BaixarTodos,
}

pub enum Evento {
    Levantado(Levantamento),
    /// O save do Xbox do jogo `alvo` vindo da nuvem: bytes prontos e bytes do save inteiro.
    Andamento { alvo: String, feito: u64, total: u64 },
    Pronto { alvo: String, mensagem: Result<String, String> },
    Sincronizado(Result<String, String>),
    /// A resposta do `NuvemAgora`: a ficha aberta é lida de novo.
    NuvemFeita { alvo: String, mensagem: Result<String, String> },
    /// Andamento do `BaixarTodos`; o último vem com `terminou`.
    Lote(Lote),
}

/// Duas respostas numa só. Uma falha não esconde o que deu certo na outra.
fn juntar_mensagens(a: Result<String, String>, b: Result<String, String>) -> Result<String, String> {
    let junto = |a: &str, b: &str| if a.is_empty() || b.is_empty() { format!("{a}{b}") } else { format!("{a} · {b}") };
    match (a, b) {
        (Ok(a), Ok(b)) => Ok(junto(&a, &b)),
        (Err(a), Ok(b)) | (Ok(b), Err(a)) | (Err(a), Err(b)) => Err(junto(&a, &b)),
    }
}

/// A conta da nuvem mudou: o que se sabia da outra não vale mais.
pub(crate) fn nuvem_trocou() {
    nuvem_saves::trocou();
}

/// A sessão de um jogo começou e acabou: o que o emulador grava no meio é o save dele, e nada
/// sobe sozinho enquanto há jogo aberto.
pub fn abriu(alvo: &str) {
    nuvem_saves::abriu(alvo);
}
pub fn fechou() {
    nuvem_saves::fechou();
}

pub struct Servico {
    tx: std::sync::mpsc::Sender<Comando>,
    rx: std::sync::mpsc::Receiver<Evento>,
}

impl Servico {
    pub fn start() -> Self {
        let (tx, entrada) = std::sync::mpsc::channel::<Comando>();
        let (saida, rx) = std::sync::mpsc::channel::<Evento>();
        let _ = std::thread::Builder::new().name("vitrine-nuvem-fila".into()).spawn(nuvem_saves::vigiar_fila);
        let _ = std::thread::Builder::new().name("vitrine-saves".into()).spawn(move || {
            /* A NUVEM DE CADA FICHA VAI NUM FIO À PARTE. Antes era tudo neste fio, em fila: um
             * save grande (97 s medidos) segurava os saves de todas as fichas abertas depois,
             * que ficavam em "Procurando os saves…" por minutos. Agora este fio responde na
             * hora com o que há no PC, e a ficha que deixou de interessar tem a rede cortada. */
            let ultimo: std::sync::Arc<std::sync::Mutex<Option<Levantamento>>> = Default::default();
            let mut voo: Option<(String, Cancelar, std::thread::JoinHandle<()>)> = None;
            // A sincronização de depois da partida leva até minutos: num fio à parte, para as
            // fichas seguirem respondendo. Uma por vez, e o mesmo jogo espera a dele para abrir.
            let mut sinc: Option<(String, std::thread::JoinHandle<()>)> = None;
            let lote_rodando = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
            let largar = |voo: &mut Option<(String, Cancelar, std::thread::JoinHandle<()>)>| {
                if let Some((_, c, _)) = voo.take() { c.store(true, std::sync::atomic::Ordering::SeqCst); }
            };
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
                        largar(&mut voo);
                        // Na hora: o que está neste PC, inclusive o save do Xbox já baixado.
                        let rapido = levantar_com(&jogo, ModoXbox::Local);
                        *ultimo.lock().unwrap_or_else(|e| e.into_inner()) = Some(rapido.clone());
                        if saida.send(Evento::Levantado(rapido)).is_err() { break; }
                        crate::wake::notify();
                        // Depois a nuvem, por trás e sem prender este fio.
                        let cancelar: Cancelar = Default::default();
                        let (saida, ultimo, c, alvo) = (saida.clone(), ultimo.clone(), cancelar.clone(), jogo.alvo.clone());
                        let fio = std::thread::Builder::new().name("vitrine-saves-nuvem".into()).spawn(move || {
                            let (saida_a, alvo_a, c_a) = (std::sync::Mutex::new(saida.clone()), jogo.alvo.clone(), c.clone());
                            let avisar: Andamento = std::sync::Arc::new(move |feito, total| {
                                if c_a.load(std::sync::atomic::Ordering::SeqCst) { return; }
                                let _ = saida_a.lock().unwrap_or_else(|e| e.into_inner()).send(Evento::Andamento { alvo: alvo_a.clone(), feito, total });
                                crate::wake::notify();
                            });
                            let lev = levantar_cancelavel(&jogo, ModoXbox::Rede, Some(c.clone()), Some(avisar));
                            if c.load(std::sync::atomic::Ordering::SeqCst) { return; }
                            *ultimo.lock().unwrap_or_else(|e| e.into_inner()) = Some(lev.clone());
                            let _ = saida.send(Evento::Levantado(lev));
                            crate::wake::notify();
                        });
                        if let Ok(fio) = fio { voo = Some((alvo, cancelar, fio)); }
                        continue;
                    }
                    Comando::Preparar { jogo } => {
                        // O fim da partida anterior ainda subindo: o save que vai abrir é o dela.
                        if sinc.as_ref().is_some_and(|(a, _)| *a == jogo.alvo) {
                            if let Some((_, fio)) = sinc.take() { let _ = fio.join(); }
                        }
                        Evento::Pronto { mensagem: Ok(nuvem_saves::antes_de_abrir(&jogo)), alvo: jogo.alvo }
                    }
                    Comando::NuvemAgora { jogo, vistos, origem } => {
                        largar(&mut voo);
                        *ultimo.lock().unwrap_or_else(|e| e.into_inner()) = None;
                        let (saida, antes, alvo) = (saida.clone(), sinc.take(), jogo.alvo.clone());
                        let fio = std::thread::Builder::new().name("vitrine-saves-nuvem-agora".into()).spawn(move || {
                            if let Some((_, fio)) = antes { let _ = fio.join(); }
                            let mensagem = nuvem_saves::agora(&jogo, &vistos, origem);
                            let _ = saida.send(Evento::NuvemFeita { alvo: jogo.alvo, mensagem });
                            crate::wake::notify();
                        });
                        if let Ok(fio) = fio { sinc = Some((alvo, fio)); }
                        continue;
                    }
                    Comando::NuvemTodos(jogos) => {
                        let _ = std::thread::Builder::new().name("vitrine-nuvem-todos".into()).spawn(move || nuvem_saves::todos(jogos));
                        continue;
                    }
                    Comando::Aplicar { jogo, escolha, origem, a_mao } => {
                        if sinc.as_ref().is_some_and(|(a, _)| *a == jogo.alvo) {
                            if let Some((_, fio)) = sinc.take() { let _ = fio.join(); }
                            *ultimo.lock().unwrap_or_else(|e| e.into_inner()) = None;
                        }
                        // A nuvem deste mesmo jogo ainda vindo: espera por ela (é a resposta que
                        // falta). A de outro jogo: larga.
                        match voo.take() {
                            Some((alvo, _, fio)) if alvo == jogo.alvo => { let _ = fio.join(); }
                            outro => { voo = outro; largar(&mut voo); }
                        }
                        let guardado = ultimo.lock().unwrap_or_else(|e| e.into_inner()).take().filter(|l| l.jogo == jogo && !l.parcial);
                        let lev = match guardado { Some(l) => l, None => levantar(&jogo) };
                        let indice = indice_da_escolha(&lev, escolha, origem);
                        let da_nuvem = indice.as_ref().is_ok_and(|i| lev.fontes[*i].origem == Origem::Nuvem);
                        let mut mensagem = indice.and_then(|i| aplicar(&lev, i));
                        // A escolha pode ter saído antes de a nuvem responder.
                        if !a_mao && !da_nuvem {
                            let m = nuvem_saves::antes_de_abrir(&jogo);
                            if !m.is_empty() { mensagem = juntar_mensagens(mensagem, Ok(m)); }
                        }
                        Evento::Pronto { alvo: jogo.alvo, mensagem }
                    }
                    Comando::Sincronizar { jogo, vistos } => {
                        let (saida, antes, alvo) = (saida.clone(), sinc.take(), jogo.alvo.clone());
                        let fio = std::thread::Builder::new().name("vitrine-saves-sinc".into()).spawn(move || {
                            if let Some((_, fio)) = antes { let _ = fio.join(); }
                            let daqui = sincronizar(&jogo, &vistos);
                            let r = juntar_mensagens(daqui, nuvem_saves::depois_de_jogar(&jogo, &vistos));
                            let _ = saida.send(Evento::Sincronizado(r));
                            crate::wake::notify();
                        });
                        if let Ok(fio) = fio { sinc = Some((alvo, fio)); }
                        continue;
                    }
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
    fn casa_pasta_com_conteiner_como_o_cyberpunk() {
        let pc_raiz = PathBuf::from(r"C:\Saved Games\Cyberpunk 2077");
        let pc: Vec<PathBuf> = ["AutoSave-0", "AutoSave-1", "ManualSave-0"].iter()
            .flat_map(|p| ["sav.dat", "metadata.9.json", "screenshot.png"].map(|f| pc_raiz.join(p).join(f)))
            .collect();
        let b = |c: &str, n: &str| (c.to_string(), n.to_string(), PathBuf::from(format!("x/{c}/{n}")));
        let bl = vec![
            b("Save-AutoSave-0", "AutoSave-0"), b("Save-AutoSave-0", "metadata.9.json"), b("Save-AutoSave-0", "screenshot.png"),
            b("Save-AutoSave-1", "AutoSave-1"), b("Save-AutoSave-1", "metadata.9.json"), b("Save-AutoSave-1", "reserved"), b("Save-AutoSave-1", "screenshot.png"),
            b("Save-ManualSave-0", "ManualSave-0"), b("Save-ManualSave-0", "metadata.9.json"), b("Save-ManualSave-0", "screenshot.png"),
            // Só no Xbox:
            b("Save-AutoSave-7", "AutoSave-7"), b("Save-AutoSave-7", "metadata.9.json"), b("Save-AutoSave-7", "reserved"),
        ];
        let pares = casar(&bl, &pc);
        let alvo = |i: usize| pares.iter().find(|(k, _)| *k == i).map(|(_, f)| f.clone());
        assert_eq!(alvo(0), Some(pc_raiz.join(r"AutoSave-0\sav.dat")));
        assert_eq!(alvo(4), Some(pc_raiz.join(r"AutoSave-1\metadata.9.json")), "metadata da pasta certa");
        assert_eq!(alvo(3), Some(pc_raiz.join(r"AutoSave-1\sav.dat")), "o blob com o nome da pasta, mesmo com o reserved sobrando");
        assert_eq!(alvo(5), None, "reserved não existe no PC");
        assert_eq!(alvo(7), Some(pc_raiz.join(r"ManualSave-0\sav.dat")));
        let novos = completar(&bl, &pares);
        assert_eq!(novos, vec![(10, pc_raiz.join(r"AutoSave-7\sav.dat")), (11, pc_raiz.join(r"AutoSave-7\metadata.9.json"))]);
        // Baldur's Gate 3: a pasta troca espaço por hífen no Xbox.
        let bg = PathBuf::from(r"C:\BG3\Savegames\Story\Tav-401__Um Nautiloide no Inferno - 0h 14min");
        let pc2 = vec![bg.join("Um Nautiloide no Inferno - 0h 14min.lsv"), bg.join("Um Nautiloide no Inferno - 0h 14min.WebP")];
        let bl2 = vec![b("Savegames/Story/Tav-401__Um-Nautiloide-no-Inferno---0h-14min", "Um Nautiloide no Inferno - 0h 14min.lsv")];
        assert_eq!(casar(&bl2, &pc2), vec![(0, pc2[0].clone())]);
    }

    /// O plano Xbox → PC de um jogo de verdade, SEM copiar nada: o que iria para onde.
    /// `VITRINE_JOGO=… VITRINE_STEAM=… VITRINE_XODUS_CLI=… -- --ignored plano_xbox_para_pc --nocapture`.
    #[test]
    #[ignore = "usa a rede e a nuvem do Xbox da conta (só lê)"]
    fn plano_xbox_para_pc() {
        let nome = std::env::var("VITRINE_JOGO").expect("VITRINE_JOGO");
        let steam_id = std::env::var("VITRINE_STEAM").ok().and_then(|s| s.parse().ok()).unwrap_or(0);
        let lev = levantar(&Jogo { nome, steam_id, alvo: format!("steam://rungameid/{steam_id}"), ..Default::default() });
        println!("destino {:?} · aviso {:?} · origens {:?}", lev.destino, lev.aviso, lev.fontes.iter().map(|f| &f.rotulo).collect::<Vec<_>>());
        let Some(xbox) = lev.fontes.iter().find(|f| f.origem == Origem::Xbox) else { println!("sem origem Xbox"); return };
        let para = lev.destino_fonte.clone().expect("destino");
        let dir = &xbox.raizes[0];
        let index: serde_json::Value = serde_json::from_slice(&std::fs::read(dir.join("index.json")).unwrap()).unwrap();
        let bl = blobs(&index, dir);
        let pares = casar(&bl, &para.pc_arquivos);
        let mut novos = completar(&bl, &pares);
        novos.extend(completar_por_caminho(&bl, &pares, &para.raizes));
        println!("{} blobs no Xbox · {} casam com arquivos do PC · {} viram arquivos novos · {} ficam de fora", bl.len(), pares.len(), novos.len(), bl.len() - pares.len() - novos.len());
        for (i, f) in pares.iter().chain(&novos).take(12) { println!("  {}/{} → {}", bl[*i].0, bl[*i].1, f.display()); }
        let fora: Vec<_> = (0..bl.len()).filter(|i| !pares.iter().chain(&novos).any(|(k, _)| k == i)).map(|i| format!("{}/{}", bl[i].0, bl[i].1)).collect();
        println!("  de fora: {:?}", &fora[..fora.len().min(12)]);
    }

    /// As origens de um jogo qualquer, medindo o tempo (só lê). `VITRINE_JOGO="Sekiro…"
    /// VITRINE_STEAM=814380 -- --ignored levanta_um_jogo --nocapture`.
    #[test]
    #[ignore = "usa a rede, o manifesto e a nuvem do Xbox da conta"]
    fn levanta_um_jogo() {
        let nome = std::env::var("VITRINE_JOGO").expect("VITRINE_JOGO");
        let steam_id = std::env::var("VITRINE_STEAM").ok().and_then(|s| s.parse().ok()).unwrap_or(0);
        let alvo = std::env::var("VITRINE_ALVO").unwrap_or_else(|_| format!("steam://rungameid/{steam_id}"));
        // As três situações: na hora (só este PC), a nuvem pela primeira vez, a nuvem de novo.
        let jogo = Jogo { nome, steam_id, alvo, ..Default::default() };
        for (rotulo, modo) in [("local", ModoXbox::Local), ("rede 1", ModoXbox::Rede), ("rede 2", ModoXbox::Rede)] {
            let t = std::time::Instant::now();
            let l = levantar_com(&jogo, modo);
            println!("{rotulo}: {:.2} s · {} origens {:?} · aviso {:?}", t.elapsed().as_secs_f32(), l.fontes.len(), l.fontes.iter().map(|f| f.rotulo.clone()).collect::<Vec<_>>(), l.aviso);
        }
        let lev = levantar_com(&jogo, ModoXbox::Local);
        for f in &lev.fontes { println!("  {} · {} arquivos · {:?}", f.rotulo, f.arquivos, f.raizes); }
    }

    /// Uma pasta de repack de mentira, em `%TEMP%`.
    fn repack(nome: &str, arquivos: &[(&str, &str)]) -> PathBuf {
        let raiz = std::env::temp_dir().join("tungsten-saves-teste").join(nome);
        let _ = std::fs::remove_dir_all(&raiz);
        for (rel, conteudo) in arquivos {
            let p = raiz.join(rel);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, conteudo).unwrap();
        }
        raiz
    }

    #[test]
    fn appid_do_crack_e_raiz_do_jogo() {
        // Unreal: o exe e o crack em Binaries\Win64, o marcador na raiz.
        let r = repack("ue", &[
            ("vitrine.jogo", "titulo=Jogo\nalvo=x"),
            (r"Jogo\Binaries\Win64\Jogo-Win64-Shipping.exe", "MZ"),
            (r"Jogo\Binaries\Win64\steam_settings\steam_appid.txt", "1091500\n"),
        ]);
        assert_eq!(raiz_do_jogo(&r.join(r"Jogo\Binaries\Win64")), r);
        assert_eq!(appid_da_pasta(&r), Some(1091500));
        // OnlineFix: o 480 emprestado perde para o RealAppId.
        let o = repack("onlinefix", &[("OnlineFix.ini", "[Main]\nFakeAppId=480\nRealAppId=1245620\n"), ("steam_appid.txt", "480")]);
        assert_eq!(appid_da_pasta(&o), Some(1245620));
        // CODEX / RUNE: AppId= no .ini, com comentário no fim da linha.
        let c = repack("codex", &[(r"bin\steam_emu.ini", "[Settings]\nAppId=292030 ; o jogo\n")]);
        assert_eq!(appid_da_pasta(&c), Some(292030));
        // Sem marcador: sobe das pastas de binário.
        let s = repack("sem-marcador", &[(r"bin\x64\a.exe", "MZ")]);
        assert_eq!(raiz_do_jogo(&s.join(r"bin\x64")), s);
    }

    #[test]
    fn acha_o_save_que_o_emulador_grava_dentro_da_pasta() {
        let r = repack("gse-local", &[
            ("vitrine.jogo", "titulo=Jogo Local\nalvo=x"),
            (r"Win64\Jogo.exe", "MZ"),
            (r"Win64\steam_settings\steam_appid.txt", "999001"),
            (r"Win64\steam_settings\configs.user.ini", "[user::saves]\nlocal_save_path=./meus saves\n"),
            (r"Win64\meus saves\999001\remote\save1.sav", "progresso"),
        ]);
        let jogo = Jogo {
            nome: "Jogo Local".into(),
            alvo: r.join(r"Win64\Jogo.exe").to_string_lossy().into(),
            pasta: Some(r.join("Win64")),
            ..Default::default()
        };
        let lev = levantar(&jogo);
        let hydra = lev.fontes.iter().find(|f| f.origem == Origem::Hydra).expect("o save local do GSE");
        assert_eq!(hydra.arquivos, 1);
        assert!(hydra.raizes[0].ends_with(r"meus saves\999001"), "{:?}", hydra.raizes);
        assert_eq!(lev.destino, Some(Origem::Hydra));
        // Goldberg clássico: local_save.txt ao lado da DLL.
        let g = repack("goldberg-local", &[
            (r"steam_api64.dll", "MZ"),
            ("steam_appid.txt", "999002"),
            ("local_save.txt", "SAVEDATA"),
            (r"SAVEDATA\999002\slot0.dat", "x"),
        ]);
        let locais = pastas_hydra_locais(&g, 999002);
        assert!(locais.iter().any(|(_, p)| p.ends_with(r"SAVEDATA\999002") && p.is_dir()));
    }

    #[test]
    fn nome_de_pasta_tira_o_que_o_windows_recusa() {
        assert_eq!(nome_de_pasta("Call of Duty®: WWII"), "Call of Duty®_ WWII");
        assert_eq!(nome_de_pasta("Watch Dogs?2 ."), "Watch Dogs_2");
        assert_eq!(nome_de_pasta(r"A|B/C\D"), "A_B_C_D");
        // Título sem nome (ou só pontos): a pasta é a do scid, nunca a raiz de todos, que o
        // download seguinte apagaria inteira.
        let raiz = Path::new(r"C:\Saves da nuvem Xbox");
        assert_eq!(pasta_do_titulo(raiz, "", "00000000-0000-0000-0000-00006f2bbf2a"), raiz.join("00000000-0000-0000-0000-00006f2bbf2a"));
        assert_eq!(pasta_do_titulo(raiz, " ... ", "abc"), raiz.join("abc"));
        assert_eq!(pasta_do_titulo(raiz, "", ""), raiz.join("_"));
        assert_eq!(pasta_do_titulo(raiz, "Halo", "abc"), raiz.join("Halo"));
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

    /// Uma conta de mentira com os títulos (reais) que davam errado.
    fn nuvem_de_teste() -> Nuvem {
        let t = |nome: &str, id: &str, produto: &str, pfn: &str, aparelhos: &[&str]| serde_json::json!({
            "name": nome, "titleId": id, "productId": produto, "pfn": if pfn.is_empty() { serde_json::Value::Null } else { serde_json::json!(pfn) },
            "scid": format!("00000000-0000-0000-0000-{:012x}", id.parse::<u64>().unwrap()), "devices": aparelhos,
        });
        Nuvem { cli: PathBuf::new(), conta: "teste".into(), cancelar: None, andamento: None, titulos: vec![
            t("Hollow Knight", "1710147573", "", "", &["Win32"]),
            t("Hollow Knight: Silksong", "1668241504", "9N116V0599HB", "TeamCherry.HollowKnightSilksong_y4jvztpgccj42", &["PC", "XboxOne"]),
            t("Hollow Knight: Voidheart Edition", "2059211995", "9MW9469V91LM", "TeamCherry.15373CD61C66B_y4jvztpgccj42", &["PC", "XboxOne"]),
            t("DRAGON BALL FIGHTERZ (Xbox Series X|S)", "15959542", "9P1BKCL3NVVG", "NAMCOBANDAIGamesInc.DRAGONBALLFighterZXSX_gdy2aq6ez762w", &["XboxSeries"]),
            t("ACA NEOGEO METAL SLUG for Windows", "2101461383", "9PM9GC921BJM", "HAMSTERCorporation.ACANEOGEOMETALSLUGforWindows_7xd3265gdqs6r", &["PC"]),
            t("ACA NEOGEO AERO FIGHTERS 2", "1060271764", "C0KSJ5Z8S0BQ", "HAMSTERCorporation.f4f76083_7xd3265gdqs6r", &["PC", "XboxOne"]),
            t("Saints Row IV: Re-Elected", "964214247", "BVCVS12P1H14", "DeepSilver.console_hmv7qcest37me", &["XboxOne"]),
            t("Saints Row IV: Re-Elected", "1716433734", "9NFVLZQDZHKW", "DeepSilver.SaintsRowIVRe-Elected_hmv7qcest37me", &["PC"]),
            t("Gears of War: E-Day", "1810111157", "9N4PT8HGCDHQ", "Microsoft.Fairlightbasegame_8wekyb3d8bbwe", &["PC", "XboxSeries"]),
            t("Gears of War: E-Day Multiplayer Beta", "2146838759", "9NHLZS3G6D8H", "Microsoft.FairlightBeta_8wekyb3d8bbwe", &["PC"]),
        ] }
    }

    #[test]
    fn o_mesmo_jogo_com_sobrenome_de_edicao_ou_plataforma() {
        assert_eq!(sobra_do_nome("Hollow Knight", "Hollow Knight"), Some(0));
        assert_eq!(sobra_do_nome("Hollow Knight", "Hollow Knight: Voidheart Edition"), Some(1));
        assert_eq!(sobra_do_nome("Hollow Knight", "Hollow Knight: Silksong"), None, "é outro jogo");
        assert_eq!(sobra_do_nome("DRAGON BALL FighterZ", "DRAGON BALL FIGHTERZ (Xbox Series X|S)"), Some(3));
        assert_eq!(sobra_do_nome("Forza Horizon 4 Standard Edition", "Forza Horizon 4"), Some(1));
        assert_eq!(sobra_do_nome("The Witcher 3: Wild Hunt – Complete Edition", "The Witcher 3: Wild Hunt"), Some(1));
        assert_eq!(sobra_do_nome("Gears of War: E-Day", "Gears of War: E-Day Multiplayer Beta"), None);
        assert_eq!(sobra_do_nome("Halo", "Halo: The Master Chief Collection"), None);
        assert_eq!(sobra_do_nome("", "Halo"), None);
    }

    #[test]
    fn o_par_do_xbox_de_um_jogo_da_steam_ou_de_repack() {
        let n = nuvem_de_teste();
        let par = |nome: &str| n.titulo(&Jogo { nome: nome.into(), alvo: "C:\\Jogos\\x\\x.exe".into(), ..Default::default() }).map(|t| t.nome);
        assert_eq!(par("Hollow Knight").as_deref(), Some("Hollow Knight: Voidheart Edition"), "o Win32 sem pfn não vale; o Silksong é outro jogo");
        assert_eq!(par("Hollow Knight (v1.5.68 + 2 Bonus OSTs, MULTi10) [FitGirl Repack]").as_deref(), Some("Hollow Knight: Voidheart Edition"));
        assert_eq!(par("DRAGON BALL FighterZ").as_deref(), Some("DRAGON BALL FIGHTERZ (Xbox Series X|S)"));
        assert_eq!(par("Gears of War: E-Day").as_deref(), Some("Gears of War: E-Day"), "o nome igual vence o beta");
        assert_eq!(par("Jogo Que Não Existe"), None);
        // O mesmo nome duas vezes na conta: o de PC, não o de console que veio primeiro.
        let saints = n.titulo(&Jogo { nome: "Saints Row IV: Re-Elected".into(), ..Default::default() }).unwrap();
        assert_eq!(saints.pfn, "DeepSilver.SaintsRowIVRe-Elected_hmv7qcest37me");
        // O número que a ficha sabe vence o nome.
        let pelo_numero = n.titulo(&Jogo { nome: "Qualquer".into(), xbox_title: Some(1668241504), ..Default::default() }).unwrap();
        assert_eq!(pelo_numero.nome, "Hollow Knight: Silksong");
    }

    #[test]
    fn jogo_da_loja_so_casa_pelas_chaves_exatas() {
        let n = nuvem_de_teste();
        let loja = |nome: &str, produto: &str, pasta: Option<PathBuf>| n.titulo(&Jogo {
            nome: nome.into(), alvo: format!("{}{produto}", crate::xbox_loja::PREFIXO), pasta, ..Default::default()
        }).map(|t| t.nome);
        // O Metal Slug de Xbox One (outro produto) não pega o save do "for Windows" pelo nome.
        assert_eq!(loja("ACA NEOGEO METAL SLUG", "C5DB629HCWPK", None), None);
        assert_eq!(loja("Nome diferente na loja", "c0ksj5z8s0bq", None).as_deref(), Some("ACA NEOGEO AERO FIGHTERS 2"), "pelo produto, sem ligar para o nome");
        // Comprado num pacote (o produto da biblioteca é o do pacote): vale o que o jogo declara.
        let pasta = std::env::temp_dir().join("tungsten-saves-teste").join("loja-gears");
        let _ = std::fs::remove_dir_all(&pasta);
        std::fs::create_dir_all(&pasta).unwrap();
        std::fs::write(pasta.join("MicrosoftGame.Config"), "<Game><TitleId>6BE41AB5</TitleId><StoreId>9N4PT8HGCDHQ</StoreId></Game>").unwrap();
        assert_eq!(ids_do_pacote(&pasta), (Some(0x6BE41AB5), Some("9N4PT8HGCDHQ".into())));
        assert_eq!(loja("Pacote de Gears", "9ZZZZZZZZZZZ", Some(pasta)).as_deref(), Some("Gears of War: E-Day"));
    }

    #[test]
    fn casa_o_conteiner_que_e_o_arquivo_como_o_code_vein() {
        let b = |c: &str, n: &str| (c.to_string(), n.to_string(), PathBuf::from(format!("x/{c}/{n}")));
        let bl = vec![b("CommonData_Slot0v008", "Data"), b("GameData_Slot0v011", "Data")];
        let pasta = PathBuf::from(r"C:\Users\x\AppData\Local\CodeVein\Saved\SaveGames\1605541763");
        let pc = vec![pasta.join("GameData_Slot0v011.sav"), pasta.join("GameData_Slot1v011.sav"), pasta.join("steam_autocloud.vdf")];
        assert_eq!(casar(&bl, &pc), vec![(1, pc[0].clone())], "só o slot que existe dos dois lados");
        // Dois blobs no contêiner: o nome do contêiner não basta para dizer qual é o arquivo.
        let dois = vec![b("GameData_Slot0v011", "Data"), b("GameData_Slot0v011", "Extra")];
        assert!(casar(&dois, &pc).is_empty());
    }

    #[test]
    fn a_listagem_diz_se_a_nuvem_mudou() {
        let index = serde_json::json!({"containers": [
            {"name": "A", "clientFileTime": "2026-10-08T19:28:41.2460000Z", "blobs": []},
            {"name": "B", "clientFileTime": "2026-10-12T14:18:15.7010000Z", "blobs": []},
        ]});
        let lista = |b: &str| serde_json::json!({"items": [
            {"fileName": "B,savedgame", "clientFileTime": b, "etag": "x"},
            {"fileName": "A,savedgame", "clientFileTime": "2026-10-08T19:28:41.2460000Z", "etag": "y"},
            {"fileName": "outra-coisa", "clientFileTime": "2020-01-01T00:00:00Z"},
        ]});
        assert!(!lista_mudou(&index, &lista("2026-10-12T14:18:15.7010000Z")), "a ordem e o que não é save não contam");
        assert!(lista_mudou(&index, &lista("2026-11-11T10:00:00.0000000Z")), "um contêiner regravado");
        assert!(lista_mudou(&index, &serde_json::json!({"items": []})), "apagado na nuvem");
        assert!(lista_mudou(&serde_json::json!({"containers": []}), &lista("x")), "save novo onde não havia");
        // Com o etag guardado, a mesma data com outro etag é mudança.
        let com_etag = serde_json::json!({"containers": [{"name": "A", "clientFileTime": "t", "etag": "1"}]});
        assert!(!lista_mudou(&com_etag, &serde_json::json!({"items": [{"fileName": "A,savedgame", "clientFileTime": "t", "etag": "1"}]})));
        assert!(lista_mudou(&com_etag, &serde_json::json!({"items": [{"fileName": "A,savedgame", "clientFileTime": "t", "etag": "2"}]})));
    }

    #[test]
    fn o_erro_do_cli_vira_frase() {
        assert!(explicar("Xbox social unavailable (ticket-interaction-required).").contains("reconecte a conta"));
        assert!(recusa_passageira("Xbox social unavailable (ticket-interaction-required)."));
        assert!(!recusa_passageira("Xbox social unavailable (sign-in-required).") && !recusa_passageira("Xbox social unavailable (cloud-save-http)."));
        assert!(explicar("Xbox social unavailable (sign-in-required).").contains("reconecte"));
        assert!(explicar("NEXUS x | Xbox social unavailable (cloud-save-response).").contains("não respondeu"));
        assert_eq!(explicar("a | b | coisa nova"), "coisa nova");
        assert_eq!(explicar(CANCELADO), CANCELADO);
    }

    /// Um pedido cancelado larga o processo na hora e não conta como falha da nuvem.
    #[test]
    fn pedido_cancelado_encerra_o_processo() {
        // Qualquer programa que fique vivo serve de `xodus-cli`: o `ping -n 30` ignora o resto.
        let cli = PathBuf::from(std::env::var("SystemRoot").unwrap_or_else(|_| "C:\\Windows".into())).join("System32").join("ping.exe");
        let cancelar: Cancelar = Default::default();
        let n = Nuvem { cli, conta: "teste".into(), titulos: Vec::new(), cancelar: Some(cancelar.clone()), andamento: None };
        let t = std::time::Instant::now();
        let c = cancelar.clone();
        std::thread::spawn(move || { std::thread::sleep(Duration::from_millis(300)); c.store(true, std::sync::atomic::Ordering::SeqCst); });
        // `ping native-social cloud-save` falha sozinho em instantes; com `-n 30 127.0.0.1` no lugar ficaria 30 s.
        let r = n.pedir_com(&["-n", "30", "127.0.0.1"], serde_json::json!({}));
        assert_eq!(r.unwrap_err(), CANCELADO);
        assert!(t.elapsed() < Duration::from_secs(5), "levou {:?}", t.elapsed());
        // E o levantamento cancelado antes de começar nem toca na rede.
        let jogo = Jogo { nome: "Cuphead".into(), alvo: "steam://rungameid/268910".into(), steam_id: 268910, ..Default::default() };
        let lev = levantar_cancelavel(&jogo, ModoXbox::Rede, Some(cancelar), None);
        assert!(lev.parcial && lev.fontes.is_empty() && lev.aviso.is_empty());
    }

    /* APLICAR DE VERDADE, NUMA CÓPIA. O caminho inteiro do "Jogar com o save do Xbox"
     * (`aplicar`: casar, criar os saves que só existem no Xbox, backup, copiar), com a conta e
     * os saves reais, mas com o destino trocado por uma cópia das pastas do PC em `%TEMP%`:
     * nada do jogo de verdade é tocado. Depois confere arquivo por arquivo.
     * `VITRINE_JOGO=… VITRINE_STEAM=… -- --ignored aplica_o_xbox_numa_copia --nocapture`. */
    #[test]
    #[ignore = "usa a rede e a nuvem do Xbox da conta (só lê); escreve em %TEMP% e em saves-backup"]
    fn aplica_o_xbox_numa_copia() {
        let nome = std::env::var("VITRINE_JOGO").expect("VITRINE_JOGO");
        let steam_id = std::env::var("VITRINE_STEAM").ok().and_then(|s| s.parse().ok()).unwrap_or(0);
        let mut lev = levantar(&Jogo { nome: nome.clone(), steam_id, alvo: format!("steam://rungameid/{steam_id}"), ..Default::default() });
        println!("origens {:?} · destino {:?} · aviso {:?}", lev.fontes.iter().map(|f| &f.rotulo).collect::<Vec<_>>(), lev.destino, lev.aviso);
        let escolha = lev.fontes.iter().position(|f| f.origem == Origem::Xbox).expect("sem origem Xbox");
        let real = lev.destino_fonte.clone().expect("sem destino");
        // A cópia: cada raiz com os três últimos pedaços do caminho (o BG3 casa por "Savegames\\Story").
        let caixa = std::env::temp_dir().join("tungsten-aplicar-teste").join(nome_de_pasta(&nome));
        let _ = std::fs::remove_dir_all(&caixa);
        let mut raizes = Vec::new();
        for (i, r) in real.raizes.iter().enumerate() {
            let cauda: PathBuf = r.components().rev().take(3).collect::<Vec<_>>().into_iter().rev().collect();
            let nova = caixa.join(format!("r{i}")).join(cauda);
            if r.is_dir() {
                for f in arquivos_de(r) {
                    let alvo = nova.join(f.strip_prefix(r).unwrap());
                    std::fs::create_dir_all(alvo.parent().unwrap()).unwrap();
                    std::fs::copy(&f, alvo).unwrap();
                }
                std::fs::create_dir_all(&nova).unwrap();
            } else if r.is_file() {
                std::fs::create_dir_all(nova.parent().unwrap()).unwrap();
                std::fs::copy(r, &nova).unwrap();
            }
            raizes.push(nova);
        }
        let copia = nova_fonte(real.origem, raizes, "");
        assert_eq!(copia.arquivos, real.arquivos, "a cópia tem os mesmos arquivos do PC");
        let antes: HashMap<PathBuf, Vec<u8>> = copia.pc_arquivos.iter().map(|f| (f.clone(), std::fs::read(f).unwrap())).collect();
        lev.destino_fonte = Some(copia.clone());
        let t = std::time::Instant::now();
        let msg = aplicar(&lev, escolha).expect("aplicar");
        println!("aplicar: \"{msg}\" em {:.2} s", t.elapsed().as_secs_f32());
        // Confere: cada par tem os bytes do blob; o resto não foi tocado; nada sumiu.
        let dir = &lev.fontes[escolha].raizes[0];
        let index: serde_json::Value = serde_json::from_slice(&std::fs::read(dir.join("index.json")).unwrap()).unwrap();
        let bl = blobs(&index, dir);
        let mut pares = casar(&bl, &copia.pc_arquivos);
        let novos: Vec<_> = completar(&bl, &pares).into_iter().chain(completar_por_caminho(&bl, &pares, &copia.raizes)).collect();
        let (mut iguais_antes, mut trocados) = (0, 0);
        for (i, f) in &pares {
            let blob = std::fs::read(&bl[*i].2).unwrap();
            assert_eq!(std::fs::read(f).unwrap(), blob, "{} não ficou com o conteúdo do Xbox", f.display());
            if antes.get(f) == Some(&blob) { iguais_antes += 1 } else { trocados += 1 }
        }
        // `completar_por_caminho` só cria o que não existia: depois de aplicar, as pastas já existem.
        let criados: Vec<PathBuf> = arquivos_de(&caixa).into_iter().filter(|f| !antes.contains_key(f)).collect();
        for f in &criados {
            let igual = bl.iter().any(|b| std::fs::read(&b.2).ok() == std::fs::read(f).ok());
            assert!(igual, "{} foi criado sem ser um blob do Xbox", f.display());
        }
        pares.extend(novos);
        let tocados: std::collections::HashSet<&PathBuf> = pares.iter().map(|(_, f)| f).collect();
        let mut intactos = 0;
        for (f, bytes) in &antes {
            assert!(f.is_file(), "{} sumiu", f.display());
            if !tocados.contains(f) { assert_eq!(&std::fs::read(f).unwrap(), bytes, "{} mudou sem ter par", f.display()); intactos += 1; }
        }
        println!("{} blobs no Xbox · {trocados} arquivos trocados · {iguais_antes} já eram iguais · {} criados · {intactos} do PC intactos (sem par)", bl.len(), criados.len());
        for f in criados.iter().take(6) { println!("  novo: {}", f.strip_prefix(&caixa).unwrap().display()); }
        // O backup do que havia antes.
        let nome_bk: String = lev.jogo.nome.chars().map(|c| if c.is_alphanumeric() || c == ' ' { c } else { '_' }).collect();
        let bk = raiz_vitrine().join("saves-backup").join(nome_bk.trim());
        let ultimo = std::fs::read_dir(&bk).unwrap().flatten().map(|e| e.path()).max().expect("sem backup");
        let guardados = arquivos_de(&ultimo);
        println!("backup: {} arquivos em {}", guardados.len(), ultimo.display());
        assert_eq!(guardados.len(), antes.len(), "o backup tem tudo o que havia");
    }

    /// O par do Xbox de cada jogo instalado neste PC (Steam e a pasta de jogos), com a conta
    /// de verdade. Só lê a lista de títulos: `-- --ignored pares_dos_instalados --nocapture`.
    #[test]
    #[ignore = "usa a conta do Xbox (só a lista de títulos)"]
    fn pares_dos_instalados() {
        let nuvem = sessao().expect("sem nuvem");
        let mut jogos: Vec<Jogo> = crate::installed::steam_games().into_iter()
            .map(|g| Jogo { nome: g.name, alvo: g.target, steam_id: g.app_id, ..Default::default() }).collect();
        for e in std::fs::read_dir(crate::xbox_loja::pasta_de_jogos()).into_iter().flatten().flatten() {
            let pasta = e.path();
            let nome = e.file_name().to_string_lossy().to_string();
            if pasta.join("MicrosoftGame.Config").is_file() {
                let produto = ids_do_pacote(&pasta).1.unwrap_or_default();
                jogos.push(Jogo { nome, alvo: format!("{}{produto}", crate::xbox_loja::PREFIXO), pasta: Some(pasta), ..Default::default() });
            } else if pasta.join("vitrine.jogo").is_file() {
                jogos.push(Jogo { nome, alvo: pasta.join("jogo.exe").to_string_lossy().to_string(), ..Default::default() });
            }
        }
        for j in &jogos {
            let par = nuvem.titulo(j);
            println!("{:<10} {:<48} → {}", if j.alvo.starts_with("steam") { "Steam" } else if j.alvo.starts_with("xbox") { "Loja" } else { "Repack" },
                j.nome, par.as_ref().map_or("— sem par".to_string(), |t| format!("{} [{}]", t.nome, t.pfn)));
            if par.is_none() {
                // Os títulos da conta de nome parecido (a primeira palavra comprida), para ver por que não casou.
                let n = normalizar(&j.nome);
                let chave = n.split(' ').find(|p| p.len() >= 4).unwrap_or("").to_string();
                for t in nuvem.titulos.iter().filter(|t| !chave.is_empty() && normalizar(texto(t, "name")).contains(&chave)) {
                    println!("             ? {} · pfn={} scid={} devices={} titleId={} productId={}", texto(t, "name"), !texto(t, "pfn").is_empty(), !texto(t, "scid").is_empty(), t["devices"], texto(t, "titleId"), texto(t, "productId"));
                }
            }
        }
    }

    /// O que a ficha de cada jogo da Steam instalado mostra, só com o que já está neste PC
    /// (a sessão guardada e os saves do Xbox já baixados): `-- --ignored fichas_dos_instalados --nocapture`.
    #[test]
    #[ignore = "lê os saves deste PC e a sessão guardada do Xbox (sem rede)"]
    fn fichas_dos_instalados() {
        for g in crate::installed::steam_games() {
            let jogo = Jogo { nome: g.name, alvo: g.target, steam_id: g.app_id, pasta: Some(g.install_dir), ..Default::default() };
            let lev = levantar_com(&jogo, ModoXbox::Local);
            let fontes: Vec<String> = lev.fontes.iter().map(|f| format!("{} [{}]", f.rotulo, f.arquivos)).collect();
            println!("{:<34} {} {}", jogo.nome, fontes.join(" | "), if lev.aviso.is_empty() { String::new() } else { format!("· AVISO: {}", lev.aviso) });
            // Do save do Xbox, quantos arquivos têm par no PC.
            if let Some(x) = lev.fontes.iter().find(|f| f.origem == Origem::Xbox) {
                let dir = &x.raizes[0];
                let index: serde_json::Value = serde_json::from_slice(&std::fs::read(dir.join("index.json")).unwrap()).unwrap();
                let bl = blobs(&index, dir);
                let pc: Vec<PathBuf> = lev.fontes.iter().filter(|f| f.origem != Origem::Xbox).flat_map(|f| f.pc_arquivos.clone()).collect();
                let pares = casar(&bl, &pc);
                println!("    Xbox: {} blobs, {} com par no PC ({} arquivos no PC)", bl.len(), pares.len(), pc.len());
                for (i, (c, b, _)) in bl.iter().enumerate().filter(|(i, _)| !pares.iter().any(|(k, _)| k == i)).take(6) { println!("      sem par #{i}: {c} / {b}"); }
            }
        }
    }

    /// Lies of P: o contêiner traz um número na frente do nome do arquivo do PC.
    #[test]
    fn conteiner_com_numero_na_frente_e_perfil_com_o_numero_da_conta() {
        let bl: Vec<(String, String, PathBuf)> = ["2909053857Account_1", "2909053857OptionSlot", "2909053857SaveData-1_Character_1"]
            .iter().enumerate().map(|(i, c)| (c.to_string(), "Data".to_string(), PathBuf::from(format!("x{i}")))).collect();
        let pasta = PathBuf::from(r"C:\Jogo\LiesofP\Saved\SaveGames\1605541763");
        let pc = vec![pasta.join("Account_1.sav"), pasta.join("OptionSlot.sav"), pasta.join("SaveData-1_Character_1.sav"), pasta.join("SaveData-1_Character_2.sav")];
        let pares = casar(&bl, &pc);
        assert_eq!(pares, vec![(0, pc[0].clone()), (1, pc[1].clone()), (2, pc[2].clone())]);
        // Um número curto faz parte do nome ("2077Save"), e o nome só de números não vira vazio.
        let bl = vec![("2077Save".to_string(), "Data".to_string(), PathBuf::from("x")), ("1234567890".to_string(), "Data".to_string(), PathBuf::from("y"))];
        assert!(casar(&bl, &[PathBuf::from(r"C:\a\Save.sav"), PathBuf::from(r"C:\a\outro.sav")]).is_empty());

        // Baldur's Gate 3: o perfil fica na pasta com o número da conta no Xbox e em `Public` no PC.
        let bl = vec![
            ("PlayerProfiles/2535425183097761".to_string(), "profile8.lsf".to_string(), PathBuf::from("p")),
            ("Savegames/Story/Tav-1__AutoSave_0".to_string(), "AutoSave_0.lsv".to_string(), PathBuf::from("q")),
        ];
        let raiz = PathBuf::from(r"C:\Users\x\AppData\Local\Larian Studios\Baldur's Gate 3\PlayerProfiles\Public");
        let pc = vec![raiz.join("profile8.lsf"), raiz.join("Savegames").join("Story").join("Outro-2__AutoSave_0").join("AutoSave_0.lsv")];
        assert_eq!(casar(&bl, &pc), vec![(0, pc[0].clone())], "o perfil casa; o save de outro personagem continua de fora");
    }

    fn pasta_de_teste(nome: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("vitrine-saves-teste-{nome}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    /// Uma pasta por save e o mesmo nome de arquivo em todas: cada um vai para a pasta dele.
    #[test]
    fn saves_de_mesmo_nome_em_pastas_diferentes_nao_caem_no_mesmo_arquivo() {
        let base = pasta_de_teste("mesmo-nome");
        let (a, b) = (base.join("pc"), base.join("hydra"));
        for (raiz, slots) in [(&a, vec!["Slot1", "Slot2", "Slot3"]), (&b, vec!["Slot1", "Slot2"])] {
            for slot in slots {
                std::fs::create_dir_all(raiz.join(slot)).unwrap();
                std::fs::write(raiz.join(slot).join("sav.dat"), format!("{slot} de {}", raiz.display())).unwrap();
            }
            std::fs::write(raiz.join("opcoes.ini"), b"x").unwrap();
        }
        let de = nova_fonte(Origem::Pc, vec![a.clone()], "");
        let para = nova_fonte(Origem::Hydra, vec![b.clone()], "");
        let pares = pares_do_pc(&de, &para, &b);
        let destino = |rel: &str| pares.iter().find(|(f, _)| *f == a.join(rel)).map(|(_, d)| d.clone()).unwrap();
        assert_eq!(destino("Slot1\\sav.dat"), b.join("Slot1").join("sav.dat"));
        assert_eq!(destino("Slot2\\sav.dat"), b.join("Slot2").join("sav.dat"));
        assert_eq!(destino("Slot3\\sav.dat"), b.join("Slot3").join("sav.dat"), "o save que só existe na origem vira uma pasta nova");
        assert_eq!(destino("opcoes.ini"), b.join("opcoes.ini"));
        let alvos: std::collections::HashSet<&PathBuf> = pares.iter().map(|(_, d)| d).collect();
        assert_eq!(alvos.len(), pares.len(), "dois arquivos nunca vão para o mesmo destino");

        // O nome sozinho só vale quando é único dos dois lados (a pasta mudou de nome).
        let (c, d) = (base.join("um"), base.join("outro"));
        std::fs::create_dir_all(c.join("perfil-a")).unwrap();
        std::fs::create_dir_all(d.join("perfil-b")).unwrap();
        std::fs::write(c.join("perfil-a").join("jogo.sav"), b"1").unwrap();
        std::fs::write(d.join("perfil-b").join("jogo.sav"), b"2").unwrap();
        let pares = pares_do_pc(&nova_fonte(Origem::Pc, vec![c.clone()], ""), &nova_fonte(Origem::Steam, vec![d.clone()], ""), &d);
        assert_eq!(pares, vec![(c.join("perfil-a").join("jogo.sav"), d.join("perfil-b").join("jogo.sav"))]);
        let _ = std::fs::remove_dir_all(&base);
    }

    fn escrever(p: &Path, texto: &str, idade_s: u64) {
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, texto).unwrap();
        std::fs::File::options().write(true).open(p).unwrap().set_modified(SystemTime::now() - Duration::from_secs(idade_s)).unwrap();
    }

    /// Um save do Xbox já baixado: (contêiner, blob, conteúdo).
    fn copia_do_xbox(dir: &Path, scid: &str, blobs: &[(&str, &str, &str)]) -> Fonte {
        let mut conts: Vec<serde_json::Value> = Vec::new();
        for (c, b, texto) in blobs {
            escrever(&dir.join(c).join(b), texto, 0);
            let blob = serde_json::json!({"name": b, "file": b, "size": texto.len()});
            match conts.iter_mut().find(|x| x["name"] == *c) {
                Some(x) => x["blobs"].as_array_mut().unwrap().push(blob),
                None => conts.push(serde_json::json!({"name": c, "folder": c, "clientFileTime": "2026-12-01T10:00:00.0000000Z", "blobs": [blob]})),
            }
        }
        let index = serde_json::json!({"scid": scid, "containers": conts});
        std::fs::write(dir.join("index.json"), index.to_string()).unwrap();
        Fonte { origem: Origem::Xbox, rotulo: "Xbox".into(), quando: quando_xbox(&index), arquivos: blobs.len(), raizes: vec![dir.to_path_buf()],
            pc_arquivos: Vec::new(), pasta_nova: None, marca: marca_xbox(&index) }
    }

    fn lev_de(alvo: &str, destino: Origem, mut fontes: Vec<Fonte>) -> Levantamento {
        fontes.sort_by(|a, b| b.quando.cmp(&a.quando));
        Levantamento { jogo: Jogo { nome: format!("Teste {alvo}"), alvo: alvo.into(), ..Default::default() },
            destino_fonte: fontes.iter().find(|f| f.origem == destino).cloned(), destino: Some(destino), fontes, conta: "a".into(), ..Default::default() }
    }

    /// Um começo de jogo no PC não passa por cima do save de outra origem que ninguém ligou.
    #[test]
    fn so_troca_sozinho_o_save_que_ja_foi_ligado() {
        let base = pasta_de_teste("ligados");
        let registro = base.join("ligados.json");
        let (pc, hydra) = (base.join("pc"), base.join("hydra"));
        escrever(&pc.join("save.dat"), "comeco", 10);
        escrever(&hydra.join("save.dat"), "cem horas", 9999);
        let ler = || lev_de("jogo-a", Origem::Pc, vec![nova_fonte(Origem::Pc, vec![pc.clone()], ""), nova_fonte(Origem::Hydra, vec![hydra.clone()], "")]);
        let hydra_tem = || std::fs::read_to_string(hydra.join("save.dat")).unwrap();

        // Nunca ligados: fica tudo como está, e a mensagem diz por quê.
        let m = sincronizar_com(&ler(), &Vec::new(), None, &registro).unwrap();
        assert!(m.contains("mantido"), "{m}");
        assert_eq!(hydra_tem(), "cem horas");

        // A pessoa marcou o do PC com os dois na tela: agora troca, e ficam ligados.
        let vistos = ler().vistos();
        assert!(sincronizar_com(&ler(), &vistos, None, &registro).unwrap().contains("1 arquivos"));
        assert_eq!(hydra_tem(), "comeco");

        // Dali em diante, sozinho: jogou no PC, o outro acompanha.
        escrever(&pc.join("save.dat"), "mais longe", 0);
        std::fs::File::options().write(true).open(pc.join("save.dat")).unwrap().set_modified(SystemTime::now() + Duration::from_secs(60)).unwrap();
        sincronizar_com(&ler(), &Vec::new(), None, &registro).unwrap();
        assert_eq!(hydra_tem(), "mais longe");

        // O outro mudou por fora: deixa de ser o que foi ligado. Nem a escolha de antes vale.
        escrever(&hydra.join("save.dat"), "jogado em outro lugar", 0);
        escrever(&pc.join("save.dat"), "seguiu no pc", 0);
        std::fs::File::options().write(true).open(pc.join("save.dat")).unwrap().set_modified(SystemTime::now() + Duration::from_secs(60)).unwrap();
        assert!(sincronizar_com(&ler(), &vistos, None, &registro).unwrap().contains("mantido"));
        assert_eq!(hydra_tem(), "jogado em outro lugar");
        let _ = std::fs::remove_dir_all(&base);
        let _ = std::fs::remove_dir_all(raiz_vitrine().join("saves-backup").join("Teste jogo-a"));
    }

    /// Qual save vem marcado: o mais novo só quando o que ele substitui já foi ligado.
    #[test]
    fn a_sugestao_nao_troca_save_que_ninguem_ligou() {
        let base = pasta_de_teste("sugestao");
        let registro = base.join("ligados.json");
        let pc = base.join("pc");
        escrever(&pc.join("slot_0.sav"), "do pc", 90 * 24 * 3600);
        let xbox = copia_do_xbox(&base.join("xbox"), "s", &[("Saves", "slot_0", "do console")]);
        let novo = || lev_de("jogo-b", Origem::Pc, vec![nova_fonte(Origem::Pc, vec![pc.clone()], ""), xbox.clone()]);
        let mut l = novo();
        assert_eq!(l.fontes[0].origem, Origem::Xbox, "o do console é o mais recente");
        sugerir(&mut l, &Ligados::ler(&registro));
        assert_eq!((l.fontes[l.sugerida()].origem, l.conflito), (Origem::Pc, true));
        // Ligados: o mais recente vem marcado, sem perguntar.
        ligar(&registro, "jogo-b", &[(chave_ligado(Origem::Pc, "a"), novo().fontes[1].marca.clone())]);
        let mut l = novo();
        sugerir(&mut l, &Ligados::ler(&registro));
        assert_eq!((l.fontes[l.sugerida()].origem, l.conflito), (Origem::Xbox, false));
        // O mesmo save dos dois lados liga sozinho, e não há o que trazer antes de abrir.
        escrever(&pc.join("slot_0.sav"), "do console", 90 * 24 * 3600);
        let mut l = novo();
        ligar_iguais(&l, &registro);
        let lig = Ligados::ler(&registro);
        assert!(lig.ligada("jogo-b", "Xbox a", &xbox.marca) && !lig.ligada("jogo-b", "Xbox b", &xbox.marca), "a ligação é da conta");
        sugerir(&mut l, &lig);
        assert_eq!((l.fontes[l.sugerida()].origem, l.conflito), (Origem::Pc, false));
        // A origem marcada que saiu da lista é erro, e não o save de quem ocupou o lugar.
        assert!(indice_da_escolha(&l, 0, Some(Origem::Hydra)).is_err());
        assert_eq!(indice_da_escolha(&l, 0, Some(Origem::Pc)), Ok(1));
        let _ = std::fs::remove_dir_all(&base);
    }

    /// Um arquivo preso não deixa o save pela metade; o backup aceita a raiz que é um arquivo.
    #[test]
    fn troca_tudo_ou_nada_e_backup_de_raiz_que_e_arquivo() {
        use std::os::windows::fs::OpenOptionsExt;
        let base = pasta_de_teste("gravar");
        for n in ["a", "b"] { escrever(&base.join("novo").join(n), "novo", 9999); escrever(&base.join("velho").join(n), "velho", 9999); }
        let pares: Vec<_> = ["a", "b"].iter().map(|n| (base.join("novo").join(n), base.join("velho").join(n))).collect();
        let preso = std::fs::OpenOptions::new().read(true).share_mode(1).open(&pares[1].1).unwrap();
        assert!(gravar(&pares).unwrap_err().contains("em uso"));
        assert_eq!(std::fs::read_to_string(&pares[0].1).unwrap(), "velho", "o primeiro também não muda");
        assert_eq!(std::fs::read_dir(base.join("velho")).unwrap().count(), 2, "sem sobras");
        drop(preso);
        assert_eq!(gravar(&pares), Ok(2));
        assert_eq!(std::fs::read_to_string(&pares[1].1).unwrap(), "novo");
        assert!(std::fs::metadata(&pares[1].1).unwrap().modified().unwrap().elapsed().unwrap_or_default() < Duration::from_secs(60), "data de agora");

        // O Ludusavi dá a pasta e os arquivos dela: um arquivo é um só, e o backup sai inteiro.
        let (x, y) = (base.join("um").join("jogo.sav"), base.join("dois").join("jogo.sav"));
        escrever(&x, "um", 0);
        escrever(&y, "dois", 0);
        let f = nova_fonte(Origem::Pc, vec![x.clone(), y.clone(), base.join("um"), PathBuf::from(x.to_string_lossy().to_uppercase())], "");
        assert_eq!(f.arquivos, 2);
        copiar_para_backup(&f.pc_arquivos, &f.raizes, &base.join("bk")).unwrap();
        let mut guardados: Vec<String> = arquivos_de(&base.join("bk")).iter().map(|p| std::fs::read_to_string(p).unwrap()).collect();
        guardados.sort();
        assert_eq!(guardados, ["dois", "um"]);
        let _ = std::fs::remove_dir_all(&base);
    }

    /// Dois títulos de mesmo nome (Code Vein de PC e de console): uma pasta para cada.
    #[test]
    fn titulos_de_mesmo_nome_nao_dividem_a_copia() {
        let raiz = pasta_de_teste("mesmo-titulo");
        let (a, b) = ("00000000-0000-0000-0000-0000736f444d", "00000000-0000-0000-0000-0000aabbccdd");
        assert_eq!(pasta_da_copia(&raiz, "CODE VEIN", a), raiz.join("CODE VEIN"));
        copia_do_xbox(&raiz.join("CODE VEIN"), a, &[("c", "Data", "x")]);
        assert_eq!(pasta_da_copia(&raiz, "CODE VEIN", a), raiz.join("CODE VEIN"));
        assert_eq!(pasta_da_copia(&raiz, "CODE VEIN", b), raiz.join("CODE VEIN [aabbccdd]"));
        // A cópia com um arquivo faltando não é cópia.
        assert!(copia_inteira(&raiz.join("CODE VEIN")));
        std::fs::remove_file(raiz.join("CODE VEIN").join("c").join("Data")).unwrap();
        assert!(!copia_inteira(&raiz.join("CODE VEIN")));
        let _ = std::fs::remove_dir_all(&raiz);
    }

    #[test]
    fn arquivo_de_mesmo_nome_em_varios_conteineres_so_casa_na_pasta_dele() {
        let b = |c: &str, n: &str| (c.to_string(), n.to_string(), PathBuf::from("x"));
        let bl = vec![b("Save-AutoSave-3", "metadata.9.json"), b("Save-ManualSave-0", "metadata.9.json")];
        let pasta = PathBuf::from(r"C:\Saved Games\Cyberpunk 2077");
        let pc = vec![pasta.join("ManualSave-0").join("metadata.9.json")];
        assert_eq!(casar(&bl, &pc), vec![(1, pc[0].clone())], "não o do primeiro contêiner da lista");
        assert!(casar(&bl, &[pasta.join("metadata.9.json")]).is_empty(), "sem pasta, ninguém sabe de quem é");
    }

    #[test]
    fn numero_no_nome_nao_e_plataforma() {
        assert_eq!(sobra_do_nome("FINAL FANTASY", "FINAL FANTASY X"), None);
        assert_eq!(sobra_do_nome("Mega Man", "Mega Man 11"), None);
        assert_eq!(sobra_do_nome("50 Years", "50 Years (for Windows 10)"), Some(1));
        assert_eq!(sobra_do_nome("FIFA 21", "FIFA 21 Xbox One"), Some(1));
        assert!(erro_de_conta("Xbox social unavailable (account-changed).") && !erro_de_conta("cloud list status 403 | cloud-save-http"));
        assert_eq!(data_curta(SystemTime::now()), "hoje");
        assert_eq!(data_curta(SystemTime::now() - Duration::from_secs(24 * 3600)), "ontem");
    }

    /// O save mais novo de outra origem não é trocado pelo da versão jogada, mais velho.
    #[test]
    fn o_mais_novo_fica_e_o_igual_nao_e_copiado_de_novo() {
        let (cedo, tarde) = (UNIX_EPOCH + Duration::from_secs(1_000), UNIX_EPOCH + Duration::from_secs(2_000));
        assert!(mais_novo(Some(tarde), Some(cedo)));
        assert!(!mais_novo(Some(cedo), Some(tarde)));
        assert!(!mais_novo(Some(cedo), Some(cedo)));
        // Sem data de um dos lados não dá para dizer: a sincronização segue como antes.
        assert!(!mais_novo(None, Some(cedo)) && !mais_novo(Some(tarde), None));

        let base = pasta_de_teste("iguais");
        std::fs::write(base.join("a"), b"mesmo conteudo").unwrap();
        std::fs::write(base.join("b"), b"mesmo conteudo").unwrap();
        std::fs::write(base.join("c"), b"outro conteudo").unwrap();
        assert!(iguais(&base.join("a"), &base.join("b")));
        assert!(!iguais(&base.join("a"), &base.join("c")), "mesmo tamanho, bytes diferentes");
        assert!(!iguais(&base.join("a"), &base.join("nao-existe")));

        // A cópia baixada de outra conta não vale; a de antes da marca, sim.
        assert!(copia_da_conta(&base, "conta-a"));
        carimbar_conta(&base, "Conta-A");
        assert!(copia_da_conta(&base, "conta-a") && !copia_da_conta(&base, "conta-b"));
        let _ = std::fs::remove_dir_all(&base);
    }
}

#[cfg(test)]
mod medida_gta6 {
    /// Quanto custa procurar o appid na pasta do GTA VI desta máquina.
    #[test]
    #[ignore]
    fn appid_na_pasta_do_gta6() {
        let (pasta, _) = crate::conquistas_gta6::do_launcher().expect("sem o VODKA");
        let t = std::time::Instant::now();
        let id = super::appid_da_pasta(&pasta);
        println!("appid {id:?} em {:.0} ms", t.elapsed().as_secs_f64() * 1000.0);
    }
}
