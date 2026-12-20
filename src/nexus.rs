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
    Instalar(u32),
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
    let mut conta_lida = false;
    for comando in rx {
        match comando {
            Comando::Abrir(jogo) => {
                let conhecido = dominios.get(&jogo.alvo).cloned();
                publicar(&r, |x| {
                    let (conta, tem_chave, andamento, ultimo, pergunta, entrando_no_site) = (x.conta.take(), x.tem_chave, x.andamento.take(), x.ultimo.take(), x.pergunta.take(), x.entrando_no_site);
                    *x = Retrato { alvo: jogo.alvo.clone(), jogo: jogo.nome.clone(), procurando: conhecido.is_none(), carregando: true, conta, tem_chave, andamento, ultimo, pergunta,
                        site_logado: crate::nexus_fotos::sessao_guardada(), entrando_no_site, ..Default::default() };
                });
                if !conta_lida {
                    conta_lida = true;
                    let chave = ler_chave();
                    if !chave.is_empty() {
                        let conta = rt.block_on(validar(&http, &chave));
                        publicar(&r, |x| { x.tem_chave = true; x.conta = conta.ok(); });
                    }
                }
                let (dominio, jogo_id) = match conhecido {
                    Some(d) => d,
                    None => match rt.block_on(achar_jogo(&http, &jogo.nome)) {
                        Ok(achado) => {
                            let d = achado.unwrap_or_default();
                            dominios.insert(jogo.alvo.clone(), d.clone());
                            d
                        }
                        /* A REDE CAIU, e não "o jogo não tem página": antes a falha era
                         * guardada como resposta e o jogo ficava sem mods até reabrir o
                         * Tungsten. Agora nada é guardado e a próxima abertura procura de novo. */
                        Err(motivo) => {
                            *contexto.lock().unwrap_or_else(|e| e.into_inner()) = Contexto { jogo: jogo.clone(), ..Default::default() };
                            publicar(&r, |x| { x.procurando = false; x.carregando = false; x.aviso = motivo; });
                            continue;
                        }
                    },
                };
                *contexto.lock().unwrap_or_else(|e| e.into_inner()) = Contexto { jogo: jogo.clone(), dominio: dominio.clone(), jogo_id };
                if dominio.is_empty() {
                    publicar(&r, |x| {
                        x.procurando = false;
                        x.carregando = false;
                        x.aviso = "Este jogo não tem página no Nexus Mods, ou o nome dele lá é outro.".into();
                    });
                    continue;
                }
                let instalados = ler_registros(&dominio);
                publicar(&r, |x| { x.procurando = false; x.dominio = dominio.clone(); x.instalados = instalados; });
                listar(&rt, &http, &r, &dominio, jogo_id, "", Ordem::default(), 0);
            }
            Comando::Listar { busca, ordem, de } => {
                let c = contexto.lock().unwrap_or_else(|e| e.into_inner()).clone();
                if !c.dominio.is_empty() {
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
                    Err(motivo) => publicar(&r, |x| { x.resultado = motivo; x.erro = true; }),
                }
            }
            Comando::Instalar(id) => {
                if r.lock().unwrap_or_else(|e| e.into_inner()).1.andamento.is_some() {
                    continue;
                }
                let c = contexto.lock().unwrap_or_else(|e| e.into_inner()).clone();
                let alvo = r.lock().unwrap_or_else(|e| e.into_inner()).1.mods.iter().find(|m| m.id == id).cloned().unwrap_or_default();
                static INSTALACAO: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
                let n = INSTALACAO.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                publicar(&r, |x| {
                    let (nome, jogo, alvo_jogo) = (if alvo.nome.is_empty() { format!("Mod {id}") } else { alvo.nome.clone() }, x.jogo.clone(), x.alvo.clone());
                    x.andamento = Some(Andamento { id, etapa: "Pedindo os arquivos ao Nexus…".into(), fracao: -1.0, nome, jogo, alvo: alvo_jogo, n, ..Default::default() });
                    x.resultado.clear();
                    x.erro = false;
                });
                let (r, canal) = (r.clone(), canal.clone());
                let _ = std::thread::Builder::new().name("vitrine-nexus-instalar".into()).spawn(move || {
                    let fim = instalar(&c, id, &alvo, &r, &canal);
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
                let ja = { let g = r.lock().unwrap_or_else(|e| e.into_inner()); g.1.fotos.contains_key(&id) || g.1.fotos_buscando.contains(&id) };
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
    if let Some(erro) = v["errors"][0]["message"].as_str() {
        return Err(format!("O Nexus Mods recusou a consulta: {erro}"));
    }
    Ok(v["data"].clone())
}

fn so_letras(texto: &str) -> String {
    texto.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect()
}

/// O nome do jogo no Nexus, pelo título. Tenta o título inteiro e depois sem a edição
/// ("GOTY Edition"); só aceita o jogo de mesmo nome, e não o primeiro parecido.
async fn achar_jogo(http: &reqwest::Client, titulo: &str) -> Result<Option<(String, u64)>, String> {
    let limpo: String = titulo.chars().filter(|c| !matches!(c, '™' | '®' | '©')).collect();
    let curto = crate::renodx::sem_edicao(&limpo);
    for nome in [limpo.trim().to_string(), curto.trim().to_string()] {
        if nome.is_empty() {
            continue;
        }
        let dados = graphql(http, "query($n:String!){games(filter:{name:[{value:$n,op:WILDCARD}]},count:20){nodes{id name domainName}}}", serde_json::json!({ "n": nome })).await?;
        if let Some(d) = escolher_jogo(&dados, &nome) {
            return Ok(Some(d));
        }
    }
    Ok(None)
}

fn numero(v: &serde_json::Value) -> u64 {
    v.as_u64().or_else(|| v.as_str().and_then(|t| t.parse().ok())).unwrap_or(0)
}

fn escolher_jogo(dados: &serde_json::Value, titulo: &str) -> Option<(String, u64)> {
    let alvo = so_letras(titulo);
    let jogo = dados["games"]["nodes"].as_array()?.iter().find(|j| j["name"].as_str().is_some_and(|n| so_letras(n) == alvo))?;
    Some((jogo["domainName"].as_str()?.to_string(), numero(&jogo["id"])))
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
    if !busca.trim().is_empty() {
        filtro["name"] = serde_json::json!([{ "value": busca.trim(), "op": "WILDCARD" }]);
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
        match resposta {
            Ok(dados) => {
                let (total, mods) = ler_mods(&dados, jogo_id);
                x.total = total;
                x.aviso.clear();
                if de == 0 {
                    x.mods = mods;
                } else {
                    // A página seguinte: só o que ainda não está (a ordem do site muda no meio).
                    for m in mods {
                        if !x.mods.iter().any(|a| a.id == m.id) {
                            x.mods.push(m);
                        }
                    }
                }
            }
            Err(motivo) => x.aviso = motivo,
        }
    });
}

/// A galeria de um mod, pelo processo que lê a página dele. Devolve os endereços das
/// MINIATURAS (as fotos inteiras passam de vários megabytes, e a tela as mostra pequenas).
fn ler_galeria(dominio: &str, jogo_id: u64, id: u32) -> Vec<String> {
    let Ok(exe) = std::env::current_exe() else { return Vec::new() };
    let _ = std::fs::create_dir_all(raiz().join("mods"));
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
fn miniatura_da_foto(url: &str, id: u32) -> Option<String> {
    let resto = url.strip_prefix("https://staticdelivery.nexusmods.com/mods/")?;
    let (jogo, arquivo) = resto.split_once(&format!("/images/{id}/"))?;
    let limpo = |t: &str| !t.is_empty() && t.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'));
    (limpo(jogo) && limpo(arquivo)).then(|| format!("https://staticdelivery.nexusmods.com/mods/{jogo}/images/thumbnails/{id}/{arquivo}"))
}

/* ------------------------------------------------------------------------ */
/* A conta e os arquivos (API antiga, com a chave)                           */
/* ------------------------------------------------------------------------ */

fn com_chave(pedido: reqwest::RequestBuilder, chave: &str) -> reqwest::RequestBuilder {
    pedido.header("apikey", chave).header("Application-Name", "Tungsten").header("Application-Version", env!("CARGO_PKG_VERSION"))
}

async fn validar(http: &reqwest::Client, chave: &str) -> Result<Conta, String> {
    if chave.len() < 20 || chave.len() > 400 || chave.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return Err("Isso não parece uma chave do Nexus. Ela fica em nexusmods.com, na sua conta, aba API.".into());
    }
    let r = com_chave(http.get(format!("{V1}/users/validate.json")), chave).send().await.map_err(|_| "Sem resposta do Nexus Mods. Confira a internet.".to_string())?;
    if r.status().as_u16() == 401 {
        return Err("O Nexus não aceitou a chave. Copie de novo em nexusmods.com, na sua conta, aba API.".into());
    }
    if !r.status().is_success() {
        return Err(format!("O Nexus Mods respondeu {}", r.status().as_u16()));
    }
    let v: serde_json::Value = r.json().await.map_err(|_| "O Nexus Mods respondeu algo que não entendi".to_string())?;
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

/// Põe o conteúdo de `de` dentro de `para`, por cima do que houver.
fn mover_por_cima(de: &Path, para: &Path) {
    let Ok(entradas) = std::fs::read_dir(de) else { return };
    for e in entradas.flatten() {
        let (origem, destino) = (e.path(), para.join(e.file_name()));
        if origem.is_dir() {
            let _ = std::fs::create_dir_all(&destino);
            mover_por_cima(&origem, &destino);
        } else {
            let _ = std::fs::remove_file(&destino);
            let _ = std::fs::rename(&origem, &destino).or_else(|_| std::fs::copy(&origem, &destino).map(|_| ()));
        }
    }
}

/// O que uma instalação tem em mãos (para não passar dez coisas a cada função).
struct Obra<'a> {
    c: &'a Contexto,
    r: &'a Compartilhado,
    canal: &'a Canal,
    rt: tokio::runtime::Runtime,
    http: reqwest::Client,
    chave: String,
    pasta_do_jogo: PathBuf,
    exe: Option<PathBuf>,
    /// O que vai na frente de cada etapa ("Dependência 1 de 2: X · ").
    prefixo: std::cell::RefCell<String>,
}

fn instalar(c: &Contexto, id: u32, alvo: &Mod, r: &Compartilhado, canal: &Canal) -> Result<String, String> {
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
        o.um(*dependencia, nome, false).map_err(|motivo| {
            format!("A dependência {nome} não instalou: {motivo}{}", if postas.is_empty() { "" } else { " As anteriores ficaram instaladas." })
        })?;
        postas.push(nome.clone());
    }
    o.prefixo.borrow_mut().clear();
    let feito = o.um(id, &alvo.nome, true)?;

    let mut frase = format!("{} instalado em {} ({} {})", feito.nome, feito.onde, feito.arquivos.len(), if feito.arquivos.len() == 1 { "arquivo" } else { "arquivos" });
    if !feito.plugins.is_empty() {
        frase.push_str(" · plugin ligado na ordem de carga");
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
    fn etapa(&self, texto: &str, fracao: f32) {
        let texto = format!("{}{texto}", self.prefixo.borrow());
        publicar(self.r, |x| if let Some(a) = x.andamento.as_mut() { a.etapa = texto; a.fracao = fracao; });
    }

    /// Mostra a pergunta na tela e espera a resposta (as marcas por grupo).
    fn perguntar(&self, mut p: Pergunta) -> Result<Vec<Vec<bool>>, String> {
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
            Ok(None) => Err("Instalação cancelada.".into()),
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
            if ja.contains(&q.id) || fila.len() >= 16 || !vistos.insert(q.id) {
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
                let resposta = com_chave(self.http.get(format!("{V1}/games/{dominio}/mods/{id}/files/{arquivo}/download_link.json{extra}")), &self.chave).send().await.map_err(|_| "Sem resposta do Nexus Mods.".to_string())?;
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
            let mut resposta = self.http.get(endereco).timeout(Duration::from_secs(3600)).send().await.map_err(|_| "O download do mod não começou.".to_string())?;
            if !resposta.status().is_success() {
                return Err(format!("O servidor de arquivos do Nexus respondeu {}", resposta.status().as_u16()));
            }
            let total = resposta.content_length().unwrap_or(0);
            let mut saida = std::fs::File::create(pacote).map_err(|e| format!("Não consegui gravar o mod: {e}"))?;
            let (mut feito, mut ultimo, mut desde) = (0u64, Instant::now(), 0u64);
            while let Some(pedaco) = resposta.chunk().await.map_err(|_| "A conexão caiu no meio do download do mod.".to_string())? {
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
    /// `escolher`: perguntar quais arquivos (o mod que a pessoa pediu); as dependências
    /// vão com o arquivo principal.
    fn um(&self, id: u32, nome: &str, escolher: bool) -> Result<Instalado, String> {
        let dominio = self.c.dominio.as_str();
        self.etapa("Pedindo os arquivos ao Nexus…", -1.0);
        let resposta: serde_json::Value = self.rt.block_on(async {
            let resposta = com_chave(self.http.get(format!("{V1}/games/{dominio}/mods/{id}/files.json")), &self.chave).send().await.map_err(|_| "Sem resposta do Nexus Mods.".to_string())?;
            match resposta.status().as_u16() {
                200 => resposta.json().await.map_err(|_| "O Nexus respondeu algo que não entendi".to_string()),
                401 => Err("O Nexus não aceitou a chave da conta. Aperte X e cole de novo.".to_string()),
                403 => Err("O autor escondeu os arquivos deste mod.".to_string()),
                429 => Err("O Nexus limitou os pedidos desta conta por hoje. Tente mais tarde.".to_string()),
                outro => Err(format!("O Nexus Mods respondeu {outro}")),
            }
        })?;
        let principal = escolher_arquivo(&resposta).ok_or("Este mod não tem arquivo para baixar.")?;
        let todos = candidatos(&resposta);
        let mut escolhidos = vec![principal.clone()];
        if escolher && todos.len() > 1 {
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
        let fim = self.na_pasta(id, nome, &versao, &escolhidos, &trabalho);
        let _ = std::fs::remove_dir_all(&trabalho);
        fim
    }

    fn na_pasta(&self, id: u32, nome: &str, versao: &str, escolhidos: &[(u64, String, String)], trabalho: &Path) -> Result<Instalado, String> {
        let dominio = self.c.dominio.as_str();
        let extraido = trabalho.join("x");
        std::fs::create_dir_all(&extraido).map_err(|e| format!("Não consegui criar a pasta do mod: {e}"))?;
        for (i, (arquivo, nome_do_arquivo, _)) in escolhidos.iter().enumerate() {
            let rotulo = if escolhidos.len() > 1 { format!(" o arquivo {} de {}", i + 1, escolhidos.len()) } else { String::new() };
            let endereco = self.endereco(id, *arquivo)?;
            let nome_seguro: String = nome_do_arquivo.chars().map(|ch| if ch.is_ascii_alphanumeric() || matches!(ch, '.' | '-' | '_') { ch } else { '_' }).collect();
            let pacote = trabalho.join(if nome_seguro.is_empty() { "mod.zip".to_string() } else { nome_seguro });
            self.baixar(&endereco, &pacote, &rotulo)?;
            self.etapa("Descompactando…", -1.0);
            let aqui = trabalho.join(format!("x{i}"));
            let _ = std::fs::create_dir_all(&aqui);
            let fim = crate::hatch::extrair(&pacote, &aqui, &Arc::new(crate::hatch::Progresso::default()));
            if fim != crate::hatch::Fim::Ok {
                return Err(format!("Mod baixado, mas {}", fim.frase()));
            }
            let _ = std::fs::remove_file(&pacote);
            mover_por_cima(&aqui, &extraido);
        }

        self.etapa("Instalando na pasta do jogo…", -1.0);
        let mut relativos = Vec::new();
        listar_arquivos(&extraido, &extraido, &mut relativos);
        const XML: &str = "fomod/moduleconfig.xml";
        let instalador = relativos.iter().find(|a| { let m = a.to_ascii_lowercase(); m.ends_with(XML) && (m.len() == XML.len() || m[..m.len() - XML.len()].ends_with('/')) && m.matches('/').count() <= 3 }).cloned();
        let plano = match instalador {
            // O autor diz o que vai e para onde, conforme o que a pessoa escolher.
            Some(xml) => {
                let raiz = extraido.join(xml[..xml.len() - XML.len()].trim_end_matches('/'));
                let config = crate::fomod::ler(&std::fs::read(extraido.join(&xml)).map_err(|e| format!("Não consegui ler o instalador do mod: {e}"))?)?;
                let pares = self.assistente(&config, nome, &raiz)?;
                if pares.is_empty() {
                    return Err("Com as opções escolhidas, o instalador do mod não põe arquivo nenhum.".into());
                }
                let origem_de: HashMap<String, String> = pares.iter().filter_map(|(de, para)| {
                    Some((para.clone(), de.strip_prefix(&extraido).ok()?.to_string_lossy().replace('\\', "/")))
                }).collect();
                let virtuais: Vec<String> = pares.into_iter().map(|(_, para)| para).collect();
                let mut plano = planejar(&virtuais, &self.pasta_do_jogo, self.exe.as_deref())?;
                plano.arquivos.retain_mut(|(origem, _)| match origem_de.get(origem.as_str()) {
                    Some(real) => { *origem = real.clone(); true }
                    None => false,
                });
                plano
            }
            None => planejar(&relativos, &self.pasta_do_jogo, self.exe.as_deref())?,
        };
        let mut feito = aplicar(&plano, &extraido, dominio, id, if nome.is_empty() { &escolhidos[0].1 } else { nome }, versao)?;
        ligar_plugins(dominio, id, &mut feito);
        Ok(feito)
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

/// O `plugins.txt` do jogo, para os que usam o formato com asterisco (`*Mod.esp` = ligado).
fn plugins_txt(dominio: &str) -> Option<PathBuf> {
    let pastas: &[&str] = match dominio {
        "skyrimspecialedition" => &["Skyrim Special Edition", "Skyrim Special Edition GOG", "Skyrim Special Edition EPIC", "Skyrim Special Edition MS"],
        "skyrimvr" => &["Skyrim VR"],
        "enderalspecialedition" => &["Enderal Special Edition"],
        "fallout4" => &["Fallout4", "Fallout4 MS"],
        "fallout4vr" => &["Fallout4VR"],
        "starfield" => &["Starfield"],
        _ => &[],
    };
    let local = PathBuf::from(std::env::var_os("LOCALAPPDATA")?);
    pastas.iter().map(|p| local.join(p)).find(|p| p.is_dir()).map(|p| p.join("plugins.txt"))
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
    std::fs::write(txt, saida)
}

/// (ligado, nome do plugin) de uma linha, sem os espaços e sem a marca de início do arquivo.
fn plugin_da_linha(linha: &[u8]) -> (bool, &[u8]) {
    let l = linha.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(linha).trim_ascii();
    match l.strip_prefix(b"*") {
        Some(nome) => (true, nome.trim_ascii()),
        None => (false, l),
    }
}

/// Liga os plugins no arquivo; devolve os que ligou (para a remoção desligar só esses).
fn ligar_em(txt: &Path, nomes: &[String]) -> Vec<String> {
    let mut linhas = linhas_do_txt(txt);
    let mut ligados = Vec::new();
    for nome in nomes {
        let e_ele = |l: &Vec<u8>| plugin_da_linha(l).1.eq_ignore_ascii_case(nome.as_bytes());
        if linhas.iter().any(|l| e_ele(l) && plugin_da_linha(l).0) {
            continue;
        }
        let ligada = format!("*{nome}").into_bytes();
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
    let antes = linhas_do_txt(txt);
    let linhas: Vec<Vec<u8>> = antes.iter().filter(|l| {
        let (ligado, nome) = plugin_da_linha(l);
        !(ligado && nomes.iter().any(|m| m.as_bytes().eq_ignore_ascii_case(nome)))
    }).cloned().collect();
    if linhas.len() != antes.len() {
        let _ = gravar_txt(txt, &linhas);
    }
}

/// Mod com `.esp`/`.esm`/`.esl` na pasta `Data`: sem a linha no `plugins.txt` o jogo
/// não o carrega. Fica anotado no registro, para a remoção tirar a linha.
fn ligar_plugins(dominio: &str, id: u32, feito: &mut Instalado) {
    let nomes = plugins_de(feito);
    // Os que a versão anterior deste mod já tinha ligado (ver `aplicar`): continuam na
    // linha em que estavam; os que a versão nova não traz mais saem do arquivo.
    let herdados = std::mem::take(&mut feito.plugins);
    let txt_de_antes = feito.plugins_txt.take();
    let (ficam, saem): (Vec<String>, Vec<String>) = herdados.into_iter().partition(|h| nomes.iter().any(|n| n.eq_ignore_ascii_case(h)));
    if let Some(txt) = txt_de_antes.as_deref().filter(|_| !saem.is_empty()) {
        desligar_em(txt, &saem);
    }
    let txt = plugins_txt(dominio).filter(|_| !nomes.is_empty());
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
        let _ = std::fs::write(registro(dominio, id), serde_json::to_vec_pretty(feito).unwrap_or_default());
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
pub fn planejar(arquivos: &[String], jogo: &Path, exe: Option<&Path>) -> Result<Plano, String> {
    let seguros: Vec<&String> = arquivos.iter()
        .filter(|a| Path::new(a.as_str()).components().all(|c| matches!(c, Component::Normal(_))))
        .filter(|a| !do_instalador(a))
        .collect();
    if seguros.is_empty() {
        return Err("O pacote do mod veio vazio.".into());
    }
    let uteis: Vec<&String> = seguros.iter().copied().filter(|a| !eh_enfeite(a)).collect();
    if uteis.is_empty() {
        return Err("O pacote só tem textos e imagens: não há o que instalar.".into());
    }
    let partes = |a: &str| a.split('/').map(str::to_string).collect::<Vec<_>>();
    // Quantos níveis de embrulho dá para tirar: todos os arquivos úteis sob a mesma pasta.
    let mut embrulho = 0usize;
    while embrulho < 3 {
        let primeiro = partes(uteis[0]);
        if primeiro.len() <= embrulho + 1 || !uteis.iter().all(|a| { let p = partes(a); p.len() > embrulho + 1 && p[embrulho].eq_ignore_ascii_case(&primeiro[embrulho]) }) {
            break;
        }
        embrulho += 1;
    }
    let exe_dir = exe.and_then(Path::parent).filter(|d| d.starts_with(jogo)).map(Path::to_path_buf);
    let data = existe_em(jogo, "Data").map(|n| jogo.join(n)).filter(|d| d.is_dir());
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
    let onde_de = |base: &Path| match base.strip_prefix(jogo).ok().filter(|r| !r.as_os_str().is_empty()) {
        Some(rel) => rel.display().to_string(),
        None => "a pasta do jogo".to_string(),
    };
    // O pacote a partir do nível `nivel`, dentro de `base`: o nome das pastas segue o do
    // disco (o jogo tem `Data`, o pacote traz `data`).
    let espelhar = |base: &Path, nivel: usize| -> Vec<(String, PathBuf)> {
        seguros.iter().filter(|a| partes(a).len() > nivel).map(|a| {
            let mut destino = PathBuf::new();
            let mut atual = base.to_path_buf();
            for parte in &partes(a)[nivel..] {
                let real = existe_em(&atual, parte).unwrap_or_else(|| parte.clone());
                destino.push(&real);
                atual.push(&real);
            }
            ((*a).clone(), destino)
        }).collect()
    };
    // 1. Espelho: o melhor casamento, preferindo tirar menos embrulho e a base mais rasa.
    let mut melhor: Option<(usize, usize, PathBuf)> = None;
    for nivel in 0..=embrulho {
        let nomes: std::collections::BTreeSet<String> = uteis.iter().map(|a| partes(a)[nivel].to_ascii_lowercase()).collect();
        // Só pastas contam: um arquivo solto de mesmo nome não prova o lugar.
        let pastas: Vec<&String> = nomes.iter().filter(|n| uteis.iter().any(|a| { let p = partes(a); p.len() > nivel + 1 && p[nivel].eq_ignore_ascii_case(n) })).collect();
        for base in &bases {
            let casam = pastas.iter().filter(|n| existe_em(base, n).is_some_and(|real| base.join(real).is_dir())).count();
            if casam > 0 && melhor.as_ref().is_none_or(|(c, _, _)| casam > *c) {
                melhor = Some((casam, nivel, base.clone()));
            }
        }
    }
    if let Some((_, nivel, base)) = melhor {
        return Ok(Plano { arquivos: espelhar(&base, nivel), onde: onde_de(&base), base });
    }
    // 2. Pelo tipo dos arquivos.
    let ext = |a: &str| a.rsplit('/').next().unwrap_or("").rsplit('.').next().unwrap_or("").to_ascii_lowercase();
    let todos = |tipos: &[&str]| uteis.iter().all(|a| tipos.contains(&ext(a).as_str()));
    let achatar = |base: PathBuf, onde: String| -> Plano {
        let arquivos = uteis.iter().map(|a| ((*a).clone(), PathBuf::from(a.rsplit('/').next().unwrap_or(a)))).collect();
        Plano { base, arquivos, onde }
    };
    let manter = |base: PathBuf, onde: String| -> Plano {
        let arquivos = uteis.iter().map(|a| ((*a).clone(), partes(a)[embrulho..].iter().collect::<PathBuf>())).collect();
        Plano { base, arquivos, onde }
    };
    if let Some(data) = data {
        // Jogo da Bethesda: um plugin solto, ou uma pasta das que a `Data` costuma ter
        // (mesmo que o jogo ainda não a tenha: `SKSE\Plugins` nasce com o primeiro mod).
        const PASTAS: [&str; 34] = ["meshes", "textures", "scripts", "interface", "sound", "music", "strings", "skse", "f4se", "sfse", "nvse", "obse", "fose", "materials", "seq", "video", "shadersfx", "lodsettings", "grass", "facegen", "dialogueviews", "source", "mcm", "tools", "calientetools", "nemesis_engine", "netscriptframework", "dyndolod", "platform", "vis", "terrain", "geometries", "particles", "menus"];
        for nivel in 0..=embrulho {
            let serve = uteis.iter().any(|a| {
                let p = partes(a);
                if p.len() == nivel + 1 { matches!(ext(a).as_str(), "esp" | "esm" | "esl" | "bsa" | "ba2") } else { p.len() > nivel && PASTAS.contains(&p[nivel].to_ascii_lowercase().as_str()) }
            });
            if serve {
                return Ok(Plano { arquivos: espelhar(&data, nivel), onde: onde_de(&data), base: data });
            }
        }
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
            return Ok(manter(plugins, "BepInEx\\plugins".into()));
        }
        if let Some(d) = exe_dir {
            let onde = onde_de(&d);
            return Ok(manter(d, format!("{onde} (junto do executável)")));
        }
    }
    // 3. Sem pista: na pasta do jogo, como veio.
    Ok(Plano {
        arquivos: espelhar(jogo, 0),
        onde: "a pasta do jogo, como veio no pacote (não deu para saber a pasta certa: confira a página do mod)".into(),
        base: jogo.to_path_buf(),
    })
}

/// Põe os arquivos no lugar, guardando o que for sobrescrito, e grava o registro.
fn aplicar(plano: &Plano, extraido: &Path, dominio: &str, id: u32, nome: &str, versao: &str) -> Result<Instalado, String> {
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
    let mut feito = Instalado { id, nome: nome.to_string(), versao: versao.to_string(), onde: plano.onde.clone(), base: plano.base.clone(),
        plugins: herdados, plugins_txt: txt_herdado, quando: agora(), ..Default::default() };
    // Os destinos já postos NESTA instalação: o segundo arquivo para o mesmo lugar só troca o primeiro.
    let mut postos: std::collections::HashSet<String> = Default::default();
    let gravar = |feito: &Instalado| {
        let _ = std::fs::create_dir_all(pasta_dos_mods(dominio));
        std::fs::write(registro(dominio, id), serde_json::to_vec_pretty(feito).unwrap_or_default()).map_err(|e| format!("Não consegui gravar o registro do mod: {e}"))
    };
    let mut vezes: HashMap<&str, usize> = HashMap::new();
    for (origem, _) in &plano.arquivos {
        *vezes.entry(origem.as_str()).or_default() += 1;
    }
    for (origem, destino) in &plano.arquivos {
        let de = extraido.join(origem);
        // A mesma origem para dois destinos (o instalador com opções faz isso): copia.
        let copiar = vezes.get(origem.as_str()).copied().unwrap_or(1) > 1;
        let para = plano.base.join(destino);
        // As pastas que não existiam: anotadas da mais funda para a mais rasa.
        let mut novas = Vec::new();
        let mut pai = para.parent();
        while let Some(p) = pai.filter(|p| !p.exists() && p.starts_with(&plano.base)) {
            novas.push(p.strip_prefix(&plano.base).unwrap_or(p).to_path_buf());
            pai = p.parent();
        }
        /* DOIS ARQUIVOS DO PACOTE PARA O MESMO LUGAR (`Data/x` e `data/x`, ou duas opções
         * do instalador): o primeiro era guardado como se fosse do jogo, e a remoção o
         * "devolvia" para a pasta do jogo, onde ficava para sempre. */
        let repetido = !postos.insert(para.to_string_lossy().to_lowercase());
        let existia = para.is_file();
        let passo = (|| -> std::io::Result<()> {
            if let Some(p) = para.parent() {
                std::fs::create_dir_all(p)?;
            }
            if repetido {
                let _ = std::fs::remove_file(&para);
            } else if para.is_file() {
                let salvo = guarda.join(destino);
                if let Some(p) = salvo.parent() {
                    std::fs::create_dir_all(p)?;
                }
                std::fs::rename(&para, &salvo).or_else(|_| std::fs::copy(&para, &salvo).map(|_| ()))?;
                feito.guardados.push(destino.clone());
            }
            if copiar { std::fs::copy(&de, &para).map(|_| ()) } else { std::fs::rename(&de, &para).or_else(|_| std::fs::copy(&de, &para).map(|_| ())) }
        })();
        feito.pastas.extend(novas);
        if let Err(e) = passo {
            /* O ARQUIVO PELA METADE TAMBÉM É DESFEITO. A cópia que falha no meio (disco
             * cheio) deixa um pedaço no lugar: fora do registro, ele ficava na pasta do
             * jogo e ainda impedia a volta do original guardado, que era apagado em seguida. */
            let guardou = feito.guardados.last() == Some(destino);
            if !repetido && para.is_file() && (!existia || guardou) {
                feito.arquivos.push(destino.clone());
            }
            // O que já foi posto fica registrado, para o desfazer funcionar.
            let _ = gravar(&feito);
            let _ = remover(dominio, id);
            return Err(format!("Não consegui gravar {} na pasta do jogo: {e}. Desfiz o que tinha posto.", destino.display()));
        }
        if !repetido {
            feito.arquivos.push(destino.clone());
        }
    }
    gravar(&feito)?;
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

/// `atualizando`: a versão nova do mesmo mod vem em seguida, e os plugins dele ficam no
/// `plugins.txt` onde estão.
fn remover_de(dominio: &str, id: u32, atualizando: bool) -> Result<String, String> {
    let caminho = registro(dominio, id);
    let feito: Instalado = std::fs::read(&caminho).ok().and_then(|b| serde_json::from_slice(&b).ok()).ok_or("Não achei o registro deste mod: não sei que arquivos ele pôs.")?;
    let guarda = pasta_dos_mods(dominio).join(format!("{id}-guardados"));
    let dentro = |rel: &Path| rel.components().all(|c| matches!(c, Component::Normal(_)));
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
    let mut cedidos: std::collections::HashSet<PathBuf> = Default::default();
    let mut falhas = 0usize;
    for rel in feito.arquivos.iter().filter(|r| dentro(r)) {
        let alvo = feito.base.join(rel);
        let lugar = mesmo_lugar(&alvo);
        // O primeiro que veio depois e guardou este arquivo: a cópia guardada por ele é a deste mod.
        let herdeiro = depois.iter_mut().find_map(|(_, o)| {
            let i = o.guardados.iter().position(|g| dentro(g) && mesmo_lugar(&o.base.join(g)) == lugar)?;
            Some((o, i))
        });
        if let Some((outro, i)) = herdeiro {
            let dele = pasta_dos_mods(dominio).join(format!("{}-guardados", outro.id)).join(&outro.guardados[i]);
            let meu = guarda.join(rel);
            if feito.guardados.contains(rel) && meu.is_file() {
                let _ = std::fs::remove_file(&dele);
                if std::fs::rename(&meu, &dele).or_else(|_| std::fs::copy(&meu, &dele).map(|_| ())).is_err() {
                    falhas += 1;
                    continue;
                }
            } else {
                let _ = std::fs::remove_file(&dele);
                outro.guardados.remove(i);
                outro.quando = instalado_em(dominio, outro);
                let _ = std::fs::write(registro(dominio, outro.id), serde_json::to_vec_pretty(outro).unwrap_or_default());
            }
            cedidos.insert(rel.clone());
            continue;
        }
        if alvo.is_file() && std::fs::remove_file(&alvo).is_err() {
            falhas += 1;
        }
    }
    for rel in feito.guardados.iter().filter(|r| dentro(r) && !cedidos.contains(*r)) {
        let (salvo, alvo) = (guarda.join(rel), feito.base.join(rel));
        if salvo.is_file() && !alvo.exists() && std::fs::rename(&salvo, &alvo).or_else(|_| std::fs::copy(&salvo, &alvo).map(|_| ())).is_err() {
            falhas += 1;
        }
    }
    // As pastas criadas, das mais fundas para as rasas; só saem vazias.
    let mut pastas: Vec<&PathBuf> = feito.pastas.iter().filter(|r| dentro(r)).collect();
    pastas.sort_by_key(|p| std::cmp::Reverse(p.components().count()));
    pastas.dedup();
    for rel in pastas {
        let _ = std::fs::remove_dir(feito.base.join(rel));
    }
    if falhas > 0 {
        return Err(format!("{falhas} arquivos de {} não puderam ser tirados (o jogo está aberto?). Tente de novo.", feito.nome));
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
        assert_eq!(escolher_jogo(&jogos, "Lies of P"), Some(("liesofp".to_string(), 5441)));
        assert_eq!(escolher_jogo(&jogos, "Lies"), None, "parecido nao e o mesmo jogo");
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
        let feito = aplicar(&plano, &extraido, &dominio, 7, "Mod de teste", "1.0").unwrap();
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
                aplicar(&plano, &x, &dominio, id, &format!("Mod {id}"), "1.0").unwrap();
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
            aplicar(&planejar(&v(&["bin/mod.asi"]), &jogo, None).unwrap(), &x, &dominio, id, &format!("Mod {id}"), "1.0").unwrap();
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
        let plano = Plano { base: jogo.clone(), onde: "a pasta do jogo".into(), arquivos: vec![("a.dll".into(), PathBuf::from("bin/mod.dll")), ("b.dll".into(), PathBuf::from("bin/MOD.dll"))] };
        let feito = aplicar(&plano, &x, &dominio, 9, "Mod", "1.0").unwrap();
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
}
