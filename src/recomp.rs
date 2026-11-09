//! RECOMP: os ports por recompilação estática do recomp-launcher
//! (github.com/sp00nznet/recomp-launcher), dentro da Vitrine.
//!
//! A MESMA LÓGICA DO ORIGINAL: o catálogo (`catalog.json`) lista os jogos; cada jogo
//! publica na release mais nova um `launcher/launcher.json` que diz o que a build
//! precisa (os arquivos do jogo), o script de setup e o padrão dos atalhos de jogar. A
//! Vitrine baixa o código do port (o zip da tag) e as fontes extras, roda o setup do
//! próprio repositório com a pasta da cópia da pessoa e acompanha as linhas
//! `[n/N] etapa`. Nada do jogo é baixado: o port é montado a partir da cópia que a
//! pessoa já tem.
//!
//! O QUE A VITRINE FAZ A MAIS: acha a cópia sozinha também na própria biblioteca (o
//! jogo instalado por qualquer loja ou repack, as ROMs dos Clássicos) e em Downloads,
//! Área de Trabalho, Documentos e na pasta de jogos; o catálogo vem do GitHub e fica
//! guardado (abre na hora, sem internet); e o port pronto entra na biblioteca como
//! qualquer jogo, com capa, tempo de jogo e a Home.
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use tokio::sync::mpsc;

mod ocarina;

pub(crate) fn e_ocarina(alvo: &str) -> bool { ocarina::e_alvo(alvo) }

pub(crate) fn abrir_ocarina(alvo: &str) -> Result<windows::Win32::Foundation::HANDLE, String> { ocarina::abrir(alvo) }

const CATALOGO_URL: &str = "https://raw.githubusercontent.com/sp00nznet/recomp-launcher/main/catalog.json";
const CATALOGO_EMBUTIDO: &str = include_str!("../assets/recomp/catalog.json");
/// Ports de fora do recomp-launcher: pacotes prontos e o instalador do Ocarina Recomp.
const EXTRAS_EMBUTIDOS: &str = include_str!("../assets/recomp/extras.json");
/// O catálogo guardado vale por seis horas: a API do GitHub dá 60 consultas por hora sem conta.
const VALIDADE: u64 = 6 * 3600;

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Entrada {
    pub repo: String,
    pub title: String,
    pub platform: String,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Busca {
    pub name: String,
    /// Todos têm de existir; cada um aceita alternativas `a|b` e curingas (`*.iso`).
    pub files: Vec<String>,
    /// A pasta em `steamapps/common`.
    pub steam: String,
    /// `HKLM\...\Valor` com a pasta do jogo.
    pub registry: Vec<String>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct FonteExtra {
    pub repo: String,
    #[serde(rename = "ref")]
    pub referencia: String,
    pub dir: String,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Escolha {
    pub id: String,
    pub label: String,
    pub note: String,
}

/// O `launcher/launcher.json` de um port.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Manifesto {
    pub title: String,
    pub repo: String,
    pub accent: String,
    pub note: HashMap<String, String>,
    pub game: Busca,
    pub sources: Vec<FonteExtra>,
    pub setup: HashMap<String, Vec<String>>,
    pub play: String,
    pub choices: Vec<Escolha>,
    /// Pacote de Windows da release (pronto ou com instalador portátil).
    pub pronto: Option<Pronto>,
}

/// Como um port pronto se instala: o pacote da release e o que fazer com a cópia.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Pronto {
    /// Pedaço do nome do pacote de Windows na release (`Win64.zip`). Vazio: ainda não há.
    pub asset: String,
    /// O executável de jogar (aceita curinga).
    pub exe: String,
    /// O port lê a ROM da própria pasta: a Vitrine copia a cópia da pessoa para lá.
    pub copiar_rom: bool,
    /// Cria `portable.txt` (saves e ajustes ficam na pasta do port).
    pub portatil: bool,
    /// "Estável", "Experimental"...
    pub situacao: String,
    /// As palavras do nome do jogo para achar a ROM (o título tem o nome do projeto).
    pub palavras: String,
}

/// Uma entrada de `extras.json`.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
struct Extra {
    repo: String,
    tag: String,
    title: String,
    platform: String,
    asset: String,
    exe: String,
    files: Vec<String>,
    precisa: String,
    palavras: String,
    copiar_rom: bool,
    portatil: bool,
    situacao: String,
    nota: String,
}

fn extras() -> Vec<Item> {
    serde_json::from_str::<Vec<Extra>>(EXTRAS_EMBUTIDOS).unwrap_or_default().into_iter().map(|e| Item {
        entrada: Entrada { repo: e.repo.clone(), title: e.title.clone(), platform: e.platform.clone() },
        tag: e.tag,
        manifesto: Some(Manifesto {
            title: e.title,
            repo: e.repo,
            note: HashMap::from([("windows".to_string(), e.nota)]),
            game: Busca { name: e.precisa, files: e.files, ..Default::default() },
            play: e.exe.clone(),
            pronto: Some(Pronto { asset: e.asset, exe: e.exe, copiar_rom: e.copiar_rom, portatil: e.portatil, situacao: e.situacao, palavras: e.palavras }),
            ..Default::default()
        }),
        sem_pacote: false,
    }).collect()
}

/// Junta os extras ao catálogo: os que faltam entram; os que já estão ganham o manifesto
/// embutido (que é a fonte deles), mantendo a tag que veio do GitHub.
fn juntar_extras(itens: &mut Vec<Item>) {
    for x in extras() {
        match itens.iter_mut().find(|i| i.entrada.repo == x.entrada.repo) {
            Some(i) => {
                if i.tag.is_empty() { i.tag = x.tag; }
                i.entrada = x.entrada;
                i.manifesto = x.manifesto;
            }
            None => itens.push(x),
        }
    }
}

impl Manifesto {
    fn ocarina(&self) -> bool {
        self.repo == ocarina::REPO
    }

    fn nota(&self) -> String {
        self.note.get("windows").or_else(|| self.note.get("default")).cloned().unwrap_or_default()
    }
    fn comando(&self) -> Option<&Vec<String>> {
        self.setup.get("windows").or_else(|| self.setup.get("default").filter(|c| c.first().is_some_and(|p| p.eq_ignore_ascii_case("powershell"))))
    }
    /// Só "este computador": as outras opções (Android, Linux arm64) não são para cá.
    /// Dá para instalar no Windows: tem setup, ou é pronto, o projeto publica pacote de
    /// Windows e o GitHub não confirmou que falta.
    fn instalavel(&self, sem_pacote: bool) -> bool {
        self.comando().is_some() || self.pronto.as_ref().is_some_and(|p| !p.asset.is_empty() && !sem_pacote)
    }
    /// A build precisa da cópia antes: as que compilam, e os prontos que leem a ROM da pasta.
    fn precisa_copia(&self) -> bool {
        self.ocarina() || self.pronto.as_ref().is_none_or(|p| p.copiar_rom)
    }
    /// As palavras para achar a cópia pelo nome.
    fn nome_busca<'a>(&'a self, titulo: &'a str) -> &'a str {
        self.pronto.as_ref().map(|p| p.palavras.as_str()).filter(|p| !p.is_empty()).unwrap_or(titulo)
    }
    fn escolhas(&self) -> String {
        self.choices.iter().find(|c| c.id == "pc").or(self.choices.first()).map(|c| c.id.clone()).unwrap_or_default()
    }
}

/// Um jogo do catálogo, como fica guardado: a entrada, a release mais nova e o manifesto dela.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
struct Item {
    entrada: Entrada,
    tag: String,
    manifesto: Option<Manifesto>,
    /// Port pronto cujo projeto o GitHub CONFIRMOU não ter pacote de Windows. Sem
    /// resposta (limite de consultas) não conta: o port segue instalável e a instalação
    /// confere a release na hora.
    sem_pacote: bool,
}

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct Guardado {
    quando: u64,
    itens: Vec<Item>,
}

/// O que fica guardado de cada port instalado.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
struct Estado {
    /// A pasta (ou o arquivo) da cópia escolhida pela pessoa.
    jogo: String,
    /// A tag construída; vazia: não construído.
    construido: String,
    /// Os atalhos de jogar achados no fim da build.
    jogar: Vec<String>,
}

/// Uma linha da aba.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Linha {
    pub repo: String,
    pub titulo: String,
    pub plataforma: String,
    /// "#rrggbb" do port.
    pub cor: String,
    pub nota: String,
    /// O que a build precisa: "Star Wars Episode I: Racer ROM".
    pub precisa: String,
    /// A release mais nova.
    pub tag: String,
    /// Onde a cópia está, e como foi achada ("Steam", "Biblioteca", "Downloads", "Você escolheu").
    pub copia: String,
    pub origem: String,
    /// A tag construída; vazia: não instalado.
    pub construido: String,
    /// Os atalhos de jogar: (nome, caminho).
    pub jogar: Vec<(String, String)>,
    pub construindo: bool,
    pub passo: (u32, u32),
    pub etapa: String,
    pub erro: String,
    /// O manifesto ainda não chegou (sem internet e sem nada guardado).
    pub sem_manifesto: bool,
    /// Este port não tem instalação para Windows.
    pub sem_windows: bool,
    /// A situação do projeto ("Estável", "Experimental"), nos ports prontos.
    pub situacao_port: String,
    /// Instalar exige a cópia achada antes (nos outros, o jogo pede a cópia no menu dele).
    pub precisa_copia: bool,
    /// O pacote inclui o instalador oficial e as ferramentas para compilar o Ocarina.
    pub instalador_ocarina: bool,
}

impl Linha {
    pub fn instalado(&self) -> bool {
        !self.construido.is_empty() && !self.jogar.is_empty()
    }
    pub fn atualizar(&self) -> bool {
        self.instalado() && !self.tag.is_empty() && self.tag != self.construido
    }
}

#[derive(Clone, Debug, Default)]
pub struct Retrato {
    pub carregando: bool,
    pub aviso: String,
    pub raiz: String,
    pub jogos: Vec<Linha>,
}

pub enum Comando {
    /// Lê o catálogo (o guardado já, o do GitHub se venceu) e procura as cópias.
    /// `candidatos`: (nome, caminho) do que a biblioteca da Vitrine tem; `raiz`: a pasta dos ports.
    Carregar { candidatos: Vec<(String, PathBuf)>, raiz: PathBuf, atualizar: bool },
    /// A pessoa digitou onde está a cópia.
    Caminho(String, String),
    Construir(String),
    Cancelar(String),
}

struct Partilha {
    versao: AtomicU64,
    retrato: Mutex<Retrato>,
}

pub struct Servico {
    tx: mpsc::UnboundedSender<Comando>,
    partilha: Arc<Partilha>,
}

impl Servico {
    pub fn iniciar() -> Self {
        let (tx, rx) = mpsc::unbounded_channel();
        let partilha = Arc::new(Partilha { versao: AtomicU64::new(0), retrato: Mutex::new(Retrato::default()) });
        let p = partilha.clone();
        let _ = std::thread::Builder::new().name("vitrine-recomp".into()).spawn(move || {
            let Ok(rt) = tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().build() else { return };
            rt.block_on(laco(rx, p));
        });
        Self { tx, partilha }
    }
    pub fn enviar(&self, c: Comando) {
        let _ = self.tx.send(c);
    }
    /// O retrato, só quando mudou desde `visto`.
    pub fn poll(&self, visto: &mut u64) -> Option<Retrato> {
        let v = self.partilha.versao.load(Ordering::Acquire);
        if v == *visto {
            return None;
        }
        *visto = v;
        Some(self.partilha.retrato.lock().unwrap_or_else(|e| e.into_inner()).clone())
    }
}

/* ------------------------------------------------------------------ pastas */

fn pasta() -> PathBuf {
    std::env::var_os("LOCALAPPDATA").map(PathBuf::from).unwrap_or_else(std::env::temp_dir).join("Vitrine").join("recomp")
}

fn arquivo_estado(repo: &str) -> PathBuf {
    pasta().join("estado").join(format!("{}.json", nome_repo(repo)))
}

fn nome_repo(repo: &str) -> &str {
    repo.rsplit('/').next().unwrap_or(repo)
}

fn ler_estado(repo: &str) -> Estado {
    std::fs::read(arquivo_estado(repo)).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
}

fn gravar_estado(repo: &str, e: &Estado) {
    let p = arquivo_estado(repo);
    if let Some(d) = p.parent() {
        let _ = std::fs::create_dir_all(d);
    }
    if let Ok(j) = serde_json::to_vec_pretty(e) {
        let _ = std::fs::write(p, j);
    }
}

fn agora() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

/* --------------------------------------------------------- achar a cópia */

/// Curinga simples, sem diferenciar maiúsculas: `*` e `?`.
pub fn casa(padrao: &str, nome: &str) -> bool {
    fn ir(p: &[char], n: &[char]) -> bool {
        match (p.first(), n.first()) {
            (None, None) => true,
            (Some('*'), _) => ir(&p[1..], n) || (!n.is_empty() && ir(p, &n[1..])),
            (Some('?'), Some(_)) => ir(&p[1..], &n[1..]),
            (Some(a), Some(b)) => a.eq_ignore_ascii_case(b) && ir(&p[1..], &n[1..]),
            _ => false,
        }
    }
    let p: Vec<char> = padrao.chars().collect();
    let n: Vec<char> = nome.chars().collect();
    ir(&p, &n)
}

fn tem_curinga(s: &str) -> bool {
    s.contains(['*', '?'])
}

/// Uma alternativa existe nesta pasta? Caminho com barras é relativo à pasta.
fn existe(dir: &Path, alt: &str) -> bool {
    let alt = alt.replace('\\', "/");
    let (sub, arq) = match alt.rsplit_once('/') {
        Some((s, a)) => (dir.join(s), a.to_string()),
        None => (dir.to_path_buf(), alt.clone()),
    };
    if !tem_curinga(&arq) {
        return sub.join(&arq).exists();
    }
    std::fs::read_dir(&sub).map(|it| it.flatten().any(|e| casa(&arq, &e.file_name().to_string_lossy()))).unwrap_or(false)
}

/// A pasta tem tudo o que a build pede?
pub fn confere(dir: &Path, files: &[String]) -> bool {
    !files.is_empty() && dir.is_dir() && files.iter().all(|item| item.split('|').any(|alt| existe(dir, alt.trim())))
}

/// Palavras que contam para dizer que um arquivo é deste jogo.
fn palavras(titulo: &str) -> Vec<String> {
    const COMUNS: [&str; 8] = ["the", "and", "edition", "deluxe", "episode", "star", "wars", "recomp"];
    titulo
        .split(|c: char| !c.is_alphanumeric())
        .map(str::to_lowercase)
        .filter(|p| p.chars().count() >= 4 && !COMUNS.contains(&p.as_str()))
        .collect()
}

/// O nome do arquivo parece ser deste jogo (para ROMs e ISOs soltas, de nome livre).
pub fn parece(arquivo: &str, titulo: &str) -> bool {
    let a = arquivo.to_lowercase();
    let ps = palavras(titulo);
    !ps.is_empty() && ps.iter().filter(|p| a.contains(p.as_str())).count() * 2 >= ps.len().max(1)
}

/// Os arquivos soltos que a build aceita (curingas: `*.z64`, `*.iso`...).
fn curingas(files: &[String]) -> Vec<String> {
    files.iter().flat_map(|i| i.split('|')).map(str::trim).filter(|a| tem_curinga(a) && !a.contains('/')).map(str::to_string).collect()
}

fn pastas_comuns(extra: &[PathBuf]) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = extra.to_vec();
    if let Some(u) = std::env::var_os("USERPROFILE").map(PathBuf::from) {
        for d in ["Downloads", "Desktop", "Documents", "OneDrive\\Desktop", "OneDrive\\Documentos", "Documents\\ROMs", "ROMs"] {
            v.push(u.join(d));
        }
    }
    v
}

/// Pastas até `fundo` níveis abaixo, com um teto para não varrer o disco inteiro.
fn subpastas(raiz: &Path, fundo: u8, teto: usize) -> Vec<PathBuf> {
    let mut out = vec![raiz.to_path_buf()];
    let mut fila = vec![(raiz.to_path_buf(), 0u8)];
    while let Some((d, n)) = fila.pop() {
        if n >= fundo || out.len() >= teto {
            continue;
        }
        let Ok(it) = std::fs::read_dir(&d) else { continue };
        for e in it.flatten() {
            if e.file_type().is_ok_and(|t| t.is_dir()) {
                out.push(e.path());
                fila.push((e.path(), n + 1));
            }
        }
    }
    out
}

fn registro(chave: &str) -> Option<PathBuf> {
    use windows::core::HSTRING;
    use windows::Win32::System::Registry::*;
    let resto = chave.strip_prefix("HKLM\\").or_else(|| chave.strip_prefix("HKEY_LOCAL_MACHINE\\"))?;
    let (sub, valor) = resto.rsplit_once('\\')?;
    let mut buf = vec![0u16; 1024];
    let mut bytes = (buf.len() * 2) as u32;
    unsafe {
        RegGetValueW(HKEY_LOCAL_MACHINE, &HSTRING::from(sub), &HSTRING::from(valor), RRF_RT_REG_SZ, None, Some(buf.as_mut_ptr().cast()), Some(&mut bytes)).ok().ok()?;
    }
    let fim = buf.iter().position(|c| *c == 0).unwrap_or(buf.len());
    let p = PathBuf::from(String::from_utf16_lossy(&buf[..fim]));
    Some(if p.is_file() { p.parent()?.to_path_buf() } else { p })
}

/// Onde está a cópia: (pasta, de onde veio).
fn achar(m: &Manifesto, titulo: &str, candidatos: &[(String, PathBuf)], steam: &[PathBuf], comuns: &[PathBuf]) -> Option<(PathBuf, String)> {
    let files = &m.game.files;
    // Steam: a pasta do jogo em qualquer biblioteca.
    if !m.game.steam.is_empty() {
        for raiz in steam {
            let d = raiz.join(&m.game.steam);
            if confere(&d, files) {
                return Some((d, "Steam".into()));
            }
        }
    }
    for chave in &m.game.registry {
        if let Some(d) = registro(chave).filter(|d| confere(d, files)) {
            return Some((d, "Instalação do Windows".into()));
        }
    }
    // A biblioteca da Vitrine: jogos instalados (a pasta e as de cima) e ROMs dos Clássicos.
    for (nome, caminho) in candidatos {
        let dir = if caminho.is_file() { caminho.parent().map(Path::to_path_buf) } else { Some(caminho.clone()) };
        let Some(dir) = dir else { continue };
        let mesmo = parece(nome, titulo) || parece(&caminho.to_string_lossy(), titulo);
        if !mesmo {
            continue;
        }
        for d in std::iter::successors(Some(dir.as_path()), |d| d.parent()).take(3) {
            if confere(d, files) {
                return Some((d.to_path_buf(), "Biblioteca do Tungsten".into()));
            }
        }
        for d in subpastas(&dir, 2, 60) {
            if confere(&d, files) {
                return Some((d, "Biblioteca do Tungsten".into()));
            }
        }
    }
    // ROMs e ISOs soltas em Downloads, Área de Trabalho, Documentos e na pasta de jogos:
    // só com o nome parecido com o do jogo, para não pegar a ROM de outro.
    let soltos = curingas(files);
    if !soltos.is_empty() {
        for raiz in comuns {
            for d in subpastas(raiz, 2, 200) {
                let Ok(it) = std::fs::read_dir(&d) else { continue };
                let achou = it.flatten().any(|e| {
                    let n = e.file_name().to_string_lossy().to_string();
                    soltos.iter().any(|p| casa(p, &n)) && parece(&n, titulo)
                });
                if achou && confere(&d, files) {
                    let origem = raiz.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
                    return Some((d, origem));
                }
            }
        }
    }
    None
}

/* ------------------------------------------------------------- rede */

fn http() -> reqwest::Client {
    reqwest::Client::builder()
        .user_agent(concat!("Vitrine/", env!("CARGO_PKG_VERSION")))
        .timeout(std::time::Duration::from_secs(60))
        .build()
        .unwrap_or_default()
}

async fn texto(c: &reqwest::Client, url: &str) -> Option<String> {
    let r = c.get(url).send().await.ok()?.error_for_status().ok()?;
    r.text().await.ok()
}

/// A release mais nova que tem `launcher/launcher.json`, e o manifesto dela.
async fn release(c: &reqwest::Client, repo: &str) -> Option<(String, Manifesto)> {
    let lista = texto(c, &format!("https://api.github.com/repos/{repo}/releases?per_page=5")).await?;
    let lista: Vec<serde_json::Value> = serde_json::from_str(&lista).ok()?;
    for r in lista.iter().filter(|r| !r["draft"].as_bool().unwrap_or(false)) {
        let Some(tag) = r["tag_name"].as_str() else { continue };
        if let Some(j) = texto(c, &format!("https://raw.githubusercontent.com/{repo}/{tag}/launcher/launcher.json")).await {
            if let Ok(m) = serde_json::from_str::<Manifesto>(&j) {
                return Some((tag.to_string(), m));
            }
        }
    }
    None
}

/// A release mais nova (pré-release vale) com um pacote cujo nome contém `asset`:
/// (tag, endereço, bytes).
/// `Err`: o GitHub não respondeu (limite de consultas, sem rede). `Ok(None)`: respondeu
/// e não há pacote de Windows.
async fn release_pronta(c: &reqwest::Client, repo: &str, asset: &str) -> Result<Option<(String, String, u64)>, ()> {
    if asset.is_empty() {
        return Ok(None);
    }
    let lista = texto(c, &format!("https://api.github.com/repos/{repo}/releases?per_page=5")).await.ok_or(())?;
    let lista: Vec<serde_json::Value> = serde_json::from_str(&lista).map_err(|_| ())?;
    for r in lista.iter().filter(|r| !r["draft"].as_bool().unwrap_or(false)) {
        let Some(tag) = r["tag_name"].as_str() else { continue };
        let achado = r["assets"].as_array().into_iter().flatten().find(|a| {
            let n = a["name"].as_str().unwrap_or("");
            n.contains(asset) && n.to_ascii_lowercase().ends_with(".zip")
        });
        if let Some(a) = achado {
            let Some(url) = a["browser_download_url"].as_str() else { continue };
            return Ok(Some((tag.to_string(), url.to_string(), a["size"].as_u64().unwrap_or(0))));
        }
    }
    Ok(None)
}

/// A ROM (ou o disco) dentro da cópia: o próprio arquivo, ou o da pasta que casa com o jogo.
fn arquivo_da_copia(copia: &Path, files: &[String], nome: &str) -> Option<PathBuf> {
    if copia.is_file() {
        return Some(copia.to_path_buf());
    }
    let soltos = curingas(files);
    let mut achados: Vec<PathBuf> = std::fs::read_dir(copia).ok()?.flatten().map(|e| e.path())
        .filter(|p| p.is_file() && p.file_name().is_some_and(|n| soltos.iter().any(|s| casa(s, &n.to_string_lossy()))))
        .collect();
    achados.sort();
    achados.iter().find(|p| parece(&p.to_string_lossy(), nome)).or(achados.first()).cloned()
}

/// Instala um port pronto: baixa o pacote de Windows da release, abre na pasta do port e
/// prepara a cópia. Devolve a tag instalada.
async fn instalar_pronto(repo: &str, m: &Manifesto, copia: &str, raiz: &Path, ev: &mpsc::UnboundedSender<Ev>) -> Result<String, String> {
    let p = m.pronto.clone().unwrap_or_default();
    let dir = raiz.join(nome_repo(repo));
    let copia_ocarina = if m.ocarina() { ocarina::preparar(&dir, copia)? } else { None };
    let total = if m.ocarina() { 9 } else { 4 };
    let c = http();
    let (tag, url, bytes) = match release_pronta(&c, repo, &p.asset).await {
        Ok(Some(r)) => r,
        Ok(None) => return Err("O projeto ainda não tem uma versão pronta para Windows.".into()),
        Err(()) => return Err("O GitHub não respondeu agora (limite de consultas por hora); tente de novo em alguns minutos.".into()),
    };
    let _ = ev.send(Ev::Passo(repo.into(), 1, total, format!("Baixando o pacote {tag} ({} MB)", bytes.max(1) / 1_048_576)));
    // O pacote pode passar de 100 MB: sem o limite de 60 s das consultas.
    let grande = reqwest::Client::builder().user_agent(concat!("Vitrine/", env!("CARGO_PKG_VERSION"))).build().unwrap_or_default();
    let dados = grande.get(&url).send().await.and_then(|r| r.error_for_status()).map_err(|e| format!("não baixou o pacote: {e}"))?
        .bytes().await.map_err(|e| format!("não baixou o pacote: {e}"))?;
    let _ = ev.send(Ev::Passo(repo.into(), 2, total, "Abrindo o pacote".into()));
    std::fs::create_dir_all(&dir).map_err(|e| format!("não deu para criar {}: {e}", dir.display()))?;
    let destino = if m.ocarina() { dir.join(".instalador") } else { dir.clone() };
    tokio::task::spawn_blocking(move || abrir_zip_plano(&dados, &destino)).await.map_err(|e| e.to_string())??;
    if m.ocarina() {
        ocarina::instalar(&dir, copia_ocarina.as_deref(), ev).await?;
        return Ok(tag);
    }
    let _ = ev.send(Ev::Passo(repo.into(), 3, 4, "Preparando a sua cópia".into()));
    if p.copiar_rom {
        let rom = arquivo_da_copia(Path::new(copia), &m.game.files, m.nome_busca(&m.title)).ok_or("Não achei a ROM dentro da cópia escolhida.")?;
        let nome = rom.file_name().ok_or("ROM sem nome")?;
        std::fs::copy(&rom, dir.join(nome)).map_err(|e| format!("não deu para copiar a ROM: {e}"))?;
    }
    if p.portatil {
        let _ = std::fs::write(dir.join("portable.txt"), b"");
    }
    if jogaveis(&dir, m).is_empty() {
        return Err(format!("O pacote abriu, mas não tem o executável {}.", p.exe));
    }
    let _ = ev.send(Ev::Passo(repo.into(), 4, 4, "Pronto".into()));
    Ok(tag)
}

/// Abre um pacote de release. Se tudo estiver dentro de uma única pasta, ela sai; os
/// pacotes "planos" (Ship of Harkinian, Zelda64Recomp...) abrem como estão.
fn abrir_zip_plano(bytes: &[u8], destino: &Path) -> Result<(), String> {
    let mut z = zip::ZipArchive::new(std::io::Cursor::new(bytes)).map_err(|e| format!("pacote inválido: {e}"))?;
    let nomes: Vec<PathBuf> = (0..z.len()).filter_map(|i| z.by_index(i).ok().and_then(|f| f.enclosed_name())).collect();
    let topo = nomes.first().and_then(|n| n.components().next()).map(|c| c.as_os_str().to_owned());
    let tirar = topo.as_ref().is_some_and(|t| nomes.iter().all(|n| n.components().count() > 1 && n.components().next().map(|c| c.as_os_str()) == Some(t.as_os_str())));
    for i in 0..z.len() {
        let mut f = z.by_index(i).map_err(|e| e.to_string())?;
        let Some(nome) = f.enclosed_name() else { continue };
        let resto: PathBuf = if tirar { nome.components().skip(1).collect() } else { nome };
        if resto.as_os_str().is_empty() {
            continue;
        }
        let alvo = destino.join(resto);
        if f.is_dir() {
            std::fs::create_dir_all(&alvo).map_err(|e| e.to_string())?;
        } else {
            if let Some(d) = alvo.parent() {
                std::fs::create_dir_all(d).map_err(|e| e.to_string())?;
            }
            let mut saida = std::fs::File::create(&alvo).map_err(|e| format!("{}: {e}", alvo.display()))?;
            std::io::copy(&mut f, &mut saida).map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}

/// Baixa o zip do código (`archive/<ref>.zip`) e abre em `destino`, sem a pasta de cima.
async fn baixar_codigo(c: &reqwest::Client, repo: &str, referencia: &str, destino: &Path) -> Result<(), String> {
    if destino.join(".git").exists() {
        return Ok(());
    }
    let url = format!("https://github.com/{repo}/archive/{referencia}.zip");
    let bytes = c.get(&url).send().await.and_then(|r| r.error_for_status()).map_err(|e| format!("não baixou {repo}: {e}"))?;
    let bytes = bytes.bytes().await.map_err(|e| format!("não baixou {repo}: {e}"))?;
    let destino = destino.to_path_buf();
    tokio::task::spawn_blocking(move || abrir_zip(&bytes, &destino)).await.map_err(|e| e.to_string())?
}

fn abrir_zip(bytes: &[u8], destino: &Path) -> Result<(), String> {
    let mut z = zip::ZipArchive::new(std::io::Cursor::new(bytes)).map_err(|e| format!("zip inválido: {e}"))?;
    for i in 0..z.len() {
        let mut f = z.by_index(i).map_err(|e| e.to_string())?;
        let Some(nome) = f.enclosed_name() else { continue };
        // Tira a pasta de cima (`repo-tag/`).
        let resto: PathBuf = nome.components().skip(1).collect();
        if resto.as_os_str().is_empty() {
            continue;
        }
        let alvo = destino.join(resto);
        if f.is_dir() {
            std::fs::create_dir_all(&alvo).map_err(|e| e.to_string())?;
        } else {
            if let Some(d) = alvo.parent() {
                std::fs::create_dir_all(d).map_err(|e| e.to_string())?;
            }
            let mut saida = std::fs::File::create(&alvo).map_err(|e| format!("{}: {e}", alvo.display()))?;
            std::io::copy(&mut f, &mut saida).map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}

/* ------------------------------------------------------------- o laço */

/// `[3/7] Compilando...` → (3, 7, "Compilando...").
pub fn passo_da_linha(l: &str) -> Option<(u32, u32, String)> {
    let l = l.trim_start();
    let resto = l.strip_prefix('[')?;
    let (n, resto) = resto.split_once('/')?;
    let (t, resto) = resto.split_once(']')?;
    Some((n.trim().parse().ok()?, t.trim().parse().ok()?, resto.trim().to_string()))
}

/// O que abre o jogo: o executável dos ports prontos, os atalhos dos compilados.
pub fn jogaveis(dir: &Path, m: &Manifesto) -> Vec<(String, String)> {
    if m.ocarina() { return ocarina::jogaveis(dir, &m.title) }
    let Some(p) = &m.pronto else { return atalhos(dir, &m.play) };
    let Ok(it) = std::fs::read_dir(dir) else { return Vec::new() };
    let mut v: Vec<(String, String)> = it.flatten().filter_map(|e| {
        let n = e.file_name().to_string_lossy().to_string();
        (n.to_ascii_lowercase().ends_with(".exe") && casa(&p.exe, &n)).then(|| (m.title.clone(), e.path().to_string_lossy().into_owned()))
    }).collect();
    v.sort();
    v
}

/// Os atalhos de jogar na pasta do port: `.cmd`, `.bat` e `.lnk` que casam com `play`.
pub fn atalhos(dir: &Path, padrao: &str) -> Vec<(String, String)> {
    let Ok(it) = std::fs::read_dir(dir) else { return Vec::new() };
    let mut v: Vec<(String, String)> = it
        .flatten()
        .filter_map(|e| {
            let n = e.file_name().to_string_lossy().to_string();
            let ext = n.rsplit('.').next().unwrap_or("").to_ascii_lowercase();
            (casa(padrao, &n) && matches!(ext.as_str(), "cmd" | "bat" | "lnk")).then(|| {
                let base = n.rsplit_once('.').map_or(n.as_str(), |(b, _)| b);
                let nome = base.replace(" (recomp)", "").trim_start_matches("Play ").trim().to_string();
                (nome, e.path().to_string_lossy().into_owned())
            })
        })
        .collect();
    v.sort();
    v
}

struct Mundo {
    partilha: Arc<Partilha>,
    r: Retrato,
    itens: Vec<Item>,
    raiz: PathBuf,
    /// O processo de cada build em curso.
    builds: HashMap<String, u32>,
    /// Permite cancelar também o download, antes de existir um processo de setup.
    tarefas: HashMap<String, tokio::task::AbortHandle>,
    ev: mpsc::UnboundedSender<Ev>,
}

enum Ev {
    Passo(String, u32, u32, String),
    Linha(String, String),
    Fim(String, Result<(), String>),
    Processo(String, u32),
    Catalogo(Vec<Item>, String),
}

impl Mundo {
    fn publicar(&mut self) {
        let mut g = self.partilha.retrato.lock().unwrap_or_else(|e| e.into_inner());
        *g = self.r.clone();
        drop(g);
        self.partilha.versao.fetch_add(1, Ordering::Release);
        crate::wake::notify();
    }

    fn linha(&mut self, repo: &str) -> Option<&mut Linha> {
        self.r.jogos.iter_mut().find(|l| l.repo == repo)
    }

    /// Refaz as linhas a partir dos itens, guardando o andamento das builds.
    fn montar(&mut self, candidatos: &[(String, PathBuf)]) {
        let steam: Vec<PathBuf> = {
            let mut v: Vec<PathBuf> = crate::installed::steam_games().iter().filter_map(|g| g.install_dir.parent().map(Path::to_path_buf)).collect();
            v.sort();
            v.dedup();
            v
        };
        let comuns = pastas_comuns(&[self.raiz.parent().map(Path::to_path_buf).unwrap_or_default()]);
        let antes = std::mem::take(&mut self.r.jogos);
        let mut linhas = Vec::new();
        for it in &self.itens {
            let e = ler_estado(&it.entrada.repo);
            let anterior = antes.iter().find(|l| l.repo == it.entrada.repo);
            let mut l = Linha {
                repo: it.entrada.repo.clone(),
                titulo: it.entrada.title.clone(),
                plataforma: it.entrada.platform.clone(),
                tag: it.tag.clone(),
                construido: e.construido.clone(),
                sem_manifesto: it.manifesto.is_none(),
                ..Default::default()
            };
            if let Some(m) = &it.manifesto {
                l.cor = m.accent.clone();
                l.nota = m.nota();
                l.precisa = m.game.name.clone();
                l.sem_windows = !m.instalavel(it.sem_pacote);
                l.situacao_port = m.pronto.as_ref().map(|p| p.situacao.clone()).unwrap_or_default();
                let dir = self.raiz.join(nome_repo(&l.repo));
                l.instalador_ocarina = m.ocarina();
                l.precisa_copia = m.precisa_copia() && !(m.ocarina() && ocarina::preparado(&dir));
                l.jogar = jogaveis(&dir, m);
                // A escolha da pessoa vence; senão, a procura.
                if !e.jogo.is_empty() && Path::new(&e.jogo).exists() {
                    l.copia = e.jogo.clone();
                    l.origem = "Você escolheu".into();
                } else if let Some((d, origem)) = achar(m, m.nome_busca(&l.titulo), candidatos, &steam, &comuns) {
                    l.copia = d.to_string_lossy().into_owned();
                    l.origem = origem;
                }
            }
            if let Some(a) = anterior.filter(|a| a.construindo) {
                l.construindo = true;
                l.passo = a.passo;
                l.etapa = a.etapa.clone();
            }
            linhas.push(l);
        }
        // Instalados primeiro, depois por plataforma e nome.
        linhas.sort_by(|a, b| b.instalado().cmp(&a.instalado()).then(a.titulo.to_lowercase().cmp(&b.titulo.to_lowercase())));
        self.r.jogos = linhas;
        self.r.raiz = self.raiz.to_string_lossy().into_owned();
    }

    fn construir(&mut self, repo: String) {
        if self.tarefas.contains_key(&repo) || self.linha(&repo).is_some_and(|l| l.construindo) {
            return;
        }
        let Some(it) = self.itens.iter().find(|i| i.entrada.repo == repo).cloned() else { return };
        let Some(m) = it.manifesto.clone() else { return };
        let copia = self.linha(&repo).map(|l| l.copia.clone()).unwrap_or_default();
        if m.pronto.is_some() {
            let precisa_copia = m.precisa_copia() && !(m.ocarina() && ocarina::preparado(&self.raiz.join(nome_repo(&repo))));
            if !m.instalavel(it.sem_pacote) || (precisa_copia && copia.is_empty()) {
                if let Some(l) = self.linha(&repo) {
                    l.erro = if copia.is_empty() { format!("Falta a cópia: {}.", m.game.name) } else { "Ainda não há versão pronta para Windows.".into() };
                }
                self.publicar();
                return;
            }
            if let Some(l) = self.linha(&repo) {
                l.construindo = true;
                l.passo = (0, if m.ocarina() { 9 } else { 4 });
                l.etapa = "Procurando o pacote para Windows".into();
                l.erro.clear();
            }
            self.publicar();
            let (raiz, ev) = (self.raiz.clone(), self.ev.clone());
            let chave = repo.clone();
            let tarefa = tokio::spawn(async move {
                let r = instalar_pronto(&repo, &m, &copia, &raiz, &ev).await;
                let r = r.map(|tag| {
                    let dir = raiz.join(nome_repo(&repo));
                    let jogar: Vec<String> = jogaveis(&dir, &m).into_iter().map(|a| a.1).collect();
                    gravar_estado(&repo, &Estado { jogo: copia, construido: tag, jogar });
                });
                let _ = ev.send(Ev::Fim(repo, r));
            });
            self.tarefas.insert(chave, tarefa.abort_handle());
            return;
        }
        let Some(comando) = m.comando().cloned() else { return };
        if copia.is_empty() {
            if let Some(l) = self.linha(&repo) {
                l.erro = format!("Falta a cópia: {}.", m.game.name);
            }
            self.publicar();
            return;
        }
        let jogo = if Path::new(&copia).is_file() { Path::new(&copia).parent().map(|p| p.to_string_lossy().into_owned()).unwrap_or(copia.clone()) } else { copia.clone() };
        if let Some(l) = self.linha(&repo) {
            l.construindo = true;
            l.passo = (0, 0);
            l.etapa = "Baixando o código do port".into();
            l.erro.clear();
        }
        self.publicar();
        let (raiz, ev, tag, escolhas) = (self.raiz.clone(), self.ev.clone(), if it.tag.is_empty() { "main".to_string() } else { it.tag.clone() }, m.escolhas());
        let chave = repo.clone();
        let tarefa = tokio::spawn(async move {
            let r = construir(&repo, &tag, &m, &comando, &jogo, &escolhas, &raiz, &ev).await;
            if r.is_ok() {
                let dir = raiz.join(nome_repo(&repo));
                let jogar: Vec<String> = jogaveis(&dir, &m).into_iter().map(|a| a.1).collect();
                gravar_estado(&repo, &Estado { jogo: copia, construido: tag, jogar });
            }
            let _ = ev.send(Ev::Fim(repo, r));
        });
        self.tarefas.insert(chave, tarefa.abort_handle());
    }
}

#[allow(clippy::too_many_arguments)]
async fn construir(repo: &str, tag: &str, m: &Manifesto, comando: &[String], jogo: &str, escolhas: &str, raiz: &Path, ev: &mpsc::UnboundedSender<Ev>) -> Result<(), String> {
    let c = http();
    let dir = raiz.join(nome_repo(repo));
    std::fs::create_dir_all(&dir).map_err(|e| format!("não deu para criar {}: {e}", dir.display()))?;
    baixar_codigo(&c, repo, tag, &dir).await?;
    for f in &m.sources {
        let _ = ev.send(Ev::Passo(repo.into(), 0, 0, format!("Baixando {}", nome_repo(&f.repo))));
        baixar_codigo(&c, &f.repo, if f.referencia.is_empty() { "main" } else { &f.referencia }, &raiz.join(&f.dir)).await?;
    }
    let _ = ev.send(Ev::Passo(repo.into(), 0, 0, "Começando o setup do port".into()));
    let args: Vec<String> = comando.iter().map(|a| a.replace("{game}", jogo).replace("{choices}", escolhas)).collect();
    let logs = raiz.join("logs");
    let _ = std::fs::create_dir_all(&logs);
    let log = logs.join(format!("{}-{}.log", nome_repo(repo), agora()));
    let mut cmd = tokio::process::Command::new(&args[0]);
    cmd.args(&args[1..])
        .current_dir(&dir)
        .env("RECOMP_LAUNCHER", "1")
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .kill_on_drop(true);
    #[cfg(windows)]
    cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    let mut filho = cmd.spawn().map_err(|e| format!("não deu para rodar o setup: {e}"))?;
    if let Some(pid) = filho.id() {
        let _ = ev.send(Ev::Processo(repo.into(), pid));
    }
    use tokio::io::{AsyncBufReadExt, BufReader};
    let (Some(out), Some(err)) = (filho.stdout.take(), filho.stderr.take()) else { return Err("sem saída do setup".into()) };
    let ultimas = Arc::new(Mutex::new(Vec::<String>::new()));
    let ler = |fluxo: Box<dyn tokio::io::AsyncRead + Unpin + Send>, repo: String, ev: mpsc::UnboundedSender<Ev>, log: PathBuf, ultimas: Arc<Mutex<Vec<String>>>| async move {
        use std::io::Write;
        let mut linhas = BufReader::new(fluxo).lines();
        let mut arq = std::fs::OpenOptions::new().create(true).append(true).open(&log).ok();
        while let Ok(Some(l)) = linhas.next_line().await {
            if let Some(a) = arq.as_mut() {
                let _ = writeln!(a, "{l}");
            }
            if let Some((n, t, texto)) = passo_da_linha(&l) {
                let _ = ev.send(Ev::Passo(repo.clone(), n, t, texto));
            } else if !l.trim().is_empty() {
                let _ = ev.send(Ev::Linha(repo.clone(), l.trim().chars().take(140).collect()));
            }
            let mut u = ultimas.lock().unwrap_or_else(|e| e.into_inner());
            u.push(l);
            if u.len() > 40 {
                u.remove(0);
            }
        }
    };
    let a = tokio::spawn(ler(Box::new(out), repo.into(), ev.clone(), log.clone(), ultimas.clone()));
    let b = tokio::spawn(ler(Box::new(err), repo.into(), ev.clone(), log.clone(), ultimas.clone()));
    let status = filho.wait().await.map_err(|e| e.to_string())?;
    let _ = (a.await, b.await);
    let achados = atalhos(&dir, &m.play);
    if status.success() && !achados.is_empty() {
        return Ok(());
    }
    let u = ultimas.lock().unwrap_or_else(|e| e.into_inner());
    let motivo = u.iter().rev().find_map(|l| l.split_once("Setup stopped:").map(|(_, r)| r.trim().to_string()))
        .or_else(|| u.iter().rev().find(|l| !l.trim().is_empty()).map(|l| l.trim().to_string()))
        .unwrap_or_default();
    Err(if status.success() {
        "O setup terminou, mas não deixou o atalho de jogar.".into()
    } else if motivo.is_empty() {
        format!("O setup parou (código {}). O registro está em {}.", status.code().unwrap_or(-1), log.display())
    } else {
        format!("{motivo} (registro em {})", log.display())
    })
}

fn ler_guardado() -> Guardado {
    std::fs::read(pasta().join("catalogo.json")).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
}

async fn baixar_catalogo(antes: Vec<Item>) -> (Vec<Item>, String) {
    let c = http();
    let lista: Vec<Entrada> = match texto(&c, CATALOGO_URL).await.and_then(|t| serde_json::from_str(&t).ok()) {
        Some(l) => l,
        None => return (antes, "Sem conexão com o GitHub: mostrando o catálogo guardado.".into()),
    };
    let mut itens = Vec::new();
    let mut falhas = 0;
    for e in lista {
        match release(&c, &e.repo).await {
            Some((tag, m)) => itens.push(Item { entrada: e, tag, manifesto: Some(m), sem_pacote: false }),
            None => {
                falhas += 1;
                // Sem resposta (limite da API): o guardado deste jogo vale.
                let velho = antes.iter().find(|i| i.entrada.repo == e.repo).cloned();
                itens.push(velho.unwrap_or(Item { entrada: e, ..Default::default() }));
            }
        }
    }
    // Os ports prontos: a tag da release mais nova com o pacote de Windows.
    for mut x in extras() {
        let asset = x.manifesto.as_ref().and_then(|m| m.pronto.as_ref()).map(|p| p.asset.clone()).unwrap_or_default();
        match release_pronta(&c, &x.entrada.repo, &asset).await {
            Ok(Some((tag, _, _))) => x.tag = tag,
            Ok(None) => x.sem_pacote = true,
            // Sem resposta: vale o que estava guardado.
            Err(()) => if let Some(v) = antes.iter().find(|i| i.entrada.repo == x.entrada.repo) {
                x.tag = v.tag.clone();
                x.sem_pacote = v.sem_pacote;
            },
        }
        itens.retain(|i| i.entrada.repo != x.entrada.repo);
        itens.push(x);
    }
    let aviso = if falhas > 0 { format!("{falhas} jogos não responderam agora (limite do GitHub); tente de novo mais tarde.") } else { String::new() };
    (itens, aviso)
}

async fn laco(mut rx: mpsc::UnboundedReceiver<Comando>, partilha: Arc<Partilha>) {
    let (ev_tx, mut ev_rx) = mpsc::unbounded_channel();
    let guardado = ler_guardado();
    let mut itens: Vec<Item> = if guardado.itens.is_empty() {
        serde_json::from_str::<Vec<Entrada>>(CATALOGO_EMBUTIDO).unwrap_or_default().into_iter().map(|e| Item { entrada: e, ..Default::default() }).collect()
    } else {
        guardado.itens
    };
    juntar_extras(&mut itens);
    let mut m = Mundo { partilha, r: Retrato::default(), itens, raiz: pasta().join("jogos"), builds: HashMap::new(), tarefas: HashMap::new(), ev: ev_tx.clone() };
    let mut candidatos: Vec<(String, PathBuf)> = Vec::new();
    let mut baixando = false;
    loop {
        tokio::select! {
            c = rx.recv() => {
                let Some(c) = c else { break };
                match c {
                    Comando::Carregar { candidatos: novos, raiz, atualizar } => {
                        candidatos = novos;
                        m.raiz = raiz;
                        let m_raiz = m.raiz.clone();
                        let _ = std::fs::create_dir_all(&m_raiz);
                        m.montar(&candidatos);
                        let guardado = ler_guardado();
                        // Port novo no catálogo extra (versão nova da Vitrine): atualiza já.
                        let faltam_extras = !guardado.itens.is_empty()
                            && extras().iter().any(|x| !guardado.itens.iter().any(|i| i.entrada.repo == x.entrada.repo));
                        let vencido = agora().saturating_sub(guardado.quando) > VALIDADE || m.itens.iter().all(|i| i.manifesto.is_none()) || faltam_extras;
                        if (vencido || atualizar) && !baixando {
                            baixando = true;
                            m.r.carregando = true;
                            let (antes, ev) = (m.itens.clone(), ev_tx.clone());
                            tokio::spawn(async move {
                                let (itens, aviso) = baixar_catalogo(antes).await;
                                let _ = ev.send(Ev::Catalogo(itens, aviso));
                            });
                        }
                        m.publicar();
                    }
                    Comando::Caminho(repo, caminho) => {
                        let caminho = caminho.trim().trim_matches('"').to_string();
                        let mut e = ler_estado(&repo);
                        e.jogo = caminho.clone();
                        gravar_estado(&repo, &e);
                        m.montar(&candidatos);
                        let manifesto = m.itens.iter().find(|i| i.entrada.repo == repo).and_then(|i| i.manifesto.as_ref());
                        let files = manifesto.map(|x| x.game.files.clone()).unwrap_or_default();
                        let erro_ocarina = manifesto.filter(|x| x.ocarina()).map(|_| ocarina::copia(Path::new(&caminho)).err().unwrap_or_default());
                        let dir = if Path::new(&caminho).is_file() { Path::new(&caminho).parent().map(Path::to_path_buf).unwrap_or_default() } else { PathBuf::from(&caminho) };
                        if let Some(l) = m.linha(&repo) {
                            l.erro = if !Path::new(&caminho).exists() {
                                "Esse caminho não existe.".into()
                            } else if let Some(erro) = erro_ocarina {
                                erro
                            } else if !confere(&dir, &files) {
                                format!("Essa pasta não tem o que a build pede: {}.", files.join(", "))
                            } else {
                                String::new()
                            };
                        }
                        m.publicar();
                    }
                    Comando::Construir(repo) => m.construir(repo),
                    Comando::Cancelar(repo) => {
                        if let Some(pid) = m.builds.remove(&repo) {
                            // A árvore inteira: o setup abre compiladores e instaladores.
                            let _ = std::process::Command::new("taskkill").args(["/T", "/F", "/PID", &pid.to_string()]).creation_flags_ok().status();
                        }
                        if let Some(tarefa) = m.tarefas.remove(&repo) { tarefa.abort(); }
                        if let Some(l) = m.linha(&repo) {
                            l.construindo = false;
                            l.erro = "Instalação cancelada.".into();
                        }
                        m.publicar();
                    }
                }
            }
            e = ev_rx.recv() => {
                let Some(e) = e else { continue };
                match e {
                    Ev::Processo(repo, pid) => {
                        if m.tarefas.contains_key(&repo) {
                            m.builds.insert(repo, pid);
                        } else {
                            let _ = std::process::Command::new("taskkill").args(["/T", "/F", "/PID", &pid.to_string()]).creation_flags_ok().status();
                        }
                    }
                    Ev::Passo(repo, n, t, texto) => {
                        if let Some(l) = m.linha(&repo) {
                            if t > 0 { l.passo = (n, t); }
                            l.etapa = texto;
                        }
                        m.publicar();
                    }
                    Ev::Linha(repo, texto) => {
                        // Sem `[n/N]`, a última linha útil mostra que algo anda.
                        if let Some(l) = m.linha(&repo) {
                            if l.passo.1 == 0 { l.etapa = texto; }
                        }
                        m.publicar();
                    }
                    Ev::Fim(repo, r) => {
                        m.builds.remove(&repo);
                        m.tarefas.remove(&repo);
                        m.montar(&candidatos);
                        if let Some(l) = m.linha(&repo) {
                            l.construindo = false;
                            if let Err(e) = r { l.erro = e; }
                        }
                        m.publicar();
                    }
                    Ev::Catalogo(itens, aviso) => {
                        baixando = false;
                        m.itens = itens;
                        let _ = std::fs::create_dir_all(pasta());
                        if let Ok(j) = serde_json::to_vec(&Guardado { quando: agora(), itens: m.itens.clone() }) {
                            let _ = std::fs::write(pasta().join("catalogo.json"), j);
                        }
                        m.r.carregando = false;
                        m.r.aviso = aviso;
                        m.montar(&candidatos);
                        m.publicar();
                    }
                }
            }
        }
    }
}

/// `taskkill` sem janela de console piscando.
trait SemJanela {
    fn creation_flags_ok(&mut self) -> &mut Self;
}
impl SemJanela for std::process::Command {
    fn creation_flags_ok(&mut self) -> &mut Self {
        use std::os::windows::process::CommandExt;
        self.creation_flags(0x0800_0000)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn os_ports_prontos_entram_no_catalogo() {
        let x = extras();
        assert_eq!(x.len(), 8);
        let soh = x.iter().find(|i| i.entrada.repo == "HarbourMasters/Shipwright").expect("Ship of Harkinian");
        let m = soh.manifesto.as_ref().unwrap();
        let p = m.pronto.as_ref().unwrap();
        assert!(p.copiar_rom && m.precisa_copia());
        assert_eq!(m.nome_busca(&m.title), "Ocarina of Time");
        assert!(m.instalavel(false), "sem resposta do GitHub, continua instalável");
        assert!(!m.instalavel(true), "o GitHub confirmou que não há pacote");
        // Sem pacote de Windows publicado: nunca instalável, mesmo com tag.
        let dmc = x.iter().find(|i| i.entrada.repo == "Gui-Tora/dmc-recomp").unwrap().manifesto.clone().unwrap();
        assert!(!dmc.instalavel(false));
        // O Zelda64Recomp pede a ROM no menu dele: instala sem cópia achada.
        let z = x.iter().find(|i| i.entrada.repo == "Zelda64Recomp/Zelda64Recomp").unwrap().manifesto.clone().unwrap();
        assert!(!z.precisa_copia());
        let ocarina = x.iter().find(|i| i.entrada.repo == ocarina::REPO).expect("Ocarina de Switch 2");
        assert_eq!(ocarina.entrada.platform, "Switch 2");
        assert_eq!(ocarina.tag, "v0.2.6");
        let ocarina = ocarina.manifesto.as_ref().unwrap();
        assert!(ocarina.ocarina() && ocarina.precisa_copia() && ocarina.instalavel(false));
        assert!(!ocarina.instalavel(true));
        assert_eq!(curingas(&ocarina.game.files), ["*.nup", "*.nup"]);
        // A ROM com nome livre casa pelas palavras do jogo, não pelo nome do projeto.
        assert!(parece("Legend of Zelda, The - Ocarina of Time (USA).z64", m.nome_busca(&m.title)));
        assert!(!parece("Legend of Zelda, The - Majora's Mask (USA).z64", m.nome_busca(&m.title)));
    }

    #[test]
    fn extras_juntam_sem_duplicar() {
        let mut itens = vec![Item { entrada: Entrada { repo: "HarbourMasters/Shipwright".into(), ..Default::default() }, tag: "9.3.1".into(), manifesto: None, sem_pacote: false }];
        juntar_extras(&mut itens);
        assert_eq!(itens.len(), 8);
        let soh = itens.iter().find(|i| i.entrada.repo == "HarbourMasters/Shipwright").unwrap();
        assert_eq!(soh.tag, "9.3.1", "a tag guardada fica");
        assert!(soh.manifesto.as_ref().is_some_and(|m| m.pronto.is_some()));
    }

    fn zip_com(arquivos: &[(&str, &[u8])]) -> Vec<u8> {
        use std::io::Write;
        let mut buf = std::io::Cursor::new(Vec::new());
        {
            let mut z = zip::ZipWriter::new(&mut buf);
            for (nome, dados) in arquivos {
                z.start_file(*nome, zip::write::SimpleFileOptions::default()).unwrap();
                z.write_all(dados).unwrap();
            }
            z.finish().unwrap();
        }
        buf.into_inner()
    }

    #[test]
    fn pacote_plano_e_pacote_com_pasta() {
        let base = std::env::temp_dir().join(format!("vitrine-recomp-zip-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let plano = zip_com(&[("soh.exe", b"MZ"), ("assets/a.txt", b"x")]);
        abrir_zip_plano(&plano, &base.join("plano")).unwrap();
        assert!(base.join("plano/soh.exe").is_file() && base.join("plano/assets/a.txt").is_file());
        let pasta = zip_com(&[("Jogo-1.0/jogo.exe", b"MZ"), ("Jogo-1.0/data/b.bin", b"y")]);
        abrir_zip_plano(&pasta, &base.join("pasta")).unwrap();
        assert!(base.join("pasta/jogo.exe").is_file(), "a pasta única de cima sai");
        let m = Manifesto { title: "Jogo".into(), pronto: Some(Pronto { exe: "*.exe".into(), ..Default::default() }), ..Default::default() };
        assert_eq!(jogaveis(&base.join("pasta"), &m).len(), 1);
        let _ = std::fs::remove_dir_all(&base);
    }

    /// Instala de verdade o Zelda64Recomp (baixa o pacote real do GitHub) numa pasta
    /// temporária e confere o executável e o modo portátil. `-- --ignored zelda64_de_verdade`.
    #[test]
    #[ignore]
    fn zelda64_de_verdade() {
        let raiz = std::env::temp_dir().join(format!("vitrine-recomp-real-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&raiz);
        let item = extras().into_iter().find(|i| i.entrada.repo == "Zelda64Recomp/Zelda64Recomp").unwrap();
        let m = item.manifesto.unwrap();
        let (tx, mut rx) = mpsc::unbounded_channel();
        let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        let tag = rt.block_on(instalar_pronto(&item.entrada.repo, &m, "", &raiz, &tx)).expect("instalação");
        drop(tx);
        while let Ok(e) = rx.try_recv() {
            if let Ev::Passo(_, n, t, texto) = e { println!("[{n}/{t}] {texto}"); }
        }
        let dir = raiz.join("Zelda64Recomp");
        let jogar = jogaveis(&dir, &m);
        println!("tag {tag} · jogar {jogar:?}");
        assert!(jogar.iter().any(|(_, p)| p.ends_with("Zelda64Recompiled.exe")));
        assert!(dir.join("portable.txt").is_file());
        let _ = std::fs::remove_dir_all(&raiz);
    }

    #[test]
    fn curingas_e_alternativas() {
        assert!(casa("*.z64", "Star Wars Racer (USA).Z64"));
        assert!(casa("Play *", "Play Burnout 3.cmd"));
        assert!(casa("* (recomp).*", "Yuri's Revenge (recomp).cmd"));
        assert!(!casa("*.gbc", "zelda.gb"));
        let d = std::env::temp_dir().join("vitrine-recomp-teste");
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(d.join("WIN95/SC2K")).unwrap();
        std::fs::write(d.join("WIN95/SC2K/SIMCITY.EXE"), b"x").unwrap();
        let files = vec!["SIMCITY.EXE|simcity.exe|WIN95/SC2K/SIMCITY.EXE|*.iso".to_string()];
        assert!(confere(&d, &files), "achou pelo caminho de dentro do disco");
        assert!(!confere(&d, &["gamemd.exe".to_string(), "game.exe".to_string()]));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn so_rom_com_nome_do_jogo() {
        assert!(parece("Star Wars Episode I - Racer (USA).z64", "Star Wars Episode I: Racer"));
        assert!(!parece("Mario Kart 64 (USA).z64", "Star Wars Episode I: Racer"));
        assert!(parece("Legend of Zelda, The - Link's Awakening DX (USA).gbc", "Link's Awakening DX"));
    }

    #[test]
    fn passos_e_atalhos() {
        assert_eq!(passo_da_linha("[3/7] Compilando o jogo"), Some((3, 7, "Compilando o jogo".into())));
        assert_eq!(passo_da_linha("  [10/12]  Pronto"), Some((10, 12, "Pronto".into())));
        assert_eq!(passo_da_linha("[INFO] nada"), None);
        let d = std::env::temp_dir().join("vitrine-recomp-atalhos");
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        for n in ["Yuri's Revenge (recomp).cmd", "Red Alert 2 (recomp).cmd", "Red Alert 2 (recomp).sh", "setup.ps1"] {
            std::fs::write(d.join(n), b"x").unwrap();
        }
        let a = atalhos(&d, "* (recomp).*");
        assert_eq!(a.iter().map(|x| x.0.as_str()).collect::<Vec<_>>(), ["Red Alert 2", "Yuri's Revenge"]);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn o_catalogo_embutido_le() {
        let l: Vec<Entrada> = serde_json::from_str(CATALOGO_EMBUTIDO).unwrap();
        assert!(l.len() >= 30 && l.iter().any(|e| e.repo == "sp00nznet/racer"));
    }

    #[test]
    fn manifesto_do_racer() {
        let j = r#"{"title":"Star Wars Episode I: Racer","repo":"sp00nznet/racer","game":{"name":"ROM","files":["*.z64"]},
            "setup":{"windows":["powershell","-File","tools\\setup.ps1","-Game","{game}","-Targets","{choices}"]},
            "choices":[{"id":"pc","label":"This computer"},{"id":"android","label":"Android"}],"play":"Star Wars Episode I Racer (recomp).*"}"#;
        let m: Manifesto = serde_json::from_str(j).unwrap();
        assert_eq!(m.escolhas(), "pc");
        assert!(m.comando().is_some());
        assert_eq!(curingas(&m.game.files), vec!["*.z64".to_string()]);
    }
}
