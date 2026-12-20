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
//!
//! E O CATÁLOGO DO RECOMPLAUNCHER (`recomp/rl.rs`): mais de mil ports de PC, com capa,
//! autor e versão, instalados pelo pacote da release de cada projeto. Os que a aba já
//! tinha por conta própria (os daqui de cima e os de `extras.json`) continuam como eram, e
//! só ganham a capa e os números de lá.
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use tokio::sync::mpsc;

mod ocarina;
mod achar;
mod ajustes;
mod disco;
mod rl;

/// O port instalado pelo catálogo do RecompLauncher abre com a receita guardada (os
/// argumentos, as variáveis e a pasta que o projeto pede). `None`: não é um deles.
pub(crate) fn abrir_port(alvo: &str) -> Option<Result<windows::Win32::Foundation::HANDLE, String>> {
    rl::receita(alvo).map(|r| rl::abrir(&r))
}

pub use ajustes::Folha as FolhaAjustes;

/// Abre os ajustes de um port instalado: o perfil vem do catálogo guardado, e `{install}` é a
/// pasta do port (ou a do jogo, quando o instalador do projeto o pôs em outro lugar).
pub fn abrir_ajustes(chave: &str, titulo: &str, jogar: &str, raiz: &str) -> Option<FolhaAjustes> {
    let guardado: GuardadoPorts = serde_json::from_slice(&std::fs::read(pasta().join("recomplauncher.json")).ok()?).ok()?;
    let port = guardado.ports.into_iter().find(|p| p.id == chave)?;
    let perfil = ajustes::ler(port.ajustes.as_ref()?)?;
    let do_port = Path::new(raiz).join(chave);
    let exe = Path::new(jogar);
    let install = if exe.starts_with(&do_port) || jogar.is_empty() { do_port } else { exe.parent().map(Path::to_path_buf).unwrap_or(do_port) };
    let mut folha = FolhaAjustes::abrir(titulo, perfil, &install, pasta().join("ajustes").join(format!("{}.json", nome_repo(chave))));
    if !jogar.is_empty() {
        folha.resolvidos_em = Some(rl::arquivo_args(jogar));
    }
    Some(folha)
}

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
        // Lista vazia no manifesto (vem da internet) não é comando: `construir` usa `args[0]`.
        self.setup.get("windows").or_else(|| self.setup.get("default").filter(|c| c.first().is_some_and(|p| p.eq_ignore_ascii_case("powershell")))).filter(|c| !c.is_empty())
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

/// O catálogo do RecompLauncher como fica guardado.
#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct GuardadoPorts {
    quando: u64,
    ports: Vec<rl::Port>,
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
    /// Quando foi instalado (segundos Unix); nos estados antigos, a data do arquivo.
    instalado_em: u64,
    /// O jogo (e não só o port) já foi visto no lugar: fica guardado entre atualizações.
    jogo_visto: bool,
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
    /// O port está instalado, mas os arquivos do jogo ainda não: ele só abre para pedir a cópia.
    pub falta_jogo: bool,
    /// O port tem uma pasta à espera dos arquivos do jogo, e a aba sabe enchê-la com a cópia.
    pub espera_arquivos: bool,
    /// O perfil do port traz ajustes (resolução, tela cheia…) que a aba sabe mudar.
    pub tem_ajustes: bool,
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
    /// O nome da linha para o serviço: o repositório, ou o id do catálogo do RecompLauncher.
    pub chave: String,
    /// O jogo original, quando o port tem outro nome ("Hookshot" → Ocarina of Time).
    pub jogo: String,
    pub autor: String,
    /// A data da release mais nova (AAAA-MM-DD) e o tamanho do pacote.
    pub lancado: String,
    pub tamanho: String,
    pub estrelas: u32,
    pub genero: String,
    pub licenca: String,
    /// O endereço da capa (a chave dela no cache de capas).
    pub capa: String,
    /// O que a pessoa faz à mão, dito pelo catálogo, e as etapas do setup do projeto.
    pub aviso: String,
    pub passos: Vec<String>,
    /// O que instalar quer dizer, para a confirmação.
    pub modo: Modo,
    /// Por que não dá para instalar por aqui (com `sem_windows`).
    pub motivo: String,
    /// O andamento de 0 a 1, quando a instalação o diz assim (download, `progress`).
    pub fracao: Option<f32>,
    /// Título, jogo, plataforma e autor em minúsculas, para a busca.
    pub busca: String,
}

/// Como um port se instala (ver a confirmação em `recomp_screen`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Modo {
    /// Baixa o código e roda o script de setup do repositório (recomp-launcher).
    #[default]
    Codigo,
    /// Baixa o pacote pronto da release.
    Pacote,
    /// O instalador oficial do Ocarina Recomp.
    Ocarina,
    /// O instalador ou o setup do próprio projeto, com janela.
    Instalador,
    /// O preparo sem janela do projeto, a partir da cópia.
    Preparo,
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
    /// O jogo pedido às fontes terminou de baixar em `alvo`: acha a cópia ali, guarda-a
    /// como a deste port e instala.
    CopiaBaixada(String, String),
}

/* ------------------------------------------------------------ as fontes */

/// Os títulos das fontes do Catálogo, prontos para procurar a cópia de um port: o nome
/// em minúsculas de cada opção e onde ela está em `catalogo` (jogo, opção). Montado uma
/// vez por catálogo, porque são dezenas de milhares de títulos e o foco muda a cada linha.
#[derive(Default)]
pub struct Fontes {
    nomes: Vec<(String, u32, u32)>,
}

impl Fontes {
    pub fn novo(catalogo: &[crate::sources::Entry]) -> Self {
        let mut nomes = Vec::new();
        for (j, e) in catalogo.iter().enumerate() {
            for (o, op) in e.options.iter().enumerate() {
                nomes.push((sem_apostrofo(&op.title).to_lowercase(), j as u32, o as u32));
            }
        }
        Fontes { nomes }
    }

    /// As opções de download que parecem ser a cópia deste jogo, as da plataforma dele
    /// primeiro. O nome inteiro do jogo tem de estar no título; quem confirma é a pessoa,
    /// que vê o título, a fonte e o tamanho antes de baixar.
    pub fn ofertas(&self, jogo: &str, plataforma: &str, catalogo: &[crate::sources::Entry]) -> Vec<crate::layout::CatalogueOption> {
        let quer = distintivas(jogo);
        let Some(ancora) = quer.iter().max_by_key(|q| q.len()) else { return Vec::new() };
        let marcas = marcas_da_plataforma(plataforma);
        let console = !marcas.is_empty();
        let mut achadas: Vec<(i32, &crate::sources::DownloadOption)> = Vec::new();
        for (nome, j, o) in self.nomes.iter().filter(|(n, _, _)| n.contains(ancora.as_str())) {
            let fichas = fichas_do_nome(nome);
            if !quer.iter().all(|q| fichas.contains(q)) {
                continue;
            }
            let Some(op) = catalogo.get(*j as usize).and_then(|e| e.options.get(*o as usize)) else { continue };
            // Duas palavras da plataforma ("xbox 360") valem só juntas.
            let da_plataforma = marcas.iter().any(|m| m.split(' ').all(|p| fichas.contains(p)));
            let de_pc = ["fitgirl", "dodi", "repack", "gog", "elamigos", "steamrip", "portable"].iter().any(|m| fichas.contains(*m));
            let base: i32 = if da_plataforma { 100 } else if console && de_pc { -100 } else { 0 };
            // O que sobra no título além do jogo: outro jogo da série, uma coletânea.
            let sobra = (fichas.len().saturating_sub(quer.len()) as i32).min(40);
            achadas.push((base - sobra, op));
        }
        achadas.sort_by(|a, b| b.0.cmp(&a.0));
        achadas.into_iter().take(24).map(|(_, o)| crate::layout::CatalogueOption {
            source: o.source_name.clone(),
            title: o.title.clone(),
            size: o.file_size.clone(),
            date: o.upload_date.chars().take(10).collect(),
            uri: o.uri.clone(),
        }).collect()
    }
}

/// Como os títulos das fontes costumam dizer a plataforma de uma cópia. Vazio: jogo de PC.
fn marcas_da_plataforma(plataforma: &str) -> Vec<&'static str> {
    let mut m: Vec<&'static str> = match plataforma {
        "Nintendo 64" => vec!["n64", "nintendo 64"],
        "Super Nintendo" => vec!["snes", "super nintendo"],
        "Game Boy Advance" => vec!["gba"],
        "Game Boy" | "Game Boy Color" => vec!["gbc", "game boy"],
        "NES" => vec!["nes"],
        "Genesis" | "32X" => vec!["genesis", "mega drive"],
        "Nintendo DS" => vec!["nds", "nintendo ds"],
        "Nintendo 3DS" => vec!["3ds"],
        "Nintendo Switch" => vec!["switch", "nsw", "ns"],
        "Nintendo Switch 2" => vec!["switch 2", "ns2", "switch"],
        "PlayStation" => vec!["ps1", "psx", "playstation"],
        "PlayStation 2" => vec!["ps2", "playstation 2"],
        "PlayStation 3" => vec!["ps3", "playstation 3"],
        "PlayStation Vita" => vec!["vita", "psvita"],
        "PSP" => vec!["psp"],
        "GameCube" => vec!["gamecube", "gc", "ngc"],
        "Wii" => vec!["wii"],
        "Wii U" => vec!["wiiu", "wii u"],
        "Dreamcast" => vec!["dreamcast", "dc"],
        "Xbox" => vec!["xbox"],
        "Xbox 360" => vec!["xbox 360", "x360", "xbox360", "xbla"],
        p if p.is_empty() || p.contains("PC") || p.contains("Windows") || p.contains("DOS") => return Vec::new(),
        _ => vec!["rom", "iso"],
    };
    m.extend(extensoes(plataforma).iter().copied().filter(|e| *e != "bin" && *e != "img"));
    m
}

/// A cópia dentro do que as fontes baixaram: `alvo` é o arquivo ou a pasta que a fila
/// entregou. Para um port que lê um arquivo, o maior com a extensão da plataforma; para
/// um que lê uma pasta, a primeira que tem o que ele procura.
fn copia_baixada(p: &rl::Port, alvo: &Path) -> Option<PathBuf> {
    let exts = extensoes(&p.plataforma);
    let da_plataforma = |c: &Path| c.extension().is_some_and(|e| exts.contains(&e.to_string_lossy().to_lowercase().as_str()));
    if alvo.is_file() && p.quer_arquivo() && da_plataforma(alvo) {
        return Some(alvo.to_path_buf());
    }
    let raiz = if alvo.is_dir() { alvo.to_path_buf() } else { alvo.parent()?.to_path_buf() };
    let pastas = subpastas(&raiz, 4, 600);
    if p.quer_arquivo() {
        let maior = pastas.iter().flat_map(|d| std::fs::read_dir(d).into_iter().flatten().flatten())
            .map(|e| e.path()).filter(|c| c.is_file() && da_plataforma(c))
            .max_by_key(|c| c.metadata().map(|m| m.len()).unwrap_or(0));
        if maior.is_some() {
            return maior;
        }
    }
    if p.quer_pasta() {
        // Sem nada para conferir, a pasta que a fila entregou é a melhor aposta.
        return pastas.iter().find(|d| !p.contem.is_empty() && p.confere_copia(d).is_ok()).cloned()
            .or_else(|| p.contem.is_empty().then(|| raiz.clone()));
    }
    None
}

/// Os downloads pedidos às fontes que ainda não chegaram: endereço → port. Em disco, para
/// o port ser instalado mesmo que o jogo termine de baixar noutra abertura do Tungsten.
pub fn esperas() -> HashMap<String, String> {
    std::fs::read(pasta().join("baixando.json")).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
}

pub fn gravar_esperas(e: &HashMap<String, String>) {
    let _ = std::fs::create_dir_all(pasta());
    let _ = std::fs::write(pasta().join("baixando.json"), serde_json::to_vec(e).unwrap_or_default());
}

/// As plataformas com o nome por extenso, como no catálogo do RecompLauncher.
fn plataforma_por_extenso(p: &str) -> &str {
    match p {
        "N64" => "Nintendo 64",
        "PS1" => "PlayStation",
        "PS2" => "PlayStation 2",
        "PS3" => "PlayStation 3",
        "Switch 2" => "Nintendo Switch 2",
        outro => outro,
    }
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

/// A pasta em que o port está de verdade. A dos downloads pode ter mudado depois da
/// instalação: aí vale a pasta de mesmo nome acima do programa de jogar.
fn pasta_do_port(raiz: &Path, id: &str, jogar: &[String]) -> PathBuf {
    let aqui = raiz.join(id);
    if aqui.is_dir() {
        return aqui;
    }
    jogar.iter().find_map(|j| Path::new(j).ancestors().skip(1).find(|a| a.file_name().is_some_and(|n| n.to_string_lossy().eq_ignore_ascii_case(id))).map(Path::to_path_buf))
        .or_else(|| jogar.first().and_then(|j| Path::new(j).parent().map(Path::to_path_buf)))
        .unwrap_or(aqui)
}

fn ler_estado(repo: &str) -> Estado {
    let arq = arquivo_estado(repo);
    let mut e: Estado = std::fs::read(&arq).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
    if e.instalado_em == 0 && !e.construido.is_empty() {
        e.instalado_em = std::fs::metadata(&arq).and_then(|m| m.modified()).ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_secs()).unwrap_or(0);
    }
    e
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

/* ------------------------------------------- a cópia, para o catálogo grande */

fn sem_apostrofo(t: &str) -> String {
    t.replace(['\'', '\u{2019}'], "")
}

/// As palavras que distinguem um jogo: as do subtítulo ("Ocarina of Time"), ou as do nome
/// todo. Os números contam ("Tenkaichi 3" não é o 2).
fn distintivas(jogo: &str) -> Vec<String> {
    const COMUNS: [&str; 12] = ["the", "of", "and", "a", "an", "to", "in", "for", "de", "la", "no", "version"];
    let fichas = |t: &str| -> Vec<String> {
        sem_apostrofo(t).split(|c: char| !c.is_alphanumeric()).map(str::to_lowercase)
            .filter(|p| !p.is_empty() && (p.len() >= 2 || p.chars().all(|c| c.is_ascii_digit())) && !COMUNS.contains(&p.as_str())).collect()
    };
    let sub = jogo.rsplit_once(':').map(|(_, s)| s).or_else(|| jogo.rsplit_once(" - ").map(|(_, s)| s)).map(fichas).unwrap_or_default();
    if sub.is_empty() { fichas(jogo) } else { sub }
}

fn fichas_do_nome(nome: &str) -> std::collections::HashSet<String> {
    sem_apostrofo(nome).split(|c: char| !c.is_alphanumeric()).map(str::to_lowercase).filter(|p| !p.is_empty()).collect()
}

/// As extensões em que a cópia de cada plataforma costuma vir.
fn extensoes(plataforma: &str) -> &'static [&'static str] {
    match plataforma {
        "Nintendo 64" => &["z64", "n64", "v64"],
        "Super Nintendo" => &["sfc", "smc"],
        "Game Boy Advance" => &["gba"],
        "Game Boy" | "Game Boy Color" => &["gb", "gbc"],
        "NES" => &["nes"],
        "Genesis" | "32X" => &["md", "gen", "32x", "bin"],
        "Nintendo DS" => &["nds"],
        "Nintendo 3DS" => &["3ds", "cia", "cci", "cxi"],
        "Nintendo Switch" => &["nsp", "xci"],
        "Nintendo Switch 2" => &["nup", "nsp", "xci"],
        "PlayStation" => &["cue", "bin", "iso", "chd", "img"],
        "GameCube" | "Wii" => &["iso", "rvz", "gcm", "wbfs", "ciso"],
        "Dreamcast" => &["cdi", "gdi", "chd", "iso"],
        "PSP" => &["iso", "cso"],
        _ => &["iso"],
    }
}

/// Os arquivos de jogo das pastas de sempre e da biblioteca, lidos uma vez por montagem:
/// com mais de mil ports, procurar pasta por pasta para cada um não cabe.
#[derive(Default)]
struct Indice {
    /// (caminho, extensão, palavras do nome).
    arquivos: Vec<(PathBuf, String, std::collections::HashSet<String>)>,
    /// As pastas dos jogos da biblioteca: (pasta, palavras do nome do jogo).
    pastas: Vec<(PathBuf, std::collections::HashSet<String>)>,
}

impl Indice {
    fn por(&mut self, caminho: PathBuf, nome: &str) {
        const TODAS: [&str; 32] = ["z64", "n64", "v64", "sfc", "smc", "gba", "gb", "gbc", "nes", "md", "gen", "32x", "bin", "nds", "3ds", "cia", "cci", "cxi",
            "nsp", "xci", "nup", "cue", "iso", "chd", "img", "rvz", "gcm", "wbfs", "cdi", "cso", "gdi", "ciso"];
        let ext = caminho.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
        if TODAS.contains(&ext.as_str()) {
            let mut f = fichas_do_nome(&caminho.file_stem().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default());
            f.extend(fichas_do_nome(nome));
            self.arquivos.push((caminho, ext, f));
        }
    }

    fn novo(candidatos: &[(String, PathBuf)], comuns: &[PathBuf]) -> Self {
        let mut i = Indice::default();
        for (nome, caminho) in candidatos {
            if caminho.is_file() {
                i.por(caminho.clone(), nome);
                if let Some(d) = caminho.parent() { i.pastas.push((d.to_path_buf(), fichas_do_nome(nome))) }
            } else {
                i.pastas.push((caminho.clone(), fichas_do_nome(nome)));
            }
        }
        for raiz in comuns {
            for d in subpastas(raiz, 2, 200) {
                for e in std::fs::read_dir(&d).into_iter().flatten().flatten() {
                    i.por(e.path(), "");
                }
            }
        }
        i
    }

    /// A cópia para este port: (caminho, de onde veio).
    fn achar(&self, p: &rl::Port) -> Option<(PathBuf, String)> {
        let quer = distintivas(&p.jogo);
        if quer.is_empty() {
            return None;
        }
        if p.quer_arquivo() {
            let exts = extensoes(&p.plataforma);
            if let Some((c, _, _)) = self.arquivos.iter().find(|(_, e, f)| exts.contains(&e.as_str()) && quer.iter().all(|q| f.contains(q))) {
                return Some((c.clone(), "Achada no seu PC".into()));
            }
        }
        if p.quer_pasta() && !p.contem.is_empty() {
            for (d, _) in self.pastas.iter().filter(|(_, f)| quer.iter().all(|q| f.contains(q))) {
                if p.confere_copia(d).is_ok() {
                    return Some((d.clone(), "Biblioteca do Tungsten".into()));
                }
            }
        }
        None
    }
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
    let nomes: Vec<(PathBuf, bool)> = (0..z.len()).filter_map(|i| z.by_index(i).ok().and_then(|f| Some((f.enclosed_name()?, f.is_dir())))).collect();
    let topo = nomes.first().and_then(|(n, _)| n.components().next()).map(|c| c.as_os_str().to_owned());
    // A entrada da própria pasta de cima (`Jogo-1.0/`, que muitos zipadores gravam) não
    // impede de tirá-la; um arquivo solto na raiz, sim.
    let tirar = topo.as_ref().is_some_and(|t| nomes.iter().all(|(n, pasta)| (*pasta || n.components().count() > 1) && n.components().next().map(|c| c.as_os_str()) == Some(t.as_os_str())));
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

/// A próxima linha da saída de um processo, sem o fim de linha. Os bytes que não são
/// UTF-8 (o console em português escreve "Não" na página 850) viram `�`: o `lines()` do
/// tokio para de ler no primeiro deles, e o cano largado derruba ou trava o setup.
pub(crate) async fn proxima_linha<R: tokio::io::AsyncBufRead + Unpin>(leitor: &mut R, buf: &mut Vec<u8>) -> Option<String> {
    use tokio::io::AsyncBufReadExt;
    buf.clear();
    match leitor.read_until(b'\n', buf).await {
        Ok(0) | Err(_) => None,
        Ok(_) => {
            let fim = buf.iter().rposition(|&b| b != b'\n' && b != b'\r').map_or(0, |i| i + 1);
            Some(String::from_utf8_lossy(&buf[..fim]).into_owned())
        }
    }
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
    /// Os ports do catálogo do RecompLauncher.
    ports: Vec<rl::Port>,
    /// Há andamento novo ainda não publicado (as linhas de uma build chegam aos montes).
    sujo: bool,
}

enum Ev {
    Passo(String, u32, u32, String),
    Linha(String, String),
    Fim(String, Result<(), String>),
    Processo(String, u32),
    Catalogo(Vec<Item>, String),
    /// O andamento de 0 a 1 e o que está sendo feito.
    Fracao(String, f32, String),
    /// O catálogo do RecompLauncher chegou (ou não: `None`).
    Ports(Option<Vec<rl::Port>>),
}

impl Mundo {
    fn publicar(&mut self) {
        let mut g = self.partilha.retrato.lock().unwrap_or_else(|e| e.into_inner());
        *g = self.r.clone();
        drop(g);
        self.partilha.versao.fetch_add(1, Ordering::Release);
        crate::wake::notify();
    }

    fn linha(&mut self, chave: &str) -> Option<&mut Linha> {
        self.r.jogos.iter_mut().find(|l| l.chave == chave)
    }

    /// A linha de um port do catálogo do RecompLauncher.
    fn linha_do_port(&self, p: &rl::Port, instalados: &std::collections::HashSet<String>, indice: &Indice) -> Linha {
        let modo = p.modo();
        let mut l = Linha {
            chave: p.id.clone(),
            repo: p.repo.clone(),
            titulo: p.nome.clone(),
            plataforma: p.plataforma.clone(),
            nota: p.resumo.clone(),
            precisa: p.pede(),
            tem_ajustes: p.ajustes.is_some(),
            tag: p.tag.clone(),
            jogo: p.jogo.clone(),
            autor: p.autor.clone(),
            lancado: p.lancado.clone(),
            tamanho: p.tamanho.clone(),
            estrelas: p.estrelas,
            genero: p.genero.clone(),
            licenca: p.licenca.clone(),
            capa: p.capa.clone(),
            aviso: p.nota.clone(),
            passos: p.passos.clone(),
            precisa_copia: p.precisa_copia(),
            situacao_port: match (p.arquivado, p.situacao.as_str()) {
                (true, _) => "Projeto arquivado".into(),
                (_, "ended") => "Projeto encerrado".into(),
                (_, "paused") => "Projeto em pausa".into(),
                (_, "complete") => "Completo".into(),
                _ => String::new(),
            },
            modo: match modo {
                rl::Modo::Instalador => Modo::Instalador,
                rl::Modo::Preparo => Modo::Preparo,
                _ => Modo::Pacote,
            },
            ..Default::default()
        };
        if let rl::Modo::Fora(motivo) = modo {
            l.sem_windows = true;
            l.motivo = motivo.into();
        }
        // O disco só é lido para quem já foi instalado ou teve a cópia escolhida.
        if instalados.contains(&p.id.to_lowercase()) {
            let e = ler_estado(&p.id);
            l.construido = e.construido.clone();
            l.jogar = e.jogar.iter().filter(|j| Path::new(j).is_file() && !rl::e_instalador(Path::new(j))).map(|j| (p.nome.clone(), j.clone())).collect();
            if !l.jogar.is_empty() {
                let dir = pasta_do_port(&self.raiz, &p.id, &e.jogar);
                // O jogo que o instalador do projeto pôs em outra pasta não deixa rastro nesta.
                let fora = rl::so_por_rastro(p) && !e.jogar.iter().any(|j| Path::new(j).starts_with(&dir));
                l.falta_jogo = !fora && rl::falta_jogo(p, &dir, e.jogo_visto, e.instalado_em);
                if !fora && !l.falta_jogo && !e.jogo_visto && rl::so_por_rastro(p) && e.instalado_em > 0 && dir.is_dir() {
                    gravar_estado(&p.id, &Estado { jogo_visto: true, ..e.clone() });
                }
                l.espera_arquivos = l.falta_jogo && rl::pasta_de_espera(&dir).is_some();
            }
            if !e.jogo.is_empty() && Path::new(&e.jogo).exists() {
                l.copia = e.jogo;
                l.origem = "Você escolheu".into();
            }
        }
        /* A CÓPIA É PROCURADA PARA TODO PORT, e não só para os que a recebem do Tungsten.
         * Dois terços do catálogo pedem a cópia na janela do próprio jogo (ou do
         * instalador do projeto): para esses o caminho achado aparece na ficha e vai para
         * a área de transferência na hora em que a janela pede. */
        if l.copia.is_empty() && !l.sem_windows {
            if let Some((c, origem)) = indice.achar(p) {
                l.copia = c.to_string_lossy().into_owned();
                l.origem = origem;
            }
        }
        l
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
        let em_curso: HashMap<&str, &Linha> = antes.iter().filter(|l| l.construindo).map(|l| (l.chave.as_str(), l)).collect();
        // O que o catálogo do RecompLauncher sabe dos ports que já estavam na aba: a capa e os números.
        let por_repo: HashMap<String, &rl::Port> = self.ports.iter().map(|p| (p.repo.to_lowercase(), p)).collect();
        let mut linhas = Vec::new();
        for it in &self.itens {
            let e = ler_estado(&it.entrada.repo);
            let anterior = em_curso.get(it.entrada.repo.as_str()).copied();
            let mut l = Linha {
                chave: it.entrada.repo.clone(),
                modo: match &it.manifesto {
                    Some(m) if m.ocarina() => Modo::Ocarina,
                    Some(m) if m.pronto.is_some() => Modo::Pacote,
                    _ => Modo::Codigo,
                },
                repo: it.entrada.repo.clone(),
                titulo: it.entrada.title.clone(),
                plataforma: plataforma_por_extenso(&it.entrada.platform).to_string(),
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
            if let Some(p) = por_repo.get(&l.repo.to_lowercase()) {
                l.capa = p.capa.clone();
                l.estrelas = p.estrelas;
                l.autor = p.autor.clone();
                l.jogo = p.jogo.clone();
                l.lancado = p.lancado.clone();
                l.tamanho = p.tamanho.clone();
                l.genero = p.genero.clone();
                l.licenca = p.licenca.clone();
                if l.nota.is_empty() { l.nota = p.resumo.clone() }
            }
            if let Some(a) = anterior {
                l.construindo = true;
                l.passo = a.passo;
                l.etapa = a.etapa.clone();
                l.fracao = a.fracao;
            }
            linhas.push(l);
        }
        // O catálogo do RecompLauncher, menos o que a aba já tinha por conta própria.
        if !self.ports.is_empty() {
            let nossos: std::collections::HashSet<String> = self.itens.iter().map(|i| i.entrada.repo.to_lowercase()).collect();
            let instalados: std::collections::HashSet<String> = std::fs::read_dir(pasta().join("estado")).into_iter().flatten().flatten()
                .filter_map(|e| e.file_name().to_string_lossy().strip_suffix(".json").map(str::to_lowercase)).collect();
            let indice = Indice::novo(candidatos, &comuns);
            let mut vistos = std::collections::HashSet::new();
            for p in self.ports.iter().filter(|p| !nossos.contains(&p.repo.to_lowercase())) {
                if !vistos.insert(p.id.as_str()) { continue }
                let mut l = self.linha_do_port(p, &instalados, &indice);
                if let Some(a) = em_curso.get(p.id.as_str()) {
                    l.construindo = true;
                    l.passo = a.passo;
                    l.etapa = a.etapa.clone();
                    l.fracao = a.fracao;
                }
                linhas.push(l);
            }
        }
        for l in &mut linhas {
            l.busca = format!("{} {} {} {}", l.titulo, l.jogo, l.plataforma, l.autor).to_lowercase();
        }
        // Instalados primeiro; depois os mais conhecidos (as estrelas do projeto) e o nome.
        linhas.sort_by(|a, b| b.instalado().cmp(&a.instalado()).then(b.estrelas.cmp(&a.estrelas)).then_with(|| a.titulo.to_lowercase().cmp(&b.titulo.to_lowercase())));
        self.r.jogos = linhas;
        self.r.raiz = self.raiz.to_string_lossy().into_owned();
    }

    fn construir(&mut self, repo: String) {
        if self.tarefas.contains_key(&repo) || self.linha(&repo).is_some_and(|l| l.construindo) {
            return;
        }
        let Some(it) = self.itens.iter().find(|i| i.entrada.repo == repo).cloned() else { return self.construir_port(repo) };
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
                    gravar_estado(&repo, &Estado { jogo: copia, construido: tag, jogar, instalado_em: agora(), jogo_visto: false });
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
                gravar_estado(&repo, &Estado { jogo: copia, construido: tag, jogar, instalado_em: agora(), jogo_visto: false });
            }
            let _ = ev.send(Ev::Fim(repo, r));
        });
        self.tarefas.insert(chave, tarefa.abort_handle());
    }
}

impl Mundo {
    /// Instala um port do catálogo do RecompLauncher.
    fn construir_port(&mut self, chave: String) {
        let Some(p) = self.ports.iter().find(|p| p.id == chave).cloned() else { return };
        let copia = self.linha(&chave).map(|l| l.copia.clone()).unwrap_or_default();
        let falta = match p.modo() {
            rl::Modo::Fora(motivo) => Some(format!("{motivo}.")),
            _ if p.precisa_copia() && copia.is_empty() => Some(format!("Falta a cópia: {}.", p.pede())),
            _ => None,
        };
        if let Some(erro) = falta {
            if let Some(l) = self.linha(&chave) { l.erro = erro }
            return self.publicar();
        }
        if let Some(l) = self.linha(&chave) {
            l.construindo = true;
            l.passo = (0, 0);
            l.fracao = Some(0.0);
            l.etapa = "Procurando o pacote para Windows".into();
            l.erro.clear();
        }
        self.publicar();
        let (raiz, ev) = (self.raiz.clone(), self.ev.clone());
        let k = chave.clone();
        let tarefa = tokio::spawn(async move {
            // Já está na pasta, nesta versão, e só falta o jogo: põe a cópia no lugar sem baixar de novo.
            let e = ler_estado(&p.id);
            let onde = pasta_do_port(&raiz, &p.id, &e.jogar);
            let dir = raiz.join(&p.id);
            let so_o_jogo = e.construido == p.tag && !e.jogar.is_empty() && e.jogar.iter().all(|j| Path::new(j).is_file()) && rl::falta_jogo(&p, &onde, e.jogo_visto, e.instalado_em);
            let r = if so_o_jogo {
                rl::preparar_jogo(&p, &copia, &onde, &k, &ev).await.map(|()| gravar_estado(&p.id, &Estado { jogo: copia, ..e }))
            } else {
                rl::instalar(&p, &copia, &dir, &k, &ev).await.map(|f| gravar_estado(&p.id, &Estado { jogo: copia, construido: f.tag, jogar: f.jogar, instalado_em: agora(), jogo_visto: e.jogo_visto }))
            };
            let _ = ev.send(Ev::Fim(k, r));
        });
        self.tarefas.insert(chave, tarefa.abort_handle());
    }

    /// A pessoa disse onde está a cópia de um port do catálogo (ou, num port com
    /// instalador próprio, onde ele pôs o jogo). Devolve o erro para a linha.
    fn caminho_do_port(&mut self, p: &rl::Port, caminho: &str) -> String {
        let dir = self.raiz.join(&p.id);
        if p.modo() == rl::Modo::Instalador && !p.precisa_copia() {
            if !Path::new(caminho).exists() {
                return "Esse caminho não existe.".into();
            }
            return match rl::adotar(p, &dir, caminho) {
                Some(f) => { gravar_estado(&p.id, &Estado { jogo: caminho.into(), construido: f.tag, jogar: f.jogar, instalado_em: agora(), jogo_visto: true }); String::new() }
                // Não é onde o jogo foi instalado: é a cópia, para o instalador do projeto.
                None if p.confere_copia(Path::new(caminho)).is_ok() && Path::new(caminho).is_file() => {
                    let mut e = ler_estado(&p.id);
                    e.jogo = caminho.to_string();
                    gravar_estado(&p.id, &e);
                    String::new()
                }
                None => format!("Não achei {} nessa pasta.", if p.depois.is_empty() { "o jogo" } else { &p.depois }),
            };
        }
        let mut e = ler_estado(&p.id);
        e.jogo = caminho.to_string();
        gravar_estado(&p.id, &e);
        p.confere_copia(Path::new(caminho)).err().unwrap_or_default()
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
    let (Some(out), Some(err)) = (filho.stdout.take(), filho.stderr.take()) else { return Err("sem saída do setup".into()) };
    let ultimas = Arc::new(Mutex::new(Vec::<String>::new()));
    let ler = |fluxo: Box<dyn tokio::io::AsyncRead + Unpin + Send>, repo: String, ev: mpsc::UnboundedSender<Ev>, log: PathBuf, ultimas: Arc<Mutex<Vec<String>>>| async move {
        use std::io::Write;
        let (mut leitor, mut buf) = (tokio::io::BufReader::new(fluxo), Vec::new());
        let mut arq = std::fs::OpenOptions::new().create(true).append(true).open(&log).ok();
        while let Some(l) = proxima_linha(&mut leitor, &mut buf).await {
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
    let ports_guardados: GuardadoPorts = std::fs::read(pasta().join("recomplauncher.json")).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
    // O catálogo guardado por uma versão que ainda não lia os ajustes dos ports: vale como vencido.
    let mut ports_quando = if ports_guardados.ports.iter().any(|p| p.ajustes.is_some()) { ports_guardados.quando } else { 0 };
    let mut m = Mundo { partilha, r: Retrato::default(), itens, raiz: pasta().join("jogos"), builds: HashMap::new(), tarefas: HashMap::new(), ev: ev_tx.clone(),
        ports: ports_guardados.ports, sujo: false };
    let mut candidatos: Vec<(String, PathBuf)> = Vec::new();
    let mut baixando = false;
    let mut baixando_ports = false;
    let mut relogio = tokio::time::interval(std::time::Duration::from_millis(120));
    relogio.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
    loop {
        tokio::select! {
            _ = relogio.tick(), if m.sujo => {
                m.sujo = false;
                m.publicar();
            }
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
                        // O catálogo do RecompLauncher tem a validade dele: um endereço só, sem o limite do GitHub.
                        if (atualizar || m.ports.is_empty() || agora().saturating_sub(ports_quando) > VALIDADE) && !baixando_ports {
                            baixando_ports = true;
                            m.r.carregando = true;
                            let (antes, ev) = (m.ports.clone(), ev_tx.clone());
                            tokio::spawn(async move {
                                let _ = ev.send(Ev::Ports(rl::baixar(&http(), &antes).await));
                            });
                        }
                        m.publicar();
                    }
                    Comando::Caminho(repo, caminho) => {
                        let caminho = caminho.trim().trim_matches('"').to_string();
                        if let Some(p) = m.ports.iter().find(|p| p.id == repo).cloned().filter(|_| !m.itens.iter().any(|i| i.entrada.repo == repo)) {
                            let erro = m.caminho_do_port(&p, &caminho);
                            m.montar(&candidatos);
                            if let Some(l) = m.linha(&repo) { l.erro = erro }
                            m.publicar();
                            continue;
                        }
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
                    Comando::CopiaBaixada(chave, alvo) => {
                        let alvo = PathBuf::from(alvo);
                        if let Some(p) = m.ports.iter().find(|p| p.id == chave).cloned().filter(|_| !m.itens.iter().any(|i| i.entrada.repo == chave)) {
                            let erro = match copia_baixada(&p, &alvo) {
                                Some(c) => m.caminho_do_port(&p, &c.to_string_lossy()),
                                None => format!("O download terminou em {}, mas não achei ali a cópia que o port lê ({}). Aperte A para dizer onde ela está.", alvo.display(), p.pede()),
                            };
                            m.montar(&candidatos);
                            if erro.is_empty() {
                                m.construir(chave);
                            } else if let Some(l) = m.linha(&chave) {
                                l.erro = erro;
                            }
                        } else {
                            // Os ports antigos da aba conferem a cópia na remontagem.
                            let mut e = ler_estado(&chave);
                            e.jogo = alvo.to_string_lossy().into_owned();
                            gravar_estado(&chave, &e);
                            m.montar(&candidatos);
                            if m.linha(&chave).is_some_and(|l| !l.copia.is_empty()) {
                                m.construir(chave);
                            }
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
                            l.fracao = None;
                        }
                        m.sujo = true;
                    }
                    Ev::Fracao(chave, f, texto) => {
                        if let Some(l) = m.linha(&chave) {
                            l.fracao = Some(f);
                            if !texto.is_empty() { l.etapa = texto }
                        }
                        m.sujo = true;
                    }
                    Ev::Ports(novos) => {
                        baixando_ports = false;
                        match novos {
                            Some(ports) => {
                                ports_quando = agora();
                                let _ = std::fs::create_dir_all(pasta());
                                if let Ok(j) = serde_json::to_vec(&GuardadoPorts { quando: ports_quando, ports: ports.clone() }) {
                                    let _ = std::fs::write(pasta().join("recomplauncher.json"), j);
                                }
                                m.ports = ports;
                            }
                            None if m.ports.is_empty() => m.r.aviso = "Sem conexão com o catálogo do RecompLauncher: só os ports da própria aba.".into(),
                            None => {}
                        }
                        m.r.carregando = baixando;
                        m.montar(&candidatos);
                        m.publicar();
                    }
                    Ev::Linha(repo, texto) => {
                        // Sem `[n/N]`, a última linha útil mostra que algo anda.
                        if let Some(l) = m.linha(&repo) {
                            if l.passo.1 == 0 { l.etapa = texto; }
                        }
                        m.sujo = true;
                    }
                    Ev::Fim(repo, r) => {
                        m.builds.remove(&repo);
                        m.tarefas.remove(&repo);
                        m.montar(&candidatos);
                        if let Some(l) = m.linha(&repo) {
                            l.construindo = false;
                            l.fracao = None;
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
                        m.r.carregando = baixando_ports;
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
    fn as_fontes_oferecem_a_copia_da_plataforma_primeiro() {
        let op = |t: &str| crate::sources::DownloadOption { title: t.into(), uri: format!("magnet:?xt={t}"), source_name: "F".into(), ..Default::default() };
        let catalogo = vec![
            crate::sources::Entry { title: "Sonic Unleashed".into(), options: vec![op("Sonic Unleashed [FitGirl Repack]"), op("Sonic Unleashed (Xbox 360) [ISO]")], ..Default::default() },
            crate::sources::Entry { title: "Sonic Generations".into(), options: vec![op("Sonic Generations v1.0")], ..Default::default() },
            crate::sources::Entry { title: "Zelda".into(), options: vec![op("The Legend of Zelda: Ocarina of Time (2026) [NUP]"), op("The Legend of Zelda Majoras Mask")], ..Default::default() },
        ];
        let f = Fontes::novo(&catalogo);
        let o = f.ofertas("Sonic Unleashed", "Xbox 360", &catalogo);
        assert_eq!(o.iter().map(|o| o.title.as_str()).collect::<Vec<_>>(), ["Sonic Unleashed (Xbox 360) [ISO]", "Sonic Unleashed [FitGirl Repack]"]);
        let o = f.ofertas("The Legend of Zelda: Ocarina of Time", "Nintendo Switch 2", &catalogo);
        assert_eq!(o.len(), 1);
        assert!(o[0].title.contains("[NUP]") && o[0].uri.starts_with("magnet:"));
        assert!(f.ofertas("Banjo-Kazooie", "Nintendo 64", &catalogo).is_empty());
    }

    /// As fontes cadastradas neste PC, de verdade: `VITRINE_JOGOS="Jogo|Plataforma;..."`.
    #[test]
    #[ignore]
    fn fontes_de_verdade() {
        let fontes = crate::sources::Catalogue::open().all_cached();
        let catalogo = crate::sources::group_by_game(&fontes, None);
        let f = Fontes::novo(&catalogo);
        println!("{} fontes · {} jogos · {} opções", fontes.len(), catalogo.len(), f.nomes.len());
        for s in &fontes { println!("  fonte {} · {} títulos", s.name, s.downloads.len()) }
        let pedidos = std::env::var("VITRINE_JOGOS").unwrap_or_else(|_| "Sonic Unleashed|Xbox 360;Skate 3|Xbox 360;The Legend of Zelda: Ocarina of Time|Nintendo Switch 2".into());
        for pedido in pedidos.split(';') {
            let (jogo, plataforma) = pedido.split_once('|').unwrap_or((pedido, ""));
            let agora = std::time::Instant::now();
            let o = f.ofertas(jogo, plataforma, &catalogo);
            println!("{jogo} ({plataforma}): {} ofertas em {:?}", o.len(), agora.elapsed());
            for o in o.iter().take(6) { println!("    {} · {} · {} · {}", o.title, o.source, o.size, o.uri.chars().take(28).collect::<String>()) }
        }
    }

    #[test]
    fn a_copia_baixada_e_achada_dentro_da_pasta_da_fila() {
        let d = std::env::temp_dir().join(format!("vitrine-recomp-baixada-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(d.join("Jogo [NUP]").join("dentro")).unwrap();
        std::fs::write(d.join("Jogo [NUP]").join("leia.txt"), b"x").unwrap();
        std::fs::write(d.join("Jogo [NUP]").join("dentro").join("jogo.nup"), vec![0u8; 64]).unwrap();
        std::fs::write(d.join("Jogo [NUP]").join("dentro").join("update.nsp"), vec![0u8; 8]).unwrap();
        let p = rl::Port { plataforma: "Nintendo Switch 2".into(), aceita: "file".into(), ..Default::default() };
        assert_eq!(copia_baixada(&p, &d.join("Jogo [NUP]")), Some(d.join("Jogo [NUP]").join("dentro").join("jogo.nup")));
        // A fila às vezes entrega um arquivo da pasta: a busca é na pasta dele.
        assert_eq!(copia_baixada(&p, &d.join("Jogo [NUP]").join("leia.txt")), Some(d.join("Jogo [NUP]").join("dentro").join("jogo.nup")));
        let n64 = rl::Port { plataforma: "Nintendo 64".into(), aceita: "file".into(), ..Default::default() };
        assert_eq!(copia_baixada(&n64, &d.join("Jogo [NUP]")), None);
        let _ = std::fs::remove_dir_all(&d);
    }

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

    /// Uma linha em página 850 no meio da saída não para a leitura (o `lines()` parava, e
    /// o setup ficava escrevendo num cano fechado).
    #[test]
    fn saida_fora_de_utf8_nao_para_a_leitura() {
        let rt = tokio::runtime::Builder::new_current_thread().build().unwrap();
        let linhas = rt.block_on(async {
            let dados: &[u8] = b"[1/3] Baixando\r\nN\xc6o achei o cl.exe\r\n[2/3] Compilando\nfim";
            let (mut leitor, mut buf, mut v) = (tokio::io::BufReader::new(dados), Vec::new(), Vec::new());
            while let Some(l) = proxima_linha(&mut leitor, &mut buf).await {
                v.push(l);
            }
            v
        });
        assert_eq!(linhas, ["[1/3] Baixando", "N\u{FFFD}o achei o cl.exe", "[2/3] Compilando", "fim"]);
        assert_eq!(passo_da_linha(&linhas[2]), Some((2, 3, "Compilando".into())));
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
        // Com a entrada da pasta gravada no zip (`Jogo-1.0/`), ela sai do mesmo jeito.
        let com_entrada = {
            use std::io::Write;
            let mut buf = std::io::Cursor::new(Vec::new());
            {
                let mut z = zip::ZipWriter::new(&mut buf);
                z.add_directory("Jogo-1.0/", zip::write::SimpleFileOptions::default()).unwrap();
                z.start_file("Jogo-1.0/jogo.exe", zip::write::SimpleFileOptions::default()).unwrap();
                z.write_all(b"MZ").unwrap();
                z.finish().unwrap();
            }
            buf.into_inner()
        };
        abrir_zip_plano(&com_entrada, &base.join("entrada")).unwrap();
        assert!(base.join("entrada/jogo.exe").is_file(), "a entrada da pasta de cima não a deixa no caminho");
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
    fn a_copia_certa_para_cada_port_do_catalogo() {
        assert_eq!(distintivas("The Legend of Zelda: Ocarina of Time"), ["ocarina", "time"]);
        assert_eq!(distintivas("Dragon Ball Z: Budokai Tenkaichi 3"), ["budokai", "tenkaichi", "3"]);
        assert_eq!(distintivas("Banjo-Kazooie"), ["banjo", "kazooie"]);
        assert_eq!(distintivas("The Legend of Zelda: Majora's Mask"), ["majoras", "mask"]);
        let base = std::env::temp_dir().join(format!("vitrine-recomp-indice-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(base.join("roms")).unwrap();
        for n in ["roms/Legend of Zelda, The - Ocarina of Time (USA).z64", "roms/Legend of Zelda, The - Majora's Mask (USA).z64",
            "Zelda Ocarina of Time NS2.nup", "roms/Budokai Tenkaichi 2 (USA).iso", "leia.txt"] {
            std::fs::write(base.join(n), b"x").unwrap();
        }
        std::fs::create_dir_all(base.join("Bloodborne")).unwrap();
        std::fs::write(base.join("Bloodborne/eboot.bin"), b"x").unwrap();
        let candidatos = vec![("Bloodborne".to_string(), base.join("Bloodborne")), ("Outro Jogo".to_string(), base.join("roms"))];
        let i = Indice::novo(&candidatos, &[base.clone()]);
        assert_eq!(i.arquivos.len(), 5, "só o que tem cara de ROM ou disco (o eboot.bin conta, o leia.txt não)");
        let port = |jogo: &str, plataforma: &str, aceita: &str, contem: &[&str]| rl::Port {
            jogo: jogo.into(), plataforma: plataforma.into(), aceita: aceita.into(), contem: contem.iter().map(|c| c.to_string()).collect(), ..Default::default() };
        let nome = |a: Option<(PathBuf, String)>| a.map(|(p, _)| p.file_name().unwrap().to_string_lossy().into_owned());
        // A mesma história em duas plataformas: cada port pega a cópia da sua.
        assert_eq!(nome(i.achar(&port("The Legend of Zelda: Ocarina of Time", "Nintendo 64", "file", &[]))).as_deref(), Some("Legend of Zelda, The - Ocarina of Time (USA).z64"));
        assert_eq!(nome(i.achar(&port("The Legend of Zelda: Ocarina of Time", "Nintendo Switch 2", "file", &[]))).as_deref(), Some("Zelda Ocarina of Time NS2.nup"));
        assert_eq!(nome(i.achar(&port("The Legend of Zelda: Majora's Mask", "Nintendo 64", "file", &[]))).as_deref(), Some("Legend of Zelda, The - Majora's Mask (USA).z64"));
        assert_eq!(i.achar(&port("Dragon Ball Z: Budokai Tenkaichi 3", "PlayStation 2", "iso", &[])), None, "o 2 não é o 3");
        // Pasta de jogo instalado: só com o arquivo que o port procura.
        assert_eq!(nome(i.achar(&port("Bloodborne", "PlayStation 4", "folder", &["eboot.bin"]))).as_deref(), Some("Bloodborne"));
        assert_eq!(i.achar(&port("Bloodborne", "PlayStation 4", "folder", &["param.sfo"])), None);
        let _ = std::fs::remove_dir_all(&base);
    }

    /// Baixa o catálogo de verdade do RecompLauncher e confere o Hookshot (o manifesto
    /// vem do repositório dele). `-- --ignored catalogo_de_verdade --nocapture`.
    #[test]
    #[ignore]
    fn catalogo_de_verdade() {
        let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        let ports = rt.block_on(rl::baixar(&http(), &[])).expect("o catálogo");
        let conta = |m: fn(&rl::Modo) -> bool| ports.iter().filter(|p| m(&p.modo())).count();
        println!("{} ports · prontos {} · instalador {} · preparo {} · fora {}", ports.len(),
            conta(|m| *m == rl::Modo::Pronto), conta(|m| *m == rl::Modo::Instalador), conta(|m| *m == rl::Modo::Preparo), conta(|m| matches!(m, rl::Modo::Fora(_))));
        println!("precisam da cópia antes: {} · com capa: {}", ports.iter().filter(|p| p.precisa_copia()).count(), ports.iter().filter(|p| !p.capa.is_empty()).count());
        assert!(ports.len() > 1000);
        let h = ports.iter().find(|p| p.id == "hookshot").expect("Hookshot");
        println!("hookshot {} {} {} · {:?} · {}", h.tag, h.arquivo, h.sha256, h.modo(), h.pede());
        assert_eq!(h.repo, "NotRexed/Hookshot");
        assert!(h.modo() == rl::Modo::Preparo && h.precisa_copia(), "o manifesto do repositório traz o preparo");
        assert!(!h.capa.is_empty());
    }

    /// Instala de verdade um port pronto do catálogo (baixa o pacote real, confere o
    /// SHA-256, abre e acha o executável). `-- --ignored port_de_verdade --nocapture`;
    /// `VITRINE_PORT=<id>` escolhe outro.
    #[test]
    #[ignore]
    fn port_de_verdade() {
        let id = std::env::var("VITRINE_PORT").unwrap_or_else(|_| "banjorecomp".into());
        let raiz = std::env::temp_dir().join(format!("vitrine-rl-real-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&raiz);
        let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        let ports = rt.block_on(rl::baixar(&http(), &[])).expect("o catálogo");
        let p = ports.iter().find(|p| p.id == id).expect("o port");
        println!("{} {} · {} · {:?} · precisa da cópia: {}", p.nome, p.tag, if p.arquivo.is_empty() { &p.glob } else { &p.arquivo }, p.modo(), p.precisa_copia());
        let (tx, mut rx) = mpsc::unbounded_channel();
        let dir = raiz.join(&p.id);
        // `VITRINE_COPIA=<caminho>`: a cópia, para os ports que a pedem antes.
        let copia = std::env::var("VITRINE_COPIA").unwrap_or_default();
        let feito = rt.block_on(rl::instalar(p, &copia, &dir, &p.id, &tx));
        drop(tx);
        let mut ditos: Vec<String> = Vec::new();
        while let Ok(e) = rx.try_recv() {
            if let Ev::Fracao(_, f, texto) = e { ditos.push(format!("{:.0}% {texto}", f * 100.0)); }
        }
        ditos.dedup_by(|a, b| a.split(':').next() == b.split(':').next());
        for d in ditos.iter().rev().take(12).rev() { println!("andamento: {d}"); }
        let feito = feito.expect("instalação");
        println!("tag {} · jogar {:?}", feito.tag, feito.jogar);
        assert!(feito.jogar.iter().all(|j| Path::new(j).is_file()) && !feito.jogar.is_empty());
        let receita = rl::receita(&feito.jogar[0]).expect("a receita de abrir");
        println!("receita {receita:?}");
        let _ = std::fs::remove_file(rl::arquivo_receita(&feito.jogar[0]));
        assert!(!dir.join(".baixando").exists() && !dir.join(".abrindo").exists());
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

    /// Manifesto da internet com a lista de setup vazia não vira comando (era `args[0]`).
    #[test]
    fn manifesto_com_setup_vazio_nao_tem_comando() {
        let j = r#"{"title":"X","repo":"a/b","game":{"name":"ROM","files":["*.z64"]},"setup":{"windows":[]},"play":"x"}"#;
        let m: Manifesto = serde_json::from_str(j).unwrap();
        assert!(m.comando().is_none());
    }
}
