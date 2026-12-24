//! Os mods do Nexus Mods para o jogo da ficha: a lista, a busca, a conta, o download e a
//! instalação na pasta do jogo. A tela está em `mods_screen.rs`.
//!
//! DUAS APIS, PORQUE CADA UMA FAZ UMA COISA. A lista e a busca vêm do GraphQL
//! (`/v2/graphql`), que é público: ordena por endossos, downloads e data, e procura pelo
//! nome. Os arquivos de um mod e o endereço de download vêm da API antiga (`/v1`), que
//! exige a chave pessoal da conta.
//!
//! BAIXAR SEM SAIR DAQUI É SÓ DA CONTA PREMIUM, e a regra é do Nexus: para a conta
//! gratuita o endereço de download só sai depois do clique em "Slow download" na página
//! deles, que devolve um link `nxm://`. Esse link é recolhido (`--nxm`) e o resto segue
//! igual. Não há como pular esse clique sem burlar o site.
//!
//! ONDE O MOD VAI NÃO ESTÁ ESCRITO EM LUGAR NENHUM: cada jogo tem o seu costume, e o
//! Vortex resolve com uma extensão por jogo. Aqui a pasta é deduzida (`planejar`): o
//! arquivo é casado com as pastas que o jogo já tem e, sem casar, pelo tipo dos arquivos
//! (a `Data` dos jogos da Bethesda, paks de Unreal, `.archive` do Cyberpunk, DLLs ao lado
//! do executável). Sem pista nenhuma, vai para a pasta do jogo como veio, e a tela diz
//! que foi sem certeza. Tudo o que é escrito fica num registro, e remover desfaz arquivo
//! por arquivo, devolvendo o que foi sobrescrito.
//!
//! O QUE O MOD PRECISA VAI JUNTO: as dependências que o autor declarou no Nexus (e as
//! delas) são baixadas e instaladas antes, na ordem; as de fora do Nexus são ditas no
//! fim. Mod com mais de um arquivo pergunta quais; mod com instalador de opções (FOMOD,
//! lido em `fomod.rs`) pergunta passo a passo, na tela, pelo controle.

use std::collections::HashMap;
use std::os::windows::process::CommandExt;
use std::path::{Component, Path, PathBuf};
use std::sync::{mpsc, Arc, Mutex};
use std::time::{Duration, Instant};

const GRAPHQL: &str = "https://api.nexusmods.com/v2/graphql";
const V1: &str = "https://api.nexusmods.com/v1";
const CREATE_NO_WINDOW: u32 = 0x0800_0000;
/// Quantos mods vêm por pedido.
pub const PAGINA: usize = 30;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Mod {
    pub id: u32,
    pub nome: String,
    pub resumo: String,
    pub autor: String,
    pub versao: String,
    pub categoria: String,
    /// "2026-10-26".
    pub atualizado: String,
    pub miniatura: String,
    pub downloads: u64,
    pub endossos: u64,
    /// Conteúdo adulto (a tela marca com "18+").
    pub adulto: bool,
    /// O que o autor diz que o mod precisa.
    pub requisitos: Vec<Requisito>,
}

/// Uma dependência de um mod, como o Nexus a guarda.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Requisito {
    /// O mod no Nexus (0 quando é de fora).
    pub id: u32,
    pub nome: String,
    /// De fora do Nexus (um instalador da Microsoft, um site): não dá para instalar daqui.
    pub externo: bool,
    pub url: String,
    /// Um mod do Nexus, mas da página de outro jogo.
    pub outro_jogo: bool,
}

impl Requisito {
    /// Dá para baixar e instalar sozinho, antes do mod que pede?
    pub fn automatico(&self) -> bool {
        !self.externo && !self.outro_jogo && self.id != 0
    }
}

/// Como um grupo de opções se escolhe.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Escolha {
    Uma,
    AteUma,
    AoMenosUma,
    #[default]
    Livre,
    Todas,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct OpcaoP {
    pub nome: String,
    pub descricao: String,
    pub marcada: bool,
    /// Não dá para mudar (obrigatória, ou indisponível).
    pub travada: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct GrupoP {
    pub nome: String,
    pub tipo: Escolha,
    pub opcoes: Vec<OpcaoP>,
}

/// O que a instalação precisa que a pessoa escolha: os arquivos do mod, ou um passo do
/// instalador com opções dele. A instalação espera a resposta.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Pergunta {
    pub n: u64,
    pub titulo: String,
    pub sub: String,
    pub grupos: Vec<GrupoP>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Ordem {
    #[default]
    Endossos,
    Downloads,
    Atualizados,
    Novos,
}

impl Ordem {
    pub const TODAS: [Ordem; 4] = [Ordem::Endossos, Ordem::Downloads, Ordem::Atualizados, Ordem::Novos];

    pub fn rotulo(self) -> &'static str {
        match self {
            Ordem::Endossos => "Mais endossados",
            Ordem::Downloads => "Mais baixados",
            Ordem::Atualizados => "Atualizados",
            Ordem::Novos => "Novos",
        }
    }

    fn campo(self) -> &'static str {
        match self {
            Ordem::Endossos => "endorsements",
            Ordem::Downloads => "downloads",
            Ordem::Atualizados => "updatedAt",
            Ordem::Novos => "createdAt",
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Conta {
    pub nome: String,
    pub premium: bool,
}

/// Um mod instalado por aqui, como o registro guarda.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Instalado {
    pub id: u32,
    pub nome: String,
    pub versao: String,
    /// A pasta onde os arquivos foram postos, para a tela dizer.
    pub onde: String,
    /// A base (absoluta) e os arquivos, relativos a ela.
    pub base: PathBuf,
    pub arquivos: Vec<PathBuf>,
    /// Os que já existiam e foram guardados antes de sobrescrever.
    pub guardados: Vec<PathBuf>,
    /// As pastas criadas para o mod (saem na remoção, se ficarem vazias).
    pub pastas: Vec<PathBuf>,
    /// Os plugins (.esp/.esm/.esl) ligados no `plugins.txt` do jogo, e em qual arquivo.
    pub plugins: Vec<String>,
    pub plugins_txt: Option<PathBuf>,
    /// Quando foi instalado (milissegundos Unix); nos registros antigos, a data do arquivo.
    /// Diz qual de dois mods pôs por último um arquivo que os dois têm.
    pub quando: u64,
    /// Está sendo posto ou tirado. Se isto ficou no disco, o PC desligou (ou o Tungsten
    /// fechou) no meio: ver `desfazer_interrompidas`.
    pub pela_metade: bool,
    /// Os arquivos do jogo que o mod trocou, como ele os deixou (tamanho e data): se mudaram
    /// depois, quem mexeu foi uma atualização do jogo.
    pub marcas: Vec<(PathBuf, u64, u64)>,
    /// A versão que a página do mod dizia na instalação (a do arquivo costuma ser outra).
    pub pagina: String,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Andamento {
    pub id: u32,
    pub etapa: String,
    /// 0..1, ou negativo quando não há medida.
    pub fracao: f32,
    /// O que a tela de Downloads mostra: o nome do mod, o jogo (e o alvo dele na
    /// biblioteca, para a capa), a velocidade do download e qual instalação é (`n`, para
    /// uma linha tirada da tela não voltar).
    pub nome: String,
    pub jogo: String,
    pub alvo: String,
    pub bytes_por_segundo: u64,
    pub n: u64,
    /// Quando acabou: deu certo? e o que a instalação disse.
    pub fim: Option<(bool, String)>,
}

#[derive(Clone, Debug, Default)]
pub struct Retrato {
    /// O alvo do jogo na biblioteca (a chave: a tela pode ter trocado de jogo).
    pub alvo: String,
    pub jogo: String,
    /// O nome do jogo no Nexus ("cyberpunk2077"); vazio enquanto procura ou se não há.
    pub dominio: String,
    pub procurando: bool,
    pub carregando: bool,
    pub total: usize,
    pub mods: Vec<Mod>,
    /// De qual busca e ordem é a lista acima, e se o site não tem mais nada depois dela.
    pub lista_de: (String, Ordem),
    pub acabou: bool,
    pub aviso: String,
    pub conta: Option<Conta>,
    pub tem_chave: bool,
    pub instalados: HashMap<u32, Instalado>,
    pub andamento: Option<Andamento>,
    /// A última instalação que acabou (com `fim`), para a linha da tela de Downloads.
    pub ultimo: Option<Andamento>,
    /// A escolha que a instalação está esperando.
    pub pergunta: Option<Pergunta>,
    /// As fotos da galeria de cada mod já consultado (endereços das miniaturas), e os
    /// mods cuja galeria está sendo lida agora.
    pub fotos: HashMap<u32, Vec<String>>,
    pub fotos_buscando: std::collections::HashSet<u32>,
    /// Logado no site do Nexus (a sessão guardada; ver `nexus_fotos.rs`), e a janela do
    /// login aberta agora.
    pub site_logado: bool,
    pub entrando_no_site: bool,
    /// O que a última instalação ou remoção disse, e se foi erro.
    pub resultado: String,
    pub erro: bool,
}

pub enum Comando {
    Abrir(crate::renodx::Jogo),
    Listar { busca: String, ordem: Ordem, de: usize },
    Chave(String),
    /// O mod inteiro, e não o número: a lista pode ter mudado entre o aperto e o pedido, e
    /// sem achá-lo nela a instalação ia sem as dependências.
    Instalar(Box<Mod>),
    /// Parar a instalação em curso (até a hora de pôr os arquivos no jogo).
    Cancelar,
    Remover(u32),
    /// A resposta de uma `Pergunta` (pelo `n` dela): as marcas por grupo, ou `None` se a
    /// pessoa cancelou.
    Responder(u64, Option<Vec<Vec<bool>>>),
    /// Ler a galeria de fotos de um mod (da página dele; ver `nexus_fotos.rs`).
    Fotos(u32),
    /// Abrir a janela do login no site do Nexus (`vitrine.exe --nexus-entrar`).
    EntrarNoSite,
}

/// A janela do login no site está aberta: a guarda de janelas do Tungsten a deixa em paz.
pub static ENTRANDO_NO_SITE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

type Resposta = Option<Vec<Vec<bool>>>;
/// Por onde a resposta chega à instalação que perguntou.
type Canal = Arc<Mutex<Option<(u64, mpsc::Sender<Resposta>)>>>;
type Compartilhado = Arc<Mutex<(u64, Retrato)>>;

/// O jogo aberto, para a thread que instala.
#[derive(Clone, Default)]
struct Contexto {
    jogo: crate::renodx::Jogo,
    dominio: String,
    /// O número do jogo no Nexus (as dependências são pedidas por ele).
    jogo_id: u64,
}

pub struct Servico {
    tx: mpsc::Sender<Comando>,
    retrato: Compartilhado,
}

impl Servico {
    pub fn start() -> Self {
        let (tx, rx) = mpsc::channel::<Comando>();
        let retrato: Compartilhado = Arc::default();
        let r = retrato.clone();
        let _ = std::thread::Builder::new().name("vitrine-nexus".into()).spawn(move || laco(rx, r));
        Self { tx, retrato }
    }

    pub fn send(&self, c: Comando) {
        let _ = self.tx.send(c);
    }

    pub fn poll(&self, visto: &mut u64) -> Option<Retrato> {
        let r = self.retrato.lock().unwrap_or_else(|e| e.into_inner());
        if r.0 == *visto {
            return None;
        }
        *visto = r.0;
        Some(r.1.clone())
    }
}

fn publicar(r: &Compartilhado, muda: impl FnOnce(&mut Retrato)) {
    let mut g = r.lock().unwrap_or_else(|e| e.into_inner());
    muda(&mut g.1);
    g.0 += 1;
    drop(g);
    crate::wake::notify();
}

fn raiz() -> PathBuf {
    std::env::var_os("LOCALAPPDATA").map(PathBuf::from).unwrap_or_else(std::env::temp_dir).join("Vitrine")
}

fn arquivo_da_chave() -> PathBuf {
    raiz().join("nexus-chave.bin")
}

fn ler_chave() -> String {
    crate::secrets::load(&arquivo_da_chave()).map(|c| c.trim().to_string()).unwrap_or_default()
}

/// Onde o `--nxm` deixa o link que o navegador entregou.
fn arquivo_do_link() -> PathBuf {
    raiz().join("nexus-nxm.txt")
}

/// `vitrine.exe --nxm <link>`: guarda o link para a instalação que está esperando.
pub fn recolher_link(link: &str) {
    let _ = std::fs::create_dir_all(raiz());
    let _ = std::fs::write(arquivo_do_link(), link.trim());
}

fn cliente() -> Option<reqwest::Client> {
    reqwest::Client::builder()
        .timeout(Duration::from_secs(30))
        .user_agent(concat!("Tungsten/", env!("CARGO_PKG_VERSION")))
        .build()
        .ok()
}

fn laco(rx: mpsc::Receiver<Comando>, r: Compartilhado) {
    let Ok(rt) = tokio::runtime::Builder::new_current_thread().enable_all().build() else { return };
    let Some(http) = cliente() else { return };
    let contexto: Arc<Mutex<Contexto>> = Arc::default();
    // O nome do jogo no Nexus, por alvo: a busca não se repete a cada abertura.
    let mut dominios: HashMap<String, (String, u64)> = HashMap::new();
    let canal: Canal = Arc::default();
    // A instalação em curso: o mesmo sinal para o download, a espera e o extrator.
    let mut progresso: Arc<crate::hatch::Progresso> = Arc::default();
    let mut fila: std::collections::VecDeque<Comando> = Default::default();
    loop {
        if fila.is_empty() {
            match rx.recv() { Ok(c) => fila.push_back(c), Err(_) => return }
        }
        fila.extend(rx.try_iter());
        let Some(comando) = fila.pop_front() else { continue };
        if superado(&comando, &fila) {
            continue;
        }
        match comando {
            Comando::Abrir(jogo) => {
                let conhecido = dominios.get(&jogo.alvo).cloned();
                let chave = ler_chave();
                publicar(&r, |x| {
                    let (conta, andamento, ultimo, pergunta, entrando_no_site) = (x.conta.take(), x.andamento.take(), x.ultimo.take(), x.pergunta.take(), x.entrando_no_site);
                    *x = Retrato { alvo: jogo.alvo.clone(), jogo: jogo.nome.clone(), procurando: conhecido.is_none(), carregando: true, conta, tem_chave: !chave.is_empty(), andamento, ultimo, pergunta,
                        site_logado: crate::nexus_fotos::sessao_guardada(), entrando_no_site, ..Default::default() };
                });
                abrir(&rt, &http, &r, &contexto, &mut dominios, jogo, conhecido);
                /* A CONTA É CONFERIDA DEPOIS DA LISTA, e de novo enquanto não der certo. Antes era
                 * uma vez só, antes de tudo: sem internet naquela hora, a conta ficava sem nome
                 * até reabrir o Tungsten; e a chave que o Nexus não aceita mais aparecia como
                 * "Conta ligada". */
                if !chave.is_empty() && r.lock().unwrap_or_else(|e| e.into_inner()).1.conta.is_none() {
                    match rt.block_on(validar(&http, &chave)) {
                        Ok(conta) => publicar(&r, |x| x.conta = Some(conta)),
                        Err((true, _)) => publicar(&r, |x| {
                            x.tem_chave = false;
                            x.resultado = "O Nexus não aceita mais a chave guardada. Copie outra em nexusmods.com, na sua conta, aba API, e aperte X.".into();
                            x.erro = true;
                        }),
                        Err(_) => {}
                    }
                }
            }
            Comando::Listar { busca, ordem, de } => {
                let c = contexto.lock().unwrap_or_else(|e| e.into_inner()).clone();
                /* A PÁGINA SEGUINTE DE OUTRA LISTA NÃO ENTRA NESTA: pedida quando a tela ainda
                 * mostrava a ordem anterior, ela caía no fim da lista nova e pulava mods. */
                let continua = { let g = r.lock().unwrap_or_else(|e| e.into_inner()); de == 0 || (g.1.lista_de == (busca.clone(), ordem) && g.1.mods.len() == de) };
                if !continua {
                    publicar(&r, |x| x.carregando = false);
                } else if !c.dominio.is_empty() {
                    publicar(&r, |x| x.carregando = true);
                    listar(&rt, &http, &r, &c.dominio, c.jogo_id, &busca, ordem, de);
                }
            }
            Comando::Chave(chave) => {
                let chave = chave.trim().to_string();
                publicar(&r, |x| { x.resultado = "Conferindo a chave no Nexus…".into(); x.erro = false; });
                match rt.block_on(validar(&http, &chave)) {
                    Ok(conta) => {
                        let salvou = crate::secrets::save_account(&arquivo_da_chave(), &chave);
                        publicar(&r, |x| {
                            x.tem_chave = true;
                            x.resultado = match &salvou {
                                Ok(()) => format!("Conta {} conectada{}", conta.nome, if conta.premium { " · Premium: baixa direto" } else { " · gratuita: o download passa pelo site" }),
                                Err(e) => format!("Conta {} vale, mas a chave não pôde ser guardada: {e}", conta.nome),
                            };
                            x.erro = salvou.is_err();
                            x.conta = Some(conta);
                        });
                    }
                    Err((_, motivo)) => publicar(&r, |x| { x.resultado = motivo; x.erro = true; }),
                }
            }
            Comando::Cancelar => {
                progresso.parar.store(true, std::sync::atomic::Ordering::Release);
                // Se ela espera uma escolha, a espera acaba já.
                if let Some((_, tx)) = canal.lock().unwrap_or_else(|e| e.into_inner()).take() {
                    let _ = tx.send(None);
                }
                publicar(&r, |x| {
                    x.pergunta = None;
                    if let Some(a) = x.andamento.as_mut() { a.etapa = "Cancelando…".into(); a.fracao = -1.0; a.bytes_por_segundo = 0; }
                });
            }
            Comando::Instalar(alvo) => {
                let id = alvo.id;
                if r.lock().unwrap_or_else(|e| e.into_inner()).1.andamento.is_some() {
                    continue;
                }
                let c = contexto.lock().unwrap_or_else(|e| e.into_inner()).clone();
                static INSTALACAO: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
                let n = INSTALACAO.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                publicar(&r, |x| {
                    let (nome, jogo, alvo_jogo) = (if alvo.nome.is_empty() { format!("Mod {id}") } else { alvo.nome.clone() }, x.jogo.clone(), x.alvo.clone());
                    x.andamento = Some(Andamento { id, etapa: "Pedindo os arquivos ao Nexus…".into(), fracao: -1.0, nome, jogo, alvo: alvo_jogo, n, ..Default::default() });
                    x.resultado.clear();
                    x.erro = false;
                });
                progresso = Arc::default();
                let (r, canal, progresso) = (r.clone(), canal.clone(), progresso.clone());
                let _ = std::thread::Builder::new().name("vitrine-nexus-instalar".into()).spawn(move || {
                    let fim = instalar(&c, id, &alvo, &r, &canal, progresso);
                    let nome = if alvo.nome.is_empty() { format!("Mod {id}") } else { alvo.nome.clone() };
                    match &fim {
                        Ok(_) => crate::notificacoes::de_jogo("Mod instalado", &nome),
                        Err(motivo) if motivo == CANCELADA => {}
                        Err(motivo) => crate::notificacoes::de_jogo("O mod não foi instalado", &format!("{nome} · {motivo}")),
                    }
                    publicar(&r, |x| {
                        x.ultimo = x.andamento.take().map(|mut a| {
                            a.fim = Some(match &fim { Ok(frase) => (true, frase.clone()), Err(motivo) => (false, motivo.clone()) });
                            a
                        });
                        x.pergunta = None;
                        match fim {
                            Ok(frase) => {
                                x.resultado = frase;
                                x.erro = false;
                            }
                            Err(motivo) => { x.resultado = motivo; x.erro = true; }
                        }
                        // O que entrou no meio do caminho (as dependências) fica, mesmo com erro depois.
                        if x.dominio == c.dominio { x.instalados = ler_registros(&c.dominio); }
                    });
                });
            }
            Comando::Fotos(id) => {
                let c = contexto.lock().unwrap_or_else(|e| e.into_inner()).clone();
                let ja = { let g = r.lock().unwrap_or_else(|e| e.into_inner()); g.1.fotos.get(&id).is_some_and(|f| !f.is_empty()) || g.1.fotos_buscando.contains(&id) };
                if ja || c.dominio.is_empty() || c.jogo_id == 0 {
                    continue;
                }
                publicar(&r, |x| { x.fotos_buscando.insert(id); });
                let r = r.clone();
                let _ = std::thread::Builder::new().name("vitrine-nexus-fotos".into()).spawn(move || {
                    let lista = ler_galeria(&c.dominio, c.jogo_id, id);
                    publicar(&r, |x| {
                        x.fotos_buscando.remove(&id);
                        // A leitura confere a sessão do site (e a apaga se ela acabou).
                        x.site_logado = crate::nexus_fotos::sessao_guardada();
                        if x.dominio == c.dominio { x.fotos.insert(id, lista); }
                    });
                });
            }
            Comando::EntrarNoSite => {
                if ENTRANDO_NO_SITE.swap(true, std::sync::atomic::Ordering::Relaxed) {
                    continue;
                }
                publicar(&r, |x| { x.entrando_no_site = true; x.resultado = "Entre na sua conta na janela do Nexus que abriu.".into(); x.erro = false; });
                let r = r.clone();
                let _ = std::thread::Builder::new().name("vitrine-nexus-entrar".into()).spawn(move || {
                    // Depois da leitura de fotos em curso: as duas usam o mesmo perfil do navegador,
                    // e a janela do login abria dentro do navegador escondido das fotos.
                    let _vez = NAVEGADOR.lock().unwrap_or_else(|e| e.into_inner());
                    let saida = std::env::current_exe().and_then(|exe| std::process::Command::new(exe).arg("--nexus-entrar").status());
                    let codigo = saida.ok().and_then(|s| s.code()).unwrap_or(2);
                    ENTRANDO_NO_SITE.store(false, std::sync::atomic::Ordering::Relaxed);
                    publicar(&r, |x| {
                        x.entrando_no_site = false;
                        x.site_logado = crate::nexus_fotos::sessao_guardada();
                        (x.resultado, x.erro) = match codigo {
                            0 => {
                                // As galerias que vieram vazias (as 18+) são lidas de novo, agora logado.
                                x.fotos.retain(|_, f| f.len() > 1);
                                ("Entrou no site do Nexus: as fotos de mod 18+ passam a aparecer.".into(), false)
                            }
                            1 => ("A janela do Nexus fechou antes de você entrar.".into(), true),
                            _ => ("Não consegui abrir o login do Nexus (precisa do Chrome, Edge ou Brave instalado).".into(), true),
                        };
                    });
                });
            }
            Comando::Responder(n, resposta) => {
                let mut g = canal.lock().unwrap_or_else(|e| e.into_inner());
                if g.as_ref().is_some_and(|(esperado, _)| *esperado == n) {
                    if let Some((_, tx)) = g.take() {
                        let _ = tx.send(resposta);
                    }
                }
                drop(g);
                publicar(&r, |x| if x.pergunta.as_ref().is_some_and(|p| p.n == n) { x.pergunta = None; });
            }
            Comando::Remover(id) => {
                // A instalação em curso mexe nos mesmos arquivos e registros: uma de cada vez.
                if r.lock().unwrap_or_else(|e| e.into_inner()).1.andamento.is_some() {
                    publicar(&r, |x| { x.resultado = "Espere a instalação em curso terminar para remover um mod.".into(); x.erro = true; });
                    continue;
                }
                let dominio = contexto.lock().unwrap_or_else(|e| e.into_inner()).dominio.clone();
                let fim = remover(&dominio, id);
                publicar(&r, |x| {
                    match fim {
                        Ok(nome) => { x.instalados.remove(&id); x.resultado = format!("{nome} removido"); x.erro = false; }
                        Err(motivo) => { x.resultado = motivo; x.erro = true; }
                    }
                });
            }
        }
    }
}

/// Um navegador por vez no perfil do Nexus (as fotos e o login). Com dois, o segundo entregava
/// o pedido ao primeiro e fechava: as fotos do segundo mod vinham sempre vazias.
static NAVEGADOR: Mutex<()> = Mutex::new(());

/// O pedido já não interessa: outro igual, mais novo, está logo atrás. Passar pelas quatro
/// ordens fazia quatro consultas em fila, com a tela mostrando a lista de cada uma no caminho.
fn superado(c: &Comando, fila: &std::collections::VecDeque<Comando>) -> bool {
    match c {
        Comando::Abrir(_) => fila.iter().any(|f| matches!(f, Comando::Abrir(_))),
        Comando::Listar { .. } => fila.iter().any(|f| matches!(f, Comando::Abrir(_) | Comando::Listar { de: 0, .. })),
        _ => false,
    }
}

/// A página do jogo no Nexus, o que já está instalado e a primeira lista.
fn abrir(rt: &tokio::runtime::Runtime, http: &reqwest::Client, r: &Compartilhado, contexto: &Mutex<Contexto>, dominios: &mut HashMap<String, (String, u64)>, jogo: crate::renodx::Jogo, conhecido: Option<(String, u64)>) {
    let (dominio, jogo_id) = match conhecido {
        Some(d) => d,
        None => match rt.block_on(achar_jogo(http, &jogo.nome, jogo.steam_id)) {
            Ok(achado) => {
                let d = achado.unwrap_or_default();
                dominios.insert(jogo.alvo.clone(), d.clone());
                d
            }
            /* A REDE CAIU, e não "o jogo não tem página": antes a falha era
             * guardada como resposta e o jogo ficava sem mods até reabrir o
             * Tungsten. Agora nada é guardado e a próxima abertura procura de novo. */
            Err(motivo) => {
                *contexto.lock().unwrap_or_else(|e| e.into_inner()) = Contexto { jogo, ..Default::default() };
                publicar(r, |x| { x.procurando = false; x.carregando = false; x.aviso = motivo; });
                return;
            }
        },
    };
    *contexto.lock().unwrap_or_else(|e| e.into_inner()) = Contexto { jogo, dominio: dominio.clone(), jogo_id };
    if dominio.is_empty() {
        publicar(r, |x| {
            x.procurando = false;
            x.carregando = false;
            x.aviso = "Este jogo não tem página no Nexus Mods, ou o nome dele lá é outro.".into();
        });
        return;
    }
    let parou = if r.lock().unwrap_or_else(|e| e.into_inner()).1.andamento.is_none() { desfazer_interrompidas(&dominio) } else { None };
    let instalados = ler_registros(&dominio);
    publicar(r, |x| {
        x.procurando = false;
        x.dominio = dominio.clone();
        x.instalados = instalados;
        if let Some((frase, erro)) = parou { x.resultado = frase; x.erro = erro; }
    });
    listar(rt, http, r, &dominio, jogo_id, "", Ordem::default(), 0);
}

/* ------------------------------------------------------------------------ */
/* A lista e a busca (GraphQL, sem conta)                                    */
/* ------------------------------------------------------------------------ */

async fn graphql(http: &reqwest::Client, consulta: &str, variaveis: serde_json::Value) -> Result<serde_json::Value, String> {
    let corpo = serde_json::json!({ "query": consulta, "variables": variaveis });
    let resposta = http.post(GRAPHQL).json(&corpo).send().await.map_err(|_| "Sem resposta do Nexus Mods. Confira a internet.".to_string())?;
    if !resposta.status().is_success() {
        return Err(format!("O Nexus Mods respondeu {}", resposta.status().as_u16()));
    }
    let v: serde_json::Value = resposta.json().await.map_err(|_| "O Nexus Mods respondeu algo que não entendi".to_string())?;
    // Erro num pedaço (a ficha de um mod que saiu do ar) não apaga o resto da resposta.
    let veio = v["data"].as_object().is_some_and(|d| d.values().any(|x| !x.is_null()));
    if let Some(erro) = v["errors"][0]["message"].as_str().filter(|_| !veio) {
        return Err(format!("O Nexus Mods recusou a consulta: {erro}"));
    }
    Ok(v["data"].clone())
}

/// O jogo no Nexus, pelo título (e pelo número da Steam, quando há dois de mesmo nome). As
/// regras do nome estão em `nexus_jogos.rs`; aqui, uma consulta só com todas as buscas.
async fn achar_jogo(http: &reqwest::Client, titulo: &str, steam_id: u32) -> Result<Option<(String, u64)>, String> {
    let (inteiros, termos) = crate::nexus_jogos::buscas(titulo, steam_id);
    if inteiros.is_empty() {
        return Ok(None);
    }
    let (mut pede, mut campos, mut variaveis) = (Vec::new(), String::new(), serde_json::Map::new());
    for (i, (texto, op)) in inteiros.iter().map(|t| (t, "EQUALS")).chain(termos.iter().map(|t| (t, "WILDCARD"))).enumerate() {
        pede.push(format!("$b{i}:String!"));
        campos.push_str(&format!("j{i}:games(filter:{{name:[{{value:$b{i},op:{op}}}]}},count:100){{nodes{{id name domainName downloadCount}}}} "));
        variaveis.insert(format!("b{i}"), texto.clone().into());
    }
    let dados = graphql(http, &format!("query({}){{{campos}}}", pede.join(",")), variaveis.into()).await?;
    Ok(crate::nexus_jogos::escolher(&ler_jogos(&dados), titulo, steam_id).map(|j| (j.dominio, j.id)))
}

/// Os jogos de todas as buscas da resposta.
fn ler_jogos(dados: &serde_json::Value) -> Vec<crate::nexus_jogos::Jogo> {
    dados.as_object().into_iter().flat_map(|d| d.values()).filter_map(|b| b["nodes"].as_array()).flatten().filter_map(|j| {
        let dominio = j["domainName"].as_str()?.to_string();
        // O domínio vira nome de pasta e pedaço de endereço.
        let limpo = !dominio.is_empty() && !dominio.contains("..") && !dominio.chars().any(|c| c.is_whitespace() || c.is_control() || r#"\/:*?"<>|&#%"#.contains(c));
        limpo.then(|| Some(crate::nexus_jogos::Jogo { id: numero(&j["id"]), nome: j["name"].as_str()?.to_string(), downloads: numero(&j["downloadCount"]), dominio })).flatten()
    }).collect()
}

fn numero(v: &serde_json::Value) -> u64 {
    v.as_u64().or_else(|| v.as_str().and_then(|t| t.parse().ok())).unwrap_or(0)
}

fn ler_requisitos(m: &serde_json::Value, jogo_id: u64) -> Vec<Requisito> {
    m["modRequirements"]["nexusRequirements"]["nodes"].as_array().map(|l| l.iter().map(|q| {
        let externo = q["externalRequirement"].as_bool().unwrap_or(false);
        Requisito {
            id: numero(&q["modId"]) as u32,
            nome: q["modName"].as_str().unwrap_or("").trim().to_string(),
            externo,
            url: q["url"].as_str().unwrap_or("").trim().to_string(),
            outro_jogo: !externo && jogo_id != 0 && numero(&q["gameId"]) != jogo_id,
        }
    }).filter(|q| !q.nome.is_empty()).collect()).unwrap_or_default()
}

const CAMPOS_DE_REQUISITO: &str = "modRequirements{nexusRequirements{nodes{modId modName gameId externalRequirement url}}}";

/// As dependências de um mod que não está na lista da tela (a dependência de uma dependência).
async fn requisitos_de(http: &reqwest::Client, jogo_id: u64, id: u32) -> Vec<Requisito> {
    let consulta = format!("query($f:ModsFilter){{mods(filter:$f,count:1){{nodes{{modId {CAMPOS_DE_REQUISITO}}}}}}}");
    let filtro = serde_json::json!({ "gameId": [{ "value": jogo_id.to_string(), "op": "EQUALS" }], "modId": [{ "value": id.to_string(), "op": "EQUALS" }] });
    match graphql(http, &consulta, serde_json::json!({ "f": filtro })).await {
        Ok(dados) => ler_requisitos(&dados["mods"]["nodes"][0], jogo_id),
        Err(_) => Vec::new(),
    }
}

fn ler_mods(dados: &serde_json::Value, jogo_id: u64) -> (usize, Vec<Mod>) {
    let total = dados["mods"]["totalCount"].as_u64().unwrap_or(0) as usize;
    let texto = |v: &serde_json::Value| v.as_str().unwrap_or("").trim().to_string();
    let mods = dados["mods"]["nodes"].as_array().map(|l| l.iter().filter_map(|m| {
        Some(Mod {
            id: m["modId"].as_u64()? as u32,
            nome: texto(&m["name"]),
            resumo: texto(&m["summary"]).replace("<br />", " ").replace("<br>", " "),
            autor: texto(&m["author"]),
            versao: texto(&m["version"]),
            categoria: texto(&m["modCategory"]["name"]),
            atualizado: texto(&m["updatedAt"]).chars().take(10).collect(),
            miniatura: texto(&m["thumbnailUrl"]),
            downloads: m["downloads"].as_u64().unwrap_or(0),
            endossos: m["endorsements"].as_u64().unwrap_or(0),
            adulto: m["adultContent"].as_bool().unwrap_or(false),
            requisitos: ler_requisitos(m, jogo_id),
        })
    }).filter(|m| !m.nome.is_empty()).collect()).unwrap_or_default();
    (total, mods)
}

fn listar(rt: &tokio::runtime::Runtime, http: &reqwest::Client, r: &Compartilhado, dominio: &str, jogo_id: u64, busca: &str, ordem: Ordem, de: usize) {
    let mut filtro = serde_json::json!({
        "gameDomainName": [{ "value": dominio, "op": "EQUALS" }],
    });
    // Sem a pontuação: a busca do site exige cada palavra como veio, e "souls:" não acha "Souls".
    let termos = busca.split(|c: char| !c.is_alphanumeric()).filter(|p| !p.is_empty()).collect::<Vec<_>>().join(" ");
    if !busca.trim().is_empty() {
        filtro["name"] = serde_json::json!([{ "value": if termos.is_empty() { busca.trim() } else { termos.as_str() }, "op": "WILDCARD" }]);
    }
    let variaveis = serde_json::json!({ "f": filtro, "s": [{ ordem.campo(): { "direction": "DESC" } }], "c": PAGINA, "o": de });
    let consulta = format!("query($f:ModsFilter,$s:[ModsSort!],$c:Int,$o:Int){{mods(filter:$f,sort:$s,count:$c,offset:$o){{totalCount nodes{{modId name summary author version downloads endorsements thumbnailUrl updatedAt adultContent modCategory{{name}} {CAMPOS_DE_REQUISITO}}}}}}}");
    let resposta = rt.block_on(graphql(http, &consulta, variaveis));
    let dominio = dominio.to_string();
    publicar(r, |x| {
        if x.dominio != dominio {
            return;
        }
        x.carregando = false;
        if de == 0 { x.lista_de = (busca.to_string(), ordem); }
        match resposta {
            Ok(dados) => {
                let (total, mods) = ler_mods(&dados, jogo_id);
                x.total = total;
                x.aviso.clear();
                if de == 0 {
                    x.acabou = mods.is_empty();
                    x.mods = mods;
                } else {
                    let antes = x.mods.len();
                    // A página seguinte: só o que ainda não está (a ordem do site muda no meio).
                    for m in mods {
                        if !x.mods.iter().any(|a| a.id == m.id) {
                            x.mods.push(m);
                        }
                    }
                    // Nada de novo: sem isto, cada aperto no fim da lista pedia a mesma página.
                    x.acabou = x.mods.len() == antes;
                }
            }
            Err(motivo) => {
                x.aviso = motivo;
                /* A BUSCA (OU A ORDEM) QUE FALHOU NÃO MOSTRA A LISTA ANTERIOR: ela aparecia
                 * como se fosse o resultado, e o erro não aparecia. */
                if de == 0 { x.mods.clear(); x.total = 0; }
            }
        }
    });
}

/// A galeria de um mod, pelo processo que lê a página dele. Devolve os endereços das
/// MINIATURAS (as fotos inteiras passam de vários megabytes, e a tela as mostra pequenas).
fn ler_galeria(dominio: &str, jogo_id: u64, id: u32) -> Vec<String> {
    let Ok(exe) = std::env::current_exe() else { return Vec::new() };
    let _ = std::fs::create_dir_all(raiz().join("mods"));
    let _vez = NAVEGADOR.lock().unwrap_or_else(|e| e.into_inner());
    let saida = raiz().join("mods").join(format!("fotos-{dominio}-{id}.json"));
    let _ = std::fs::remove_file(&saida);
    let filho = std::process::Command::new(exe)
        .args(["--nexus-fotos", dominio, &jogo_id.to_string(), &id.to_string()]).arg(&saida)
        .creation_flags(CREATE_NO_WINDOW).spawn();
    let Ok(mut filho) = filho else { return Vec::new() };
    let inicio = Instant::now();
    while !matches!(filho.try_wait(), Ok(Some(_))) {
        if inicio.elapsed() > Duration::from_secs(60) {
            let _ = filho.kill();
            break;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    let lista: Vec<String> = std::fs::read(&saida).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
    let _ = std::fs::remove_file(&saida);
    lista.iter().filter_map(|u| miniatura_da_foto(u, id)).collect()
}

/// `…/mods/5441/images/161/arquivo.png` → `…/mods/5441/images/thumbnails/161/arquivo.png`.
/// Nos mods antigos não há a pasta do mod: `…/images/28-4-146.jpg` → `…/images/thumbnails/28-4-146.jpg`.
fn miniatura_da_foto(url: &str, id: u32) -> Option<String> {
    let resto = url.strip_prefix("https://staticdelivery.nexusmods.com/mods/")?;
    let (jogo, resto) = resto.split_once("/images/")?;
    let (pasta, arquivo) = match resto.strip_prefix(&format!("{id}/")) {
        Some(a) => (format!("{id}/"), a),
        None => (String::new(), resto.strip_prefix(&format!("{id}-")).map(|_| resto)?),
    };
    let limpo = |t: &str| !t.is_empty() && t.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'));
    (limpo(jogo) && limpo(arquivo)).then(|| format!("https://staticdelivery.nexusmods.com/mods/{jogo}/images/thumbnails/{pasta}{arquivo}"))
}

/* ------------------------------------------------------------------------ */
/* A conta e os arquivos (API antiga, com a chave)                           */
/* ------------------------------------------------------------------------ */

fn com_chave(pedido: reqwest::RequestBuilder, chave: &str) -> reqwest::RequestBuilder {
    pedido.header("apikey", chave).header("Application-Name", "Tungsten").header("Application-Version", env!("CARGO_PKG_VERSION"))
}

/// A conta da chave. No erro: se foi a chave que o Nexus recusou (e não a rede), e o motivo.
async fn validar(http: &reqwest::Client, chave: &str) -> Result<Conta, (bool, String)> {
    let da_rede = |m: &str| (false, m.to_string());
    if chave.len() < 20 || chave.len() > 400 || chave.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return Err((true, "Isso não parece uma chave do Nexus. Ela fica em nexusmods.com, na sua conta, aba API.".into()));
    }
    let r = com_chave(http.get(format!("{V1}/users/validate.json")), chave).send().await.map_err(|_| da_rede("Sem resposta do Nexus Mods. Confira a internet."))?;
    if r.status().as_u16() == 401 {
        return Err((true, "O Nexus não aceitou a chave. Copie de novo em nexusmods.com, na sua conta, aba API.".into()));
    }
    if !r.status().is_success() {
        return Err((false, format!("O Nexus Mods respondeu {}", r.status().as_u16())));
    }
    let v: serde_json::Value = r.json().await.map_err(|_| da_rede("O Nexus Mods respondeu algo que não entendi"))?;
    Ok(Conta { nome: v["name"].as_str().unwrap_or("").to_string(), premium: v["is_premium"].as_bool().unwrap_or(false) })
}

/// O arquivo de um mod que vale instalar: (id, nome do arquivo, versão).
///
/// O PRINCIPAL DO AUTOR primeiro (`is_primary`); sem ele, o arquivo "MAIN" mais novo;
/// sem nenhum, o mais novo que não seja versão velha nem arquivado. Opcionais e
/// atualizações não entram sozinhos: dependem do principal.
fn escolher_arquivo(resposta: &serde_json::Value) -> Option<(u64, String, String)> {
    let lista = resposta["files"].as_array()?;
    let quando = |f: &serde_json::Value| f["uploaded_timestamp"].as_u64().unwrap_or(0);
    let categoria = |f: &serde_json::Value| f["category_name"].as_str().unwrap_or("").to_ascii_uppercase();
    let escolhido = lista.iter().filter(|f| f["is_primary"].as_bool().unwrap_or(false) && categoria(f) == "MAIN").max_by_key(|f| quando(f))
        .or_else(|| lista.iter().filter(|f| categoria(f) == "MAIN").max_by_key(|f| quando(f)))
        .or_else(|| lista.iter().filter(|f| !matches!(categoria(f).as_str(), "OLD_VERSION" | "ARCHIVED" | "")).max_by_key(|f| quando(f)))?;
    Some((
        escolhido["file_id"].as_u64()?,
        escolhido["file_name"].as_str()?.to_string(),
        escolhido["version"].as_str().unwrap_or("").to_string(),
    ))
}

/// O link `nxm://<jogo>/mods/<mod>/files/<arquivo>?key=…&expires=…`, desmontado.
fn ler_nxm(link: &str) -> Option<(String, u32, u64, String, String)> {
    let resto = link.trim().strip_prefix("nxm://")?;
    let (caminho, consulta) = resto.split_once('?').unwrap_or((resto, ""));
    let partes: Vec<&str> = caminho.split('/').collect();
    let [dominio, "mods", id, "files", arquivo] = partes.as_slice() else { return None };
    let valor = |nome: &str| consulta.split('&').find_map(|p| p.strip_prefix(nome)?.strip_prefix('=')).unwrap_or("").to_string();
    let limpo = |t: &str| !t.is_empty() && t.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_'));
    let (chave, expira) = (valor("key"), valor("expires"));
    (limpo(dominio) && limpo(&chave) && limpo(&expira)).then(|| Some((dominio.to_ascii_lowercase(), id.parse().ok()?, arquivo.parse().ok()?, chave, expira))).flatten()
}

/// Registra o `nxm://` para este programa, se ninguém mais o tem. Devolve o motivo
/// quando o link é de outro programa (o Vortex): tomar dele quebraria o Vortex.
fn registrar_nxm() -> Result<(), String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let nosso = exe.to_string_lossy().to_lowercase();
    let chave = "HKCU\\Software\\Classes\\nxm\\shell\\open\\command";
    let reg = |args: &[&str]| std::process::Command::new("reg").args(args).creation_flags(CREATE_NO_WINDOW).output();
    if let Ok(saida) = reg(&["query", chave, "/ve"]) {
        let atual = String::from_utf8_lossy(&saida.stdout).to_lowercase();
        if saida.status.success() && atual.contains(".exe") && !atual.contains(&nosso) && !atual.contains("vitrine") {
            return Err("O link do Nexus (nxm) está com outro programa, como o Vortex. Sem a conta Premium, o download tem que passar por ele.".into());
        }
    }
    let comando = format!("\"{}\" --nxm \"%1\"", exe.display());
    let ok = [
        reg(&["add", "HKCU\\Software\\Classes\\nxm", "/ve", "/d", "URL:NXM Protocol", "/f"]),
        reg(&["add", "HKCU\\Software\\Classes\\nxm", "/v", "URL Protocol", "/d", "", "/f"]),
        reg(&["add", chave, "/ve", "/d", &comando, "/f"]),
    ].iter().all(|s| s.as_ref().is_ok_and(|o| o.status.success()));
    if ok { Ok(()) } else { Err("Não consegui registrar o link do Nexus (nxm) neste usuário.".into()) }
}

/* ------------------------------------------------------------------------ */
/* Baixar e instalar                                                         */
/* ------------------------------------------------------------------------ */

fn pasta_dos_mods(dominio: &str) -> PathBuf {
    raiz().join("mods").join(dominio)
}

fn registro(dominio: &str, id: u32) -> PathBuf {
    pasta_dos_mods(dominio).join(format!("{id}.json"))
}

fn ler_registros(dominio: &str) -> HashMap<u32, Instalado> {
    std::fs::read_dir(pasta_dos_mods(dominio)).map(|e| e.flatten()
        .filter(|e| e.path().extension().is_some_and(|x| x == "json"))
        .filter_map(|e| serde_json::from_slice::<Instalado>(&std::fs::read(e.path()).ok()?).ok())
        .map(|i| (i.id, i)).collect()).unwrap_or_default()
}

/// O registro é o que sabe desfazer o mod: gravado inteiro ou não gravado (uma queda no meio
/// de uma gravação comum deixava o arquivo zerado, e o mod sem remoção).
fn gravar_registro(dominio: &str, feito: &Instalado) -> std::io::Result<()> {
    std::fs::create_dir_all(pasta_dos_mods(dominio))?;
    crate::session_store::atomic_write(&registro(dominio, feito.id), &serde_json::to_vec_pretty(feito)?)
}

/// Prende a pasta de trabalho de uma instalação, enquanto o que isto devolve existir.
fn prender(trabalho: &Path) -> Option<std::fs::File> {
    use std::os::windows::fs::OpenOptionsExt;
    std::fs::OpenOptions::new().write(true).create(true).truncate(false).share_mode(0).open(trabalho.join("em-uso")).ok()
}

/// Há uma instalação viva nesta pasta (deste Tungsten ou de outro aberto)?
fn presa(trabalho: &Path) -> bool {
    use std::os::windows::fs::OpenOptionsExt;
    let marca = trabalho.join("em-uso");
    marca.is_file() && std::fs::OpenOptions::new().read(true).share_mode(0).open(marca).is_err()
}

/// O PC DESLIGOU (ou o Tungsten fechou) NO MEIO DE UMA INSTALAÇÃO: o jogo ficava com metade
/// dos arquivos do mod, os dele guardados noutra pasta, e nada na tela, porque o registro só
/// era gravado no fim. Agora ele é gravado antes de o primeiro arquivo ser mexido, e na
/// próxima abertura da tela o que parou no meio é desfeito. As pastas de download que
/// sobraram (podiam ter gigabytes) também saem.
fn desfazer_interrompidas(dominio: &str) -> Option<(String, bool)> {
    let trabalho = |id: u32| pasta_dos_mods(dominio).join(format!("{id}-baixando"));
    let mut dito = None;
    for feito in ler_registros(dominio).into_values().filter(|f| f.pela_metade && !presa(&trabalho(f.id))) {
        dito = Some(match remover(dominio, feito.id) {
            Ok(nome) => (format!("A instalação de {nome} tinha parado no meio: desfiz, e o jogo está como antes dela."), false),
            Err(motivo) => (motivo, true),
        });
    }
    for e in std::fs::read_dir(pasta_dos_mods(dominio)).into_iter().flatten().flatten() {
        if e.file_name().to_string_lossy().ends_with("-baixando") && !presa(&e.path()) {
            let _ = std::fs::remove_dir_all(e.path());
        }
    }
    dito
}

fn extensao(nome: &str) -> String {
    nome.rsplit('/').next().unwrap_or("").rsplit_once('.').map(|(_, e)| e.to_ascii_lowercase()).unwrap_or_default()
}

/// É um arquivo compactado (pelo começo dele, ou ao menos pelo nome)?
fn e_pacote(caminho: &Path) -> bool {
    use std::io::Read;
    let mut inicio = Vec::new();
    let _ = std::fs::File::open(caminho).map(|f| f.take(6).read_to_end(&mut inicio));
    [&b"PK"[..], b"Rar!", b"7z\xBC\xAF"].iter().any(|m| inicio.starts_with(m))
        || matches!(extensao(&caminho.to_string_lossy().replace('\\', "/")).as_str(), "zip" | "7z" | "rar" | "001" | "gz" | "xz" | "tar" | "tgz" | "bz2")
}

/// Os arquivos de um mod que dá para escolher: o que não é versão velha nem arquivado.
/// Os principais primeiro, depois os outros, dos mais velhos para os mais novos (é a
/// ordem em que são postos: o de depois fica por cima).
fn candidatos(resposta: &serde_json::Value) -> Vec<&serde_json::Value> {
    let categoria = |f: &serde_json::Value| f["category_name"].as_str().unwrap_or("").to_ascii_uppercase();
    let mut lista: Vec<&serde_json::Value> = resposta["files"].as_array().map(|l| l.iter().filter(|f| !matches!(categoria(f).as_str(), "OLD_VERSION" | "ARCHIVED" | "")).collect()).unwrap_or_default();
    lista.sort_by_key(|f| (categoria(f) != "MAIN", f["uploaded_timestamp"].as_u64().unwrap_or(0)));
    lista
}

fn categoria_em_portugues(c: &str) -> &'static str {
    match c.to_ascii_uppercase().as_str() {
        "MAIN" => "principal",
        "UPDATE" => "atualização",
        "OPTIONAL" => "opcional",
        "MISCELLANEOUS" => "diversos",
        _ => "arquivo",
    }
}

/// O que uma instalação tem em mãos (para não passar dez coisas a cada função).
struct Obra<'a> {
    c: &'a Contexto,
    r: &'a Compartilhado,
    canal: &'a Canal,
    rt: tokio::runtime::Runtime,
    http: reqwest::Client,
    /// O endereço da API (nos testes, um servidor daqui mesmo).
    api: String,
    chave: String,
    pasta_do_jogo: PathBuf,
    exe: Option<PathBuf>,
    /// O que vai na frente de cada etapa ("Dependência 1 de 2: X · ").
    prefixo: std::cell::RefCell<String>,
    /// O `parar` dele é o "cancelar" da pessoa: vale para a espera, o download e o extrator.
    progresso: Arc<crate::hatch::Progresso>,
}

/// Por que um mod não instalou. `sem_arquivo`: não há o que baixar (a página saiu do ar, o
/// autor escondeu os arquivos), e tentar de novo não muda nada.
#[derive(Debug)]
struct Falha {
    motivo: String,
    sem_arquivo: bool,
}

impl From<String> for Falha {
    fn from(motivo: String) -> Self { Self { motivo, sem_arquivo: false } }
}

impl From<&str> for Falha {
    fn from(motivo: &str) -> Self { motivo.to_string().into() }
}

const CANCELADA: &str = "Instalação cancelada.";

fn instalar(c: &Contexto, id: u32, alvo: &Mod, r: &Compartilhado, canal: &Canal, progresso: Arc<crate::hatch::Progresso>) -> Result<String, String> {
    let pasta_do_jogo = c.jogo.pasta.clone().filter(|p| p.is_dir()).ok_or("Não achei a pasta deste jogo no disco: sem ela não há onde pôr o mod.")?;
    let chave = ler_chave();
    if chave.is_empty() {
        return Err("Falta a chave da sua conta Nexus Mods. Aperte X para colar a chave (nexusmods.com, sua conta, aba API).".into());
    }
    let exe = c.jogo.exe.clone().filter(|e| e.is_file()).or_else(|| crate::renodx::executavel_do_jogo(&pasta_do_jogo, &c.jogo.nome, None));
    let o = Obra {
        c, r, canal, chave, pasta_do_jogo, exe,
        rt: tokio::runtime::Builder::new_current_thread().enable_all().build().map_err(|e| e.to_string())?,
        http: cliente().ok_or("Não consegui preparar a rede")?,
        prefixo: Default::default(),
        progresso,
        api: V1.into(),
    };

    // As dependências primeiro, e as dependências delas antes: o que já está instalado
    // por aqui não é baixado de novo; o que é de fora do Nexus é dito no fim.
    o.etapa("Vendo do que o mod precisa…", -1.0);
    let ja: std::collections::HashSet<u32> = ler_registros(&c.dominio).into_keys().collect();
    let mut vistos = std::collections::HashSet::from([id]);
    let (mut fila, mut fora) = (Vec::new(), Vec::new());
    o.resolver(&alvo.requisitos, &ja, &mut vistos, &mut fila, &mut fora, 0);
    let mut postas: Vec<String> = Vec::new();
    for (i, (dependencia, nome)) in fila.iter().enumerate() {
        *o.prefixo.borrow_mut() = format!("Dependência {} de {}: {nome} · ", i + 1, fila.len());
        match o.um(*dependencia, nome, None) {
            Ok(_) => postas.push(nome.clone()),
            /* A DEPENDÊNCIA QUE NÃO EXISTE MAIS NÃO IMPEDE O MOD. O autor não atualiza a lista,
             * e um mod que pedia uma página apagada nunca instalava por aqui. É dito no fim. */
            Err(f) if f.sem_arquivo => fora.push(format!("{nome} (sem arquivo no Nexus)")),
            Err(f) if f.motivo == CANCELADA => return Err(CANCELADA.into()),
            Err(f) => return Err(format!("A dependência {nome} não instalou: {}{}", f.motivo, if postas.is_empty() { "" } else { " As anteriores ficaram instaladas." })),
        }
    }
    o.prefixo.borrow_mut().clear();
    let feito = o.um(id, &alvo.nome, Some(&alvo.versao)).map_err(|f| f.motivo)?;

    let onde = feito.onde.strip_prefix("a pasta").map(|r| format!("na pasta{r}")).unwrap_or_else(|| format!("em {}", feito.onde));
    let mut frase = format!("{} instalado {onde} ({} {})", feito.nome, feito.arquivos.len(), if feito.arquivos.len() == 1 { "arquivo" } else { "arquivos" });
    if !feito.plugins.is_empty() {
        frase.push_str(" · plugin ligado na ordem de carga");
    }
    // O jogo não carrega o plugin sozinho, e "instalado" sem isto parecia mod quebrado.
    if let Some(p) = plugins_desligados(&c.dominio, &c.jogo, &feito).first() {
        frase.push_str(&format!(" · falta ligar {p} na lista de plugins do jogo (se ele nunca foi aberto, abra uma vez)"));
    }
    if !postas.is_empty() {
        frase.push_str(&format!(" · junto, o que ele precisa: {}", postas.join(", ")));
    }
    if !fora.is_empty() {
        frase.push_str(&format!(" · precisa também, de fora daqui: {}", fora.join(", ")));
    }
    Ok(frase)
}

impl Obra<'_> {
    fn parou(&self) -> bool {
        self.progresso.parar.load(std::sync::atomic::Ordering::Acquire)
    }

    fn etapa(&self, texto: &str, fracao: f32) {
        if self.parou() {
            return; // A tela já diz "Cancelando…".
        }
        let texto = format!("{}{texto}", self.prefixo.borrow());
        publicar(self.r, |x| if let Some(a) = x.andamento.as_mut() { a.etapa = texto; a.fracao = fracao; });
    }

    /// Mostra a pergunta na tela e espera a resposta (as marcas por grupo).
    fn perguntar(&self, mut p: Pergunta) -> Result<Vec<Vec<bool>>, String> {
        if self.parou() {
            return Err(CANCELADA.into());
        }
        static N: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
        p.n = N.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let formato: Vec<usize> = p.grupos.iter().map(|g| g.opcoes.len()).collect();
        let (tx, rx) = mpsc::channel();
        *self.canal.lock().unwrap_or_else(|e| e.into_inner()) = Some((p.n, tx));
        self.etapa("Esperando a sua escolha…", -1.0);
        publicar(self.r, |x| x.pergunta = Some(p));
        match rx.recv_timeout(Duration::from_secs(1800)) {
            // A resposta vem da tela: fica do tamanho da pergunta, venha como vier.
            Ok(Some(mut marcas)) => {
                marcas.resize(formato.len(), Vec::new());
                for (m, n) in marcas.iter_mut().zip(&formato) {
                    m.resize(*n, false);
                }
                Ok(marcas)
            }
            Ok(None) => Err(CANCELADA.into()),
            Err(_) => {
                *self.canal.lock().unwrap_or_else(|e| e.into_inner()) = None;
                publicar(self.r, |x| x.pergunta = None);
                Err("A escolha não veio em 30 minutos: instalação cancelada.".into())
            }
        }
    }

    /// A ordem de instalação das dependências (as mais fundas primeiro).
    #[allow(clippy::too_many_arguments)]
    fn resolver(&self, requisitos: &[Requisito], ja: &std::collections::HashSet<u32>, vistos: &mut std::collections::HashSet<u32>, fila: &mut Vec<(u32, String)>, fora: &mut Vec<String>, fundo: usize) {
        for q in requisitos {
            if !q.automatico() {
                let nome = if q.url.is_empty() { q.nome.clone() } else { format!("{} ({})", q.nome, q.url) };
                if !fora.contains(&nome) {
                    fora.push(nome);
                }
                continue;
            }
            if ja.contains(&q.id) || !vistos.insert(q.id) {
                continue;
            }
            if fila.len() >= 16 {
                fora.push(q.nome.clone()); // Demais para ir sozinho: é dito, e não esquecido.
                continue;
            }
            if fundo < 5 {
                let dela = self.rt.block_on(requisitos_de(&self.http, self.c.jogo_id, q.id));
                self.resolver(&dela, ja, vistos, fila, fora, fundo + 1);
            }
            fila.push((q.id, q.nome.clone()));
        }
    }

    /// O endereço de download de um arquivo: direto (Premium) ou pelo clique no site.
    fn endereco(&self, id: u32, arquivo: u64) -> Result<String, String> {
        let dominio = self.c.dominio.as_str();
        let pedir_link = |extra: &str| -> Result<Result<String, u16>, String> {
            self.rt.block_on(async {
                let resposta = com_chave(self.http.get(format!("{}/games/{dominio}/mods/{id}/files/{arquivo}/download_link.json{extra}", self.api)), &self.chave).send().await.map_err(|_| "Sem resposta do Nexus Mods.".to_string())?;
                let status = resposta.status().as_u16();
                if status != 200 {
                    return Ok(Err(status));
                }
                let v: serde_json::Value = resposta.json().await.map_err(|_| "O Nexus respondeu algo que não entendi".to_string())?;
                v[0]["URI"].as_str().map(|u| Ok(u.to_string())).ok_or_else(|| "O Nexus não deu endereço de download".to_string())
            })
        };
        match pedir_link("")? {
            Ok(url) => Ok(url),
            Err(403) => {
                registrar_nxm()?;
                let _ = std::fs::remove_file(arquivo_do_link());
                let pagina = format!("https://www.nexusmods.com/{dominio}/mods/{id}?tab=files&file_id={arquivo}&nmm=1");
                /* PELO SHELL, E NÃO PELO `cmd /C start`: sem aspas (o Rust só põe com espaço),
                 * o cmd lia cada `&` do endereço como outro comando, e a página abria sem
                 * `file_id` e sem `nmm=1`, que é o que faz o "Slow download" devolver o link
                 * `nxm://`. A instalação esperava os 5 minutos e desistia. */
                crate::launch::hand_to_system(&pagina);
                self.etapa("Conta gratuita: clique em \"Slow download\" na página que abriu. O resto é por aqui.", -1.0);
                let inicio = Instant::now();
                let (chave_do_link, expira) = loop {
                    std::thread::sleep(Duration::from_millis(700));
                    if self.parou() {
                        return Err(CANCELADA.into());
                    }
                    let achado = std::fs::read_to_string(arquivo_do_link()).ok().and_then(|l| ler_nxm(&l))
                        .filter(|(d, m, a, _, _)| d == dominio && *m == id && *a == arquivo);
                    if let Some((_, _, _, k, e)) = achado {
                        let _ = std::fs::remove_file(arquivo_do_link());
                        break (k, e);
                    }
                    if inicio.elapsed() > Duration::from_secs(300) {
                        return Err("O clique em \"Slow download\" não chegou em 5 minutos. Tente de novo.".into());
                    }
                };
                pedir_link(&format!("?key={chave_do_link}&expires={expira}"))?.map_err(|s| format!("O Nexus recusou o link do site ({s}). Tente de novo."))
            }
            Err(429) => Err("O Nexus limitou os pedidos desta conta por hoje. Tente mais tarde.".into()),
            Err(outro) => Err(format!("O Nexus Mods não liberou o download ({outro}).")),
        }
    }

    fn baixar(&self, endereco: &str, pacote: &Path, rotulo: &str) -> Result<(), String> {
        self.rt.block_on(async {
            use std::io::Write;
            /* O LIMITE É DE SILÊNCIO, e não do download inteiro: com uma hora no total, um mod de
             * 20 GB numa internet comum caía sempre no meio, e uma conexão muda segurava a
             * instalação por uma hora. */
            const SILENCIO: Duration = Duration::from_secs(60);
            let calada = |_| "O servidor de arquivos do Nexus parou de responder. Tente de novo.".to_string();
            let pedido = self.http.get(endereco).timeout(Duration::from_secs(48 * 3600)).send();
            let mut resposta = tokio::time::timeout(SILENCIO, pedido).await.map_err(calada)?.map_err(|_| "O download do mod não começou.".to_string())?;
            if !resposta.status().is_success() {
                return Err(format!("O servidor de arquivos do Nexus respondeu {}", resposta.status().as_u16()));
            }
            let total = resposta.content_length().unwrap_or(0);
            let mut saida = std::fs::File::create(pacote).map_err(|e| format!("Não consegui gravar o mod: {e}"))?;
            let (mut feito, mut ultimo, mut desde) = (0u64, Instant::now(), 0u64);
            while let Some(pedaco) = tokio::time::timeout(SILENCIO, resposta.chunk()).await.map_err(calada)?.map_err(|_| "A conexão caiu no meio do download do mod.".to_string())? {
                if self.parou() {
                    return Err(CANCELADA.into());
                }
                saida.write_all(&pedaco).map_err(|e| format!("Não consegui gravar o mod: {e}"))?;
                feito += pedaco.len() as u64;
                if ultimo.elapsed() > Duration::from_millis(500) {
                    let bps = ((feito - desde) as f64 / ultimo.elapsed().as_secs_f64()) as u64;
                    (ultimo, desde) = (Instant::now(), feito);
                    let de = if total > 0 { format!(" de {}", crate::queue::tamanho(total)) } else { String::new() };
                    self.etapa(&format!("Baixando{rotulo} · {}{de}", crate::queue::tamanho(feito)), if total > 0 { feito as f32 / total as f32 } else { -1.0 });
                    publicar(self.r, |x| if let Some(a) = x.andamento.as_mut() { a.bytes_por_segundo = bps; });
                }
            }
            publicar(self.r, |x| if let Some(a) = x.andamento.as_mut() { a.bytes_por_segundo = 0; });
            Ok(())
        })
    }

    /// Um mod inteiro: escolher os arquivos, baixar, descompactar, decidir a pasta e pôr.
    /// `pagina`: a versão que a página dele diz, só no mod que a pessoa pediu, que é o que
    /// pergunta quais arquivos; as dependências vão com o arquivo principal.
    fn um(&self, id: u32, nome: &str, pagina: Option<&str>) -> Result<Instalado, Falha> {
        if self.parou() {
            return Err(CANCELADA.into());
        }
        let dominio = self.c.dominio.as_str();
        self.etapa("Pedindo os arquivos ao Nexus…", -1.0);
        let resposta: serde_json::Value = self.rt.block_on(async {
            let resposta = com_chave(self.http.get(format!("{}/games/{dominio}/mods/{id}/files.json", self.api)), &self.chave).send().await.map_err(|_| "Sem resposta do Nexus Mods.".to_string())?;
            match resposta.status().as_u16() {
                200 => resposta.json().await.map_err(|_| Falha::from("O Nexus respondeu algo que não entendi")),
                401 => Err("O Nexus não aceitou a chave da conta. Aperte X e cole de novo.".into()),
                403 => Err(Falha { motivo: "O autor escondeu os arquivos deste mod.".into(), sem_arquivo: true }),
                404 => Err(Falha { motivo: "Este mod não está mais no Nexus.".into(), sem_arquivo: true }),
                429 => Err("O Nexus limitou os pedidos desta conta por hoje. Tente mais tarde.".into()),
                outro => Err(format!("O Nexus Mods respondeu {outro}").into()),
            }
        })?;
        let principal = escolher_arquivo(&resposta).ok_or(Falha { motivo: "Este mod não tem arquivo para baixar.".into(), sem_arquivo: true })?;
        let todos = candidatos(&resposta);
        let mut escolhidos = vec![principal.clone()];
        if pagina.is_some() && todos.len() > 1 {
            let opcoes = todos.iter().map(|f| {
                let titulo = f["name"].as_str().filter(|n| !n.trim().is_empty()).or(f["file_name"].as_str()).unwrap_or("arquivo").trim().to_string();
                let tamanho = f["size_kb"].as_u64().or(f["size"].as_u64()).map(|kb| format!(" · {}", crate::queue::tamanho(kb * 1024))).unwrap_or_default();
                let versao = f["version"].as_str().filter(|v| !v.is_empty()).map(|v| format!(" · {v}")).unwrap_or_default();
                OpcaoP {
                    nome: format!("{titulo} · {}{versao}{tamanho}", categoria_em_portugues(f["category_name"].as_str().unwrap_or(""))),
                    descricao: f["description"].as_str().unwrap_or("").replace("<br />", " ").replace("<br>", " ").split_whitespace().collect::<Vec<_>>().join(" "),
                    marcada: f["file_id"].as_u64() == Some(principal.0),
                    travada: false,
                }
            }).collect();
            let marcas = self.perguntar(Pergunta {
                titulo: nome.to_string(),
                sub: "Este mod tem mais de um arquivo. Marque os que quer instalar.".into(),
                grupos: vec![GrupoP { nome: "Arquivos".into(), tipo: Escolha::AoMenosUma, opcoes }],
                ..Default::default()
            })?;
            escolhidos = todos.iter().zip(&marcas[0]).filter(|(_, m)| **m).filter_map(|(f, _)| {
                Some((f["file_id"].as_u64()?, f["file_name"].as_str()?.to_string(), f["version"].as_str().unwrap_or("").to_string()))
            }).collect();
            if escolhidos.is_empty() {
                escolhidos = vec![principal.clone()];
            }
        }
        let versao = escolhidos.iter().find(|e| e.0 == principal.0).unwrap_or(&escolhidos[0]).2.clone();

        // Baixar e descompactar cada arquivo, um por cima do outro, na pasta de trabalho.
        let trabalho = pasta_dos_mods(dominio).join(format!("{id}-baixando"));
        let _ = std::fs::remove_dir_all(&trabalho);
        std::fs::create_dir_all(&trabalho).map_err(|e| format!("Não consegui criar a pasta do mod: {e}"))?;
        // Enquanto esta marca estiver presa, ninguém trata a pasta como resto de uma queda.
        let em_uso = prender(&trabalho);
        let fim = self.na_pasta(id, nome, &versao, pagina.unwrap_or(""), &escolhidos, &trabalho);
        drop(em_uso);
        let _ = std::fs::remove_dir_all(&trabalho);
        Ok(fim?)
    }

    fn na_pasta(&self, id: u32, nome: &str, versao: &str, pagina: &str, escolhidos: &[(u64, String, String)], trabalho: &Path) -> Result<Instalado, String> {
        let dominio = self.c.dominio.as_str();
        for (i, (arquivo, nome_do_arquivo, _)) in escolhidos.iter().enumerate() {
            let rotulo = if escolhidos.len() > 1 { format!(" o arquivo {} de {}", i + 1, escolhidos.len()) } else { String::new() };
            let endereco = self.endereco(id, *arquivo)?;
            let nome_seguro: String = nome_do_arquivo.chars().map(|ch| if ch.is_control() || r#"\/:*?"<>|"#.contains(ch) { '_' } else { ch }).collect();
            let nome_seguro = match nome_seguro.trim_matches(|c: char| c == '.' || c.is_whitespace()) { "" => "mod.zip", n => n };
            let pacote = trabalho.join(nome_seguro);
            self.baixar(&endereco, &pacote, &rotulo)?;
            self.etapa("Descompactando…", -1.0);
            let aqui = trabalho.join(format!("x{i}"));
            let _ = std::fs::create_dir_all(&aqui);
            if !e_pacote(&pacote) {
                // O autor publicou o arquivo solto (um .pak, um .esp): não há o que descompactar.
                if matches!(extensao(nome_seguro).as_str(), "exe" | "msi" | "bat") {
                    return Err("O autor publicou um instalador para abrir à mão no Windows, e não os arquivos do mod. Baixe pela página dele.".into());
                }
                std::fs::rename(&pacote, aqui.join(nome_seguro)).map_err(|e| format!("Não consegui preparar o mod: {e}"))?;
                continue;
            }
            // A porcentagem do extrator vai para a linha enquanto ele trabalha.
            let fim = {
                use std::sync::atomic::{AtomicBool, Ordering};
                let (r, progresso, acabou) = (self.r, &self.progresso, AtomicBool::new(false));
                std::thread::scope(|s| {
                    s.spawn(|| {
                        let mut antes = u32::MAX;
                        while !acabou.load(Ordering::Acquire) {
                            let m = progresso.milesimos.load(Ordering::Relaxed);
                            if m != antes {
                                antes = m;
                                publicar(r, |x| if let Some(a) = x.andamento.as_mut().filter(|a| a.etapa.contains("Descompactando")) { a.fracao = m as f32 / 1000.0; });
                            }
                            std::thread::sleep(std::time::Duration::from_millis(250));
                        }
                    });
                    let fim = crate::hatch::extrair(&pacote, &aqui, progresso);
                    acabou.store(true, Ordering::Release);
                    fim
                })
            };
            if self.parou() {
                return Err(CANCELADA.into());
            }
            if fim != crate::hatch::Fim::Ok {
                return Err(format!("Mod baixado, mas {}", fim.frase()));
            }
            let _ = std::fs::remove_file(&pacote);
        }

        self.etapa("Instalando na pasta do jogo…", -1.0);
        /* CADA ARQUIVO DO MOD TEM O PLANO DELE. Antes o conteúdo de todos era misturado numa
         * pasta só: com o principal em "Mod v2\\Data" e o opcional em "Remendo\\Data", não havia
         * mais uma pasta de embrulho em comum, e tudo ia parar solto na pasta do jogo; e, com
         * dois instaladores de opções, o do segundo apagava o do primeiro. */
        let (mut planos, mut simples): (Vec<Option<Plano>>, Vec<(usize, Vec<String>)>) = (Vec::new(), Vec::new());
        for i in 0..escolhidos.len() {
            let raiz = trabalho.join(format!("x{i}"));
            let mut relativos = Vec::new();
            listar_arquivos(&raiz, &raiz, &mut relativos);
            planos.push(self.com_opcoes(&raiz, &relativos, nome)?.map(|p| p.dentro_de(&format!("x{i}"))));
            if planos[i].is_none() {
                simples.push((i, relativos));
            }
        }
        let dos_simples = match planejar_pacotes(&simples, &self.pasta_do_jogo, self.exe.as_deref(), nome) {
            // O opcional que só tem um leia-me não impede o principal, que já tem plano.
            Err(_) if planos.iter().any(Option::is_some) => Vec::new(),
            outro => outro?,
        };
        for (i, plano) in dos_simples {
            planos[i] = Some(self.variante(plano, nome)?);
        }
        let plano = juntar(planos.into_iter().flatten().collect(), &self.pasta_do_jogo);
        if self.parou() {
            return Err(CANCELADA.into());
        }
        let mut feito = aplicar(&plano, trabalho, dominio, id, if nome.is_empty() { &escolhidos[0].1 } else { nome }, versao, pagina)?;
        ligar_plugins(dominio, &self.c.jogo, &mut feito);
        Ok(feito)
    }

    /// O plano do pacote que traz um instalador com opções (FOMOD); `None` se ele não traz.
    fn com_opcoes(&self, extraido: &Path, relativos: &[String], nome: &str) -> Result<Option<Plano>, String> {
        const XML: &str = "fomod/moduleconfig.xml";
        let Some(xml) = relativos.iter().find(|a| { let m = a.to_ascii_lowercase(); m.ends_with(XML) && (m.len() == XML.len() || m[..m.len() - XML.len()].ends_with('/')) && m.matches('/').count() <= 3 }) else { return Ok(None) };
        // O autor diz o que vai e para onde, conforme o que a pessoa escolher.
        let raiz = extraido.join(xml[..xml.len() - XML.len()].trim_end_matches('/'));
        let config = crate::fomod::ler(&std::fs::read(extraido.join(xml)).map_err(|e| format!("Não consegui ler o instalador do mod: {e}"))?)?;
        let pares = self.assistente(&config, nome, &raiz)?;
        if pares.is_empty() {
            return Err("Com as opções escolhidas, o instalador do mod não põe arquivo nenhum.".into());
        }
        let origem_de: HashMap<String, String> = pares.iter().filter_map(|(de, para)| {
            Some((para.clone(), de.strip_prefix(extraido).ok()?.to_string_lossy().replace('\\', "/")))
        }).collect();
        let virtuais: Vec<String> = pares.into_iter().map(|(_, para)| para).collect();
        let mut plano = planejar_com(&virtuais, &self.pasta_do_jogo, self.exe.as_deref(), nome, true)?;
        plano.arquivos.retain_mut(|(origem, _)| match origem_de.get(origem.as_str()) {
            Some(real) => { *origem = real.clone(); true }
            None => false,
        });
        Ok(Some(plano))
    }

    /// O pacote com o mesmo arquivo em duas pastas ("Leve\\mod.pak" e "Forte\\mod.pak") traz
    /// versões para escolher uma: pergunta qual. Antes ia a última, sem dizer.
    fn variante(&self, mut plano: Plano, nome: &str) -> Result<Plano, String> {
        let pastas = variantes(&plano);
        if pastas.len() < 2 {
            return Ok(plano);
        }
        let opcoes = pastas.iter().enumerate().map(|(i, p)| {
            let titulo = p.split_once('/').map(|(_, r)| r).filter(|r| !r.is_empty()).unwrap_or("A da raiz do pacote").replace('/', " · ");
            OpcaoP { nome: titulo, marcada: i == 0, ..Default::default() }
        }).collect();
        let marcas = self.perguntar(Pergunta {
            titulo: nome.to_string(),
            sub: "O pacote traz mais de uma versão dos mesmos arquivos. Escolha uma.".into(),
            grupos: vec![GrupoP { nome: "Versão".into(), tipo: Escolha::Uma, opcoes }],
            ..Default::default()
        })?;
        let fica = marcas[0].iter().position(|m| *m).unwrap_or(0);
        plano.arquivos.retain(|(origem, _)| pastas.iter().position(|p| p == pasta_de(origem)).is_none_or(|i| i == fica));
        Ok(plano)
    }

    /// Os passos do instalador com opções, um por vez; devolve (origem, destino) de tudo
    /// o que as escolhas mandam instalar.
    fn assistente(&self, config: &crate::fomod::Config, nome: &str, raiz: &Path) -> Result<Vec<(PathBuf, String)>, String> {
        use crate::fomod::Tipo;
        let jogo = self.pasta_do_jogo.clone();
        let existe = move |arquivo: &str| jogo.join("Data").join(arquivo).exists() || jogo.join(arquivo).exists();
        let mut escolhas: Vec<(usize, Vec<Vec<bool>>)> = Vec::new();
        for (i, passo) in config.passos.iter().enumerate() {
            let flags = config.flags(&escolhas);
            if !passo.visivel.vale(&flags, &existe) {
                continue;
            }
            let padroes: Vec<Vec<(bool, bool)>> = passo.grupos.iter().map(|g| crate::fomod::marcas_padrao(g, &flags, &existe)).collect();
            // Passo em que nada se escolhe (tudo obrigatório): vai sem perguntar.
            let marcas = if padroes.iter().flatten().any(|(_, travada)| !travada) {
                let grupos = passo.grupos.iter().zip(&padroes).map(|(g, p)| GrupoP {
                    nome: g.nome.clone(),
                    tipo: match g.tipo { Tipo::ExatamenteUm => Escolha::Uma, Tipo::NoMaximoUm => Escolha::AteUma, Tipo::PeloMenosUm => Escolha::AoMenosUma, Tipo::Qualquer => Escolha::Livre, Tipo::Todos => Escolha::Todas },
                    opcoes: g.opcoes.iter().zip(p).map(|(o, (marcada, travada))| OpcaoP { nome: o.nome.clone(), descricao: o.descricao.clone(), marcada: *marcada, travada: *travada }).collect(),
                }).collect();
                let sub = format!("Instalador do mod · passo {} de {}{}", i + 1, config.passos.len(), if passo.nome.is_empty() { String::new() } else { format!(" · {}", passo.nome) });
                self.perguntar(Pergunta { titulo: nome.to_string(), sub, grupos, ..Default::default() })?
            } else {
                padroes.iter().map(|g| g.iter().map(|(marcada, _)| *marcada).collect()).collect()
            };
            escolhas.push((i, marcas));
        }
        Ok(crate::fomod::expandir(&config.arquivos(&escolhas, &existe), raiz))
    }
}

/* ------------------------------------------------------------------------ */
/* A ordem de carga dos jogos da Bethesda                                    */
/* ------------------------------------------------------------------------ */

/// O `plugins.txt` do jogo. O Skyrim SE e os Fallout 4 em diante marcam os ligados com um
/// asterisco; os antigos (ver `sem_asterisco`) escrevem no arquivo só os ligados.
///
/// O MESMO JOGO TEM UMA PASTA POR LOJA: com a da Steam e a da GOG no PC, valia sempre a da
/// Steam, e o plugin era ligado no jogo errado.
fn plugins_txt(dominio: &str, jogo: &crate::renodx::Jogo) -> Option<PathBuf> {
    let vr = jogo.nome.split_whitespace().any(|p| p.eq_ignore_ascii_case("VR"));
    let pastas: &[&str] = match dominio {
        "skyrimspecialedition" if vr => &["Skyrim VR"],
        "skyrimspecialedition" => &["Skyrim Special Edition", "Skyrim Special Edition GOG", "Skyrim Special Edition EPIC", "Skyrim Special Edition MS"],
        "enderalspecialedition" => &["Enderal Special Edition"],
        "fallout4" if vr => &["Fallout4VR"],
        "fallout4" => &["Fallout4", "Fallout4 MS"],
        "starfield" => &["Starfield"],
        "skyrim" => &["Skyrim"],
        "newvegas" => &["FalloutNV"],
        "fallout3" => &["Fallout3"],
        "oblivion" => &["Oblivion"],
        _ => &[],
    };
    let local = PathBuf::from(std::env::var_os("LOCALAPPDATA")?);
    let loja = jogo.pasta.as_deref().map(loja_da_pasta).unwrap_or("");
    let ha: Vec<&&str> = pastas.iter().filter(|p| local.join(p).is_dir()).collect();
    let qual = ha.iter().find(|p| !loja.is_empty() && p.ends_with(loja)).or(ha.first())?;
    Some(local.join(qual).join("plugins.txt"))
}

/// De que loja é a pasta do jogo, pelos arquivos que ela deixa (vazio: Steam, ou não se sabe).
fn loja_da_pasta(pasta: &Path) -> &'static str {
    let nomes: Vec<String> = std::fs::read_dir(pasta).into_iter().flatten().flatten().map(|e| e.file_name().to_string_lossy().to_lowercase()).collect();
    if nomes.iter().any(|n| n.starts_with("goggame-") || n == "galaxy64.dll") {
        " GOG"
    } else if nomes.iter().any(|n| n == ".egstore") {
        " EPIC"
    } else if nomes.iter().any(|n| n == "appxmanifest.xml") {
        " MS"
    } else {
        ""
    }
}

/// Os jogos em que estar escrito no arquivo já é estar ligado.
fn sem_asterisco(txt: &Path) -> bool {
    txt.parent().and_then(Path::file_name).is_some_and(|n| ["Skyrim", "FalloutNV", "Fallout3", "Oblivion"].iter().any(|s| n.eq_ignore_ascii_case(s)))
}

/* O `plugins.txt` É LIDO E GRAVADO EM BYTES. O jogo o escreve na página de código do
 * Windows (um plugin "Señor.esp" não é UTF-8 válido): lido como texto, as letras com
 * acento viravam o sinal de caractere inválido e eram gravadas assim, e o plugin de OUTRO mod deixava de
 * carregar. As linhas que não são nossas voltam para o disco byte a byte. */
fn linhas_do_txt(txt: &Path) -> Vec<Vec<u8>> {
    let mut linhas: Vec<Vec<u8>> = std::fs::read(txt).map(|b| b.split(|c| *c == b'\n').map(|l| l.strip_suffix(b"\r").unwrap_or(l).to_vec()).collect()).unwrap_or_default();
    while linhas.last().is_some_and(|l| l.is_empty()) {
        linhas.pop();
    }
    linhas
}

fn gravar_txt(txt: &Path, linhas: &[Vec<u8>]) -> std::io::Result<()> {
    let mut saida = Vec::new();
    for l in linhas {
        saida.extend_from_slice(l);
        saida.extend_from_slice(b"\r\n");
    }
    crate::session_store::atomic_write(txt, &saida)
}

/// (ligado, nome do plugin) de uma linha, sem os espaços e sem a marca de início do arquivo.
fn plugin_da_linha(linha: &[u8], simples: bool) -> (bool, &[u8]) {
    let l = linha.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(linha).trim_ascii();
    match l.strip_prefix(b"*") {
        Some(nome) => (true, nome.trim_ascii()),
        None => (simples, l),
    }
}

/// Os plugins do mod que o jogo não vai carregar: o arquivo dele não os tem ligados (o jogo
/// nunca foi aberto, o arquivo não deixa gravar, ou é um jogo cuja lista não conhecemos).
fn plugins_desligados(dominio: &str, jogo: &crate::renodx::Jogo, feito: &Instalado) -> Vec<String> {
    let txt = plugins_txt(dominio, jogo);
    let linhas = txt.as_deref().map(linhas_do_txt).unwrap_or_default();
    let simples = txt.as_deref().is_some_and(sem_asterisco);
    plugins_de(feito).into_iter().filter(|p| !linhas.iter().any(|l| {
        let (ligado, nome) = plugin_da_linha(l, simples);
        ligado && nome.eq_ignore_ascii_case(p.as_bytes())
    })).collect()
}

/// Liga os plugins no arquivo; devolve os que ligou (para a remoção desligar só esses).
fn ligar_em(txt: &Path, nomes: &[String]) -> Vec<String> {
    let (mut linhas, simples) = (linhas_do_txt(txt), sem_asterisco(txt));
    let mut ligados = Vec::new();
    for nome in nomes {
        let e_ele = |l: &Vec<u8>| plugin_da_linha(l, simples).1.eq_ignore_ascii_case(nome.as_bytes());
        if linhas.iter().any(|l| e_ele(l) && plugin_da_linha(l, simples).0) {
            continue;
        }
        let ligada = if simples { nome.clone() } else { format!("*{nome}") }.into_bytes();
        match linhas.iter_mut().find(|l| e_ele(l)) {
            Some(l) => *l = ligada,
            None => linhas.push(ligada),
        }
        ligados.push(nome.clone());
    }
    if !ligados.is_empty() && gravar_txt(txt, &linhas).is_err() {
        return Vec::new();
    }
    ligados
}

fn desligar_em(txt: &Path, nomes: &[String]) {
    if !txt.is_file() {
        return;
    }
    let (antes, simples) = (linhas_do_txt(txt), sem_asterisco(txt));
    let linhas: Vec<Vec<u8>> = antes.iter().filter(|l| {
        let (ligado, nome) = plugin_da_linha(l, simples);
        !(ligado && nomes.iter().any(|m| m.as_bytes().eq_ignore_ascii_case(nome)))
    }).cloned().collect();
    if linhas.len() != antes.len() {
        let _ = gravar_txt(txt, &linhas);
    }
}

/// Mod com `.esp`/`.esm`/`.esl` na pasta `Data`: sem a linha no `plugins.txt` o jogo
/// não o carrega. Fica anotado no registro, para a remoção tirar a linha.
fn ligar_plugins(dominio: &str, jogo: &crate::renodx::Jogo, feito: &mut Instalado) {
    let nomes = plugins_de(feito);
    // Os que a versão anterior deste mod já tinha ligado (ver `aplicar`): continuam na
    // linha em que estavam; os que a versão nova não traz mais saem do arquivo.
    let herdados = std::mem::take(&mut feito.plugins);
    let txt_de_antes = feito.plugins_txt.take();
    let (ficam, saem): (Vec<String>, Vec<String>) = herdados.into_iter().partition(|h| nomes.iter().any(|n| n.eq_ignore_ascii_case(h)));
    if let Some(txt) = txt_de_antes.as_deref().filter(|_| !saem.is_empty()) {
        desligar_em(txt, &saem);
    }
    let txt = plugins_txt(dominio, jogo).filter(|_| !nomes.is_empty());
    let mut ligados = ficam;
    if let Some(txt) = txt.as_deref() {
        for novo in ligar_em(txt, &nomes) {
            if !ligados.iter().any(|l| l.eq_ignore_ascii_case(&novo)) {
                ligados.push(novo);
            }
        }
    }
    let mudou = !ligados.is_empty() || !saem.is_empty();
    if !ligados.is_empty() {
        feito.plugins_txt = txt.or(txt_de_antes);
    }
    feito.plugins = ligados;
    if mudou {
        let _ = gravar_registro(dominio, feito);
    }
}

/// Os plugins que o mod pôs direto na `Data` do jogo. O pacote que traz a pasta `Data`
/// dentro dele é posto a partir da pasta do jogo (`Data/Mod.esp`): antes só valia o que
/// tinha a `Data` como base, e o plugin desses mods ficava sem ligar.
fn plugins_de(feito: &Instalado) -> Vec<String> {
    feito.arquivos.iter()
        .filter(|a| a.extension().and_then(|e| e.to_str()).is_some_and(|e| matches!(e.to_ascii_lowercase().as_str(), "esp" | "esm" | "esl")))
        .filter(|a| feito.base.join(a).parent().and_then(Path::file_name).is_some_and(|n| n.eq_ignore_ascii_case("Data")))
        .filter_map(|a| a.file_name().map(|n| n.to_string_lossy().into_owned())).collect()
}

fn listar_arquivos(raiz: &Path, pasta: &Path, saida: &mut Vec<String>) {
    let Ok(entradas) = std::fs::read_dir(pasta) else { return };
    for entrada in entradas.flatten() {
        let caminho = entrada.path();
        if caminho.is_dir() {
            listar_arquivos(raiz, &caminho, saida);
        } else if let Ok(rel) = caminho.strip_prefix(raiz) {
            saida.push(rel.to_string_lossy().replace('\\', "/"));
        }
    }
}

/// Onde cada arquivo do mod vai: (caminho dentro do pacote, destino relativo à base).
#[derive(Clone, Debug, PartialEq)]
pub struct Plano {
    pub base: PathBuf,
    pub arquivos: Vec<(String, PathBuf)>,
    /// A pasta, como a tela diz ("a pasta do jogo", "Content\\Paks\\~mods").
    pub onde: String,
    /// Falso quando não houve pista, e o pacote vai como veio.
    pub certo: bool,
    /// Os arquivos perderam as pastas do pacote (dois de mesmo nome são versões para escolher).
    pub achatado: bool,
}

impl Plano {
    /// O mesmo plano, com o pacote dentro de uma pasta (`x0`) da pasta de trabalho.
    fn dentro_de(mut self, pasta: &str) -> Self {
        for (origem, _) in &mut self.arquivos {
            *origem = format!("{pasta}/{origem}");
        }
        self
    }
}

/// A pasta de um caminho com `/` (vazia quando ele está na raiz).
fn pasta_de(caminho: &str) -> &str {
    caminho.rsplit_once('/').map(|(p, _)| p).unwrap_or("")
}

/// As pastas do pacote que trazem os mesmos arquivos, quando o destino é um só para todas.
fn variantes(plano: &Plano) -> Vec<String> {
    if !plano.achatado {
        return Vec::new();
    }
    let mut por_destino: HashMap<String, Vec<&str>> = HashMap::new();
    for (origem, destino) in &plano.arquivos {
        por_destino.entry(mesmo_lugar(destino)).or_default().push(pasta_de(origem));
    }
    let mut pastas: Vec<String> = Vec::new();
    for (origem, destino) in &plano.arquivos {
        let p = pasta_de(origem);
        if por_destino[&mesmo_lugar(destino)].len() > 1 && !pastas.iter().any(|x| x == p) {
            pastas.push(p.to_string());
        }
    }
    pastas
}

/// O plano de cada pacote sem instalador. Se algum, sozinho, não dá pista (o remendo que só
/// repete a pasta do principal), vale o de todos juntos, um por cima do outro.
fn planejar_pacotes(pacotes: &[(usize, Vec<String>)], jogo: &Path, exe: Option<&Path>, nome: &str) -> Result<Vec<(usize, Plano)>, String> {
    let (mut planos, mut motivo) = (Vec::new(), None);
    for (i, arquivos) in pacotes {
        match planejar_com(arquivos, jogo, exe, nome, false) {
            Ok(p) => planos.push((*i, p.dentro_de(&format!("x{i}")))),
            Err(e) => { motivo.get_or_insert(e); }
        }
    }
    if planos.is_empty() {
        return motivo.map_or(Ok(planos), Err);
    }
    if planos.len() > 1 && planos.iter().any(|(_, p)| !p.certo) {
        let mut de_onde: HashMap<String, (usize, &String)> = HashMap::new();
        for (i, arquivos) in pacotes {
            for a in arquivos { de_onde.insert(a.to_lowercase(), (*i, a)); }
        }
        let mut todos: Vec<String> = de_onde.values().map(|(_, a)| (*a).clone()).collect();
        todos.sort();
        if let Some(mut junto) = planejar_com(&todos, jogo, exe, nome, false).ok().filter(|p| p.certo) {
            for (origem, _) in &mut junto.arquivos {
                if let Some((i, a)) = de_onde.get(&origem.to_lowercase()) { *origem = format!("x{i}/{a}"); }
            }
            return Ok(vec![(planos[0].0, junto)]);
        }
    }
    Ok(planos)
}

/// Os planos dos arquivos de um mod num só, na ordem (o de depois ganha). Com pastas
/// diferentes, a base passa a ser a do jogo, que contém todas.
fn juntar(planos: Vec<Plano>, jogo: &Path) -> Plano {
    let mut planos = planos.into_iter();
    let mut tudo = planos.next().unwrap_or(Plano { base: jogo.to_path_buf(), arquivos: Vec::new(), onde: "a pasta do jogo".into(), certo: true, achatado: false });
    let mut ondes = vec![tudo.onde.clone()];
    let na_raiz = |p: &mut Plano| {
        let rel = p.base.strip_prefix(jogo).map(Path::to_path_buf).unwrap_or_default();
        for (_, destino) in &mut p.arquivos { *destino = rel.join(&*destino); }
        p.base = jogo.to_path_buf();
    };
    for mut p in planos {
        if p.base != tudo.base {
            na_raiz(&mut tudo);
            na_raiz(&mut p);
        }
        if !ondes.contains(&p.onde) { ondes.push(p.onde); }
        tudo.arquivos.append(&mut p.arquivos);
        tudo.certo &= p.certo;
    }
    tudo.onde = ondes.join(" e ");
    tudo
}

/// Leia-me, capturas e atalhos: não decidem para onde o mod vai.
fn eh_enfeite(caminho: &str) -> bool {
    let nome = caminho.rsplit('/').next().unwrap_or("").to_ascii_lowercase();
    let ext = nome.rsplit('.').next().unwrap_or("");
    matches!(ext, "txt" | "md" | "png" | "jpg" | "jpeg" | "url" | "pdf" | "rtf" | "html" | "docx") || nome.starts_with("readme")
}

/// A pasta `fomod` (o instalador com opções e as imagens dele): nunca vai para o jogo.
fn do_instalador(caminho: &str) -> bool {
    let m = caminho.to_ascii_lowercase();
    m.starts_with("fomod/") || m.contains("/fomod/")
}

/// Existe `nome` dentro de `pasta`, sem diferenciar maiúsculas? Devolve o nome como está no disco.
fn existe_em(pasta: &Path, nome: &str) -> Option<String> {
    std::fs::read_dir(pasta).ok()?.flatten().map(|e| e.file_name().to_string_lossy().into_owned()).find(|n| n.eq_ignore_ascii_case(nome))
}

/// O nome de cada pasta como está no disco, lido uma vez só: procurar a cada arquivo relia a
/// pasta inteira, e um pacote de texturas com milhares de arquivos ficava minutos nisso.
#[derive(Default)]
struct NomesNoDisco(HashMap<PathBuf, HashMap<String, String>>);

impl NomesNoDisco {
    fn real(&mut self, pasta: &Path, nome: &str) -> String {
        if !self.0.contains_key(pasta) {
            let dela = std::fs::read_dir(pasta).into_iter().flatten().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).map(|n| (n.to_lowercase(), n)).collect();
            self.0.insert(pasta.to_path_buf(), dela);
        }
        self.0[pasta].get(&nome.to_lowercase()).cloned().unwrap_or_else(|| nome.to_string())
    }
}

/// O mod que é uma PASTA, posta inteira na pasta de mods do jogo: o arquivo que diz que ela é
/// um mod, e onde ela vai. Sem isto o `manifest.json` e a DLL de um mod do Stardew Valley iam
/// soltos para junto do executável, um por cima do outro, e nenhum carregava.
fn pasta_de_mod(uteis: &[&String], jogo: &Path, nome: &str) -> Option<(PathBuf, Vec<(String, PathBuf)>)> {
    const MARCAS: [(&str, &str); 4] = [("manifest.json", "Mods"), ("modinfo.xml", "Mods"), ("submodule.xml", "Modules"), ("about/about.xml", "Mods")];
    let stardew = existe_em(jogo, "Stardew Valley.exe").is_some();
    for (marca, onde) in MARCAS {
        let destino = match existe_em(jogo, onde).map(|n| jogo.join(n)).filter(|p| p.is_dir()) {
            Some(p) => p,
            None if stardew && marca == "manifest.json" => jogo.join(onde),
            None => continue,
        };
        // O pacote do BepInEx (Thunderstore) também traz um `manifest.json`, que não é marca.
        if marca == "manifest.json" && !stardew && existe_em(jogo, "BepInEx").is_some() {
            continue;
        }
        let mut pastas: Vec<&str> = uteis.iter().filter_map(|a| {
            let m = a.to_ascii_lowercase();
            let r = m.strip_suffix(marca)?;
            (r.is_empty() || r.ends_with('/')).then(|| a[..r.len()].trim_end_matches('/'))
        }).collect();
        pastas.sort_by_key(|p| p.len());
        if pastas.is_empty() {
            continue;
        }
        let solto: String = nome.chars().map(|c| if c.is_control() || r#"\/:*?"<>|"#.contains(c) { ' ' } else { c }).collect();
        let solto = solto.trim_matches(|c: char| c == '.' || c.is_whitespace());
        let arquivos: Option<Vec<(String, PathBuf)>> = uteis.iter().map(|a| {
            let dela = pastas.iter().find(|p| p.is_empty() || (a.len() > p.len() && a.as_bytes()[p.len()] == b'/' && a[..p.len()].eq_ignore_ascii_case(p)))?;
            if dela.is_empty() {
                return (!solto.is_empty()).then(|| ((*a).clone(), Path::new(solto).join(a.as_str())));
            }
            let acima = pasta_de(dela);
            Some(((*a).clone(), PathBuf::from(a[acima.len()..].trim_start_matches('/'))))
        }).collect();
        if let Some(arquivos) = arquivos {
            return Some((destino, arquivos));
        }
    }
    None
}

fn procurar_pasta(raiz: &Path, fundo: usize, serve: &dyn Fn(&Path) -> bool) -> Option<PathBuf> {
    if serve(raiz) {
        return Some(raiz.to_path_buf());
    }
    if fundo == 0 {
        return None;
    }
    let mut filhas: Vec<PathBuf> = std::fs::read_dir(raiz).ok()?.flatten().map(|e| e.path()).filter(|p| p.is_dir()).collect();
    filhas.sort();
    filhas.into_iter().find_map(|f| procurar_pasta(&f, fundo - 1, serve))
}

/// Decide a pasta do mod. `arquivos`: os caminhos dentro do pacote, com `/` (ou os
/// destinos que o instalador com opções do mod pediu).
///
/// 1. O PACOTE ESPELHA A PASTA DO JOGO (o caso mais comum: `bin/x64/...`, `r6/...`,
///    `Data/...`): tira-se a pasta de embrulho, se houver, e casa-se o primeiro nível do
///    pacote com as pastas que o jogo já tem: na raiz, na `Data` ou onde está o executável.
/// 2. PELO TIPO: plugins e pastas de jogo da Bethesda vão para a `Data`, paks de Unreal
///    para `Content\Paks\~mods`, `.archive` para `archive\pc\mod`, DLLs para junto do
///    executável (ou para o `BepInEx\plugins`, se o jogo tem).
/// 3. NADA DISSO: vai para a pasta do jogo como veio, e a tela diz que foi sem certeza.
///    Remover desfaz do mesmo jeito.
#[cfg(test)]
fn planejar(arquivos: &[String], jogo: &Path, exe: Option<&Path>) -> Result<Plano, String> {
    planejar_com(arquivos, jogo, exe, "", false)
}

/// Ver acima. `nome`: o do mod (a pasta dele, quando o jogo quer uma e o pacote não traz).
/// `exato`: os caminhos são os destinos que o instalador do mod pediu, e nenhuma pasta deles
/// é embrulho.
fn planejar_com(arquivos: &[String], jogo: &Path, exe: Option<&Path>, nome: &str, exato: bool) -> Result<Plano, String> {
    let seguros: Vec<&String> = arquivos.iter()
        .filter(|a| Path::new(a.as_str()).components().all(|c| matches!(c, Component::Normal(_))))
        .filter(|a| !do_instalador(a))
        .collect();
    if seguros.is_empty() {
        return Err("O pacote do mod veio vazio.".into());
    }
    let mut uteis: Vec<&String> = seguros.iter().copied().filter(|a| !eh_enfeite(a)).collect();
    /* SÓ TEXTOS E IMAGENS PODE SER UM MOD (retratos em PNG, uma tradução em TXT): vale se as
     * pastas dele são as do jogo, ou se o instalador do mod mandou. */
    let so_enfeite = uteis.is_empty();
    if so_enfeite {
        uteis = seguros.clone();
    }
    let partes = |a: &str| a.split('/').map(str::to_string).collect::<Vec<_>>();
    // Quantos níveis de embrulho dá para tirar: todos os arquivos úteis sob a mesma pasta.
    let mut embrulho = 0usize;
    while embrulho < 3 && !exato {
        let primeiro = partes(uteis[0]);
        if primeiro.len() <= embrulho + 1 || !uteis.iter().all(|a| { let p = partes(a); p.len() > embrulho + 1 && p[embrulho].eq_ignore_ascii_case(&primeiro[embrulho]) }) {
            break;
        }
        embrulho += 1;
    }
    let exe_dir = exe.and_then(Path::parent).filter(|d| d.starts_with(jogo)).map(Path::to_path_buf);
    let data = existe_em(jogo, "Data").map(|n| jogo.join(n)).filter(|d| d.is_dir());
    // A `Data` da Bethesda, e não uma pasta "data" qualquer: tem os pacotes do motor deles.
    let da_bethesda = data.as_deref().is_some_and(|d| std::fs::read_dir(d).into_iter().flatten().flatten()
        .any(|e| matches!(extensao(&e.file_name().to_string_lossy()).as_str(), "esm" | "bsa" | "ba2")));
    let mut bases: Vec<PathBuf> = vec![jogo.to_path_buf()];
    bases.extend(data.clone());
    if let Some(d) = exe_dir.clone().filter(|d| d != jogo) {
        // A pasta do executável e as de cima dela, até a do jogo.
        let mut p = Some(d.as_path());
        while let Some(atual) = p.filter(|a| *a != jogo && a.starts_with(jogo)) {
            if !bases.iter().any(|b| b == atual) {
                bases.push(atual.to_path_buf());
            }
            p = atual.parent();
        }
    }
    // Por último, o carregador de mods: o pacote que traz só `plugins\\Mod\\...`.
    bases.extend(Some(jogo.join("BepInEx")).filter(|b| b.is_dir()));
    let onde_de = |base: &Path| match base.strip_prefix(jogo).ok().filter(|r| !r.as_os_str().is_empty()) {
        Some(rel) => rel.display().to_string(),
        None => "a pasta do jogo".to_string(),
    };
    // O pacote a partir do nível `nivel`, dentro de `base`: o nome das pastas segue o do
    // disco (o jogo tem `Data`, o pacote traz `data`).
    let disco = std::cell::RefCell::new(NomesNoDisco::default());
    let espelhar = |base: &Path, nivel: usize| -> Vec<(String, PathBuf)> {
        let mut disco = disco.borrow_mut();
        seguros.iter().filter(|a| partes(a).len() > nivel).map(|a| {
            let mut destino = PathBuf::new();
            let mut atual = base.to_path_buf();
            for parte in &partes(a)[nivel..] {
                let real = disco.real(&atual, parte);
                destino.push(&real);
                atual.push(&real);
            }
            ((*a).clone(), destino)
        }).collect()
    };
    let feito = |base: PathBuf, arquivos: Vec<(String, PathBuf)>, onde: String| Plano { base, arquivos, onde, certo: true, achatado: false };
    // 0. A pasta de mods do jogo, quando o pacote traz a marca de que cada pasta é um mod.
    if let Some((base, arquivos)) = pasta_de_mod(&uteis, jogo, nome).filter(|_| !so_enfeite) {
        return Ok(feito(base.clone(), arquivos, onde_de(&base)));
    }
    // Jogo da Bethesda: um plugin solto, ou uma pasta das que a `Data` costuma ter (mesmo que o
    // jogo ainda não a tenha: `SKSE\\Plugins` nasce com o primeiro mod). Em que nível do pacote.
    const PASTAS: [&str; 34] = ["meshes", "textures", "scripts", "interface", "sound", "music", "strings", "skse", "f4se", "sfse", "nvse", "obse", "fose", "materials", "seq", "video", "shadersfx", "lodsettings", "grass", "facegen", "dialogueviews", "source", "mcm", "tools", "calientetools", "nemesis_engine", "netscriptframework", "dyndolod", "platform", "vis", "terrain", "geometries", "particles", "menus"];
    let nivel_da_data = (0..=embrulho).find(|&nivel| uteis.iter().any(|a| {
        let p = partes(a);
        if p.len() == nivel + 1 { matches!(extensao(a).as_str(), "esp" | "esm" | "esl" | "bsa" | "ba2") } else { p.len() > nivel && PASTAS.contains(&p[nivel].to_ascii_lowercase().as_str()) }
    })).filter(|_| data.is_some() && !so_enfeite);
    // As pastas de cada nível do pacote. Só pastas contam: um arquivo solto de mesmo nome não prova o lugar.
    let pastas_do_nivel = |nivel: usize| -> std::collections::BTreeSet<String> {
        uteis.iter().filter_map(|a| { let p = partes(a); (p.len() > nivel + 1).then(|| p[nivel].to_ascii_lowercase()) }).collect()
    };
    // 1. Espelho: o melhor casamento, preferindo tirar menos embrulho e a base mais rasa.
    let mut melhor: Option<(usize, usize, PathBuf)> = None;
    for nivel in 0..=embrulho {
        let pastas = pastas_do_nivel(nivel);
        for base in &bases {
            let casam = pastas.iter().filter(|n| existe_em(base, n).is_some_and(|real| base.join(real).is_dir())).count();
            if casam > 0 && melhor.as_ref().is_none_or(|(c, _, _)| casam > *c) {
                melhor = Some((casam, nivel, base.clone()));
            }
        }
    }
    /* NO JOGO DA BETHESDA, O CONTEÚDO DA `Data` GANHA DO ESPELHO MAIS FUNDO. A `Data` de fábrica
     * não tem `textures`; tendo `interface`, o pacote `textures\\interface\\x.dds` casava pelo
     * segundo nível e perdia a pasta `textures`. E o instalador com opções escreve os destinos
     * a partir da `Data`, qualquer que seja o nome da pasta. */
    if let Some(d) = data.as_ref().filter(|_| da_bethesda) {
        let com_data = |ate: usize| (0..=ate).any(|n| pastas_do_nivel(n).contains("data"));
        // "skse\\Data\\...": aqui o nome do extensor é só o embrulho do pacote dele.
        let extensor = |k: usize| pastas_do_nivel(k).iter().any(|p| matches!(p.as_str(), "skse" | "f4se" | "sfse" | "nvse" | "obse" | "fose"));
        let nivel = nivel_da_data.filter(|k| !com_data(*k) && !(extensor(*k) && com_data(embrulho)) && melhor.as_ref().is_none_or(|(_, n, base)| n > k || (n == k && base == jogo)))
            .or((exato && !com_data(0)).then_some(0));
        if let Some(nivel) = nivel {
            return Ok(feito(d.clone(), espelhar(d, nivel), onde_de(d)));
        }
    }
    if let Some((_, nivel, base)) = melhor {
        return Ok(feito(base.clone(), espelhar(&base, nivel), onde_de(&base)));
    }
    if so_enfeite && !exato {
        return Err("O pacote só tem textos e imagens: não há o que instalar.".into());
    }
    // 2. Pelo tipo dos arquivos.
    let ext = extensao;
    let todos = |tipos: &[&str]| uteis.iter().all(|a| tipos.contains(&ext(a).as_str()));
    let achatar = |base: PathBuf, onde: String| -> Plano {
        let arquivos = uteis.iter().map(|a| ((*a).clone(), PathBuf::from(a.rsplit('/').next().unwrap_or(a)))).collect();
        Plano { base, arquivos, onde, certo: true, achatado: true }
    };
    let manter = |base: PathBuf, onde: String, nivel: usize| -> Plano {
        let arquivos = uteis.iter().map(|a| ((*a).clone(), partes(a)[nivel..].iter().collect::<PathBuf>())).collect();
        feito(base, arquivos, onde)
    };
    if let (Some(data), Some(nivel)) = (data, nivel_da_data) {
        return Ok(feito(data.clone(), espelhar(&data, nivel), onde_de(&data)));
    }
    if todos(&["pak", "ucas", "utoc", "sig"]) {
        if let Some(paks) = procurar_pasta(jogo, 3, &|p| p.file_name().is_some_and(|n| n.eq_ignore_ascii_case("Paks")) && p.parent().and_then(Path::file_name).is_some_and(|n| n.eq_ignore_ascii_case("Content"))) {
            let rel = paks.strip_prefix(jogo).map(|r| r.join("~mods").display().to_string()).unwrap_or_default();
            return Ok(achatar(paks.join("~mods"), rel));
        }
    }
    if todos(&["archive", "xl"]) {
        if let Some(pc) = Some(jogo.join("archive").join("pc")).filter(|p| p.is_dir()) {
            return Ok(achatar(pc.join("mod"), "archive\\pc\\mod".into()));
        }
    }
    if todos(&["dll", "asi", "ini", "toml", "json", "cfg"]) && uteis.iter().any(|a| matches!(ext(a).as_str(), "dll" | "asi")) {
        if let Some(plugins) = Some(jogo.join("BepInEx").join("plugins")).filter(|p| p.is_dir()) {
            return Ok(manter(plugins, "BepInEx\\plugins".into(), embrulho));
        }
        if let Some(d) = exe_dir {
            let onde = onde_de(&d);
            /* A PASTA DO CARREGADOR NÃO É EMBRULHO: `BepInEx\\plugins\\Mod\\x.dll` num jogo que
             * ainda não tem o BepInEx virava `x.dll` solto junto do executável, e o mod não
             * carregava nem depois de o BepInEx chegar. */
            const CARREGADORES: [&str; 11] = ["bepinex", "plugins", "scripts", "reframework", "red4ext", "melonloader", "mods", "userlibs", "ue4ss", "asi", "reshade-shaders"];
            let nivel = partes(uteis[0]).iter().take(embrulho).position(|p| CARREGADORES.contains(&p.to_ascii_lowercase().as_str())).unwrap_or(embrulho);
            return Ok(manter(d, format!("{onde} (junto do executável)"), nivel));
        }
    }
    // 3. Sem pista: na pasta do jogo, como veio.
    Ok(Plano {
        arquivos: espelhar(jogo, 0),
        onde: "a pasta do jogo, como veio no pacote (não deu para saber a pasta certa: confira a página do mod)".into(),
        base: jogo.to_path_buf(),
        certo: false,
        achatado: false,
    })
}

/// Põe `de` em `para`, por cima do que houver. Entre discos (os dados do Tungsten no C: e o jogo
/// no E:) é uma cópia, que entra no lugar só depois de inteira.
fn mover(de: &Path, para: &Path) -> std::io::Result<()> {
    if std::fs::rename(de, para).is_ok() {
        return Ok(());
    }
    copiar(de, para)?;
    let _ = std::fs::remove_file(de);
    Ok(())
}

fn copiar(de: &Path, para: &Path) -> std::io::Result<()> {
    let mut parte = para.as_os_str().to_os_string();
    parte.push(".tungsten-parte");
    let parte = PathBuf::from(parte);
    std::fs::copy(de, &parte).and_then(|_| std::fs::rename(&parte, para)).inspect_err(|_| { let _ = std::fs::remove_file(&parte); })
}

/// O tamanho e a data de um arquivo (milissegundos), para saber se alguém mexeu nele depois.
fn marca_de(p: &Path) -> Option<(u64, u64)> {
    let m = std::fs::metadata(p).ok().filter(|m| m.is_file())?;
    Some((m.len(), m.modified().ok()?.duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0)))
}

/// Põe os arquivos no lugar, guardando o que for sobrescrito.
///
/// O REGISTRO VAI PRIMEIRO, com tudo o que vai ser mexido (ver `desfazer_interrompidas`).
fn aplicar(plano: &Plano, extraido: &Path, dominio: &str, id: u32, nome: &str, versao: &str, pagina: &str) -> Result<Instalado, String> {
    // A versão anterior do mesmo mod sai primeiro: os arquivos dela podem ter mudado de nome.
    // Os plugins dela ficam na linha em que estão no `plugins.txt`: tirar e pôr de novo
    // jogava o plugin para o fim da ordem de carga a cada atualização.
    let (mut herdados, mut txt_herdado) = (Vec::new(), None);
    if registro(dominio, id).is_file() {
        if let Some(antes) = std::fs::read(registro(dominio, id)).ok().and_then(|b| serde_json::from_slice::<Instalado>(&b).ok()) {
            (herdados, txt_herdado) = (antes.plugins, antes.plugins_txt);
        }
        remover_de(dominio, id, true)?;
    }
    let guarda = pasta_dos_mods(dominio).join(format!("{id}-guardados"));
    /* DOIS ARQUIVOS DO PACOTE PARA O MESMO LUGAR (`Data/x` e `data/x`, ou o opcional por cima
     * do principal): vai só o de depois. Pondo os dois, o primeiro era guardado como se fosse
     * do jogo, e a remoção o "devolvia" para a pasta do jogo, onde ficava para sempre. */
    let mut lugares: HashMap<String, usize> = HashMap::new();
    let mut lista: Vec<(&str, &PathBuf)> = Vec::new();
    for (origem, destino) in &plano.arquivos {
        match lugares.entry(mesmo_lugar(destino)) {
            std::collections::hash_map::Entry::Occupied(e) => lista[*e.get()].0 = origem,
            std::collections::hash_map::Entry::Vacant(e) => { e.insert(lista.len()); lista.push((origem, destino)); }
        }
    }
    let mut feito = Instalado { id, nome: nome.to_string(), versao: versao.to_string(), pagina: pagina.to_string(), onde: plano.onde.clone(), base: plano.base.clone(),
        plugins: herdados, plugins_txt: txt_herdado, quando: agora(), pela_metade: true, ..Default::default() };
    let mut vistas: std::collections::HashSet<PathBuf> = Default::default();
    for (_, destino) in &lista {
        let para = plano.base.join(destino);
        feito.arquivos.push((*destino).clone());
        if para.is_file() || guarda.join(destino).is_file() {
            feito.guardados.push((*destino).clone());
        }
        // As pastas que não existiam, para saírem com o mod.
        let mut pai = para.parent();
        while let Some(p) = pai.filter(|p| p.starts_with(&plano.base) && vistas.insert(p.to_path_buf()) && !p.exists()) {
            feito.pastas.push(p.strip_prefix(&plano.base).unwrap_or(p).to_path_buf());
            pai = p.parent();
        }
    }
    gravar_registro(dominio, &feito).map_err(|e| format!("Não consegui gravar o registro do mod: {e}. Nada foi mexido no jogo."))?;

    let mut vezes: HashMap<&str, usize> = HashMap::new();
    for (origem, _) in &lista {
        *vezes.entry(origem).or_default() += 1;
    }
    let desfeito = |motivo: String| match remover(dominio, id) {
        Ok(_) => format!("{motivo} Desfiz o que tinha posto."),
        Err(sobra) => format!("{motivo} E não deu para desfazer tudo: {sobra}"),
    };
    for (origem, destino) in &lista {
        let (de, para, salvo) = (extraido.join(origem), plano.base.join(destino), guarda.join(destino));
        let passo = (|| -> std::io::Result<()> {
            if let Some(p) = para.parent() {
                std::fs::create_dir_all(p)?;
            }
            // Já há um guardado sem registro (a queda de uma versão antiga): aquele é o do jogo.
            let era_do_jogo = para.is_file() || salvo.is_file();
            if para.is_file() && !salvo.is_file() {
                if let Some(p) = salvo.parent() {
                    std::fs::create_dir_all(p)?;
                }
                mover(&para, &salvo)?;
            }
            // A mesma origem para dois destinos (o instalador com opções faz isso): copia.
            if vezes[origem] > 1 { copiar(&de, &para)? } else { mover(&de, &para)? }
            if let Some((tamanho, data)) = marca_de(&para).filter(|_| era_do_jogo) {
                feito.marcas.push(((*destino).clone(), tamanho, data));
            }
            Ok(())
        })();
        if let Err(e) = passo {
            return Err(desfeito(format!("Não consegui gravar {} na pasta do jogo: {e}.", destino.display())));
        }
    }
    feito.pela_metade = false;
    if let Err(e) = gravar_registro(dominio, &feito) {
        return Err(desfeito(format!("Não consegui gravar o registro do mod: {e}.")));
    }
    Ok(feito)
}

fn agora() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0)
}

/// Quando o mod foi instalado: o que o registro diz ou, nos antigos, a data do arquivo dele.
fn instalado_em(dominio: &str, m: &Instalado) -> u64 {
    if m.quando > 0 {
        return m.quando;
    }
    std::fs::metadata(registro(dominio, m.id)).and_then(|x| x.modified()).ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_millis() as u64).unwrap_or(0)
}

/// O mesmo arquivo, escrito de dois jeitos (`Data\x` e `data/X`).
fn mesmo_lugar(p: &Path) -> String {
    p.to_string_lossy().replace('/', "\\").to_lowercase()
}

/// Tira os arquivos do mod, devolve os que ele sobrescreveu e apaga as pastas que criou.
fn remover(dominio: &str, id: u32) -> Result<String, String> {
    remover_de(dominio, id, false)
}

/// Um arquivo de ajustes: o jogo escreve nele a cada partida, e ter mudado não quer dizer que
/// o jogo foi atualizado.
fn de_ajustes(p: &Path) -> bool {
    matches!(extensao(&p.to_string_lossy().replace('\\', "/")).as_str(), "ini" | "cfg" | "conf" | "json" | "xml" | "txt" | "toml" | "yaml" | "yml" | "lua" | "log" | "sav")
}

/// `atualizando`: a versão nova do mesmo mod vem em seguida, e os plugins dele ficam no
/// `plugins.txt` onde estão.
fn remover_de(dominio: &str, id: u32, atualizando: bool) -> Result<String, String> {
    let caminho = registro(dominio, id);
    let mut feito: Instalado = std::fs::read(&caminho).ok().and_then(|b| serde_json::from_slice(&b).ok()).ok_or("Não achei o registro deste mod: não sei que arquivos ele pôs.")?;
    let guardados_de = |id: u32| pasta_dos_mods(dominio).join(format!("{id}-guardados"));
    let guarda = guardados_de(id);
    let dentro = |rel: &Path| rel.components().all(|c| matches!(c, Component::Normal(_)));
    /* A PASTA DO JOGO NÃO ESTÁ MAIS LÁ (desinstalado, ou mudou de lugar): não há o que tirar, e
     * o mod ficava preso na lista para sempre. Se é o disco que falta, espera por ele. */
    let sumiu = !feito.base.is_dir();
    if sumiu && !feito.base.ancestors().last().is_some_and(Path::exists) {
        return Err(format!("O disco onde {} foi instalado não está ligado neste PC.", feito.nome));
    }
    /* UMA REMOÇÃO QUE PARA NO MEIO TAMBÉM SE RETOMA. Com o registro marcado, "o jogo tinha este
     * arquivo e a cópia guardada não está mais na guarda" quer dizer que ela já voltou. */
    let retomando = feito.pela_metade;
    feito.pela_metade = true;
    let _ = gravar_registro(dominio, &feito);
    /* O ARQUIVO QUE OUTRO MOD PÔS POR CIMA NÃO É MAIS DESTE. O mod B, instalado depois,
     * sobrescreveu um arquivo deste e guardou a cópia dele como "o que havia antes".
     * Tirar este primeiro apagava o arquivo do B; tirar o B depois "devolvia" o arquivo
     * deste mod, já removido, e o original do jogo se perdia. Agora o arquivo do B fica,
     * e o que o B guarda passa a ser o que ESTE guardava (ou nada, se o arquivo nasceu
     * com este mod): a remoção do B deixa o jogo como era. */
    let meu_tempo = instalado_em(dominio, &feito);
    let mut depois: Vec<(u64, Instalado)> = ler_registros(dominio).into_values().filter(|o| o.id != id)
        .map(|o| (instalado_em(dominio, &o), o)).filter(|(t, _)| *t > meu_tempo).collect();
    depois.sort_by_key(|(t, o)| (*t, o.id));
    // O primeiro que veio depois e guardou cada arquivo: a cópia guardada por ele é a deste mod.
    let mut herdeiros: HashMap<String, (usize, PathBuf)> = HashMap::new();
    for (i, (_, o)) in depois.iter().enumerate() {
        for g in o.guardados.iter().filter(|g| dentro(g)) {
            herdeiros.entry(mesmo_lugar(&o.base.join(g))).or_insert_with(|| (i, g.clone()));
        }
    }
    let do_jogo: std::collections::HashSet<String> = feito.guardados.iter().map(|g| mesmo_lugar(g)).collect();
    let marcas: HashMap<String, (u64, u64)> = feito.marcas.iter().map(|(p, t, d)| (mesmo_lugar(p), (*t, *d))).collect();
    let mut resolvidos: std::collections::HashSet<String> = Default::default();
    let mut largados: HashMap<usize, Vec<PathBuf>> = HashMap::new();
    let mut presos: Vec<PathBuf> = Vec::new();
    for rel in feito.arquivos.iter().filter(|r| dentro(r) && !sumiu) {
        let (alvo, meu, chave) = (feito.base.join(rel), guarda.join(rel), mesmo_lugar(rel));
        let era_do_jogo = do_jogo.contains(&chave);
        if let Some((i, dele)) = herdeiros.get(&mesmo_lugar(&alvo)) {
            let outro = &mut depois[*i].1;
            let guardado = guardados_de(outro.id).join(dele);
            let largou = largados.entry(*i).or_default();
            if !era_do_jogo {
                let _ = std::fs::remove_file(&guardado);
                largou.push(dele.clone());
            } else if meu.is_file() && mover(&meu, &guardado).is_err() {
                presos.push(rel.clone());
                continue;
            }
            // O plugin é o do outro agora: continua ligado, e sai quando ele sair.
            if let Some(k) = rel.file_name().and_then(|n| feito.plugins.iter().position(|p| n.eq_ignore_ascii_case(p))) {
                outro.plugins.push(feito.plugins.remove(k));
                if outro.plugins_txt.is_none() { outro.plugins_txt = feito.plugins_txt.clone(); }
            }
            resolvidos.insert(chave);
            continue;
        }
        if era_do_jogo && retomando && !meu.is_file() {
            resolvidos.insert(chave); // O que está no lugar já é o do jogo.
            continue;
        }
        /* O JOGO FOI ATUALIZADO DEPOIS DO MOD: o que está no lugar é o arquivo novo do jogo, e
         * devolver o guardado punha uma versão velha no meio das novas. */
        if era_do_jogo && !de_ajustes(rel) && marcas.get(&chave).is_some_and(|m| marca_de(&alvo).is_some_and(|agora| agora != *m)) {
            resolvidos.insert(chave);
            continue;
        }
        if alvo.is_file() && std::fs::remove_file(&alvo).is_err() {
            presos.push(rel.clone());
        }
    }
    for (i, largou) in largados {
        let quando = instalado_em(dominio, &depois[i].1);
        let outro = &mut depois[i].1;
        outro.quando = quando;
        let largou: std::collections::HashSet<PathBuf> = largou.into_iter().collect();
        outro.guardados.retain(|g| !largou.contains(g));
        let _ = gravar_registro(dominio, outro);
    }
    let sem_volta: std::collections::HashSet<String> = presos.iter().map(|p| mesmo_lugar(p)).collect();
    let mut por_voltar: Vec<PathBuf> = Vec::new();
    for rel in feito.guardados.iter().filter(|r| dentro(r) && !sumiu && !resolvidos.contains(&mesmo_lugar(r))) {
        let (salvo, alvo) = (guarda.join(rel), feito.base.join(rel));
        if !salvo.is_file() {
            continue;
        }
        if let Some(p) = alvo.parent() {
            let _ = std::fs::create_dir_all(p);
        }
        if sem_volta.contains(&mesmo_lugar(rel)) || (!alvo.exists() && mover(&salvo, &alvo).is_err()) {
            por_voltar.push(rel.clone());
        }
    }
    // As pastas criadas, das mais fundas para as rasas; só saem vazias.
    let mut pastas: Vec<&PathBuf> = feito.pastas.iter().filter(|r| dentro(r)).collect();
    pastas.sort_by_key(|p| std::cmp::Reverse(p.components().count()));
    for rel in pastas {
        let _ = std::fs::remove_dir(feito.base.join(rel));
    }
    if !presos.is_empty() || !por_voltar.is_empty() {
        /* O REGISTRO PASSA A TER SÓ O QUE FALTA. Com ele inteiro, a segunda tentativa apagava os
         * arquivos do jogo que a primeira tinha acabado de devolver, e a cópia já não existia. */
        let faltam = presos.len().max(por_voltar.len());
        let frase = format!("{faltam} {} de {} (o jogo está aberto?). Tente de novo.", if faltam == 1 { "arquivo não pôde ser tirado" } else { "arquivos não puderam ser tirados" }, feito.nome);
        feito.arquivos = presos;
        feito.guardados = por_voltar;
        let _ = gravar_registro(dominio, &feito);
        return Err(frase);
    }
    if let Some(txt) = feito.plugins_txt.as_deref().filter(|_| !feito.plugins.is_empty() && !atualizando) {
        desligar_em(txt, &feito.plugins);
    }
    let _ = std::fs::remove_dir_all(&guarda);
    let _ = std::fs::remove_file(&caminho);
    Ok(feito.nome)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pasta(nome: &str) -> PathBuf {
        let p = std::env::temp_dir().join(format!("vitrine-nexus-{nome}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&p);
        std::fs::create_dir_all(&p).unwrap();
        p
    }

    fn v(itens: &[&str]) -> Vec<String> {
        itens.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn a_resposta_do_nexus_vira_a_lista() {
        // Corpo real (encurtado) do GraphQL do Nexus, 13/11/2026.
        let dados: serde_json::Value = serde_json::from_str(r#"{"mods":{"totalCount":26672,"nodes":[
            {"modId":107,"name":"Cyber Engine Tweaks","summary":"Scripting framework<br />and fixes.","downloads":20189372,"endorsements":247362,"version":"1.38.1","author":"yamashi","thumbnailUrl":"https://staticdelivery.nexusmods.com/mods/3333/images/thumbnails/107/x.png","updatedAt":"2026-10-26T01:28:58Z","adultContent":true,"modCategory":{"name":"Modders Resources"},
             "modRequirements":{"nexusRequirements":{"nodes":[
                {"modId":"2380","modName":"RED4ext","gameId":"3333","externalRequirement":false,"url":""},
                {"modId":"12","modName":"De outro jogo","gameId":"1704","externalRequirement":false,"url":""},
                {"modId":"0","modName":"VC++ Redist","gameId":"0","externalRequirement":true,"url":"https://aka.ms/vc"}]}}},
            {"modId":0,"name":"","summary":""}]}}"#).unwrap();
        let (total, mods) = ler_mods(&dados, 3333);
        assert_eq!((total, mods.len()), (26672, 1));
        assert_eq!((mods[0].id, mods[0].nome.as_str(), mods[0].atualizado.as_str(), mods[0].endossos), (107, "Cyber Engine Tweaks", "2026-10-26", 247_362));
        assert_eq!(mods[0].resumo, "Scripting framework and fixes.");
        assert!(mods[0].adulto);
        let automaticos: Vec<bool> = mods[0].requisitos.iter().map(Requisito::automatico).collect();
        assert_eq!((mods[0].requisitos[0].id, automaticos), (2380, vec![true, false, false]), "so o mod do mesmo jogo vai sozinho");

        let jogos: serde_json::Value = serde_json::from_str(r#"{"games":{"nodes":[{"id":9,"name":"Lies of P Demo","domainName":"liesofpdemo"},{"id":5441,"name":"Lies of P","domainName":"liesofp"}]}}"#).unwrap();
        let jogos = ler_jogos(&serde_json::json!({ "j0": jogos["games"], "j1": { "nodes": [{ "id": "1", "name": "Mau", "domainName": "../x" }] }, "j2": null }));
        assert_eq!(jogos.len(), 2, "o dominio vira nome de pasta: com .. nao entra");
        assert_eq!(crate::nexus_jogos::escolher(&jogos, "Lies of P", 0).map(|j| (j.dominio, j.id)), Some(("liesofp".to_string(), 5441)));
        assert_eq!(crate::nexus_jogos::escolher(&jogos, "Lies", 0), None, "parecido nao e o mesmo jogo");
    }

    #[test]
    fn o_arquivo_principal_e_o_link_do_site() {
        let arquivos: serde_json::Value = serde_json::from_str(r#"{"files":[
            {"file_id":1,"file_name":"velho.zip","version":"1.0","category_name":"OLD_VERSION","is_primary":false,"uploaded_timestamp":10},
            {"file_id":2,"file_name":"opcional.zip","version":"2.0","category_name":"OPTIONAL","is_primary":false,"uploaded_timestamp":99},
            {"file_id":3,"file_name":"principal.zip","version":"2.0","category_name":"MAIN","is_primary":false,"uploaded_timestamp":50},
            {"file_id":4,"file_name":"principal-antigo.zip","version":"1.5","category_name":"MAIN","is_primary":false,"uploaded_timestamp":40}]}"#).unwrap();
        assert_eq!(escolher_arquivo(&arquivos), Some((3, "principal.zip".to_string(), "2.0".to_string())));
        assert_eq!(escolher_arquivo(&serde_json::json!({ "files": [] })), None);

        assert_eq!(ler_nxm("nxm://Cyberpunk2077/mods/107/files/123?key=AbC-1_x&expires=1700000000&user_id=5"),
            Some(("cyberpunk2077".to_string(), 107, 123, "AbC-1_x".to_string(), "1700000000".to_string())));
        assert_eq!(ler_nxm("nxm://cyberpunk2077/mods/107/files/123"), None, "sem a chave do site nao serve");
        assert_eq!(ler_nxm("nxm://cyberpunk2077/collections/abc/revisions/1"), None);
        assert_eq!(ler_nxm("https://exemplo.com"), None);

        assert_eq!(miniatura_da_foto("https://staticdelivery.nexusmods.com/mods/5441/images/161/161-1754526944-2031943403.png", 161).as_deref(),
            Some("https://staticdelivery.nexusmods.com/mods/5441/images/thumbnails/161/161-1754526944-2031943403.png"));
        assert_eq!(miniatura_da_foto("https://staticdelivery.nexusmods.com/mods/5441/images/999/x.png", 161), None, "foto de outro mod nao entra");
        assert_eq!(miniatura_da_foto("https://staticdelivery.nexusmods.com/mods/1392/images/28-4-1466246391.jpg", 28).as_deref(),
            Some("https://staticdelivery.nexusmods.com/mods/1392/images/thumbnails/28-4-1466246391.jpg"), "mod antigo: sem a pasta do mod");
        assert_eq!(miniatura_da_foto("https://staticdelivery.nexusmods.com/mods/1392/images/280-4-1.jpg", 28), None);
        assert_eq!(miniatura_da_foto("https://exemplo.com/mods/5441/images/161/x.png", 161), None);
    }

    #[test]
    fn o_mod_vai_para_a_pasta_que_o_jogo_ja_tem() {
        let jogo = pasta("espelho");
        std::fs::create_dir_all(jogo.join("bin").join("x64")).unwrap();
        std::fs::create_dir_all(jogo.join("archive").join("pc")).unwrap();
        std::fs::write(jogo.join("bin").join("x64").join("Jogo.exe"), b"MZ").unwrap();
        let exe = jogo.join("bin").join("x64").join("Jogo.exe");

        // O pacote espelha a raiz, com o nome da pasta em outra caixa.
        let p = planejar(&v(&["BIN/x64/plugins/mod.asi", "bin/x64/version.dll", "leia-me.txt"]), &jogo, Some(&exe)).unwrap();
        assert_eq!((p.base.clone(), p.onde.as_str()), (jogo.clone(), "a pasta do jogo"));
        assert!(p.arquivos.contains(&("BIN/x64/plugins/mod.asi".to_string(), PathBuf::from("bin").join("x64").join("plugins").join("mod.asi"))));
        // Com uma pasta de embrulho por cima.
        let p = planejar(&v(&["Meu Mod v2/bin/x64/version.dll"]), &jogo, Some(&exe)).unwrap();
        assert_eq!(p.arquivos, vec![("Meu Mod v2/bin/x64/version.dll".to_string(), PathBuf::from("bin").join("x64").join("version.dll"))]);
        // Só o arquivo do Cyberpunk, solto.
        let p = planejar(&v(&["mod/coisa.archive", "mod/print.png"]), &jogo, Some(&exe)).unwrap();
        assert_eq!((p.base, p.arquivos), (jogo.join("archive").join("pc").join("mod"), vec![("mod/coisa.archive".to_string(), PathBuf::from("coisa.archive"))]));
        // DLL solta: junto do executável.
        let p = planejar(&v(&["dinput8.dll", "config.ini"]), &jogo, Some(&exe)).unwrap();
        assert_eq!(p.base, jogo.join("bin").join("x64"));

        // Sem pista: na pasta do jogo, como veio, e dito. A pasta do instalador com opções
        // nunca vai; caminho que sai da pasta também não.
        let p = planejar(&v(&["texturas/pedra.dds"]), &jogo, Some(&exe)).unwrap();
        assert_eq!((p.base.clone(), p.arquivos[0].1.clone()), (jogo.clone(), PathBuf::from("texturas").join("pedra.dds")));
        assert!(p.onde.contains("confira"));
        let p = planejar(&v(&["fomod/ModuleConfig.xml", "fomod/capa.png", "bin/x64/a.dll"]), &jogo, Some(&exe)).unwrap();
        assert_eq!(p.arquivos.len(), 1);
        assert!(planejar(&v(&["../fora.dll"]), &jogo, Some(&exe)).is_err());
        assert!(planejar(&v(&["leia-me.txt"]), &jogo, Some(&exe)).is_err());
        let _ = std::fs::remove_dir_all(&jogo);
    }

    #[test]
    fn jogo_da_bethesda_recebe_na_data_e_liga_o_plugin() {
        let jogo = pasta("bethesda");
        std::fs::create_dir_all(jogo.join("Data").join("Textures")).unwrap();
        // Plugin solto dentro de uma pasta de embrulho, e uma pasta que a Data ainda não tem.
        let p = planejar(&v(&["Meu Mod/Mod.esp", "Meu Mod/SKSE/Plugins/mod.dll"]), &jogo, None).unwrap();
        assert_eq!(p.base, jogo.join("Data"));
        assert!(p.arquivos.contains(&("Meu Mod/Mod.esp".to_string(), PathBuf::from("Mod.esp"))));
        // A pasta que já existe casa pelo nome do disco.
        let p = planejar(&v(&["textures/pedra.dds"]), &jogo, None).unwrap();
        assert_eq!((p.base, p.arquivos[0].1.clone()), (jogo.join("Data"), PathBuf::from("Textures").join("pedra.dds")));

        let txt = jogo.join("plugins.txt");
        std::fs::write(&txt, "# feito pelo jogo\r\n*Antigo.esp\r\nDesligado.esp\r\n").unwrap();
        let ligados = ligar_em(&txt, &v(&["Mod.esp", "antigo.esp", "Desligado.esp"]));
        assert_eq!(ligados, v(&["Mod.esp", "Desligado.esp"]), "o que ja estava ligado nao e mexido");
        assert_eq!(std::fs::read_to_string(&txt).unwrap(), "# feito pelo jogo\r\n*Antigo.esp\r\n*Desligado.esp\r\n*Mod.esp\r\n");
        desligar_em(&txt, &v(&["Mod.esp"]));
        assert_eq!(std::fs::read_to_string(&txt).unwrap(), "# feito pelo jogo\r\n*Antigo.esp\r\n*Desligado.esp\r\n");
        let _ = std::fs::remove_dir_all(&jogo);
    }

    #[test]
    fn os_arquivos_do_mod_para_escolher() {
        let arquivos: serde_json::Value = serde_json::from_str(r#"{"files":[
            {"file_id":1,"category_name":"OLD_VERSION","uploaded_timestamp":10},
            {"file_id":2,"category_name":"OPTIONAL","uploaded_timestamp":99},
            {"file_id":3,"category_name":"MAIN","uploaded_timestamp":50},
            {"file_id":5,"category_name":"UPDATE","uploaded_timestamp":60}]}"#).unwrap();
        let ids: Vec<u64> = candidatos(&arquivos).iter().filter_map(|f| f["file_id"].as_u64()).collect();
        assert_eq!(ids, vec![3, 5, 2], "o principal primeiro; o resto na ordem em que saiu");
    }

    #[test]
    fn pak_de_unreal_vai_para_os_mods_do_projeto() {
        let jogo = pasta("unreal");
        std::fs::create_dir_all(jogo.join("LiesofP").join("Content").join("Paks")).unwrap();
        let p = planejar(&v(&["Mod/z_mod_P.pak", "Mod/z_mod_P.utoc", "Mod/z_mod_P.ucas"]), &jogo, None).unwrap();
        assert_eq!(p.base, jogo.join("LiesofP").join("Content").join("Paks").join("~mods"));
        assert_eq!(p.arquivos.len(), 3);
        assert_eq!(p.arquivos[0].1, PathBuf::from("z_mod_P.pak"));
        let _ = std::fs::remove_dir_all(&jogo);
    }

    #[test]
    fn instalar_e_remover_deixam_o_jogo_como_estava() {
        let jogo = pasta("ida-e-volta");
        std::fs::create_dir_all(jogo.join("bin")).unwrap();
        std::fs::write(jogo.join("bin").join("config.ini"), b"original").unwrap();
        let extraido = pasta("ida-e-volta-x");
        std::fs::create_dir_all(extraido.join("bin").join("plugins")).unwrap();
        std::fs::write(extraido.join("bin").join("config.ini"), b"do mod").unwrap();
        std::fs::write(extraido.join("bin").join("plugins").join("mod.asi"), b"asi").unwrap();
        // Um domínio só deste teste, dentro da pasta de dados de verdade (é onde o registro vive).
        let dominio = format!("teste-{}", std::process::id());
        let plano = planejar(&v(&["bin/config.ini", "bin/plugins/mod.asi"]), &jogo, None).unwrap();
        let feito = aplicar(&plano, &extraido, &dominio, 7, "Mod de teste", "1.0", "").unwrap();
        assert_eq!(feito.arquivos.len(), 2);
        assert_eq!(std::fs::read(jogo.join("bin").join("config.ini")).unwrap(), b"do mod");
        assert!(jogo.join("bin").join("plugins").join("mod.asi").is_file());
        assert_eq!(ler_registros(&dominio).get(&7).map(|i| i.nome.as_str()), Some("Mod de teste"));

        assert_eq!(remover(&dominio, 7).unwrap(), "Mod de teste");
        assert_eq!(std::fs::read(jogo.join("bin").join("config.ini")).unwrap(), b"original", "o arquivo sobrescrito volta");
        assert!(!jogo.join("bin").join("plugins").exists(), "a pasta criada pelo mod sai");
        assert!(ler_registros(&dominio).is_empty());
        let _ = std::fs::remove_dir_all(pasta_dos_mods(&dominio));
        let _ = std::fs::remove_dir_all(&jogo);
        let _ = std::fs::remove_dir_all(&extraido);
    }

    /// Dois mods com o mesmo arquivo: tirados em qualquer ordem, o jogo volta ao original.
    #[test]
    fn dois_mods_no_mesmo_arquivo_saem_em_qualquer_ordem() {
        for (caso, primeiro_a_sair) in [("a-depois-b", 1u32), ("b-depois-a", 2u32)] {
            let jogo = pasta(&format!("dois-mods-{caso}"));
            std::fs::create_dir_all(jogo.join("bin")).unwrap();
            std::fs::write(jogo.join("bin").join("config.ini"), b"original").unwrap();
            let dominio = format!("teste-dois-{caso}-{}", std::process::id());
            let por = |id: u32, conteudo: &[u8], extra: &str| {
                let x = pasta(&format!("dois-mods-{caso}-x{id}"));
                std::fs::create_dir_all(x.join("bin")).unwrap();
                std::fs::write(x.join("bin").join("config.ini"), conteudo).unwrap();
                std::fs::write(x.join("bin").join(extra), conteudo).unwrap();
                let plano = planejar(&v(&["bin/config.ini", &format!("bin/{extra}")]), &jogo, None).unwrap();
                aplicar(&plano, &x, &dominio, id, &format!("Mod {id}"), "1.0", "").unwrap();
                let _ = std::fs::remove_dir_all(&x);
                std::thread::sleep(Duration::from_millis(15));
            };
            por(1, b"do mod 1", "um.asi");
            por(2, b"do mod 2", "dois.asi");
            let ini = jogo.join("bin").join("config.ini");
            assert_eq!(std::fs::read(&ini).unwrap(), b"do mod 2");

            remover(&dominio, primeiro_a_sair).unwrap();
            if primeiro_a_sair == 1 {
                assert_eq!(std::fs::read(&ini).unwrap(), b"do mod 2", "o arquivo que o mod 2 pôs por cima não é apagado com o mod 1");
                assert!(!jogo.join("bin").join("um.asi").exists() && jogo.join("bin").join("dois.asi").is_file());
            } else {
                assert_eq!(std::fs::read(&ini).unwrap(), b"do mod 1", "tirado o de cima, volta o de baixo");
            }
            remover(&dominio, 3 - primeiro_a_sair).unwrap();
            assert_eq!(std::fs::read(&ini).unwrap(), b"original", "{caso}: tirados os dois, o arquivo do jogo volta");
            assert_eq!(std::fs::read_dir(jogo.join("bin")).unwrap().count(), 1, "{caso}: não sobra arquivo de mod");
            assert!(ler_registros(&dominio).is_empty());
            let _ = std::fs::remove_dir_all(pasta_dos_mods(&dominio));
            let _ = std::fs::remove_dir_all(&jogo);
        }
    }

    /// O arquivo que nasceu com o mod 1 e o mod 2 trocou: tirados os dois, ele some.
    #[test]
    fn arquivo_novo_trocado_por_outro_mod_nao_fica_no_jogo() {
        let jogo = pasta("novo-trocado");
        std::fs::create_dir_all(jogo.join("bin")).unwrap();
        let dominio = format!("teste-novo-trocado-{}", std::process::id());
        for id in [1u32, 2] {
            let x = pasta(&format!("novo-trocado-x{id}"));
            std::fs::create_dir_all(x.join("bin")).unwrap();
            std::fs::write(x.join("bin").join("mod.asi"), format!("do mod {id}")).unwrap();
            aplicar(&planejar(&v(&["bin/mod.asi"]), &jogo, None).unwrap(), &x, &dominio, id, &format!("Mod {id}"), "1.0", "").unwrap();
            let _ = std::fs::remove_dir_all(&x);
            std::thread::sleep(Duration::from_millis(15));
        }
        remover(&dominio, 1).unwrap();
        assert_eq!(std::fs::read(jogo.join("bin").join("mod.asi")).unwrap(), b"do mod 2");
        remover(&dominio, 2).unwrap();
        assert!(!jogo.join("bin").join("mod.asi").exists(), "o arquivo do mod 1, já removido, não volta");
        let _ = std::fs::remove_dir_all(pasta_dos_mods(&dominio));
        let _ = std::fs::remove_dir_all(&jogo);
    }

    /// Dois arquivos do pacote para o mesmo lugar: o primeiro não vira "arquivo do jogo".
    #[test]
    fn destino_repetido_no_pacote_nao_sobra_depois_de_remover() {
        let jogo = pasta("repetido");
        std::fs::create_dir_all(jogo.join("bin")).unwrap();
        let x = pasta("repetido-x");
        std::fs::write(x.join("a.dll"), b"primeiro").unwrap();
        std::fs::write(x.join("b.dll"), b"segundo").unwrap();
        let dominio = format!("teste-repetido-{}", std::process::id());
        let plano = Plano { base: jogo.clone(), onde: "a pasta do jogo".into(), certo: true, achatado: false, arquivos: vec![("a.dll".into(), PathBuf::from("bin/mod.dll")), ("b.dll".into(), PathBuf::from("bin/MOD.dll"))] };
        let feito = aplicar(&plano, &x, &dominio, 9, "Mod", "1.0", "").unwrap();
        assert_eq!((feito.arquivos.len(), feito.guardados.len()), (1, 0));
        assert_eq!(std::fs::read(jogo.join("bin").join("mod.dll")).unwrap(), b"segundo");
        remover(&dominio, 9).unwrap();
        assert_eq!(std::fs::read_dir(jogo.join("bin")).unwrap().count(), 0);
        let _ = std::fs::remove_dir_all(pasta_dos_mods(&dominio));
        let _ = std::fs::remove_dir_all(&jogo);
        let _ = std::fs::remove_dir_all(&x);
    }

    /// O `plugins.txt` do jogo não é UTF-8: os nomes com acento dos outros mods voltam iguais.
    #[test]
    fn plugins_txt_guarda_os_bytes_dos_outros_e_acha_o_plugin_na_pasta_data() {
        let jogo = pasta("plugins-bytes");
        let txt = jogo.join("plugins.txt");
        // "Señor.esp" na página de código do Windows: 0xF1 sozinho não é UTF-8.
        let antes: &[u8] = b"*Se\xF1or.esp\r\n*Outro.esp\r\n";
        std::fs::write(&txt, antes).unwrap();
        assert_eq!(ligar_em(&txt, &v(&["Novo.esp"])), v(&["Novo.esp"]));
        assert_eq!(std::fs::read(&txt).unwrap(), b"*Se\xF1or.esp\r\n*Outro.esp\r\n*Novo.esp\r\n");
        desligar_em(&txt, &v(&["novo.esp"]));
        assert_eq!(std::fs::read(&txt).unwrap(), antes);

        // O pacote que traz a pasta Data dentro é posto a partir da pasta do jogo.
        let da_raiz = Instalado { base: jogo.clone(), arquivos: vec![PathBuf::from("Data").join("Mod.esp"), PathBuf::from("Data").join("textures").join("x.esp"), PathBuf::from("bin").join("y.esp")], ..Default::default() };
        assert_eq!(plugins_de(&da_raiz), v(&["Mod.esp"]));
        let da_data = Instalado { base: jogo.join("Data"), arquivos: vec![PathBuf::from("Mod.esm"), PathBuf::from("SKSE").join("z.esl")], ..Default::default() };
        assert_eq!(plugins_de(&da_data), v(&["Mod.esm"]));
        let _ = std::fs::remove_dir_all(&jogo);
    }

    /// Um jogo com `bin/{nome}` de conteúdo "original" e um pacote que os troca.
    fn jogo_e_pacote(caso: &str, nomes: &[&str]) -> (PathBuf, PathBuf, String, Plano) {
        let (jogo, x) = (pasta(&format!("{caso}-jogo")), pasta(&format!("{caso}-x")));
        for p in [&jogo, &x] { std::fs::create_dir_all(p.join("bin")).unwrap(); }
        for n in nomes {
            std::fs::write(jogo.join("bin").join(n), format!("original de {n}")).unwrap();
            std::fs::write(x.join("bin").join(n), format!("mod {n}")).unwrap();
        }
        std::fs::write(x.join("bin").join("novo.asi"), b"mod novo").unwrap();
        let mut arquivos: Vec<String> = nomes.iter().map(|n| format!("bin/{n}")).collect();
        arquivos.push("bin/novo.asi".into());
        let plano = planejar(&arquivos, &jogo, None).unwrap();
        (jogo, x, format!("teste-{caso}-{}", std::process::id()), plano)
    }

    fn limpar(jogo: &Path, x: &Path, dominio: &str) {
        for p in [jogo.to_path_buf(), x.to_path_buf(), pasta_dos_mods(dominio)] { let _ = std::fs::remove_dir_all(p); }
    }

    fn ler(p: PathBuf) -> String {
        std::fs::read_to_string(p).unwrap_or_else(|_| "(não existe)".into())
    }

    /// O jogo aberto segura um arquivo: a segunda tentativa não apaga o que a primeira devolveu.
    #[test]
    fn remover_de_novo_com_um_arquivo_preso_nao_perde_o_original_do_outro() {
        use std::os::windows::fs::OpenOptionsExt;
        let (jogo, x, dominio, plano) = jogo_e_pacote("preso", &["a.dll", "b.dll"]);
        aplicar(&plano, &x, &dominio, 1, "Mod", "1.0", "").unwrap();
        let preso = std::fs::OpenOptions::new().read(true).share_mode(1).open(jogo.join("bin/b.dll")).unwrap();
        let motivo = remover(&dominio, 1).unwrap_err();
        assert!(motivo.starts_with("1 arquivo não pôde"), "{motivo}");
        assert_eq!((ler(jogo.join("bin/a.dll")), ler(jogo.join("bin/b.dll"))), ("original de a.dll".into(), "mod b.dll".into()));
        assert!(remover(&dominio, 1).is_err(), "ainda preso");
        drop(preso);
        remover(&dominio, 1).unwrap();
        assert_eq!((ler(jogo.join("bin/a.dll")), ler(jogo.join("bin/b.dll"))), ("original de a.dll".into(), "original de b.dll".into()));
        assert!(!jogo.join("bin/novo.asi").exists() && ler_registros(&dominio).is_empty());
        limpar(&jogo, &x, &dominio);
    }

    /// O PC desligou com metade dos arquivos postos (em cada ponto possível): a próxima abertura
    /// deixa o jogo como era.
    #[test]
    fn a_instalacao_que_parou_no_meio_e_desfeita() {
        for ponto in 0..4 {
            let (jogo, x, dominio, _) = jogo_e_pacote(&format!("queda{ponto}"), &["a.dll", "b.dll"]);
            let guarda = pasta_dos_mods(&dominio).join("1-guardados").join("bin");
            std::fs::create_dir_all(&guarda).unwrap();
            // O que o disco teria: o registro inteiro, e as trocas até o ponto da queda.
            let rel = |n: &str| PathBuf::from("bin").join(n);
            gravar_registro(&dominio, &Instalado { id: 1, nome: "Mod".into(), base: jogo.clone(), quando: agora(), pela_metade: true,
                arquivos: vec![rel("a.dll"), rel("b.dll"), rel("novo.asi")], guardados: vec![rel("a.dll"), rel("b.dll")], ..Default::default() }).unwrap();
            if ponto >= 1 { std::fs::rename(jogo.join("bin/a.dll"), guarda.join("a.dll")).unwrap(); }
            if ponto >= 2 { std::fs::write(jogo.join("bin/a.dll"), b"meta").unwrap(); }
            if ponto >= 3 { std::fs::copy(jogo.join("bin/b.dll"), guarda.join("b.dll")).unwrap(); }
            std::fs::create_dir_all(pasta_dos_mods(&dominio).join("1-baixando").join("x0")).unwrap();
            // Com a instalação viva (deste ou de outro Tungsten), ninguém mexe.
            let viva = prender(&pasta_dos_mods(&dominio).join("1-baixando"));
            assert!(viva.is_some() && desfazer_interrompidas(&dominio).is_none() && ler_registros(&dominio).len() == 1);
            drop(viva);
            let (frase, erro) = desfazer_interrompidas(&dominio).unwrap();
            assert!(!erro && frase.contains("parado no meio"), "{frase}");
            assert_eq!((ler(jogo.join("bin/a.dll")), ler(jogo.join("bin/b.dll"))), ("original de a.dll".into(), "original de b.dll".into()), "ponto {ponto}");
            assert!(ler_registros(&dominio).is_empty() && std::fs::read_dir(pasta_dos_mods(&dominio)).unwrap().count() == 0, "não sobra nada");
            assert_eq!(desfazer_interrompidas(&dominio), None);
            limpar(&jogo, &x, &dominio);
        }
    }

    /// O registro está no disco, marcado, antes de o primeiro arquivo do jogo ser mexido.
    #[test]
    fn a_instalacao_que_falha_no_meio_volta_tudo() {
        let (jogo, x, dominio, plano) = jogo_e_pacote("falha", &["a.dll"]);
        std::fs::remove_file(x.join("bin/novo.asi")).unwrap(); // O último não está no pacote.
        let motivo = aplicar(&plano, &x, &dominio, 1, "Mod", "1.0", "").unwrap_err();
        assert!(motivo.contains("Desfiz"), "{motivo}");
        assert_eq!(ler(jogo.join("bin/a.dll")), "original de a.dll");
        assert!(ler_registros(&dominio).is_empty());
        limpar(&jogo, &x, &dominio);
    }

    #[test]
    fn o_arquivo_que_a_atualizacao_do_jogo_trocou_fica() {
        let (jogo, x, dominio, plano) = jogo_e_pacote("atualizou", &["a.dll", "ajustes.ini"]);
        aplicar(&plano, &x, &dominio, 1, "Mod", "1.0", "").unwrap();
        for n in ["a.dll", "ajustes.ini"] { std::fs::write(jogo.join("bin").join(n), b"escrito depois, pelo jogo").unwrap(); }
        remover(&dominio, 1).unwrap();
        assert_eq!(ler(jogo.join("bin/a.dll")), "escrito depois, pelo jogo", "o arquivo novo do jogo não volta para a versão velha");
        assert_eq!(ler(jogo.join("bin/ajustes.ini")), "original de ajustes.ini", "o de ajustes muda a cada partida: volta o que havia");
        limpar(&jogo, &x, &dominio);
    }

    #[test]
    fn o_mod_de_um_jogo_que_saiu_do_pc_sai_da_lista() {
        let (jogo, x, dominio, plano) = jogo_e_pacote("sumiu", &["a.dll"]);
        aplicar(&plano, &x, &dominio, 1, "Mod", "1.0", "").unwrap();
        std::fs::remove_dir_all(&jogo).unwrap();
        assert_eq!(remover(&dominio, 1).unwrap(), "Mod");
        assert!(!jogo.exists() && ler_registros(&dominio).is_empty());
        limpar(&jogo, &x, &dominio);
    }

    /// Dois mods com o mesmo plugin: tirar o de baixo não desliga o do de cima.
    #[test]
    fn o_plugin_que_o_outro_mod_trocou_continua_ligado() {
        let jogo = pasta("plugin-dois");
        std::fs::create_dir_all(jogo.join("Data")).unwrap();
        let txt = jogo.join("plugins.txt");
        let dominio = format!("teste-plugin-dois-{}", std::process::id());
        for id in [1u32, 2] {
            let x = pasta(&format!("plugin-dois-x{id}"));
            std::fs::write(x.join("Mod.esp"), format!("{id}")).unwrap();
            let mut feito = aplicar(&planejar(&v(&["Mod.esp"]), &jogo, None).unwrap(), &x, &dominio, id, "Mod", "1.0", "").unwrap();
            feito.plugins = ligar_em(&txt, &plugins_de(&feito));
            feito.plugins_txt = Some(txt.clone()).filter(|_| !feito.plugins.is_empty());
            gravar_registro(&dominio, &feito).unwrap();
            let _ = std::fs::remove_dir_all(&x);
            std::thread::sleep(Duration::from_millis(15));
        }
        remover(&dominio, 1).unwrap();
        assert_eq!(ler(txt.clone()), "*Mod.esp\r\n", "o arquivo é o do mod 2, que está instalado");
        remover(&dominio, 2).unwrap();
        assert_eq!(ler(txt), "");
        assert!(!jogo.join("Data/Mod.esp").exists());
        limpar(&jogo, &jogo, &dominio);
    }

    /// O Fallout New Vegas e os da época não usam asterisco: escrito já é ligado.
    #[test]
    fn plugins_txt_dos_jogos_antigos_vai_sem_asterisco() {
        let p = pasta("antigos").join("FalloutNV");
        std::fs::create_dir_all(&p).unwrap();
        let txt = p.join("plugins.txt");
        std::fs::write(&txt, "FalloutNV.esm\r\n").unwrap();
        assert_eq!(ligar_em(&txt, &v(&["falloutnv.esm", "Mod.esp"])), v(&["Mod.esp"]));
        assert_eq!(ler(txt.clone()), "FalloutNV.esm\r\nMod.esp\r\n");
        desligar_em(&txt, &v(&["Mod.esp"]));
        assert_eq!(ler(txt), "FalloutNV.esm\r\n");
        let _ = std::fs::remove_dir_all(p.parent().unwrap());
    }

    /// Cada arquivo do mod tem a pasta de embrulho dele: o plano é por arquivo.
    #[test]
    fn o_principal_e_o_opcional_vao_cada_um_para_o_seu_lugar() {
        let jogo = pasta("dois-pacotes");
        std::fs::create_dir_all(jogo.join("bin").join("x64")).unwrap();
        std::fs::create_dir_all(jogo.join("archive").join("pc")).unwrap();
        let exe = jogo.join("bin").join("x64").join("Jogo.exe");
        let pacotes = vec![(0, v(&["Mod v2/bin/x64/a.dll", "Mod v2/leia-me.txt"])), (1, v(&["Remendo/bin/x64/a.dll", "Remendo/bin/x64/b.dll"])), (2, v(&["cor.archive"])), (3, v(&["leia.txt"]))];
        let planos = planejar_pacotes(&pacotes, &jogo, Some(&exe), "Mod").unwrap();
        assert_eq!(planos.iter().map(|(i, _)| *i).collect::<Vec<_>>(), [0, 1, 2], "o que só tem texto fica de fora");
        let junto = juntar(planos.into_iter().map(|(_, p)| p).collect(), &jogo);
        assert_eq!(junto.base, jogo);
        let para = |o: &str| junto.arquivos.iter().find(|(a, _)| a == o).map(|(_, d)| d.clone()).unwrap_or_default();
        assert_eq!(para("x0/Mod v2/bin/x64/a.dll"), PathBuf::from("bin").join("x64").join("a.dll"));
        assert_eq!(para("x1/Remendo/bin/x64/b.dll"), PathBuf::from("bin").join("x64").join("b.dll"));
        assert_eq!(para("x2/cor.archive"), PathBuf::from("archive").join("pc").join("mod").join("cor.archive"));
        // O remendo que só repete a pasta do principal, sem pista nenhuma sozinho, vai com ele.
        let pacotes = vec![(0, v(&["Pack/bin/x64/a.dll", "Pack/extras/cor.dat"])), (1, v(&["Pack/extras/cor.dat"]))];
        let planos = planejar_pacotes(&pacotes, &jogo, Some(&exe), "Mod").unwrap();
        assert_eq!(planos.len(), 1);
        assert!(planos[0].1.arquivos.contains(&("x1/Pack/extras/cor.dat".to_string(), PathBuf::from("extras").join("cor.dat"))), "{:?}", planos[0].1);
        assert!(planejar_pacotes(&[(0, v(&["leia.txt"]))], &jogo, Some(&exe), "Mod").is_err());
        let _ = std::fs::remove_dir_all(&jogo);
    }

    #[test]
    fn duas_versoes_do_mesmo_pak_sao_para_escolher() {
        let jogo = pasta("versoes");
        std::fs::create_dir_all(jogo.join("Jogo").join("Content").join("Paks")).unwrap();
        let p = planejar(&v(&["Mod/Leve/x_P.pak", "Mod/Forte/x_P.pak", "Mod/Extra/y_P.pak"]), &jogo, None).unwrap();
        assert_eq!(variantes(&p), v(&["Mod/Leve", "Mod/Forte"]));
        let p = planejar(&v(&["Mod/Leve/x_P.pak", "Mod/Extra/y_P.pak"]), &jogo, None).unwrap();
        assert!(variantes(&p).is_empty());
        let _ = std::fs::remove_dir_all(&jogo);
    }

    /// O mod que é uma pasta (Stardew Valley, 7 Days to Die, Bannerlord) entra inteiro.
    #[test]
    fn a_pasta_do_mod_vai_para_a_pasta_de_mods() {
        let jogo = pasta("stardew");
        std::fs::write(jogo.join("Stardew Valley.exe"), b"MZ").unwrap();
        std::fs::create_dir_all(jogo.join("Content")).unwrap();
        let exe = jogo.join("Stardew Valley.exe");
        let p = planejar(&v(&["Pacote/Mod A/manifest.json", "Pacote/Mod A/a.dll", "Pacote/Mod A/Content/x.xnb", "Pacote/Mod B/manifest.json"]), &jogo, Some(&exe)).unwrap();
        assert_eq!((p.base.clone(), p.arquivos[0].1.clone(), p.arquivos[2].1.clone()), (jogo.join("Mods"), PathBuf::from("Mod A").join("manifest.json"), PathBuf::from("Mod A").join("Content").join("x.xnb")));
        // Sem pasta no pacote: ganha uma com o nome do mod.
        let p = planejar_com(&v(&["manifest.json", "a.dll"]), &jogo, Some(&exe), "Mod: C", false).unwrap();
        assert_eq!(p.arquivos[1].1, PathBuf::from("Mod  C").join("a.dll"));
        std::fs::create_dir_all(jogo.join("Modules")).unwrap();
        let p = planejar(&v(&["Bom/SubModule.xml", "Bom/bin/Win64/x.dll"]), &jogo, Some(&exe)).unwrap();
        assert_eq!((p.base, p.arquivos[1].1.clone()), (jogo.join("Modules"), PathBuf::from("Bom").join("bin").join("Win64").join("x.dll")));
        let _ = std::fs::remove_dir_all(&jogo);
    }

    #[test]
    fn a_pasta_do_carregador_nao_e_embrulho() {
        let jogo = pasta("carregador");
        let exe = jogo.join("Jogo.exe");
        std::fs::write(&exe, b"MZ").unwrap();
        let p = planejar(&v(&["BepInEx/plugins/Mod/x.dll"]), &jogo, Some(&exe)).unwrap();
        assert_eq!(p.arquivos[0].1, PathBuf::from("BepInEx").join("plugins").join("Mod").join("x.dll"));
        // Já com o BepInEx, o pacote que só traz `plugins` entra dentro dele.
        std::fs::create_dir_all(jogo.join("BepInEx").join("plugins")).unwrap();
        let p = planejar(&v(&["plugins/Mod/x.dll", "plugins/Mod/x.bundle"]), &jogo, Some(&exe)).unwrap();
        assert_eq!((p.base, p.arquivos[0].1.clone()), (jogo.join("BepInEx"), PathBuf::from("plugins").join("Mod").join("x.dll")));
        let _ = std::fs::remove_dir_all(&jogo);
    }

    /// No jogo da Bethesda, `textures\interface` não perde a `textures` porque a `Data` já tem
    /// `interface`; e o destino do instalador com opções é sempre a partir da `Data`.
    #[test]
    fn a_data_da_bethesda_ganha_do_nivel_mais_fundo() {
        let jogo = pasta("bethesda-fundo");
        std::fs::create_dir_all(jogo.join("Data").join("Interface")).unwrap();
        std::fs::create_dir_all(jogo.join("tools")).unwrap();
        std::fs::write(jogo.join("Data").join("Skyrim.esm"), b"x").unwrap();
        let data = jogo.join("Data");
        for (arquivos, destino) in [(["textures/interface/x.dds"], "textures/interface/x.dds"), (["Mod/textures/interface/x.dds"], "textures/interface/x.dds"), (["tools/x.hkx"], "tools/x.hkx")] {
            let p = planejar(&v(&arquivos), &jogo, None).unwrap();
            assert_eq!((p.base.clone(), p.arquivos[0].1.clone()), (data.clone(), destino.split('/').collect::<PathBuf>()), "{arquivos:?}");
        }
        // Com a `Data` no pacote, a base é a do jogo (o SKSE traz arquivos dos dois lados).
        let p = planejar(&v(&["skse/skse64_loader.exe", "skse/Data/Scripts/x.pex"]), &jogo, None).unwrap();
        assert_eq!((p.base, p.arquivos.len(), p.arquivos[0].1.clone()), (jogo.clone(), 2, PathBuf::from("skse64_loader.exe")));
        // Do instalador com opções: qualquer pasta, sem tirar nenhuma como embrulho.
        let p = planejar_com(&v(&["OAR/interface/x.json"]), &jogo, None, "", true).unwrap();
        assert_eq!((p.base, p.arquivos[0].1.clone()), (data, PathBuf::from("OAR").join("interface").join("x.json")));
        let _ = std::fs::remove_dir_all(&jogo);
    }

    #[test]
    fn retratos_em_png_entram_se_a_pasta_e_do_jogo() {
        let jogo = pasta("retratos");
        std::fs::create_dir_all(jogo.join("Portraits")).unwrap();
        let p = planejar(&v(&["Mod/portraits/a.png", "Mod/portraits/leia.txt"]), &jogo, None).unwrap();
        assert_eq!((p.arquivos.len(), p.arquivos[0].1.clone()), (2, PathBuf::from("Portraits").join("a.png")));
        assert!(planejar(&v(&["Mod/fotos/a.png"]), &jogo, None).is_err());
        let _ = std::fs::remove_dir_all(&jogo);
    }

    #[test]
    fn o_arquivo_solto_nao_e_pacote() {
        let p = pasta("solto");
        for (nome, conteudo, e) in [("a.pak", &b"UE4 pak"[..], false), ("b.esp", b"TES4", false), ("c.bin", b"PK\x03\x04", true), ("d", b"7z\xBC\xAF\x27\x1C", true), ("cortado.zip", b"xx", true)] {
            std::fs::write(p.join(nome), conteudo).unwrap();
            assert_eq!(e_pacote(&p.join(nome)), e, "{nome}");
        }
        let _ = std::fs::remove_dir_all(&p);
    }

    #[test]
    fn so_o_ultimo_pedido_de_lista_e_feito() {
        let lista = |de| Comando::Listar { busca: String::new(), ordem: Ordem::Novos, de };
        let fila = |c: Vec<Comando>| c.into_iter().collect::<std::collections::VecDeque<_>>();
        assert!(superado(&lista(0), &fila(vec![Comando::Fotos(1), lista(0)])));
        assert!(!superado(&lista(0), &fila(vec![lista(30)])), "a página seguinte precisa da primeira");
        assert!(superado(&lista(30), &fila(vec![Comando::Abrir(Default::default())])));
        assert!(superado(&Comando::Abrir(Default::default()), &fila(vec![Comando::Abrir(Default::default())])));
        assert!(!superado(&Comando::Remover(1), &fila(vec![lista(0)])));
    }

    /// Um zip sem compressão, com os arquivos dados.
    fn zip(arquivos: &[(&str, &[u8])]) -> Vec<u8> {
        let crc = |b: &[u8]| !b.iter().fold(!0u32, |c, b| (0..8).fold(c ^ *b as u32, |c, _| if c & 1 == 1 { (c >> 1) ^ 0xEDB8_8320 } else { c >> 1 }));
        let (mut z, mut indice) = (Vec::new(), Vec::new());
        for (nome, dados) in arquivos {
            let mut campos = Vec::new();
            for n in [20u16, 0x0800, 0, 0, 0x5A21] { campos.extend(n.to_le_bytes()); }
            for n in [crc(dados), dados.len() as u32, dados.len() as u32] { campos.extend(n.to_le_bytes()); }
            campos.extend((nome.len() as u16).to_le_bytes());
            campos.extend(0u16.to_le_bytes());
            indice.extend(b"PK\x01\x02\x14\x00");
            indice.extend(&campos);
            indice.extend([0u8; 10]);
            indice.extend((z.len() as u32).to_le_bytes());
            indice.extend(nome.as_bytes());
            z.extend(b"PK\x03\x04");
            z.extend(&campos);
            z.extend(nome.as_bytes());
            z.extend(*dados);
        }
        let (n, onde) = (arquivos.len() as u16, z.len() as u32);
        z.extend(&indice);
        z.extend(b"PK\x05\x06\0\0\0\0");
        z.extend(n.to_le_bytes());
        z.extend(n.to_le_bytes());
        z.extend((indice.len() as u32).to_le_bytes());
        z.extend(onde.to_le_bytes());
        z.extend([0, 0]);
        z
    }

    /// Um Nexus daqui mesmo: responde cada caminho com o corpo dado; o `lento` nunca termina.
    fn servidor(paginas: Vec<(String, Vec<u8>)>) -> String {
        use std::io::{Read, Write};
        let ouvido = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let endereco = format!("http://{}", ouvido.local_addr().unwrap());
        let eu = endereco.clone();
        std::thread::spawn(move || {
            for cano in ouvido.incoming().flatten() {
                let (mut cano, paginas, eu) = (cano, paginas.clone(), eu.clone());
                std::thread::spawn(move || {
                    let mut pedido = Vec::new();
                    let mut b = [0u8; 1024];
                    while !pedido.windows(4).any(|w| w == b"\r\n\r\n") {
                        match cano.read(&mut b) { Ok(n) if n > 0 => pedido.extend(&b[..n]), _ => return }
                    }
                    let texto = String::from_utf8_lossy(&pedido).into_owned();
                    let caminho = texto.split(' ').nth(1).unwrap_or("").to_string();
                    if caminho == "/lento" {
                        let _ = cano.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 100000000\r\n\r\n");
                        while cano.write_all(&[0u8; 512]).is_ok() { std::thread::sleep(Duration::from_millis(20)); }
                        return;
                    }
                    let (codigo, corpo) = match paginas.iter().find(|(p, _)| *p == caminho) {
                        Some((_, c)) => (200, if c.starts_with(b"[") || c.starts_with(b"{") { String::from_utf8_lossy(c).replace("AQUI", &eu).into_bytes() } else { c.clone() }),
                        None => (404, Vec::new()),
                    };
                    let _ = cano.write_all(format!("HTTP/1.1 {codigo} X\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", corpo.len()).as_bytes());
                    let _ = cano.write_all(&corpo);
                });
            }
        });
        endereco
    }

    /// O caminho inteiro, com o Nexus de mentira: a pergunta dos arquivos, o download, o
    /// extrator de verdade, o instalador com opções junto de um arquivo comum, e a remoção.
    #[test]
    fn um_mod_inteiro_da_lista_de_arquivos_ate_a_remocao() {
        let jogo = pasta("inteiro");
        std::fs::create_dir_all(jogo.join("Data")).unwrap();
        std::fs::write(jogo.join("Data").join("Jogo.bsa"), b"x").unwrap();
        std::fs::write(jogo.join("Data").join("solto.pak"), b"do jogo").unwrap();
        let dominio = format!("teste-inteiro-{}", std::process::id());
        let xml = br#"<config><moduleName>M</moduleName><requiredInstallFiles><folder source="Base" destination=""/></requiredInstallFiles>
            <installSteps><installStep name="1"><optionalFileGroups><group name="Cor" type="SelectExactlyOne"><plugins order="Explicit">
            <plugin name="Azul"><files><file source="azul.dds" destination="textures\cor.dds"/></files></plugin>
            <plugin name="Verde"><files><file source="verde.dds" destination="textures\cor.dds"/></files></plugin>
            </plugins></group></optionalFileGroups></installStep></installSteps></config>"#;
        let g = |resto: &str| format!("/games/{dominio}/mods/5/{resto}");
        let api = servidor(vec![
            (g("files.json"), br#"{"files":[
                {"file_id":1,"file_name":"principal.zip","name":"Principal","version":"3","category_name":"MAIN","is_primary":true,"uploaded_timestamp":1},
                {"file_id":2,"file_name":"extra.zip","name":"Extra","version":"1","category_name":"OPTIONAL","uploaded_timestamp":2},
                {"file_id":3,"file_name":"solto.pak","name":"Solto","version":"1","category_name":"OPTIONAL","uploaded_timestamp":3}]}"#.to_vec()),
            (g("files/1/download_link.json"), br#"[{"URI":"AQUI/1"}]"#.to_vec()),
            (g("files/2/download_link.json"), br#"[{"URI":"AQUI/2"}]"#.to_vec()),
            (g("files/3/download_link.json"), br#"[{"URI":"AQUI/3"}]"#.to_vec()),
            (format!("/games/{dominio}/mods/6/files.json"), br#"{"files":[{"file_id":9,"file_name":"grande.zip","version":"1","category_name":"MAIN","is_primary":true}]}"#.to_vec()),
            (format!("/games/{dominio}/mods/6/files/9/download_link.json"), br#"[{"URI":"AQUI/lento"}]"#.to_vec()),
            ("/1".into(), zip(&[("Mod v3/fomod/ModuleConfig.xml", xml), ("Mod v3/Base/Mod.esp", b"esp"), ("Mod v3/azul.dds", b"azul"), ("Mod v3/verde.dds", b"verde")])),
            ("/2".into(), zip(&[("Extra 1/Data/meshes/extra.nif", b"nif"), ("Extra 1/leia-me.txt", b"oi")])),
            ("/3".into(), b"PAK solto".to_vec()),
        ]);
        let (r, canal): (Compartilhado, Canal) = Default::default();
        let c = Contexto { jogo: crate::renodx::Jogo { nome: "Jogo".into(), pasta: Some(jogo.clone()), ..Default::default() }, dominio: dominio.clone(), jogo_id: 1 };
        let obra = |c| Obra { c, r: &r, canal: &canal, rt: tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap(), http: cliente().unwrap(),
            api: api.clone(), chave: "x".into(), pasta_do_jogo: jogo.clone(), exe: None, prefixo: Default::default(), progresso: Default::default() };
        publicar(&r, |x| x.andamento = Some(Default::default()));

        std::thread::scope(|s| {
            // Quem responde: marca os três arquivos, e depois o Verde.
            s.spawn(|| {
                for resposta in [vec![vec![true, true, true]], vec![vec![false, true]]] {
                    let (n, tx) = loop {
                        if let Some(x) = canal.lock().unwrap().take() { break x; }
                        std::thread::sleep(Duration::from_millis(10));
                    };
                    let p = loop { if let Some(p) = r.lock().unwrap().1.pergunta.clone().filter(|p| p.n == n) { break p; } };
                    assert_eq!(p.grupos[0].opcoes.len(), resposta[0].len(), "{p:?}");
                    tx.send(Some(resposta)).unwrap();
                }
            });
            let feito = obra(&c).um(5, "Mod", Some("3.0")).unwrap();
            assert_eq!((feito.versao.as_str(), feito.pagina.as_str(), feito.pela_metade), ("3", "3.0", false));
        });
        let data = jogo.join("Data");
        assert_eq!((ler(data.join("Mod.esp")), ler(data.join("textures/cor.dds")), ler(data.join("meshes/extra.nif"))), ("esp".into(), "verde".into(), "nif".into()));
        assert_eq!(ler_registros(&dominio)[&5].arquivos.len(), 5, "{:?}", ler_registros(&dominio)[&5]);
        assert!(!pasta_dos_mods(&dominio).join("5-baixando").exists(), "a pasta de trabalho sai");
        remover(&dominio, 5).unwrap();
        assert_eq!(std::fs::read_dir(&data).unwrap().count(), 2, "só o que era do jogo");
        assert_eq!(ler(data.join("solto.pak")), "do jogo");

        // Cancelar no meio do download para logo, e não deixa nada.
        let o = obra(&c);
        let parar = o.progresso.clone();
        let inicio = Instant::now();
        std::thread::spawn(move || { std::thread::sleep(Duration::from_millis(300)); parar.parar.store(true, std::sync::atomic::Ordering::Release); });
        assert_eq!(o.um(6, "Grande", None).unwrap_err().motivo, CANCELADA);
        assert!(inicio.elapsed() < Duration::from_secs(10) && ler_registros(&dominio).is_empty() && !pasta_dos_mods(&dominio).join("6-baixando").exists());
        // A página que não existe mais é dita como tal (a dependência assim não impede o mod).
        assert!(obra(&c).um(7, "Sumiu", None).unwrap_err().sem_arquivo);
        limpar(&jogo, &jogo, &dominio);
    }

    /// Na API de verdade (só leitura, sem conta): `cargo test -- --ignored nexus_ao_vivo`.
    #[test]
    #[ignore = "usa a internet"]
    fn nexus_ao_vivo_acha_os_jogos_e_lista_os_mods() {
        let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        let http = cliente().unwrap();
        for (titulo, steam, dominio) in [("The Elder Scrolls V: Skyrim Special Edition", 489_830, "skyrimspecialedition"), ("Fallout: New Vegas", 0, "newvegas"), ("Grand Theft Auto V Legacy", 271_590, "gta5"),
            ("DARK SOULS™ III", 0, "darksouls3"), ("Resident Evil 4", 2_050_650, "residentevil42023"), ("Resident Evil 4", 0, "residentevil42023"), ("Prey", 480_490, "prey2017"), ("God of War Ragnarök", 0, "godofwarragnarok"),
            ("Control Ultimate Edition", 0, "control"), ("The Witcher® 3: Wild Hunt - Complete Edition", 0, "witcher3"), ("Lies of P", 0, "liesofp"), ("Baldur's Gate 3", 0, "baldursgate3"), ("STAR WARS™ Knights of the Old Republic™", 0, "kotor"),
            ("NieR:Automata™", 0, "nierautomata"), ("S.T.A.L.K.E.R. 2: Heart of Chornobyl", 0, "stalker2heartofchornobyl"), ("DOOM", 379_720, "doom"), ("Rust", 0, "rust"), ("Um jogo que não existe 9", 0, "")] {
            let achado = rt.block_on(achar_jogo(&http, titulo, steam)).unwrap();
            assert_eq!(achado.clone().unwrap_or_default().0, dominio, "{titulo}");
        }
        let r: Compartilhado = Default::default();
        publicar(&r, |x| x.dominio = "liesofp".into());
        listar(&rt, &http, &r, "liesofp", 5441, "", Ordem::Downloads, 0);
        let g = r.lock().unwrap();
        assert!(g.1.mods.len() == PAGINA && g.1.total > PAGINA && g.1.aviso.is_empty(), "{} {}", g.1.mods.len(), g.1.aviso);
    }
}
