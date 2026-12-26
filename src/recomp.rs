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
use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use tokio::sync::mpsc;

mod ocarina;
mod achar;
mod ajustes;
mod disco;
mod entradas;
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
    let do_port = pasta_propria(Path::new(raiz), chave, &[jogar.to_string()]);
    let exe = Path::new(jogar);
    let install = if dentro(exe, &do_port) || jogar.is_empty() { do_port } else { exe.parent().map(Path::to_path_buf).unwrap_or(do_port) };
    let mut folha = FolhaAjustes::abrir(titulo, perfil, &install, ajustes_de_linha(chave));
    if !jogar.is_empty() {
        folha.resolvidos_em = Some(rl::arquivo_args(jogar));
    }
    Some(folha)
}

/// As escolhas da pessoa nos ajustes de linha de comando de um port.
fn ajustes_de_linha(chave: &str) -> PathBuf {
    pasta().join("ajustes").join(format!("{}.json", nome_repo(chave)))
}

/// A atualização pode trocar o programa de jogar, e os argumentos escolhidos ficam guardados pelo
/// nome dele: sem isto, os ajustes de linha de comando sumiam a cada versão nova.
fn refazer_args(p: &rl::Port, jogar: &str) {
    let escolhas = ajustes_de_linha(&p.id);
    let Some(perfil) = p.ajustes.as_ref().and_then(ajustes::ler).filter(|_| escolhas.is_file()) else { return };
    if let Ok(j) = serde_json::to_vec(&ajustes::argumentos(&perfil, &escolhas)) {
        let _ = crate::update_store::atomic(&rl::arquivo_args(jogar), &j);
    }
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

/// A forma de `rl::Port` no disco. Muda quando a leitura do catálogo passa a guardar outras
/// coisas: o que uma versão antiga gravou vale para mostrar, mas é pedido de novo.
const FORMATO_PORTS: u32 = 2;

/// O catálogo do RecompLauncher como fica guardado.
#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct GuardadoPorts {
    formato: u32,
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
    /// Os outros arquivos que o port pede (a atualização, o segundo disco, as chaves): o nome da
    /// entrada no perfil → onde está.
    arquivos: BTreeMap<String, String>,
    /// Quem é o port, para a linha dele continuar se ele sair do catálogo.
    nome: String,
    do_jogo: String,
    plataforma: String,
    capa: String,
    repo: String,
}

impl Estado {
    /// Há uma versão instalada, e o programa de jogar ainda está lá.
    fn instalado(&self) -> bool {
        !self.construido.is_empty() && self.jogar.iter().any(|j| Path::new(j).is_file())
    }
    fn identificar(&mut self, p: &rl::Port) {
        self.nome = p.nome.clone();
        self.do_jogo = p.jogo.clone();
        self.plataforma = p.plataforma.clone();
        self.capa = p.capa.clone();
        self.repo = p.repo.clone();
    }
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
    /// Além da cópia, ainda falta este arquivo (a atualização, o segundo disco, as chaves).
    pub falta_arquivo: String,
    /// Os outros arquivos já dados: (o que é, onde está).
    pub arquivos: Vec<(String, String)>,
    /// O que o preparo instala com o aceite de quem instala (ferramentas com licença própria).
    pub aceites: Vec<String>,
    /// Instalado, o jogo recebe o caminho da cópia a cada abertura.
    pub joga_com_copia: bool,
    /// A cópia que a pessoa escolheu e que não está mais lá.
    pub copia_sumiu: String,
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
    /// A última instalação foi cancelada pela pessoa: não é uma falha.
    pub fn cancelada(&self) -> bool {
        self.erro == rl::PAROU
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

/// Onde procurar a cópia no que a fila entregou. Um arquivo solto na própria pasta de downloads
/// (`limite`) não diz nada dos vizinhos: ali a procura pegaria o jogo de outro download.
fn onde_procurar(alvo: &Path, limite: &Path) -> Vec<PathBuf> {
    let raiz = if alvo.is_dir() { Some(alvo) } else { alvo.parent().filter(|p| !mesmo_caminho(p, limite)) };
    raiz.map(|r| subpastas(r, 4, 600)).unwrap_or_default()
}

/// A cópia dentro do que as fontes baixaram: `alvo` é o arquivo ou a pasta que a fila
/// entregou. Para um port que lê um arquivo, o maior com a extensão da plataforma (o .cue antes
/// das faixas dele); para um que lê uma pasta, a primeira que tem o que ele procura.
fn copia_baixada(p: &rl::Port, alvo: &Path, limite: &Path) -> Option<PathBuf> {
    let exts = extensoes_do_port(p);
    let da_plataforma = |c: &Path| c.extension().is_some_and(|e| exts.contains(&e.to_string_lossy().to_lowercase().as_str()));
    if alvo.is_file() && p.quer_arquivo() && da_plataforma(alvo) {
        return Some(alvo.to_path_buf());
    }
    let pastas = onde_procurar(alvo, limite);
    if p.quer_arquivo() {
        let mut achados: Vec<PathBuf> = pastas.iter().flat_map(|d| std::fs::read_dir(d).into_iter().flatten().flatten())
            .map(|e| e.path()).filter(|c| c.is_file() && da_plataforma(c)).collect();
        let indice = |c: &Path| c.extension().is_some_and(|e| e.eq_ignore_ascii_case("cue") || e.eq_ignore_ascii_case("gdi"));
        achados.sort_by_key(|c| (!indice(c), std::cmp::Reverse(c.metadata().map(|m| m.len()).unwrap_or(0))));
        if let Some(c) = achados.iter().find(|c| p.confere_copia(c).is_ok()).or(achados.first()) {
            return Some(c.clone());
        }
    }
    if p.quer_pasta() {
        // Sem nada para conferir, a pasta que a fila entregou é a melhor aposta.
        return pastas.iter().find(|d| p.confere_pasta() && p.confere_copia(d).is_ok()).cloned()
            .or_else(|| pastas.first().filter(|_| !p.confere_pasta()).cloned());
    }
    None
}

/// O mesmo, para os ports da própria aba: a pasta (ou o arquivo) que tem o que a build pede.
fn copia_baixada_item(m: &Manifesto, alvo: &Path, limite: &Path) -> Option<PathBuf> {
    if m.ocarina() && alvo.is_file() {
        if let Ok(c) = ocarina::copia(alvo) { return Some(c) }
    }
    if let Some(d) = onde_procurar(alvo, limite).into_iter().find_map(|d| if m.ocarina() { ocarina::copia(&d).ok() } else { confere(&d, &m.game.files).then_some(d) }) {
        return Some(d);
    }
    let nome = alvo.file_name()?.to_string_lossy().into_owned();
    (alvo.is_file() && curingas(&m.game.files).iter().any(|c| casa(c, &nome)) && alvo.parent().is_some_and(|d| confere(d, &m.game.files))).then(|| alvo.to_path_buf())
}

/// Os downloads pedidos às fontes que ainda não chegaram: endereço → port. Em disco, para
/// o port ser instalado mesmo que o jogo termine de baixar noutra abertura do Tungsten.
pub fn esperas() -> HashMap<String, String> {
    std::fs::read(pasta().join("baixando.json")).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
}

pub fn gravar_esperas(e: &HashMap<String, String>) {
    guardar(&pasta().join("baixando.json"), &serde_json::to_vec(e).unwrap_or_default());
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
            crate::prioridade::abaixo_da_tela();
            let Ok(rt) = tokio::runtime::Builder::new_multi_thread().worker_threads(2).thread_name("vitrine-recomp-rt").on_thread_start(crate::prioridade::abaixo_da_tela).enable_all().build() else { return };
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

/// Nos testes, uma pasta só deles: o estado e as receitas de verdade da pessoa não são tocados.
#[cfg(test)]
fn pasta() -> PathBuf {
    std::env::temp_dir().join(format!("vitrine-recomp-dados-{}", std::process::id()))
}

#[cfg(not(test))]
fn pasta() -> PathBuf {
    std::env::var_os("LOCALAPPDATA").map(PathBuf::from).unwrap_or_else(std::env::temp_dir).join("Vitrine").join("recomp")
}

fn arquivo_estado(repo: &str) -> PathBuf {
    pasta().join("estado").join(format!("{}.json", nome_repo(repo)))
}

fn nome_repo(repo: &str) -> &str {
    repo.rsplit('/').next().unwrap_or(repo)
}

/// Grava um arquivo do serviço inteiro ou não grava: desligar o PC no meio da escrita deixava o
/// estado vazio, e o port instalado voltava a "não instalado".
fn guardar(p: &Path, dados: &[u8]) {
    if let Some(d) = p.parent() {
        let _ = std::fs::create_dir_all(d);
    }
    if let Err(e) = crate::update_store::atomic(p, dados) {
        eprintln!("recomp: não gravou {}: {e}", p.display());
    }
}

fn normal(p: &Path) -> String {
    p.to_string_lossy().replace('/', "\\").trim_end_matches('\\').to_lowercase()
}

fn mesmo_caminho(a: &Path, b: &Path) -> bool {
    normal(a) == normal(b)
}

/// `p` está dentro de `dir`, em qualquer caixa.
fn dentro(p: &Path, dir: &Path) -> bool {
    normal(p).starts_with(&format!("{}\\", normal(dir)))
}

/// A pasta que o Tungsten fez para este port. A dos downloads pode ter mudado depois da
/// instalação: aí vale a de antes (`…\Recomp\<id>`, acima do programa de jogar), e a atualização
/// entra por cima dela em vez de deixar os saves para trás.
fn pasta_propria(raiz: &Path, id: &str, jogar: &[String]) -> PathBuf {
    let aqui = raiz.join(id);
    if jogar.iter().any(|j| dentro(Path::new(j), &aqui)) {
        return aqui;
    }
    let base = raiz.file_name().map(|n| n.to_string_lossy().to_lowercase()).unwrap_or_default();
    let nome = |p: Option<&Path>| p.and_then(Path::file_name).map(|n| n.to_string_lossy().to_lowercase()).unwrap_or_default();
    jogar.iter().filter(|j| Path::new(j).is_file())
        .find_map(|j| Path::new(j).ancestors().skip(1).find(|a| nome(Some(a)) == id.to_lowercase() && nome(a.parent()) == base)).map(Path::to_path_buf)
        .unwrap_or(aqui)
}

/// A pasta em que o port está de verdade: a que o Tungsten fez ou, no que o instalador do projeto
/// pôs em outro lugar, a de mesmo nome acima do programa de jogar.
fn pasta_do_port(raiz: &Path, id: &str, jogar: &[String]) -> PathBuf {
    let aqui = pasta_propria(raiz, id, jogar);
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
    if let Ok(j) = serde_json::to_vec_pretty(e) {
        guardar(&arquivo_estado(repo), &j);
    }
}

/// Muda o estado que está no disco AGORA: durante uma instalação de uma hora, a pessoa pode ter
/// dito onde está outra cópia, e gravar o estado lido no começo a apagava.
fn mudar_estado(repo: &str, f: impl FnOnce(&mut Estado)) {
    let mut e = ler_estado(repo);
    f(&mut e);
    gravar_estado(repo, &e);
}

/// Os ports com estado guardado: (id, estado).
fn estados() -> Vec<(String, Estado)> {
    std::fs::read_dir(pasta().join("estado")).into_iter().flatten().flatten()
        .filter_map(|e| e.file_name().to_string_lossy().strip_suffix(".json").map(str::to_string)).map(|id| { let e = ler_estado(&id); (id, e) }).collect()
}

/// Os ports instalados: o nome do estado, o do jogo, a pasta e o que se abre.
pub fn no_disco(raizes: &[PathBuf]) -> Vec<(String, String, PathBuf, Vec<String>)> {
    estados().into_iter().filter(|(_, e)| e.instalado()).filter_map(|(id, e)| {
        let pasta = raizes.iter().map(|r| pasta_do_port(&r.join("Recomp"), &id, &e.jogar)).find(|p| p.is_dir())?;
        Some((id.clone(), if e.nome.is_empty() { id } else { e.nome }, pasta, e.jogar))
    }).collect()
}

/// O port que abre por este executável: o nome do jogo original, o console dele e a capa do
/// catálogo (vazios quando o estado não guardou).
pub fn do_executavel(exe: &str) -> Option<(String, String, String)> {
    estados().into_iter().find(|(_, e)| e.jogar.iter().any(|j| j.eq_ignore_ascii_case(exe))).map(|(_, e)| (e.do_jogo, e.plataforma, e.capa))
}

/// A pasta do port foi apagada: a aba volta a oferecer a instalação, com a cópia já escolhida.
pub fn saiu_do_disco(id: &str) {
    mudar_estado(id, |e| { e.construido.clear(); e.jogar.clear(); e.instalado_em = 0; });
}

/// O PORT INSTALADO QUE SAIU DO CATÁLOGO CONTINUA NA ABA E NA BIBLIOTECA. O catálogo do
/// RecompLauncher tira ports (o Hookshot saiu em dezembro de 2026): sem isto, um jogo instalado
/// e funcionando sumia da biblioteca na atualização seguinte do catálogo.
fn manter_instalados(ports: &mut Vec<rl::Port>, antes: &[rl::Port], estados: &[(String, Estado)], itens: &[Item], em_curso: &dyn Fn(&str) -> bool) {
    ports.retain(|p| !p.fora);
    let dos_itens: std::collections::HashSet<String> = itens.iter().map(|i| nome_repo(&i.entrada.repo).to_lowercase()).collect();
    for p in antes.iter().filter(|p| em_curso(&p.id)) {
        if !ports.iter().any(|x| x.id == p.id) { ports.push(p.clone()) }
    }
    for (id, e) in estados.iter().filter(|(_, e)| e.instalado()) {
        if dos_itens.contains(&id.to_lowercase()) || ports.iter().any(|p| p.id.eq_ignore_ascii_case(id)) {
            continue;
        }
        let mut p = antes.iter().find(|p| p.id.eq_ignore_ascii_case(id)).cloned().unwrap_or_else(|| rl::Port {
            id: id.clone(),
            nome: if e.nome.is_empty() { nome_do_id(id) } else { e.nome.clone() },
            jogo: e.do_jogo.clone(),
            plataforma: e.plataforma.clone(),
            capa: e.capa.clone(),
            repo: e.repo.clone(),
            ..Default::default()
        });
        p.fora = true;
        p.tag = e.construido.clone();
        ports.push(p);
    }
}

/// "dbz-burst-limit" → "Dbz Burst Limit": o nome de um port de que só ficou o id.
fn nome_do_id(id: &str) -> String {
    id.split(['-', '_', '.']).filter(|p| !p.is_empty()).map(|p| {
        let mut c = p.chars();
        c.next().map(|i| i.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
    }).collect::<Vec<_>>().join(" ")
}

/// Os arquivos da pessoa para um port: a cópia do jogo e os outros que ele pede.
fn copias_de(p: &rl::Port, copia: &str, e: &Estado) -> entradas::Copias {
    let mut c: entradas::Copias = e.arquivos.iter().filter(|(_, a)| Path::new(a).exists()).map(|(id, a)| (id.clone(), PathBuf::from(a))).collect();
    if !copia.is_empty() {
        c.insert(p.id_da_copia().to_string(), PathBuf::from(copia));
    }
    c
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
            // `autorun.in[f]`: um caractere da lista.
            (Some('['), Some(c)) if p.iter().position(|x| *x == ']').is_some_and(|f| f > 1) => {
                let fim = p.iter().position(|x| *x == ']').unwrap_or(1);
                p[1..fim].iter().any(|x| x.eq_ignore_ascii_case(c)) && ir(&p[fim + 1..], &n[1..])
            }
            (Some(a), Some(b)) => a.eq_ignore_ascii_case(b) && ir(&p[1..], &n[1..]),
            _ => false,
        }
    }
    let p: Vec<char> = padrao.chars().collect();
    let n: Vec<char> = nome.chars().collect();
    ir(&p, &n)
}

fn tem_curinga(s: &str) -> bool {
    s.contains(['*', '?', '['])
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
    let a = sem_apostrofo(arquivo).to_lowercase();
    let ps = palavras(&sem_apostrofo(titulo));
    !ps.is_empty() && ps.iter().filter(|p| a.contains(p.as_str())).count() * 2 >= ps.len().max(1)
}

/// Os arquivos soltos que a build aceita (curingas: `*.z64`, `*.iso`...).
fn curingas(files: &[String]) -> Vec<String> {
    files.iter().flat_map(|i| i.split('|')).map(str::trim).filter(|a| tem_curinga(a) && !a.contains('/')).map(str::to_string).collect()
}

/// Uma pasta do Windows onde ela está de verdade: em português o nome no disco é o mesmo, mas a
/// pessoa pode tê-la movido para outro disco ou para o OneDrive.
fn conhecida(id: &windows::core::GUID) -> Option<PathBuf> {
    use windows::Win32::System::Com::CoTaskMemFree;
    use windows::Win32::UI::Shell::{SHGetKnownFolderPath, KF_FLAG_DEFAULT};
    unsafe {
        let p = SHGetKnownFolderPath(id, KF_FLAG_DEFAULT, None).ok()?;
        let texto = p.to_string().ok();
        CoTaskMemFree(Some(p.0 as *const _));
        texto.map(PathBuf::from)
    }
}

fn pastas_comuns(extra: &[PathBuf]) -> Vec<PathBuf> {
    use windows::Win32::UI::Shell::{FOLDERID_Desktop, FOLDERID_Documents, FOLDERID_Downloads};
    let mut v: Vec<PathBuf> = extra.to_vec();
    v.extend([FOLDERID_Downloads, FOLDERID_Desktop, FOLDERID_Documents].iter().filter_map(conhecida));
    if let Some(d) = conhecida(&FOLDERID_Documents) { v.push(d.join("ROMs")) }
    if let Some(u) = std::env::var_os("USERPROFILE").map(PathBuf::from) {
        for d in ["Downloads", "Desktop", "Documents", "ROMs"] {
            v.push(u.join(d));
        }
    }
    let mut vistas = std::collections::HashSet::new();
    v.retain(|d| d.is_dir() && vistas.insert(normal(d)));
    v
}

/// Pastas até `fundo` níveis abaixo, as mais perto primeiro, com um teto para não varrer o disco
/// inteiro.
fn subpastas(raiz: &Path, fundo: u8, teto: usize) -> Vec<PathBuf> {
    subpastas_sem(raiz, fundo, teto, None)
}

/// O mesmo, sem entrar em `fora` (a pasta dos ports: a cópia que está lá é a de um deles).
fn subpastas_sem(raiz: &Path, fundo: u8, teto: usize, fora: Option<&Path>) -> Vec<PathBuf> {
    let mut out = vec![raiz.to_path_buf()];
    let mut fila = std::collections::VecDeque::from([(raiz.to_path_buf(), 0u8)]);
    while let Some((d, n)) = fila.pop_front() {
        if n >= fundo {
            continue;
        }
        let Ok(it) = std::fs::read_dir(&d) else { continue };
        for e in it.flatten() {
            if out.len() >= teto {
                return out;
            }
            let p = e.path();
            if e.file_type().is_ok_and(|t| t.is_dir()) && !fora.is_some_and(|f| mesmo_caminho(f, &p)) {
                out.push(p.clone());
                fila.push_back((p, n + 1));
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
fn achar(m: &Manifesto, titulo: &str, candidatos: &[(String, PathBuf)], steam: &[PathBuf], comuns: &[PathBuf], fora: &Path) -> Option<(PathBuf, String)> {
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
                return Some((d.to_path_buf(), "Biblioteca do Matrix".into()));
            }
        }
        for d in subpastas(&dir, 2, 60) {
            if confere(&d, files) {
                return Some((d, "Biblioteca do Matrix".into()));
            }
        }
    }
    // ROMs e ISOs soltas em Downloads, Área de Trabalho, Documentos e na pasta de jogos:
    // só com o nome parecido com o do jogo, para não pegar a ROM de outro.
    let soltos = curingas(files);
    if !soltos.is_empty() {
        for raiz in comuns {
            for d in subpastas_sem(raiz, 2, 400, Some(fora)) {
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

/// Sem apóstrofos nem acentos: "Pokémon" no catálogo é "Pokemon" no nome do arquivo.
fn sem_apostrofo(t: &str) -> String {
    t.chars().filter(|c| !matches!(c, '\'' | '\u{2019}')).map(crate::sources::sem_acento).collect()
}

/// As palavras que distinguem um jogo: as do subtítulo ("Ocarina of Time"), ou as do nome
/// todo. Os números contam ("Tenkaichi 3" não é o 2).
fn distintivas(jogo: &str) -> Vec<String> {
    const COMUNS: [&str; 12] = ["the", "of", "and", "a", "an", "to", "in", "for", "de", "la", "no", "version"];
    let fichas = |t: &str| -> Vec<String> {
        sem_apostrofo(t).split(|c: char| !c.is_alphanumeric()).map(str::to_lowercase)
            .filter(|p| !p.is_empty() && (p.len() >= 2 || p == "x" || p.chars().all(|c| c.is_ascii_digit())) && !COMUNS.contains(&p.as_str())).collect()
    };
    let sub = jogo.rsplit_once(':').map(|(_, s)| s).or_else(|| jogo.rsplit_once(" - ").map(|(_, s)| s)).map(fichas).unwrap_or_default();
    if sub.is_empty() { fichas(jogo) } else { sub }
}

fn fichas_do_nome(nome: &str) -> std::collections::HashSet<String> {
    sem_apostrofo(nome).split(|c: char| !c.is_alphanumeric()).map(str::to_lowercase).filter(|p| !p.is_empty()).collect()
}

/// As palavras do nome de um arquivo sem o que vem entre parênteses e colchetes (região, disco,
/// revisão) e sem o número da versão ("v1.2" não é o segundo da série).
fn fichas_limpas(nome: &str) -> std::collections::HashSet<String> {
    let (mut fundo, mut limpo) = (0i32, String::new());
    for c in nome.chars() {
        match c {
            '(' | '[' => { fundo += 1; limpo.push(' ') }
            ')' | ']' => fundo = (fundo - 1).max(0),
            _ if fundo == 0 => limpo.push(c),
            _ => {}
        }
    }
    let c: Vec<char> = limpo.chars().collect();
    let (mut i, mut sem_versao) = (0, String::new());
    while i < c.len() {
        let mut j = i;
        while j < c.len() && (c[j].is_ascii_digit() || (c[j] == '.' && j > i && c.get(j + 1).is_some_and(char::is_ascii_digit))) { j += 1 }
        if j > i && c[i..j].contains(&'.') { sem_versao.push(' '); i = j; continue }
        let fim = j.max(i + 1);
        sem_versao.extend(&c[i..fim]);
        i = fim;
    }
    let f = fichas_do_nome(&sem_versao);
    if f.is_empty() { fichas_do_nome(nome) } else { f }
}

/// O número da série como algarismo: "vii" e "7" são o mesmo jogo.
fn canonica(t: &str) -> &str {
    match t {
        "ii" => "2", "iii" => "3", "iv" => "4", "vi" => "6", "vii" => "7", "viii" => "8", "ix" => "9",
        "x" => "10", "xi" => "11", "xii" => "12", "xiii" => "13", "xiv" => "14", "xv" => "15", "xvi" => "16",
        t => t,
    }
}

/// Palavras do nome de uma cópia que não dizem outro jogo.
fn inocente(t: &str) -> bool {
    const PALAVRAS: [&str; 62] = ["the", "of", "and", "a", "an", "to", "in", "for", "usa", "us", "europe", "eur", "eu", "japan", "jpn", "jp", "world", "pal", "ntsc", "en",
        "rom", "iso", "xiso", "game", "goty", "edition", "rev", "disc", "disk", "cd", "dvd", "full", "complete", "decrypted", "redump", "trimmed", "clean", "final",
        "n64", "64", "ns", "ns2", "nsw", "switch", "xbox", "360", "x360", "ps1", "ps2", "ps3", "psx", "psp", "gc", "ngc", "gamecube", "wii", "dc", "snes", "gba", "gbc", "nintendo", "v"];
    let numero = |x: &str| !x.is_empty() && x.bytes().all(|b| b.is_ascii_digit());
    PALAVRAS.contains(&t) || t.strip_prefix('v').is_some_and(numero) || (numero(t) && t.len() >= 4) || matches!(t, "0" | "1")
}

/// Quanto sobra num nome além do jogo; `None`: não é este jogo. "Sonic the Hedgehog 2" tem todas as
/// palavras de "Sonic the Hedgehog" e não é ele.
fn sobra(nome: &std::collections::HashSet<String>, quer: &[String], do_jogo: &std::collections::HashSet<String>) -> Option<usize> {
    let tem: std::collections::HashSet<&str> = nome.iter().map(|t| canonica(t)).collect();
    if quer.is_empty() || !quer.iter().all(|q| tem.contains(canonica(q))) {
        return None;
    }
    let jogo: std::collections::HashSet<&str> = do_jogo.iter().map(|t| canonica(t)).collect();
    let extra: Vec<&&str> = tem.iter().filter(|t| !jogo.contains(**t) && !inocente(t)).collect();
    let outro_da_serie = extra.iter().any(|t| t.parse::<u32>().is_ok_and(|n| (2..=20).contains(&n)));
    // Um nome de uma palavra só ("Budokai") não distingue nada: qualquer sobra é outro jogo.
    (!outro_da_serie && (quer.len() > 1 || extra.is_empty())).then_some(extra.len())
}

/// As extensões da cópia deste port: as do perfil; sem elas, as da plataforma.
fn extensoes_do_port(p: &rl::Port) -> Vec<&str> {
    let do_perfil = p.extensoes();
    if do_perfil.is_empty() { extensoes(&p.plataforma).to_vec() } else { do_perfil }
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

type Fichas = std::collections::HashSet<String>;

/// Um arquivo com cara de cópia: onde está, a extensão e os nomes pelos quais é reconhecido (o
/// dele e o da biblioteca, e à parte o da pasta em que está).
struct Arquivo {
    caminho: PathBuf,
    ext: String,
    nomes: Vec<Fichas>,
    da_pasta: Option<Fichas>,
}

/// Os arquivos de jogo das pastas de sempre e da biblioteca, lidos uma vez por montagem:
/// com mais de mil ports, procurar pasta por pasta para cada um não cabe.
#[derive(Default)]
struct Indice {
    arquivos: Vec<Arquivo>,
    /// As pastas de jogos: (pasta, palavras do nome do jogo, de onde veio).
    pastas: Vec<(PathBuf, Fichas, &'static str)>,
    vistos: std::collections::HashSet<String>,
}

/// Letras e números, em maiúsculas: "BLUS-31197" e "blus31197" são o mesmo código.
fn so_codigo(t: &str) -> String {
    t.chars().filter(char::is_ascii_alphanumeric).map(|c| c.to_ascii_uppercase()).collect()
}

/// A cópia serve a este port? Conferir pode custar (o SHA-256 de uma ROM, a lista de um disco), e a
/// aba é remontada muitas vezes: a resposta vale enquanto o arquivo for o mesmo.
fn serve_ao_port(p: &rl::Port, c: &Path) -> bool {
    static VISTAS: std::sync::OnceLock<Mutex<HashMap<String, bool>>> = std::sync::OnceLock::new();
    let m = std::fs::metadata(c).ok();
    if m.as_ref().is_none_or(|m| m.is_dir()) {
        return p.confere_copia(c).is_ok();
    }
    let chave = format!("{}|{}|{}|{:?}", p.id, p.tag, c.display(), m.map(|m| (m.len(), m.modified().ok())));
    let vistas = VISTAS.get_or_init(Default::default);
    if let Some(r) = vistas.lock().unwrap_or_else(|e| e.into_inner()).get(&chave) {
        return *r;
    }
    let r = p.confere_copia(c).is_ok();
    vistas.lock().unwrap_or_else(|e| e.into_inner()).insert(chave, r);
    r
}

impl Indice {
    fn por(&mut self, caminho: PathBuf, nome: &str, pasta: Option<&str>) {
        const TODAS: [&str; 38] = ["z64", "n64", "v64", "sfc", "smc", "gba", "gb", "gbc", "nes", "md", "gen", "32x", "bin", "nds", "3ds", "cia", "cci", "cxi",
            "nsp", "xci", "nup", "cue", "iso", "chd", "img", "rvz", "gcm", "wbfs", "cdi", "cso", "gdi", "ciso", "pkg", "wua", "wux", "wud", "vpk", "mdf"];
        let ext = caminho.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
        if TODAS.contains(&ext.as_str()) && self.vistos.insert(normal(&caminho)) {
            let mut nomes = vec![fichas_limpas(&caminho.file_stem().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default())];
            if !nome.is_empty() { nomes.push(fichas_limpas(nome)) }
            self.arquivos.push(Arquivo { caminho, ext, nomes, da_pasta: pasta.map(fichas_limpas) });
        }
    }

    /// `fora`: a pasta dos ports, que não é procurada (a cópia dentro dela é a de um port).
    fn novo(candidatos: &[(String, PathBuf)], comuns: &[PathBuf], fora: &Path) -> Self {
        let mut i = Indice::default();
        for (nome, caminho) in candidatos.iter().filter(|(_, c)| !dentro(c, fora)) {
            if caminho.is_file() {
                i.por(caminho.clone(), nome, None);
                if let Some(d) = caminho.parent() { i.pastas.push((d.to_path_buf(), fichas_limpas(nome), "Biblioteca do Matrix")) }
            } else {
                i.pastas.push((caminho.clone(), fichas_limpas(nome), "Biblioteca do Matrix"));
            }
        }
        for raiz in comuns {
            for d in subpastas_sem(raiz, 2, 400, Some(fora)) {
                let nome = d.file_name().map(|n| n.to_string_lossy().into_owned()).filter(|_| d != *raiz);
                for e in std::fs::read_dir(&d).into_iter().flatten().flatten() {
                    i.por(e.path(), "", nome.as_deref());
                }
                if let Some(n) = nome { i.pastas.push((d, fichas_limpas(&n), "Achada no seu PC")) }
            }
        }
        i
    }

    /// A cópia para este port: (caminho, de onde veio).
    fn achar(&self, p: &rl::Port) -> Option<(PathBuf, String)> {
        let quer = distintivas(&p.jogo);
        let do_jogo = fichas_do_nome(&p.jogo);
        let codigos: Vec<String> = p.codigos().iter().map(|c| so_codigo(c)).filter(|c| c.len() >= 5).collect();
        let tem_codigo = |c: &Path| !codigos.is_empty() && c.file_name().is_some_and(|n| { let n = so_codigo(&n.to_string_lossy()); codigos.iter().any(|x| n.contains(x.as_str())) });
        if quer.is_empty() && codigos.is_empty() {
            return None;
        }
        if p.quer_arquivo() {
            let exts = extensoes_do_port(p);
            // O código do jogo no nome vale mais que as palavras; o nome do arquivo, mais que o da
            // pasta; e o .cue, mais que as faixas dele.
            let mut achados: Vec<((u8, usize, usize), &PathBuf)> = self.arquivos.iter().filter_map(|a| {
                let ordem = exts.iter().position(|e| *e == a.ext)?;
                let pontos = if tem_codigo(&a.caminho) { (0, 0) } else {
                    a.nomes.iter().filter_map(|n| sobra(n, &quer, &do_jogo)).min().map(|s| (1, s))
                        .or_else(|| a.da_pasta.as_ref().and_then(|n| sobra(n, &quer, &do_jogo)).map(|s| (2, s)))?
                };
                Some(((pontos.0, pontos.1, ordem), &a.caminho))
            }).collect();
            achados.sort();
            if let Some((_, c)) = achados.into_iter().find(|(_, c)| serve_ao_port(p, c)) {
                return Some((c.clone(), "Achada no seu PC".into()));
            }
        }
        if p.quer_pasta() && p.confere_pasta() {
            let mut achadas: Vec<(usize, &PathBuf, &str)> = self.pastas.iter()
                .filter_map(|(d, f, origem)| if tem_codigo(d) { Some((0, d, *origem)) } else { sobra(f, &quer, &do_jogo).map(|s| (s, d, *origem)) }).collect();
            achadas.sort_by_key(|(s, _, _)| *s);
            for (_, d, origem) in achadas {
                // O programa do jogo pode estar numa pasta de dentro (`Jogo\bin\jogo.exe`).
                if let Some(d) = d.ancestors().take(3).filter(|d| d.parent().is_some()).find(|d| serve_ao_port(p, d)) {
                    return Some((d.to_path_buf(), origem.into()));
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
        .connect_timeout(std::time::Duration::from_secs(15))
        .read_timeout(std::time::Duration::from_secs(30))
        // O catálogo tem vários MB: numa internet lenta, um minuto para tudo não chegava.
        .timeout(std::time::Duration::from_secs(300))
        .build()
        .unwrap_or_default()
}

async fn texto(c: &reqwest::Client, url: &str) -> Option<String> {
    let r = c.get(url).send().await.ok()?.error_for_status().ok()?;
    r.text().await.ok()
}

/// A release mais nova que tem `launcher/launcher.json`, e o manifesto dela.
async fn release(c: &reqwest::Client, repo: &str) -> Option<(String, Manifesto)> {
    for tag in crate::github::etiquetas(c, repo).await.ok()?.iter().take(5) {
        if let Some(j) = texto(c, &format!("https://raw.githubusercontent.com/{repo}/{tag}/launcher/launcher.json")).await {
            if let Ok(m) = serde_json::from_str::<Manifesto>(&j) {
                return Some((tag.to_string(), m));
            }
        }
    }
    None
}

/// O pacote de Windows de uma release.
struct PacotePronto {
    tag: String,
    nome: String,
    url: String,
    /// O SHA-256 que o GitHub dá para o arquivo; vazio nos mais antigos.
    sha: String,
}

/// A release mais nova (pré-release vale) com um pacote cujo nome contém `asset`.
/// `Err`: o GitHub não respondeu (limite de consultas, sem rede). `Ok(None)`: respondeu
/// e não há pacote de Windows.
async fn release_pronta(c: &reqwest::Client, repo: &str, asset: &str) -> Result<Option<PacotePronto>, ()> {
    if asset.is_empty() {
        return Ok(None);
    }
    for tag in crate::github::etiquetas(c, repo).await.map_err(|_| ())?.iter().take(5) {
        let r = crate::github::da_tag(c, repo, tag).await.map_err(|_| ())?;
        let pacote = r["assets"].as_array().into_iter().flatten().find(|a| {
            let n = a["name"].as_str().unwrap_or("");
            n.contains(asset) && n.to_ascii_lowercase().ends_with(".zip")
        }).and_then(|a| Some(PacotePronto {
            tag: tag.clone(),
            nome: a["name"].as_str()?.to_string(),
            url: a["browser_download_url"].as_str()?.to_string(),
            sha: a["digest"].as_str().and_then(|d| d.strip_prefix("sha256:")).unwrap_or("").to_ascii_lowercase(),
        }));
        if pacote.is_some() {
            return Ok(pacote);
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
    let do_nome = |p: &&PathBuf| p.file_name().is_some_and(|n| parece(&n.to_string_lossy(), nome));
    // Uma pasta cheia de ROMs sem nenhuma com o nome do jogo: a primeira seria a de outro.
    achados.iter().find(do_nome).or_else(|| achados.first().filter(|_| achados.len() == 1)).cloned()
}

/// Instala um port pronto: baixa o pacote de Windows da release, abre na pasta do port e
/// prepara a cópia. Devolve a tag instalada.
async fn instalar_pronto(repo: &str, m: &Manifesto, copia: &str, dir: &Path, obra: &Obra) -> Result<String, String> {
    let p = m.pronto.clone().unwrap_or_default();
    let copia_ocarina = if m.ocarina() { ocarina::preparar(dir, copia)? } else { None };
    let total = if m.ocarina() { 9 } else { 4 };
    let c = http();
    let pacote = match release_pronta(&c, repo, &p.asset).await {
        Ok(Some(r)) => r,
        Ok(None) => return Err("O projeto ainda não tem uma versão pronta para Windows.".into()),
        Err(()) => return Err("O GitHub não respondeu agora (limite de consultas por hora); tente de novo em alguns minutos.".into()),
    };
    obra.passo(1, total, format!("Baixando o pacote {}", pacote.tag));
    std::fs::create_dir_all(dir).map_err(|e| format!("não deu para criar {}: {e}", dir.display()))?;
    let destino = if m.ocarina() { dir.join(".instalador") } else { dir.to_path_buf() };
    let baixado = rl::baixar_de(&pacote.url, &pacote.nome, &pacote.sha, &destino, obra).await?;
    obra.passo(2, total, "Abrindo o pacote".into());
    abrir_em(&baixado, &destino, obra).await?;
    if m.ocarina() {
        ocarina::instalar(dir, copia_ocarina.as_deref(), &obra.ev).await?;
        return Ok(pacote.tag);
    }
    obra.passo(3, total, "Preparando a sua cópia".into());
    if p.copiar_rom {
        let rom = arquivo_da_copia(Path::new(copia), &m.game.files, m.nome_busca(&m.title)).ok_or("Não achei a ROM deste jogo dentro da cópia escolhida: escolha o arquivo dela.")?;
        let alvo = dir.join(rom.file_name().ok_or("ROM sem nome")?);
        // A própria pasta do port pode ser a "cópia" escolhida: a ROM já está no lugar.
        if !mesmo_caminho(&rom, &alvo) {
            std::fs::copy(&rom, &alvo).map_err(|e| format!("não deu para copiar a ROM: {e}"))?;
        }
    }
    if p.portatil {
        let _ = std::fs::write(dir.join("portable.txt"), b"");
    }
    if jogaveis(dir, m).is_empty() {
        return Err(format!("O pacote abriu, mas não tem o executável {}.", p.exe));
    }
    obra.passo(4, total, "Pronto".into());
    Ok(pacote.tag)
}

/// Abre um pacote baixado em `destino` (a pasta única de cima sai) e apaga o arquivo.
async fn abrir_em(arquivo: &Path, destino: &Path, obra: &Obra) -> Result<(), String> {
    let (a, d, o) = (arquivo.to_path_buf(), destino.to_path_buf(), obra.clone());
    let r = tokio::task::spawn_blocking(move || rl::abrir_pacote(&a, &d, &[], &[], &o)).await.map_err(|e| e.to_string())?;
    let _ = std::fs::remove_dir_all(destino.join(".baixando"));
    r.map(|_| ())
}

/// Um commit de 40 letras é sempre o mesmo código; um nome (`main`, `v1`) pode mudar.
fn commit(referencia: &str) -> bool {
    referencia.len() == 40 && referencia.bytes().all(|b| b.is_ascii_hexdigit())
}

/// Baixa o zip do código (`archive/<ref>.zip`) e abre em `destino`, sem a pasta de cima.
/// `partilhada`: uma fonte extra, que vários ports usam na mesma pasta, cada um na versão que pede
/// — a de outro port sai antes, senão ficavam arquivos das duas misturados.
async fn baixar_codigo(repo: &str, referencia: &str, destino: &Path, partilhada: bool, obra: &Obra) -> Result<(), String> {
    if destino.join(".git").exists() {
        return Ok(());
    }
    let (marca, desta) = (destino.join(".vitrine-fonte"), format!("{repo}@{referencia}"));
    if partilhada {
        match std::fs::read_to_string(&marca) {
            Ok(t) if t == desta && commit(referencia) => return Ok(()),
            Ok(t) if t != desta => { let _ = std::fs::remove_dir_all(destino); }
            _ => {}
        }
    }
    let url = format!("https://github.com/{repo}/archive/{referencia}.zip");
    let baixado = rl::baixar_de(&url, "codigo.zip", "", destino, obra).await.map_err(|e| format!("{repo}: {e}"))?;
    abrir_em(&baixado, destino, obra).await.map_err(|e| format!("{repo}: {e}"))?;
    if partilhada {
        let _ = std::fs::write(&marca, desta);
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

/// Espera os leitores da saída de um processo que já terminou. A saída pode ficar aberta para
/// sempre na mão de um filho dele (o servidor do MSBuild): cinco segundos bastam para o que faltava
/// ler, a menos que `ainda` diga que o trabalho continua noutro processo.
async fn esperar_saida(a: tokio::task::JoinHandle<()>, b: tokio::task::JoinHandle<()>, ainda: impl Fn() -> bool) {
    let inicio = std::time::Instant::now();
    while !(a.is_finished() && b.is_finished()) {
        if inicio.elapsed().as_secs() >= 5 && !ainda() {
            a.abort();
            b.abort();
            return;
        }
        tokio::time::sleep(std::time::Duration::from_millis(100)).await;
    }
}

/// Uma instalação em curso, para quem trabalha nela: diz o andamento e sabe se foi cancelada. As
/// etapas que mexem em arquivos rodam em outro fio, que abortar a tarefa não para.
#[derive(Clone)]
struct Obra {
    chave: String,
    ev: mpsc::UnboundedSender<Ev>,
    parar: Arc<AtomicBool>,
    dito: Arc<Mutex<Option<std::time::Instant>>>,
}

impl Obra {
    fn nova(chave: &str, ev: &mpsc::UnboundedSender<Ev>) -> Obra {
        Obra { chave: chave.into(), ev: ev.clone(), parar: Default::default(), dito: Default::default() }
    }
    fn parou(&self) -> bool {
        self.parar.load(Ordering::Acquire)
    }
    fn manda(&self, e: Ev) {
        if !self.parou() { let _ = self.ev.send(e); }
    }
    fn diz(&self, f: f32, texto: String) {
        self.manda(Ev::Fracao(self.chave.clone(), f, texto));
    }
    /// Para as etapas que dizem o andamento milhares de vezes: no máximo duas ou três por segundo.
    fn diz_as_vezes(&self, f: f32, texto: impl FnOnce() -> String) {
        let mut d = self.dito.lock().unwrap_or_else(|e| e.into_inner());
        if d.is_none_or(|t| t.elapsed().as_millis() >= 400) {
            *d = Some(std::time::Instant::now());
            drop(d);
            self.diz(f, texto());
        }
    }
    fn passo(&self, n: u32, t: u32, texto: String) {
        self.manda(Ev::Passo(self.chave.clone(), n, t, texto));
    }
    /// O processo que o cancelamento encerra. Cancelado enquanto ele nascia: encerrado já.
    fn processo(&self, pid: u32) {
        if self.parou() { encerrar(pid) } else { let _ = self.ev.send(Ev::Processo(self.chave.clone(), pid)); }
    }
    /// O processo terminou: o número dele pode passar a ser de outro programa, que o cancelamento
    /// não pode encerrar.
    fn sem_processo(&self) {
        let _ = self.ev.send(Ev::Processo(self.chave.clone(), 0));
    }
}

/// A árvore inteira: o setup abre compiladores e instaladores.
fn encerrar(pid: u32) {
    let _ = std::process::Command::new("taskkill").args(["/T", "/F", "/PID", &pid.to_string()]).creation_flags_ok().status();
}

/// Uma instalação em curso, para quem a cancela.
struct Tarefa {
    abortar: tokio::task::AbortHandle,
    parar: Arc<AtomicBool>,
    dir: PathBuf,
}

/// Depois de um cancelamento: espera a etapa que ainda mexe nos arquivos largar a pasta e tira o que
/// ficou pela metade (um pacote de vários GB). A resposta vira `true` quando acabou.
fn limpar_cancelada(t: Tarefa) -> Arc<AtomicBool> {
    let livre = Arc::new(AtomicBool::new(false));
    let (dir, obra, fim) = (t.dir, Arc::downgrade(&t.parar), livre.clone());
    drop(t.parar);
    std::thread::spawn(move || {
        let inicio = std::time::Instant::now();
        while obra.strong_count() > 0 && inicio.elapsed().as_secs() < 600 {
            std::thread::sleep(std::time::Duration::from_millis(80));
        }
        for d in [".baixando", ".abrindo", ".vitrine-tmp"] {
            let _ = std::fs::remove_dir_all(dir.join(d));
        }
        fim.store(true, Ordering::Release);
    });
    livre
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
    tarefas: HashMap<String, Tarefa>,
    /// As canceladas que ainda estão largando a pasta: `true` quando largaram.
    encerrando: HashMap<String, Arc<AtomicBool>>,
    /// O que cada catálogo tem a dizer (sem conexão, limite do GitHub).
    aviso_itens: String,
    aviso_ports: String,
    /// Cópias que chegaram antes de o serviço saber de que port são.
    chegaram: Vec<(String, PathBuf)>,
    /// O primeiro `Carregar` já disse onde os ports ficam.
    carregado: bool,
    ev: mpsc::UnboundedSender<Ev>,
    /// Os ports do catálogo do RecompLauncher.
    ports: Vec<rl::Port>,
    /// Há andamento novo ainda não publicado (as linhas de uma build chegam aos montes).
    sujo: bool,
}

enum Ev {
    Passo(String, u32, u32, String),
    Linha(String, String),
    /// `Ok`: instalado, com o que a pessoa ainda precisa saber (ou vazio).
    Fim(String, Result<String, String>),
    /// O processo da instalação; zero: terminou.
    Processo(String, u32),
    Catalogo(Vec<Item>, Colheita),
    /// O andamento de 0 a 1 e o que está sendo feito.
    Fracao(String, f32, String),
    /// O catálogo do RecompLauncher chegou (ou não: `None`).
    Ports(Option<Vec<rl::Port>>),
}

/// Como foi a ida ao GitHub.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Colheita {
    Inteira,
    /// Tantos jogos não responderam (o limite de consultas).
    Parcial(usize),
    SemRede,
}

impl Mundo {
    fn publicar(&mut self) {
        self.r.aviso = [self.aviso_itens.as_str(), self.aviso_ports.as_str()].into_iter().filter(|a| !a.is_empty()).collect::<Vec<_>>().join(" ");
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
            aceites: p.aceites(),
            joga_com_copia: !p.fora && p.joga_com_copia(),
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
        let e = if instalados.contains(&p.id.to_lowercase()) { ler_estado(&p.id) } else { Estado::default() };
        let dir = pasta_do_port(&self.raiz, &p.id, &e.jogar);
        l.construido = e.construido.clone();
        l.jogar = e.jogar.iter().filter(|j| Path::new(j).is_file() && !rl::e_instalador(Path::new(j))).map(|j| (p.nome.clone(), j.clone())).collect();
        if !l.jogar.is_empty() {
            // O jogo que o instalador do projeto pôs em outra pasta não deixa rastro nesta.
            let fora = rl::so_por_rastro(p) && !e.jogar.iter().any(|j| dentro(Path::new(j), &dir));
            l.falta_jogo = !fora && rl::falta_jogo(p, &dir, e.jogo_visto, e.instalado_em);
            let visto = !fora && !l.falta_jogo && !e.jogo_visto && rl::so_por_rastro(p) && e.instalado_em > 0 && dir.is_dir();
            if visto || (e.nome.is_empty() && !p.fora) {
                mudar_estado(&p.id, |e| {
                    e.jogo_visto |= visto;
                    if !p.fora { e.identificar(p) }
                });
            }
            l.espera_arquivos = l.falta_jogo && rl::pasta_de_espera(&dir).is_some();
        }
        if !e.jogo.is_empty() {
            if Path::new(&e.jogo).exists() {
                l.copia = e.jogo.clone();
                l.origem = "Você escolheu".into();
            } else {
                l.copia_sumiu = e.jogo.clone();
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
        if !l.copia.is_empty() && l.precisa_copia {
            let copias = copias_de(p, &l.copia, &e);
            l.falta_arquivo = p.falta(&copias, &dir);
            l.arquivos = p.outros_arquivos(&copias);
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
        // O motivo de uma falha fica na linha até a próxima tentativa: a chegada do catálogo, segundos
        // depois, o apagava antes de a pessoa ler.
        let falhas: HashMap<&str, &Linha> = antes.iter().filter(|l| !l.erro.is_empty()).map(|l| (l.chave.as_str(), l)).collect();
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
                let dir = pasta_propria(&self.raiz, nome_repo(&l.repo), &e.jogar);
                l.instalador_ocarina = m.ocarina();
                l.precisa_copia = m.precisa_copia() && !(m.ocarina() && ocarina::preparado(&dir));
                l.jogar = jogaveis(&dir, m);
                // A escolha da pessoa vence; senão, a procura.
                if !e.jogo.is_empty() && Path::new(&e.jogo).exists() {
                    l.copia = e.jogo.clone();
                    l.origem = "Você escolheu".into();
                } else if let Some((d, origem)) = achar(m, m.nome_busca(&l.titulo), candidatos, &steam, &comuns, &self.raiz) {
                    l.copia = d.to_string_lossy().into_owned();
                    l.origem = origem;
                }
                if !e.jogo.is_empty() && !Path::new(&e.jogo).exists() { l.copia_sumiu = e.jogo.clone() }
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
            let indice = Indice::novo(candidatos, &comuns, &self.raiz);
            let mut vistos = std::collections::HashSet::new();
            // O mesmo projeto pode entrar na lista da própria aba depois de instalado por aqui: a
            // linha instalada continua.
            let instalado_aqui = |p: &rl::Port| instalados.contains(&p.id.to_lowercase()) && ler_estado(&p.id).instalado()
                && !self.itens.iter().any(|i| nome_repo(&i.entrada.repo).eq_ignore_ascii_case(&p.id));
            for p in self.ports.iter().filter(|p| !nossos.contains(&p.repo.to_lowercase()) || instalado_aqui(p)) {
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
            if let Some(a) = falhas.get(l.chave.as_str()).filter(|a| !(a.erro.starts_with("Falta a cópia") && a.copia != l.copia)) {
                l.erro = a.erro.clone();
            }
            l.busca = format!("{} {} {} {}", l.titulo, l.jogo, l.plataforma, l.autor).to_lowercase();
        }
        // Instalados primeiro; depois os mais conhecidos (as estrelas do projeto) e o nome.
        linhas.sort_by(|a, b| b.instalado().cmp(&a.instalado()).then(b.estrelas.cmp(&a.estrelas)).then_with(|| a.titulo.to_lowercase().cmp(&b.titulo.to_lowercase())));
        self.r.jogos = linhas;
        self.r.raiz = self.raiz.to_string_lossy().into_owned();
    }

    fn falhou(&mut self, chave: &str, erro: String) {
        if let Some(l) = self.linha(chave) { l.erro = erro }
        self.publicar();
    }

    /// A linha passa a "instalando".
    fn comecou(&mut self, chave: &str, total: u32, fracao: Option<f32>, etapa: &str) {
        if let Some(l) = self.linha(chave) {
            l.construindo = true;
            l.passo = (0, total);
            l.fracao = fracao;
            l.etapa = etapa.into();
            l.erro.clear();
        }
        self.publicar();
    }

    /// Põe a instalação a andar, com o que o cancelamento precisa.
    fn lancar<T>(&mut self, chave: String, dir: PathBuf, obra: Obra, tarefa: T)
    where T: std::future::Future<Output = Result<String, String>> + Send + 'static {
        let (ev, parar, k) = (self.ev.clone(), obra.parar.clone(), chave.clone());
        let mao = tokio::spawn(async move {
            let r = tarefa.await;
            drop(obra);
            let _ = ev.send(Ev::Fim(k, r));
        });
        self.tarefas.insert(chave, Tarefa { abortar: mao.abort_handle(), parar, dir });
    }

    fn cancelar(&mut self, chave: &str) {
        // Terminou agora mesmo: o fim dela já vem a caminho, e "cancelada" seria mentira.
        if self.tarefas.get(chave).is_some_and(|t| t.abortar.is_finished()) {
            return;
        }
        let tarefa = self.tarefas.remove(chave);
        if let Some(t) = &tarefa { t.parar.store(true, Ordering::Release) }
        if let Some(pid) = self.builds.remove(chave) { encerrar(pid) }
        if let Some(t) = tarefa {
            t.abortar.abort();
            self.encerrando.insert(chave.to_string(), limpar_cancelada(t));
        }
        if let Some(l) = self.linha(chave) {
            l.construindo = false;
            l.fracao = None;
            l.erro = rl::PAROU.into();
        }
        self.publicar();
    }

    fn construir(&mut self, repo: String) {
        if self.tarefas.contains_key(&repo) || self.linha(&repo).is_some_and(|l| l.construindo) {
            return;
        }
        self.encerrando.retain(|_, livre| !livre.load(Ordering::Acquire));
        if self.encerrando.contains_key(&repo) {
            return self.falhou(&repo, "A instalação cancelada ainda está largando os arquivos. Tente de novo em alguns segundos.".into());
        }
        let Some(it) = self.itens.iter().find(|i| i.entrada.repo == repo).cloned() else { return self.construir_port(repo) };
        let Some(m) = it.manifesto.clone() else { return };
        let copia = self.linha(&repo).map(|l| l.copia.clone()).unwrap_or_default();
        let dir = pasta_propria(&self.raiz, nome_repo(&repo), &ler_estado(&repo).jogar);
        let obra = Obra::nova(&repo, &self.ev);
        let guarda = |dir: &Path, m: &Manifesto, repo: &str, copia: String, tag: String| {
            let jogar: Vec<String> = jogaveis(dir, m).into_iter().map(|a| a.1).collect();
            mudar_estado(repo, |e| {
                // Só quando há cópia: a atualização sem ela não apaga a que a pessoa escolheu.
                if !copia.is_empty() && !Path::new(&e.jogo).exists() { e.jogo = copia }
                e.construido = tag;
                e.jogar = jogar;
                e.instalado_em = agora();
            });
        };
        if m.pronto.is_some() {
            let precisa_copia = m.precisa_copia() && !(m.ocarina() && ocarina::preparado(&dir));
            if !m.instalavel(it.sem_pacote) {
                return self.falhou(&repo, "Ainda não há versão pronta para Windows.".into());
            }
            if precisa_copia && copia.is_empty() {
                return self.falhou(&repo, format!("Falta a cópia: {}.", m.game.name));
            }
            self.comecou(&repo, if m.ocarina() { 9 } else { 4 }, None, "Procurando o pacote para Windows");
            let (chave, d, o) = (repo.clone(), dir.clone(), obra.clone());
            return self.lancar(chave, dir, obra, async move {
                let tag = instalar_pronto(&repo, &m, &copia, &d, &o).await?;
                guarda(&d, &m, &repo, copia, tag);
                Ok(String::new())
            });
        }
        let Some(comando) = m.comando().cloned() else { return };
        if copia.is_empty() {
            return self.falhou(&repo, format!("Falta a cópia: {}.", m.game.name));
        }
        let jogo = if Path::new(&copia).is_file() { Path::new(&copia).parent().map(|p| p.to_string_lossy().into_owned()).unwrap_or(copia.clone()) } else { copia.clone() };
        self.comecou(&repo, 0, None, "Baixando o código do port");
        // `HEAD` é o ramo principal, chame-se ele `main` ou `master`.
        let (raiz, tag, escolhas) = (self.raiz.clone(), if it.tag.is_empty() { "HEAD".to_string() } else { it.tag.clone() }, m.escolhas());
        let (chave, d, o) = (repo.clone(), dir.clone(), obra.clone());
        self.lancar(chave, dir, obra, async move {
            construir(&repo, &tag, &m, &comando, &jogo, &escolhas, &raiz, &d, &o).await?;
            guarda(&d, &m, &repo, copia, tag);
            Ok(String::new())
        });
    }
}

impl Mundo {
    /// Instala um port do catálogo do RecompLauncher.
    fn construir_port(&mut self, chave: String) {
        let Some(p) = self.ports.iter().find(|p| p.id == chave).cloned() else { return };
        if let rl::Modo::Fora(motivo) = p.modo() {
            return self.falhou(&chave, format!("{motivo}."));
        }
        let e = ler_estado(&p.id);
        let copia = self.linha(&chave).map(|l| l.copia.clone()).unwrap_or_default();
        let copias = copias_de(&p, &copia, &e);
        let dir = pasta_propria(&self.raiz, &p.id, &e.jogar);
        let onde = pasta_do_port(&self.raiz, &p.id, &e.jogar);
        self.comecou(&chave, 0, Some(0.0), "Procurando o pacote para Windows");
        let obra = Obra::nova(&chave, &self.ev);
        let (d, o) = (dir.clone(), obra.clone());
        self.lancar(chave, dir, obra, async move {
            // Já está na pasta, nesta versão, e só falta o jogo: põe a cópia no lugar sem baixar de novo.
            let so_o_jogo = e.construido == p.tag && !e.jogar.is_empty() && e.jogar.iter().all(|j| Path::new(j).is_file()) && rl::falta_jogo(&p, &onde, e.jogo_visto, e.instalado_em);
            let copia_boa = |e: &mut Estado| if !copia.is_empty() && !Path::new(&e.jogo).exists() { e.jogo = copia.clone() };
            if so_o_jogo {
                rl::preparar_jogo(&p, &copias, &onde, &o).await?;
                mudar_estado(&p.id, copia_boa);
                return Ok(String::new());
            }
            let feito = rl::instalar(&p, &copias, &d, e.instalado() && d.is_dir(), &o).await?;
            if let Some(j) = feito.jogar.first() { refazer_args(&p, j) }
            mudar_estado(&p.id, |e| {
                copia_boa(e);
                e.construido = feito.tag;
                e.jogar = feito.jogar;
                e.instalado_em = agora();
                e.identificar(&p);
            });
            Ok(feito.aviso)
        });
    }

    /// A pessoa disse onde está a cópia de um port do catálogo (ou outro arquivo que ele pede; ou,
    /// num port com instalador próprio, onde ele pôs o jogo). Devolve o erro para a linha: o que
    /// não serve não entra no lugar do que já servia.
    /// `so_copia`: veio das fontes, e um programa ali dentro não é o port instalado.
    fn caminho_do_port(&mut self, p: &rl::Port, caminho: &str, so_copia: bool) -> String {
        let c = Path::new(caminho);
        if !c.exists() {
            return "Esse caminho não existe.".into();
        }
        let e = ler_estado(&p.id);
        let dir = pasta_do_port(&self.raiz, &p.id, &e.jogar);
        let copia = Some(e.jogo.as_str()).filter(|j| Path::new(j).exists()).unwrap_or_default();
        let copias = copias_de(p, copia, &e);
        let e_programa = c.is_file() && c.extension().is_some_and(|x| ["exe", "bat", "cmd"].iter().any(|y| x.eq_ignore_ascii_case(y)));
        let recebe = p.recebe(c, &copias, &dir);
        // Um instalador próprio põe o jogo onde a pessoa escolher; e o jogo pode ter mudado de pasta.
        let pode_adotar = !so_copia && (p.modo() == rl::Modo::Instalador || p.fora || !e.construido.is_empty());
        let e_a_copia = recebe.is_ok() && !e_programa && (c.is_file() || p.confere_pasta());
        if pode_adotar && !e_a_copia {
            if let Some(f) = rl::adotar(p, &dir, caminho) {
                mudar_estado(&p.id, |e| {
                    if e.construido.is_empty() { e.construido = f.tag }
                    e.jogar = f.jogar;
                    e.instalado_em = agora();
                    e.jogo_visto = true;
                    if !p.fora { e.identificar(p) }
                });
                return String::new();
            }
        }
        match recebe {
            Ok(id) if !e_programa => {
                mudar_estado(&p.id, |e| if id == p.id_da_copia() { e.jogo = caminho.to_string() } else { e.arquivos.insert(id.clone(), caminho.to_string()); });
                if e.instalado() {
                    let e = ler_estado(&p.id);
                    rl::trocar_copia(p, &copias_de(p, &e.jogo, &e), &dir, &e.jogar);
                    if p.pede_sozinho() && rl::pasta_de_espera(&dir).is_none() { rl::dar_para_colar(&e.jogar, &e.jogo) }
                }
                String::new()
            }
            _ if p.modo() == rl::Modo::Instalador => format!("Não achei {} aí.", if p.depois.is_empty() { "o jogo instalado, nem uma cópia que sirva," } else { &p.depois }),
            Err(erro) => erro,
            Ok(_) => "Isso é um programa, não a cópia do jogo.".into(),
        }
    }

    /// O mesmo, para os ports da própria aba.
    fn caminho_do_item(&mut self, repo: &str, caminho: &str) -> String {
        let c = Path::new(caminho);
        if !c.exists() {
            return "Esse caminho não existe.".into();
        }
        if let Some(m) = self.itens.iter().find(|i| i.entrada.repo == repo).and_then(|i| i.manifesto.as_ref()) {
            let files = &m.game.files;
            let dir = if c.is_file() { c.parent().unwrap_or(c) } else { c };
            if m.ocarina() {
                if let Err(erro) = ocarina::copia(c) { return erro }
            } else if !files.is_empty() && !confere(dir, files) {
                return format!("Essa pasta não tem o que a build pede: {}.", files.join(", "));
            }
        }
        mudar_estado(repo, |e| e.jogo = caminho.to_string());
        String::new()
    }

    /// Este nome é o de um port do catálogo do RecompLauncher (e não um da própria aba)?
    fn port_de(&self, chave: &str) -> Option<rl::Port> {
        if self.itens.iter().any(|i| i.entrada.repo == chave) { return None }
        self.ports.iter().find(|p| p.id == chave).cloned()
    }

    /// Os jogos pedidos às fontes que chegaram: acha a cópia de cada um e instala o port. Os que o
    /// serviço ainda não sabe de quem são (o catálogo não veio) esperam.
    fn atender_chegadas(&mut self, candidatos: &[(String, PathBuf)]) {
        if !self.carregado { return }
        let limite = self.raiz.parent().map(Path::to_path_buf).unwrap_or_default();
        for (chave, alvo) in std::mem::take(&mut self.chegaram) {
            let achada = if let Some(p) = self.port_de(&chave) {
                copia_baixada(&p, &alvo, &limite).ok_or_else(|| p.pede()).map(|c| self.caminho_do_port(&p, &c.to_string_lossy(), true))
            } else if let Some(m) = self.itens.iter().find(|i| i.entrada.repo == chave).and_then(|i| i.manifesto.clone()) {
                copia_baixada_item(&m, &alvo, &limite).ok_or_else(|| m.game.name.clone()).map(|c| self.caminho_do_item(&chave, &c.to_string_lossy()))
            } else {
                self.chegaram.push((chave, alvo));
                continue;
            };
            let erro = achada.unwrap_or_else(|pede| format!("O download terminou em {}, mas não achei ali a cópia que o port lê ({pede}). Diga onde ela está.", alvo.display()));
            self.montar(candidatos);
            // Só anda sozinho o que esperava por ela: o port já instalado não é baixado outra vez, e o
            // que tem instalador próprio não abre uma janela horas depois de pedido.
            let pronto = self.linha(&chave).is_none_or(|l| if l.instalado() { !(l.falta_jogo && l.espera_arquivos) } else { !l.precisa_copia || !l.falta_arquivo.is_empty() });
            if !erro.is_empty() {
                if let Some(l) = self.linha(&chave) { l.erro = erro }
            } else if !pronto {
                self.construir(chave);
            }
        }
        self.publicar();
    }
}

#[allow(clippy::too_many_arguments)]
async fn construir(repo: &str, tag: &str, m: &Manifesto, comando: &[String], jogo: &str, escolhas: &str, raiz: &Path, dir: &Path, obra: &Obra) -> Result<(), String> {
    // As fontes extras são de vários ports: duas instalações não mexem na mesma pasta ao mesmo tempo.
    static FONTES: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());
    let ev = &obra.ev;
    std::fs::create_dir_all(dir).map_err(|e| format!("não deu para criar {}: {e}", dir.display()))?;
    baixar_codigo(repo, tag, dir, false, obra).await?;
    // Ao lado do port: se ele ficou na pasta de downloads de antes, é lá que o setup as procura.
    let base = dir.parent().unwrap_or(raiz);
    for f in &m.sources {
        let _vez = FONTES.lock().await;
        obra.passo(0, 0, format!("Baixando {}", nome_repo(&f.repo)));
        let destino = rl::rel(&f.dir).map(|r| base.join(r)).ok_or_else(|| format!("O manifesto do port pede uma pasta inválida ({}).", f.dir))?;
        baixar_codigo(&f.repo, if f.referencia.is_empty() { "HEAD" } else { &f.referencia }, &destino, true, obra).await?;
    }
    obra.passo(0, 0, "Começando o setup do port".into());
    let args: Vec<String> = comando.iter().map(|a| a.replace("{game}", jogo).replace("{choices}", escolhas)).collect();
    let logs = raiz.join("logs");
    let _ = std::fs::create_dir_all(&logs);
    let log = logs.join(format!("{}-{}.log", nome_repo(repo), agora()));
    let mut cmd = tokio::process::Command::new(&args[0]);
    cmd.args(&args[1..])
        .current_dir(dir)
        .env("RECOMP_LAUNCHER", "1")
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .kill_on_drop(true);
    #[cfg(windows)]
    cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    let mut filho = cmd.spawn().map_err(|e| format!("não deu para rodar o setup: {e}"))?;
    if let Some(pid) = filho.id() {
        obra.processo(pid);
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
    obra.sem_processo();
    esperar_saida(a, b, || status.success() && atalhos(dir, &m.play).is_empty()).await;
    let achados = atalhos(dir, &m.play);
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

async fn baixar_catalogo(antes: Vec<Item>) -> (Vec<Item>, Colheita) {
    let c = http();
    let lista: Vec<Entrada> = match texto(&c, CATALOGO_URL).await.and_then(|t| serde_json::from_str(&t).ok()) {
        Some(l) => l,
        None => return (antes, Colheita::SemRede),
    };
    let mut itens = Vec::new();
    let mut falhas = 0;
    for e in lista {
        crate::prioridade::ceder_async().await;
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
        crate::prioridade::ceder_async().await;
        let asset = x.manifesto.as_ref().and_then(|m| m.pronto.as_ref()).map(|p| p.asset.clone()).unwrap_or_default();
        match release_pronta(&c, &x.entrada.repo, &asset).await {
            Ok(Some(pacote)) => x.tag = pacote.tag,
            Ok(None) => x.sem_pacote = true,
            // Sem resposta: vale o que estava guardado.
            Err(()) => {
                falhas += 1;
                if let Some(v) = antes.iter().find(|i| i.entrada.repo == x.entrada.repo) {
                    x.tag = v.tag.clone();
                    x.sem_pacote = v.sem_pacote;
                }
            }
        }
        itens.retain(|i| i.entrada.repo != x.entrada.repo);
        itens.push(x);
    }
    (itens, if falhas > 0 { Colheita::Parcial(falhas) } else { Colheita::Inteira })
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
    // O catálogo guardado por uma versão que o lia de outro jeito: vale como vencido.
    let mut ports_quando = if ports_guardados.formato == FORMATO_PORTS { ports_guardados.quando } else { 0 };
    let mut ports = ports_guardados.ports.clone();
    manter_instalados(&mut ports, &ports_guardados.ports, &estados(), &itens, &|_| false);
    let mut m = Mundo { partilha, r: Retrato::default(), itens, raiz: pasta().join("jogos"), builds: HashMap::new(), tarefas: HashMap::new(), ev: ev_tx.clone(),
        encerrando: HashMap::new(), aviso_itens: String::new(), aviso_ports: String::new(), chegaram: Vec::new(), carregado: false, ports, sujo: false };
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
                        m.carregado = true;
                        // De volta à aba, "cancelada" já é passado; pedida a atualização, os erros também.
                        for l in &mut m.r.jogos { if atualizar || l.erro == rl::PAROU { l.erro.clear() } }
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
                                crate::prioridade::ceder_async().await;
                                let (itens, colheita) = baixar_catalogo(antes).await;
                                let _ = ev.send(Ev::Catalogo(itens, colheita));
                            });
                        }
                        // O catálogo do RecompLauncher tem a validade dele: um endereço só, sem o limite do GitHub.
                        if (atualizar || m.ports.iter().all(|p| p.fora) || agora().saturating_sub(ports_quando) > VALIDADE) && !baixando_ports {
                            baixando_ports = true;
                            m.r.carregando = true;
                            let (antes, ev) = (m.ports.clone(), ev_tx.clone());
                            tokio::spawn(async move {
                                crate::prioridade::ceder_async().await;
                                let _ = ev.send(Ev::Ports(rl::baixar(&http(), &antes).await));
                            });
                        }
                        m.publicar();
                        if !m.chegaram.is_empty() { m.atender_chegadas(&candidatos) }
                    }
                    Comando::Caminho(repo, caminho) => {
                        let caminho = caminho.trim().trim_matches('"').to_string();
                        let erro = match m.port_de(&repo) {
                            Some(p) => m.caminho_do_port(&p, &caminho, false),
                            None => m.caminho_do_item(&repo, &caminho),
                        };
                        m.montar(&candidatos);
                        if let Some(l) = m.linha(&repo) { l.erro = erro }
                        m.publicar();
                    }
                    Comando::CopiaBaixada(chave, alvo) => {
                        m.chegaram.push((chave, PathBuf::from(alvo)));
                        m.atender_chegadas(&candidatos);
                    }
                    Comando::Construir(repo) => m.construir(repo),
                    Comando::Cancelar(repo) => m.cancelar(&repo),
                }
            }
            e = ev_rx.recv() => {
                let Some(e) = e else { continue };
                match e {
                    Ev::Processo(repo, pid) => {
                        if pid == 0 {
                            m.builds.remove(&repo);
                        } else if m.tarefas.contains_key(&repo) {
                            m.builds.insert(repo, pid);
                        } else {
                            encerrar(pid);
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
                            Some(mut ports) => {
                                ports_quando = agora();
                                let (tarefas, antes) = (&m.tarefas, &m.ports);
                                manter_instalados(&mut ports, antes, &estados(), &m.itens, &|id| tarefas.contains_key(id));
                                if let Ok(j) = serde_json::to_vec(&GuardadoPorts { formato: FORMATO_PORTS, quando: ports_quando, ports: ports.clone() }) {
                                    guardar(&pasta().join("recomplauncher.json"), &j);
                                }
                                m.ports = ports;
                                m.aviso_ports.clear();
                            }
                            None if m.ports.iter().all(|p| p.fora) => m.aviso_ports = "Sem conexão com o catálogo do RecompLauncher: só os ports da própria aba.".into(),
                            None => m.aviso_ports = "Sem conexão com o catálogo do RecompLauncher: mostrando o guardado.".into(),
                        }
                        m.r.carregando = baixando;
                        m.montar(&candidatos);
                        m.publicar();
                        if !m.chegaram.is_empty() { m.atender_chegadas(&candidatos) }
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
                        // A release saiu depois do catálogo guardado: a tag instalada é a mais nova que
                        // se conhece. Com a antiga, a linha ficava em "Atualizar" para sempre.
                        if let Some(it) = m.itens.iter_mut().find(|i| r.is_ok() && i.entrada.repo == repo && i.manifesto.as_ref().is_some_and(|m| m.pronto.is_some())) {
                            it.tag = ler_estado(&repo).construido;
                        }
                        m.montar(&candidatos);
                        if let Some(l) = m.linha(&repo) {
                            l.construindo = false;
                            l.fracao = None;
                            match &r {
                                Ok(_) => crate::notificacoes::de_jogo("Instalação concluída", &format!("{} · veja na aba Recomp", l.titulo)),
                                Err(e) if e.contains("cancelada") => {}
                                Err(e) => crate::notificacoes::de_jogo("A instalação não terminou", &format!("{} · {e}", l.titulo)),
                            }
                            l.erro = r.unwrap_or_else(|e| e);
                        }
                        m.publicar();
                    }
                    Ev::Catalogo(itens, colheita) => {
                        baixando = false;
                        m.itens = itens;
                        /* SEM REDE, O GUARDADO NÃO VIRA "NOVO": carimbado com a hora de agora, a aba
                         * só tentava de novo seis horas depois. Com o limite do GitHub, tenta daqui a
                         * uma hora, que é quando ele acaba. */
                        let quando = match colheita {
                            Colheita::Inteira => Some(agora()),
                            Colheita::Parcial(_) => Some(agora().saturating_sub(VALIDADE - 3600)),
                            Colheita::SemRede => None,
                        };
                        if let Some(quando) = quando {
                            if let Ok(j) = serde_json::to_vec(&Guardado { quando, itens: m.itens.clone() }) {
                                guardar(&pasta().join("catalogo.json"), &j);
                            }
                        }
                        m.r.carregando = baixando_ports;
                        m.aviso_itens = match colheita {
                            Colheita::Inteira => String::new(),
                            Colheita::Parcial(n) => format!("{n} jogos não responderam agora (limite do GitHub); tente de novo mais tarde."),
                            Colheita::SemRede => "Sem conexão com o GitHub: mostrando o catálogo guardado.".into(),
                        };
                        m.montar(&candidatos);
                        m.publicar();
                        if !m.chegaram.is_empty() { m.atender_chegadas(&candidatos) }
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
        assert_eq!(copia_baixada(&p, &d.join("Jogo [NUP]"), &d), Some(d.join("Jogo [NUP]").join("dentro").join("jogo.nup")));
        // A fila às vezes entrega um arquivo da pasta: a busca é na pasta dele.
        assert_eq!(copia_baixada(&p, &d.join("Jogo [NUP]").join("leia.txt"), &d), Some(d.join("Jogo [NUP]").join("dentro").join("jogo.nup")));
        let n64 = rl::Port { plataforma: "Nintendo 64".into(), aceita: "file".into(), ..Default::default() };
        assert_eq!(copia_baixada(&n64, &d.join("Jogo [NUP]"), &d), None);
        // Solto na pasta de downloads, um arquivo não diz nada dos vizinhos: o maior de lá é de outro jogo.
        std::fs::write(d.join("outro.nup"), vec![0u8; 900]).unwrap();
        std::fs::write(d.join("pedido.rar"), b"x").unwrap();
        assert_eq!(copia_baixada(&p, &d.join("pedido.rar"), &d), None);
        // O disco com as faixas ao lado: o .cue, e não a faixa maior.
        std::fs::create_dir_all(d.join("PSX")).unwrap();
        std::fs::write(d.join("PSX/jogo.bin"), vec![0u8; 500]).unwrap();
        std::fs::write(d.join("PSX/jogo.cue"), b"FILE").unwrap();
        let psx = rl::Port { plataforma: "PlayStation".into(), aceita: "file".into(), ..Default::default() };
        assert_eq!(copia_baixada(&psx, &d.join("PSX"), &d), Some(d.join("PSX").join("jogo.cue")));
        let _ = std::fs::remove_dir_all(&d);
    }

    fn mundo(raiz: &Path) -> (Mundo, mpsc::UnboundedReceiver<Ev>) {
        let (ev, rx) = mpsc::unbounded_channel();
        let partilha = Arc::new(Partilha { versao: AtomicU64::new(0), retrato: Mutex::new(Retrato::default()) });
        (Mundo { partilha, r: Retrato::default(), itens: Vec::new(), raiz: raiz.into(), builds: HashMap::new(), tarefas: HashMap::new(), ev, encerrando: HashMap::new(),
            aviso_itens: String::new(), aviso_ports: String::new(), chegaram: Vec::new(), carregado: true, ports: Vec::new(), sujo: false }, rx)
    }

    fn pasta_nova(nome: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("vitrine-recomp-{nome}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    /// O Hookshot saiu do catálogo: instalado, ele continua na aba, para jogar.
    #[test]
    fn port_instalado_que_saiu_do_catalogo_continua() {
        let d = pasta_nova("saiu");
        std::fs::write(d.join("jogo.exe"), b"MZ").unwrap();
        let instalado = Estado { construido: "v2.1.0".into(), jogar: vec![d.join("jogo.exe").to_string_lossy().into_owned()], ..Default::default() };
        let apagado = Estado { construido: "v1".into(), jogar: vec![d.join("nao-ha.exe").to_string_lossy().into_owned()], ..Default::default() };
        let estados = vec![("hookshot".to_string(), instalado.clone()), ("sumiu-do-disco".to_string(), apagado), ("Shipwright".to_string(), instalado.clone()), ("fica".to_string(), instalado)];
        let novo = |id: &str| rl::Port { id: id.into(), tag: "v9".into(), ..Default::default() };
        let mut ports = vec![novo("fica"), novo("outro")];
        let itens = vec![Item { entrada: Entrada { repo: "HarbourMasters/Shipwright".into(), ..Default::default() }, ..Default::default() }];
        manter_instalados(&mut ports, &[], &estados, &itens, &|_| false);
        assert_eq!(ports.iter().map(|p| (p.id.as_str(), p.fora)).collect::<Vec<_>>(), [("fica", false), ("outro", false), ("hookshot", true)]);
        assert_eq!((ports[2].nome.as_str(), ports[2].tag.as_str()), ("Hookshot", "v2.1.0"), "sem 'Atualizar' para o que não há de onde");
        assert!(matches!(ports[2].modo(), rl::Modo::Fora(_)) && !ports[2].pede_sozinho());
        // O que se sabia dele fica; de volta ao catálogo, vale o de lá.
        let antes = vec![rl::Port { nome: "Hookshot".into(), jogo: "Ocarina of Time".into(), ..novo("hookshot") }];
        let mut ports = vec![novo("fica")];
        manter_instalados(&mut ports, &antes, &estados, &itens, &|_| false);
        assert_eq!(ports[1].jogo, "Ocarina of Time");
        let antes = ports.clone();
        let mut ports = vec![novo("fica"), novo("hookshot")];
        manter_instalados(&mut ports, &antes, &estados, &itens, &|_| false);
        assert!(ports.len() == 2 && !ports[1].fora);
        // Um que está sendo instalado agora não perde a linha.
        let mut ports = vec![novo("fica")];
        manter_instalados(&mut ports, &[novo("andando")], &[], &itens, &|id| id == "andando");
        assert!(ports.iter().any(|p| p.id == "andando" && !p.fora));
        let _ = std::fs::remove_dir_all(&d);
    }

    /// Cancelar espera a etapa que ainda escreve largar a pasta, tira a sobra e só então deixa
    /// instalar de novo.
    #[test]
    fn cancelar_larga_a_pasta_antes_de_recomecar() {
        let d = pasta_nova("cancela");
        std::fs::create_dir_all(d.join("x/.baixando")).unwrap();
        std::fs::write(d.join("x/.baixando/p.zip"), b"metade").unwrap();
        let rt = tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().build().unwrap();
        rt.block_on(async {
            let (mut m, mut rx) = mundo(&d);
            m.r.jogos = vec![Linha { chave: "x".into(), construindo: true, ..Default::default() }];
            let obra = Obra::nova("x", &m.ev);
            let (o, solta) = (obra.clone(), Arc::new(AtomicBool::new(false)));
            let s = solta.clone();
            m.lancar("x".into(), d.join("x"), obra, async move {
                // Uma cópia que não olha o cancelamento por um tempo.
                tokio::task::spawn_blocking(move || {
                    while !s.load(Ordering::Acquire) { std::thread::sleep(std::time::Duration::from_millis(10)) }
                    o.diz(0.5, "tarde demais".into());
                }).await.unwrap();
                Ok(String::new())
            });
            tokio::time::sleep(std::time::Duration::from_millis(80)).await;
            m.cancelar("x");
            let l = m.linha("x").unwrap();
            assert!(!l.construindo && l.erro == rl::PAROU);
            m.construir("x".into());
            assert!(m.linha("x").unwrap().erro.contains("largando"), "a pasta ainda é da instalação cancelada");
            assert!(d.join("x/.baixando").exists());
            solta.store(true, Ordering::Release);
            for _ in 0..100 {
                if m.encerrando["x"].load(Ordering::Acquire) { break }
                tokio::time::sleep(std::time::Duration::from_millis(50)).await;
            }
            assert!(m.encerrando["x"].load(Ordering::Acquire) && !d.join("x/.baixando").exists(), "o pacote pela metade sai do disco");
            assert!(rx.try_recv().is_err(), "nem andamento nem fim de uma instalação cancelada");
            // Terminada agora mesmo, o cancelamento não vale mais.
            m.lancar("x".into(), d.join("x"), Obra::nova("x", &m.ev), async { Ok("pronto".to_string()) });
            for _ in 0..100 {
                if m.tarefas["x"].abortar.is_finished() { break }
                tokio::time::sleep(std::time::Duration::from_millis(50)).await;
            }
            m.r.jogos[0].erro.clear();
            m.cancelar("x");
            assert!(m.linha("x").unwrap().erro.is_empty());
            assert!(matches!(rx.try_recv(), Ok(Ev::Fim(_, Ok(t))) if t == "pronto"));
        });
        let _ = std::fs::remove_dir_all(&d);
    }

    /// Um filho que ficou com a saída aberta não segura a instalação para sempre.
    #[test]
    fn a_saida_presa_por_um_filho_nao_trava() {
        let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        rt.block_on(async {
            let inicio = std::time::Instant::now();
            esperar_saida(tokio::spawn(std::future::pending()), tokio::spawn(async {}), || false).await;
            assert!((5..8).contains(&inicio.elapsed().as_secs()));
            let inicio = std::time::Instant::now();
            esperar_saida(tokio::spawn(async {}), tokio::spawn(async {}), || true).await;
            assert!(inicio.elapsed().as_secs() < 2);
        });
    }

    /// O caminho errado não entra no lugar do certo, e o segundo arquivo não toma o lugar do jogo.
    #[test]
    fn o_caminho_que_nao_serve_nao_apaga_o_que_servia() {
        let d = pasta_nova("caminho");
        for n in ["jogo.nsp", "atualizacao [update].nsp", "leia.txt"] { std::fs::write(d.join(n), b"x").unwrap() }
        let em = |n: &str| d.join(n).to_string_lossy().into_owned();
        let l = entradas::Lancador::do_texto(br#"{"inputs":[{"id":"base","role":"game","label":"O jogo","formats":[{"type":"file","extensions":["nsp"]}]},
            {"id":"upd","role":"update","label":"A atualiza\u00e7\u00e3o","formats":[{"type":"file","extensions":["nsp"]}]}],
            "prepare":{"program":["p.exe"],"args":["{input:base}","{input:upd}"]},"start":{"program":["j.exe"]}}"#).unwrap();
        let p = rl::Port { id: "teste-caminho".into(), tag: "v1".into(), arquivo: "p.zip".into(), lancador: Some(l), ..Default::default() };
        let (mut m, _rx) = mundo(&d.join("Recomp"));
        assert!(p.modo() == rl::Modo::Preparo && p.precisa_copia());
        assert_eq!(m.caminho_do_port(&p, &em("jogo.nsp"), false), "");
        assert_eq!(p.falta(&copias_de(&p, &em("jogo.nsp"), &ler_estado(&p.id)), &d), "A atualização");
        assert_ne!(m.caminho_do_port(&p, &em("leia.txt"), false), "");
        assert_ne!(m.caminho_do_port(&p, &em("nao-ha.nsp"), false), "");
        assert_eq!(ler_estado(&p.id).jogo, em("jogo.nsp"));
        assert_eq!(m.caminho_do_port(&p, &em("atualizacao [update].nsp"), false), "");
        let e = ler_estado(&p.id);
        assert_eq!((e.jogo.clone(), e.arquivos.get("upd").cloned()), (em("jogo.nsp"), Some(em("atualizacao [update].nsp"))));
        let copias = copias_de(&p, &e.jogo, &e);
        assert_eq!((p.falta(&copias, &d), p.outros_arquivos(&copias).len()), (String::new(), 1));
        // Os ports da própria aba também.
        m.itens = vec![Item { entrada: Entrada { repo: "a/teste-item".into(), ..Default::default() }, manifesto: Some(Manifesto { game: Busca { files: vec!["*.nsp".into()], ..Default::default() }, ..Default::default() }), ..Default::default() }];
        assert_eq!(m.caminho_do_item("a/teste-item", &em("jogo.nsp")), "");
        std::fs::create_dir_all(d.join("vazia")).unwrap();
        assert!(m.caminho_do_item("a/teste-item", &em("vazia")).contains("*.nsp"));
        assert_eq!(ler_estado("a/teste-item").jogo, em("jogo.nsp"));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_pasta_do_port_segue_o_programa() {
        let d = pasta_nova("pastas");
        let antiga = d.join("Velha/Recomp/jogo-x/bin");
        std::fs::create_dir_all(&antiga).unwrap();
        std::fs::write(antiga.join("jogo.exe"), b"MZ").unwrap();
        let exe = vec![antiga.join("jogo.exe").to_string_lossy().into_owned()];
        let raiz = d.join("Nova/Recomp");
        assert_eq!(pasta_propria(&raiz, "jogo-x", &exe), d.join("Velha/Recomp/jogo-x"), "a atualização entra onde os saves estão");
        assert_eq!(pasta_propria(&raiz, "jogo-x", &[]), raiz.join("jogo-x"));
        // O instalador do projeto pôs o jogo numa pasta de mesmo nome, que não é a do Tungsten.
        let fora = d.join("Games/Jogo-X");
        std::fs::create_dir_all(&fora).unwrap();
        std::fs::write(fora.join("jogo.exe"), b"MZ").unwrap();
        let exe = vec![fora.join("jogo.exe").to_string_lossy().into_owned()];
        assert_eq!(pasta_propria(&raiz, "jogo-x", &exe), raiz.join("jogo-x"));
        assert_eq!(pasta_do_port(&raiz, "jogo-x", &exe), fora);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_continuacao_nao_e_o_primeiro_jogo() {
        let bate = |arquivo: &str, jogo: &str| sobra(&fichas_limpas(arquivo), &distintivas(jogo), &fichas_do_nome(jogo)).is_some();
        assert!(bate("Sonic the Hedgehog (USA, Europe)", "Sonic the Hedgehog"));
        assert!(!bate("Sonic the Hedgehog 2 (World) (Rev A)", "Sonic the Hedgehog"));
        assert!(!bate("Mega Man X3 (USA)", "Mega Man X") && !bate("Mega Man X (USA)", "Mega Man"));
        assert!(bate("Final Fantasy 7 (USA) (Disc 1)", "Final Fantasy VII") && !bate("Final Fantasy VIII (Disc 1)", "Final Fantasy VII"));
        assert!(!bate("Dragon Ball Z - Budokai Tenkaichi (USA)", "Dragon Ball Z: Budokai") && bate("Dragon Ball Z - Budokai (USA)", "Dragon Ball Z: Budokai"));
        assert!(bate("Pokemon Emerald v1.2", "Pokémon Emerald") && bate("Zelda Ocarina of Time v1.2 [!]", "The Legend of Zelda: Ocarina of Time"));
        assert!(bate("Mario Kart 64 (USA)", "Mario Kart 64") && bate("Banjo-Kazooie.Xbox.360", "Banjo-Kazooie"));
    }

    #[test]
    fn uma_pasta_de_roms_nao_da_a_primeira() {
        let d = pasta_nova("roms");
        for n in ["Bomberman 64.z64", "Conker.z64"] { std::fs::write(d.join(n), b"x").unwrap() }
        let f = vec!["*.z64".to_string()];
        assert_eq!(arquivo_da_copia(&d, &f, "Ocarina of Time"), None, "a ROM de outro jogo não serve");
        std::fs::write(d.join("Zelda - Ocarina of Time.z64"), b"x").unwrap();
        assert_eq!(arquivo_da_copia(&d, &f, "Ocarina of Time"), Some(d.join("Zelda - Ocarina of Time.z64")));
        let so = d.join("so");
        std::fs::create_dir_all(&so).unwrap();
        std::fs::write(so.join("rom.z64"), b"x").unwrap();
        assert_eq!(arquivo_da_copia(&so, &f, "Ocarina of Time"), Some(so.join("rom.z64")), "a única da pasta escolhida");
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
        let (ev, _rx) = mpsc::unbounded_channel();
        let obra = Obra::nova("x", &ev);
        std::fs::create_dir_all(&base).unwrap();
        let abrir = |bytes: Vec<u8>, dir: &str| {
            std::fs::write(base.join("p.zip"), bytes).unwrap();
            rl::abrir_pacote(&base.join("p.zip"), &base.join(dir), &[], &[], &obra).unwrap();
        };
        abrir(zip_com(&[("soh.exe", b"MZ"), ("assets/a.txt", b"x")]), "plano");
        assert!(base.join("plano/soh.exe").is_file() && base.join("plano/assets/a.txt").is_file());
        abrir(zip_com(&[("Jogo-1.0/jogo.exe", b"MZ"), ("Jogo-1.0/data/b.bin", b"y")]), "pasta");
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
        let dir = raiz.join("Zelda64Recomp");
        let tag = rt.block_on(instalar_pronto(&item.entrada.repo, &m, "", &dir, &Obra::nova("z", &tx))).expect("instalação");
        drop(tx);
        while let Ok(e) = rx.try_recv() {
            if let Ev::Passo(_, n, t, texto) = e { println!("[{n}/{t}] {texto}"); }
        }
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
        let i = Indice::novo(&candidatos, &[base.clone()], &base.join("Recomp"));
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

    /// O catálogo inteiro, com quase cem projetos: mais do que a cota da API deixa por hora.
    #[test]
    #[ignore = "consulta o GitHub"]
    fn o_catalogo_inteiro_responde() {
        let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        let t = std::time::Instant::now();
        let (itens, colheita) = rt.block_on(baixar_catalogo(Vec::new()));
        println!("{} projetos, {} com versão, {:?}", itens.len(), itens.iter().filter(|i| !i.tag.is_empty()).count(), t.elapsed());
        for i in itens.iter().filter(|i| i.tag.is_empty()) { println!("sem versão: {} (sem pacote: {})", i.entrada.repo, i.sem_pacote); }
        if let Colheita::Parcial(n) = colheita { println!("sem resposta: {n}"); }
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
        let com = |f: &dyn Fn(&rl::Port) -> bool| ports.iter().filter(|p| f(p)).count();
        println!("com perfil {} · pedem arquivos {} · com ajustes {} · com aceites {}", com(&|p| p.lancador.is_some()), com(&|p| p.lancador.as_ref().is_some_and(|l| l.usa_copia())),
            com(&|p| p.ajustes.is_some()), com(&|p| !p.aceites().is_empty()));
        // Nenhuma marca do perfil chega crua ao programa.
        let mut cruas: BTreeMap<String, usize> = BTreeMap::new();
        for l in ports.iter().filter_map(|p| p.lancador.as_ref()) {
            let copias: entradas::Copias = l.entradas.iter().map(|e| (e.id.clone(), PathBuf::from(r"D:\copia.bin"))).collect();
            let lugares = entradas::Lugares { dir: Path::new(r"D:\port"), valores: &copias, jogo: Some(Path::new(r"D:\copia.bin")) };
            for i in [&l.start, &l.prepare].into_iter().flatten() {
                for a in i.args.iter().chain(i.env.values()).chain(&i.feito).filter_map(|a| entradas::preencher(a, &lugares)).filter(|a| a.contains('{')) { *cruas.entry(a).or_default() += 1 }
            }
        }
        println!("marcas que sobram: {cruas:?}");
        let sem_programa: Vec<&str> = ports.iter().filter(|p| p.lancador.as_ref().is_some_and(|l| l.prepare.is_some() && l.start.is_none())).map(|p| p.id.as_str()).collect();
        println!("preparo sem começo: {sem_programa:?}");
        // O perfil de hoje é lido: sem isto, a aba tratava todos como "só o programa".
        assert!(com(&|p| p.modo() == rl::Modo::Preparo) > 300 && com(&|p| p.precisa_copia()) > 300 && com(&|p| p.ajustes.is_some()) > 50);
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
        let feito = rt.block_on(rl::instalar(p, &copias_de(p, &copia, &Estado::default()), &dir, false, &Obra::nova(&p.id, &tx)));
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
        assert!(casa("autorun.in[f]", "AUTORUN.INF") && !casa("autorun.in[f]", "autorun.ini") && tem_curinga("a.dl[l]"));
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
