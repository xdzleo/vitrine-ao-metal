//! O Matrix no celular: o que só ele sabe responder (a biblioteca, a fila, o jogo aberto).
//!
//! QUEM ATENDE O CELULAR É O SERVIÇO (`bin/matrix_celular.rs`), que fica no ar com o Matrix
//! fechado. O Matrix aberto responde a ele por uma porta de dentro do PC, que muda a cada
//! abertura e fica anotada em `celular-porta.txt`. Se o serviço não puder abrir, o Matrix
//! atende o celular sozinho, na mesma porta 8370 e com a mesma página.
//!
//! O QUE O CELULAR VÊ É O QUE A TELA TEM: nada aqui guarda cópia. Cada pedido vira um `Pedido`
//! com um canal de resposta, a tela acorda (`wake::notify`), responde no próprio laço com a
//! biblioteca e a fila de verdade, e a resposta volta. Baixar pelo celular entra no mesmo
//! caminho do botão Baixar da ficha; pausar e cancelar, no mesmo da tela de Downloads; os
//! botões do controle do celular, na mesma fila do controle de verdade.

use crate::celular_base::{self, raiz_vitrine, Casa, Matrix, Requisicao, Resposta, CONQUISTAS, PORTA, PORTA_DO_MATRIX};
use std::net::{Ipv4Addr, TcpListener};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc, Mutex};
use std::time::Duration;

/// O que o celular pede à tela. A resposta volta, já em JSON, pelo canal.
pub enum Pedido {
    /// A biblioteca: aba ("todos", "recentes", "instalados", "xbox", "steam", "catalogo"),
    /// busca e a partir de qual (para rolar sem fim).
    Lista { aba: String, busca: String, desde: usize, n: usize },
    /// Um jogo, com as opções de download quando é do catálogo.
    Jogo { i: usize },
    Downloads,
    /// Baixar o jogo `i` (o título confere que é o mesmo); `uri` é a opção escolhida no catálogo.
    Baixar { i: usize, titulo: String, uri: Option<String> },
    /// A ação da linha de download: a principal (pausar, retomar, tentar de novo) ou cancelar.
    Download { id: u64, cancelar: bool },
    /// Abrir o jogo `i` no PC, se estiver instalado.
    Jogar { i: usize, titulo: String },
    /// O que está aberto agora, se está gravando, a fila e os guardados no SSD.
    Agora,
    /// Captura de tela (`gravar = false`) ou começar/parar a gravação do jogo aberto.
    Capturar { gravar: bool },
    FecharJogo,
    Janela(Janela),
    /// A tela do console passa a ser esta.
    Tela { id: String },
    /// Um botão do controle do celular.
    Botao(crate::input::Kind),
}

/// O que o celular faz com a janela do Matrix.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Janela { Mostrar, Esconder, Reiniciar, Fechar }

type Envio = mpsc::Sender<(Pedido, mpsc::Sender<serde_json::Value>)>;

pub struct Servidor {
    pedidos: mpsc::Receiver<(Pedido, mpsc::Sender<serde_json::Value>)>,
    /// O endereço sem a chave (`http://192.168.1.20:8370`), para mostrar na tela.
    pub endereco_curto: String,
    /// O código de 6 dígitos que o celular pede na primeira vez.
    pub codigo: String,
    /// Fechando ou desligado pelas Configurações: os laços saem e as portas fecham.
    parar: Arc<AtomicBool>,
    /// As portas abertas por este processo.
    portas: Arc<Mutex<Vec<u16>>>,
}

impl Drop for Servidor {
    fn drop(&mut self) {
        self.parar.store(true, Ordering::SeqCst);
        for porta in std::mem::take(&mut *self.portas.lock().unwrap_or_else(|e| e.into_inner())) { celular_base::acordar(porta); }
    }
}

impl Servidor {
    /// Liga o celular: a porta de dentro, para o serviço, e o próprio serviço (em segundo
    /// plano: registrar e abrir levam um instante, e a tela não espera). `com_servico` falso, nos
    /// testes, fica só na porta de dentro.
    pub fn start(com_servico: bool) -> Option<Self> {
        let (servidor, envia) = Self::novo(PORTA);
        let chave = celular_base::chave();
        let dentro = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).map_err(|e| eprintln!("celular: porta de dentro: {e}")).ok()?;
        let porta = dentro.local_addr().ok()?.port();
        servidor.abrir(dentro, Casa { chave: chave.clone(), matrix: pela_tela(envia.clone()), publica: false });
        let _ = std::fs::write(raiz_vitrine().join(PORTA_DO_MATRIX), porta.to_string());
        celular_base::anotar_endereco(&chave);
        if !com_servico { return Some(servidor); }
        let (parar, portas) = (servidor.parar.clone(), servidor.portas.clone());
        let _ = std::thread::Builder::new().name("matrix-celular-servico".into()).spawn(move || {
            celular_base::liberar_no_firewall();
            match crate::celular_servico::garantir(&parar) {
                Ok(()) => {}
                Err(e) if !parar.load(Ordering::SeqCst) => {
                    eprintln!("celular: sem o serviço ({e}); o Matrix atende sozinho");
                    let _ = crate::celular_pc::SHELL.set(crate::update_store::helper());
                    match TcpListener::bind((Ipv4Addr::UNSPECIFIED, PORTA)) {
                        Ok(o) => abrir(&portas, &parar, o, Casa { chave, matrix: pela_tela(envia), publica: true }),
                        Err(e) => eprintln!("celular: porta {PORTA}: {e}"),
                    }
                }
                Err(_) => {}
            }
        });
        Some(servidor)
    }

    /// Atende o celular direto daqui, noutra porta: os testes.
    #[cfg(test)]
    fn start_na(porta: u16) -> Option<Self> {
        let (servidor, envia) = Self::novo(porta);
        let ouvinte = TcpListener::bind((Ipv4Addr::LOCALHOST, porta)).ok()?;
        servidor.abrir(ouvinte, Casa { chave: celular_base::chave(), matrix: pela_tela(envia), publica: true });
        Some(servidor)
    }

    fn novo(porta: u16) -> (Self, Envio) {
        let (envia, pedidos) = mpsc::channel();
        let codigo = celular_base::codigo(&celular_base::chave());
        (Self { pedidos, endereco_curto: celular_base::endereco(porta), codigo, parar: Default::default(), portas: Default::default() }, envia)
    }

    fn abrir(&self, ouvinte: TcpListener, casa: Casa) { abrir(&self.portas, &self.parar, ouvinte, casa); }

    /// O próximo pedido do celular, se houver. A tela chama a cada volta do laço.
    pub fn proximo(&self) -> Option<(Pedido, mpsc::Sender<serde_json::Value>)> {
        self.pedidos.try_recv().ok()
    }
}

fn abrir(portas: &Mutex<Vec<u16>>, parar: &Arc<AtomicBool>, ouvinte: TcpListener, casa: Casa) {
    // Desligado enquanto o serviço era procurado: com a lista na mão, o `Drop` não passa no meio.
    let mut portas = portas.lock().unwrap_or_else(|e| e.into_inner());
    if parar.load(Ordering::SeqCst) { return; }
    portas.extend(ouvinte.local_addr().map(|a| a.port()));
    let parar = parar.clone();
    let _ = std::thread::Builder::new().name("matrix-celular".into()).spawn(move || celular_base::servir(ouvinte, parar, Arc::new(casa)));
}

/// Quem responde é o laço da tela, com a biblioteca de verdade.
fn pela_tela(envia: Envio) -> Matrix {
    Box::new(move |req| {
        if let Some(numero) = req.caminho.strip_prefix("/capa-da-loja/") { return capa_da_loja(numero); }
        // O que o serviço não conseguiu encerrar por não ser administrador.
        if req.e("POST", "/api/encerrar") { return crate::celular_pc::encerrar_aqui(&req.json()).0; }
        let pedido = match pedido_de(req) { Ok(p) => p, Err(r) => return r };
        let (resposta, recebe) = mpsc::channel();
        if envia.send((pedido, resposta)).is_err() { return Resposta::erro("503 Service Unavailable", "O Matrix está fechando"); }
        crate::wake::notify();
        match recebe.recv_timeout(Duration::from_secs(8)) {
            Ok(v) => Resposta::json(v),
            Err(_) => Resposta::erro("503 Service Unavailable", "O Matrix não respondeu. Tente de novo"),
        }
    })
}

fn pedido_de(req: &Requisicao) -> Result<Pedido, Resposta> {
    let corpo = req.json();
    let texto = |nome: &str| corpo[nome].as_str().unwrap_or_default().to_string();
    let indice = || corpo["i"].as_u64().map_or(usize::MAX, |v| v as usize);
    Ok(match (req.metodo.as_str(), req.caminho.as_str()) {
        ("GET", "/api/agora") => Pedido::Agora,
        ("GET", "/api/lista") => Pedido::Lista {
            aba: req.param("aba"), busca: req.param("q"), desde: req.param("desde").parse().unwrap_or(0),
            n: req.param("n").parse().unwrap_or(60).clamp(1, 400),
        },
        ("GET", "/api/jogo") => Pedido::Jogo { i: req.param("i").parse().unwrap_or(usize::MAX) },
        ("GET", "/api/downloads") => Pedido::Downloads,
        ("POST", "/api/baixar") => Pedido::Baixar { i: indice(), titulo: texto("titulo"), uri: Some(texto("uri")).filter(|u| !u.is_empty()) },
        ("POST", "/api/jogar") => Pedido::Jogar { i: indice(), titulo: texto("titulo") },
        ("POST", "/api/fechar-jogo") => Pedido::FecharJogo,
        ("POST", "/api/capturar") => Pedido::Capturar { gravar: corpo["gravar"].as_bool().unwrap_or(false) },
        ("POST", "/api/tela-do-matrix") => Pedido::Tela { id: texto("id") },
        ("POST", "/api/download") => {
            // O id vai como texto: 64 bits não cabem num número do JavaScript.
            let id = corpo["id"].as_str().and_then(|s| s.parse().ok()).ok_or_else(|| Resposta::erro("400 Bad Request", "download sem id"))?;
            Pedido::Download { id, cancelar: corpo["acao"].as_str() == Some("cancelar") }
        }
        ("POST", "/api/matrix") => Pedido::Janela(match corpo["acao"].as_str() {
            Some("mostrar") => Janela::Mostrar,
            Some("esconder") => Janela::Esconder,
            Some("reiniciar") => Janela::Reiniciar,
            Some("fechar") => Janela::Fechar,
            _ => return Err(Resposta::erro("400 Bad Request", "Não entendi o pedido")),
        }),
        ("POST", "/api/botao") => Pedido::Botao(botao(corpo["botao"].as_str().unwrap_or_default()).ok_or_else(|| Resposta::erro("400 Bad Request", "Esse botão não existe"))?),
        _ => return Err(Resposta::nao_achei()),
    })
}

/// Os botões do controle do celular, pelo que fazem no Matrix.
fn botao(nome: &str) -> Option<crate::input::Kind> {
    use crate::input::{Direction, Kind};
    Some(match nome {
        "cima" => Kind::Move(Direction::Up),
        "baixo" => Kind::Move(Direction::Down),
        "esquerda" => Kind::Move(Direction::Left),
        "direita" => Kind::Move(Direction::Right),
        "a" => Kind::Accept,
        "b" => Kind::Back,
        "x" => Kind::Alternate,
        "y" => Kind::Search,
        "lb" => Kind::TabPrev,
        "rb" => Kind::TabNext,
        "lt" => Kind::FilterPrev,
        "rt" => Kind::FilterNext,
        "menu" => Kind::Menu,
        "guia" => Kind::Guide,
        "guia_segurado" => Kind::GuideHold,
        _ => return None,
    })
}

/// O endereço da capa que o celular busca sozinho na internet: a chave da capa quando é
/// um endereço, ou a arte da Steam pelo número do jogo.
pub fn capa(lib: &crate::library::Library, i: usize) -> String {
    let chave = lib.cover_key(i);
    if chave.starts_with("https://") || chave.starts_with("http://") { return chave.to_string(); }
    if let Some(resto) = chave.strip_prefix("//") { return format!("https://{resto}"); }
    if lib.source[i] == crate::library::Source::Steam && lib.title_id[i] > 0 {
        return format!("https://shared.cloudflare.steamstatic.com/store_item_assets/steam/apps/{}/library_600x900.jpg", lib.title_id[i]);
    }
    String::new()
}

/// Dá para pedir o download deste jogo daqui (catálogo, ou jogo da conta Xbox/Steam ainda
/// não instalado e sem download andando)?
pub fn pode_baixar(lib: &crate::library::Library, i: usize) -> bool {
    use crate::library::Source;
    let alvo = lib.target(i);
    let parado = lib.baixando[i] > 100 && !lib.instalado(i);
    match lib.source[i] {
        Source::Catalogue => true,
        Source::Xbox => parado && alvo.starts_with(crate::xbox_loja::PREFIXO),
        Source::Steam => parado && alvo.starts_with(crate::steam_loja::PREFIXO),
        _ => false,
    }
}

/// O número da Steam de um endereço fixo da arte em pé (`…/steam/apps/{n}/library_600x900.jpg`),
/// ou 0. Com ele a página sabe a quem pedir a arte quando o endereço fixo falha (ver
/// `capa_da_loja`).
fn numero_da_capa_fixa(url: &str) -> u32 {
    url.strip_suffix("/library_600x900.jpg").and_then(|r| r.rsplit_once("/steam/apps/")).and_then(|(_, n)| n.parse().ok()).unwrap_or(0)
}

/// A aba da página em que o jogo entra.
fn origem_do_jogo(lib: &crate::library::Library, i: usize) -> &'static str {
    use crate::library::Source;
    match lib.source[i] { Source::Xbox => "xbox", Source::Steam => "steam", Source::Catalogue => "catalogo", _ => "" }
}

/// Um jogo da biblioteca como o celular o desenha.
pub fn jogo_json(lib: &crate::library::Library, i: usize) -> serde_json::Value {
    let estado = if lib.instalado(i) { "instalado" } else if lib.baixando[i] <= 100 { "baixando" } else { "" };
    let capa = capa(lib, i);
    serde_json::json!({
        "i": i, "titulo": lib.title(i), "fonte": lib.source[i].label(), "estado": estado, "origem": origem_do_jogo(lib, i),
        // Parado no SSD pelo quick resume: abre de onde parou.
        "guardado": crate::retomar::guardado(lib.target(i)),
        "pct": if lib.baixando[i] <= 100 { lib.baixando[i] } else { 0 },
        "loja": numero_da_capa_fixa(&capa), "capa": capa, "pode_baixar": pode_baixar(lib, i),
    })
}

/// A arte em pé que a loja dá para o jogo, para a página que não achou a do endereço fixo.
///
/// O JOGO NOVO SÓ TEM A ARTE NO CAMINHO COM HASH (ver `steam::artes_da_loja`): o Tungsten
/// acha a do Phantom Blade Zero pela loja e a guarda no cache dele, mas o celular busca a
/// capa sozinho, no endereço fixo, e ficava com as iniciais. Aqui a loja é perguntada uma
/// vez por jogo enquanto o Tungsten está aberto, e a página vai para onde ela disse.
fn capa_da_loja(numero: &str) -> Resposta {
    static ACHADAS: std::sync::Mutex<Option<std::collections::HashMap<u32, Option<String>>>> = std::sync::Mutex::new(None);
    let Some(appid) = numero.parse::<u32>().ok().filter(|n| *n > 0) else { return Resposta::nao_achei() };
    let guardada = ACHADAS.lock().ok().and_then(|a| a.as_ref()?.get(&appid).cloned());
    let achada = match guardada {
        Some(achada) => achada,
        None => {
            let perguntar = || -> Result<Option<String>, ()> {
                let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().map_err(|_| ())?;
                let cliente = reqwest::Client::builder()
                    .timeout(Duration::from_secs(8))
                    .user_agent(concat!("Vitrine/", env!("CARGO_PKG_VERSION")))
                    .build()
                    .map_err(|_| ())?;
                let achadas = rt.block_on(crate::steam::arte_na_loja(&cliente, appid, &crate::steam::CHAVES_DA_CAPA))?;
                // O endereço vai num cabeçalho: nada de quebra de linha vinda de fora.
                Ok(achadas.into_iter().flatten().find(|u| !u.chars().any(char::is_control)))
            };
            match perguntar() {
                Ok(achada) => {
                    if let Ok(mut a) = ACHADAS.lock() {
                        a.get_or_insert_with(Default::default).insert(appid, achada.clone());
                    }
                    achada
                }
                // A loja não respondeu: nada guardado, o próximo pedido pergunta de novo.
                Err(()) => None,
            }
        }
    };
    match achada {
        Some(url) => Resposta::ir_para(&url),
        None => Resposta::nao_achei(),
    }
}

/// Uma linha da tela de Downloads como o celular a desenha. O id vai como texto: 64 bits
/// não cabem num número do JavaScript.
pub fn download_json(l: &crate::layout::DownloadRow) -> serde_json::Value {
    serde_json::json!({
        "id": l.id.to_string(), "titulo": l.titulo, "rotulo": l.rotulo, "tamanho": l.tamanho,
        "percentual": l.percentual, "velocidade": l.velocidade, "falta": l.falta, "motivo": l.motivo,
        "caminho": l.caminho, "fracao": l.fracao.clamp(0.0, 1.0), "cor": l.cor,
    })
}

/* AS CONQUISTAS RECENTES: o Tungsten só as mostrava na notificação, e nada guardava a
 * lista. As últimas 50 ficam em `conquistas-recentes.json`, a mais nova primeiro, com o
 * jogo e a hora; o celular lê o arquivo direto, sem passar pela tela. */
/// O histórico do perfil (aba "Recentes") vai até 500; o celular continua recebendo as 50 últimas.
const MAX_CONQUISTAS: usize = 500;
static GRAVANDO_CONQUISTAS: std::sync::Mutex<()> = std::sync::Mutex::new(());
/// Sobe a cada conquista gravada: a aba "Recentes" do perfil relê o arquivo só quando muda.
static VERSAO_CONQUISTAS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);

/// Uma conquista do histórico, como `lembrar_conquista` grava.
#[derive(Clone, Debug, Default, PartialEq, serde::Deserialize)]
#[serde(default)]
pub struct Recente {
    pub chave: String,
    pub titulo: String,
    pub descricao: String,
    pub icone: String,
    pub gamerscore: i64,
    pub jogo: String,
    /// Milissegundos desde 1970 (UTC).
    pub quando: u64,
    pub origem: String,
}

pub fn versao_conquistas() -> u64 {
    VERSAO_CONQUISTAS.load(std::sync::atomic::Ordering::Relaxed)
}

/// O histórico inteiro, a mais nova primeiro. Uma entrada estragada não derruba as outras.
pub fn conquistas_recentes() -> Vec<Recente> {
    let _trava = GRAVANDO_CONQUISTAS.lock().unwrap_or_else(|e| e.into_inner());
    ler_recentes(&std::fs::read(raiz_vitrine().join(CONQUISTAS)).unwrap_or_default())
}

fn ler_recentes(bytes: &[u8]) -> Vec<Recente> {
    let lista: Vec<serde_json::Value> = serde_json::from_slice(bytes).unwrap_or_default();
    let mut out: Vec<Recente> = lista.into_iter().filter_map(|v| serde_json::from_value(v).ok()).filter(|r: &Recente| !r.titulo.is_empty()).collect();
    // Gravadas sempre no topo, mas a ordem é a do desbloqueio: o relógio manda.
    out.sort_by(|a, b| b.quando.cmp(&a.quando));
    out
}

/// Guarda uma conquista que acabou de sair na tela. As de teste e de prévia não entram.
pub fn lembrar_conquista(e: &crate::achievement_watch::Earned, jogo: &str) {
    if e.key.starts_with("teste-") || e.key == "preview-only" || e.title.trim().is_empty() { return; }
    let _trava = GRAVANDO_CONQUISTAS.lock().unwrap_or_else(|e| e.into_inner());
    let arquivo = raiz_vitrine().join(CONQUISTAS);
    let mut lista: Vec<serde_json::Value> = std::fs::read(&arquivo).ok()
        .and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
    let quando = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_millis() as u64;
    por_nas_recentes(&mut lista, e, jogo, quando);
    let temp = arquivo.with_extension("json.tmp");
    if std::fs::write(&temp, serde_json::to_vec(&lista).unwrap_or_default()).is_ok() {
        let _ = std::fs::rename(&temp, &arquivo);
    }
    VERSAO_CONQUISTAS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
}

/// Uma entrada por chave, a mais nova no topo.
///
/// A CONFIRMAÇÃO DO XBOX É DA MESMA CONQUISTA, e não uma nova: ela pode chegar dias depois
/// (a fila de quem estava sem rede), com outro jogo aberto ou nenhum. A entrada guarda o jogo
/// e a hora em que foi ganha, no lugar dela; antes ia para o topo, com o jogo errado.
fn por_nas_recentes(lista: &mut Vec<serde_json::Value>, e: &crate::achievement_watch::Earned, jogo: &str, agora: u64) {
    let mut nova = serde_json::json!({
        "chave": e.key, "titulo": e.title, "descricao": e.description, "icone": e.icon_url,
        "gamerscore": e.gamerscore, "jogo": jogo, "quando": agora, "origem": origem(e),
    });
    let antes = lista.iter().position(|c| c["chave"].as_str() == Some(e.key.as_str()));
    match antes {
        Some(i) if e.xbox_confirmed => {
            for campo in ["jogo", "quando"] {
                let v = &lista[i][campo];
                if v.as_str().is_some_and(|s| !s.is_empty()) || v.as_u64().is_some() { nova[campo] = v.clone(); }
            }
            lista[i] = nova;
        }
        _ => {
            if let Some(i) = antes { lista.remove(i); }
            lista.insert(0, nova);
        }
    }
    lista.truncate(MAX_CONQUISTAS);
}

/// De onde veio a conquista, pela chave de cada vigia. Procurava "retro" no começo, e a do
/// RetroAchievements começa com "ra:": ela, os troféus do PS3, as do Xenia e as do Switch
/// apareciam no celular como "Steam".
fn origem(e: &crate::achievement_watch::Earned) -> &'static str {
    match e.key.split(':').next().unwrap_or("") {
        "xbox" => "Xbox",
        "ra" => "RetroAchievements",
        "ps3" => "PlayStation 3",
        "x360" => "Xbox 360",
        "switch" => "Switch",
        "emu" => "Emulador",
        _ if e.xbox_title.is_some() => "Xbox",
        _ => "Steam",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recentes_em_ordem_de_desbloqueio_e_sem_entrada_estragada() {
        let json = br#"[
            {"chave":"a","titulo":"Primeira","jogo":"X","quando":100,"gamerscore":10,"origem":"Steam"},
            {"chave":"b","titulo":"Segunda","jogo":"Y","quando":300},
            {"chave":"c","titulo":"","quando":200},
            {"chave":"d","titulo":"Estragada","quando":"ontem"},
            {"chave":"e","titulo":"Terceira","quando":200,"icone":"http://i"}
        ]"#;
        let r = ler_recentes(json);
        assert_eq!(r.iter().map(|r| r.chave.as_str()).collect::<Vec<_>>(), ["b", "e", "a"]);
        assert_eq!((r[2].gamerscore, r[2].origem.as_str(), r[2].jogo.as_str()), (10, "Steam", "X"));
        assert!(ler_recentes(b"").is_empty());
        assert!(ler_recentes(b"{}").is_empty());
    }

    #[test]
    fn a_confirmacao_do_xbox_nao_muda_o_jogo_nem_a_hora() {
        let e = |key: &str, confirmada: bool, gs: u32| crate::achievement_watch::Earned { key: key.into(), title: "T".into(), description: String::new(),
            icon_url: String::new(), xbox_title: Some(1), xbox_account: String::new(), xbox_confirmed: confirmada, gamerscore: gs };
        let mut l = Vec::new();
        por_nas_recentes(&mut l, &e("repack:1:A", false, 0), "Jogo A", 100);
        por_nas_recentes(&mut l, &e("repack:2:B", false, 0), "Jogo B", 200);
        por_nas_recentes(&mut l, &e("repack:1:A", true, 25), "Jogo B", 900);
        let ver = |l: &[serde_json::Value]| l.iter().map(|c| format!("{} {} {}", c["jogo"].as_str().unwrap(), c["quando"], c["gamerscore"])).collect::<Vec<_>>();
        assert_eq!(ver(&l), ["Jogo B 200 0", "Jogo A 100 25"]);
        // Sem confirmação é uma nova (a do RetroAchievements ganha outra vez): vai para o topo.
        por_nas_recentes(&mut l, &e("repack:1:A", false, 0), "Jogo A", 950);
        assert_eq!(ver(&l), ["Jogo A 950 0", "Jogo B 200 0"]);
    }

    #[test]
    fn a_origem_vem_da_chave_de_cada_vigia() {
        let e = |key: &str, xbox: Option<u64>| crate::achievement_watch::Earned { key: key.into(), title: "T".into(), description: String::new(),
            icon_url: String::new(), xbox_title: xbox, xbox_account: String::new(), xbox_confirmed: false, gamerscore: 0 };
        let tabela = [("ra:123", None, "RetroAchievements"), ("ps3:NPWR1:2", None, "PlayStation 3"), ("x360:4D5307E6:1", None, "Xbox 360"),
            ("switch:Zelda:3", None, "Switch"), ("emu:C:\\x:1", None, "Emulador"), ("xbox:42:7", None, "Xbox"),
            ("steam:620:ACH", None, "Steam"), ("repack:620:ACH", Some(42), "Xbox"), ("repack:620:ACH", None, "Steam")];
        for (chave, xbox, esperada) in tabela {
            assert_eq!(origem(&e(chave, xbox)), esperada, "{chave}");
        }
    }

    #[test]
    fn a_capa_fixa_da_steam_diz_o_numero() {
        assert_eq!(numero_da_capa_fixa("https://cdn.cloudflare.steamstatic.com/steam/apps/4115450/library_600x900.jpg"), 4115450);
        assert_eq!(numero_da_capa_fixa("https://shared.cloudflare.steamstatic.com/store_item_assets/steam/apps/570/library_600x900.jpg"), 570);
        // A do caminho com hash já é a da loja; as de fora da Steam não têm número.
        assert_eq!(numero_da_capa_fixa("https://shared.cloudflare.steamstatic.com/store_item_assets/steam/apps/4115450/471e7785/library_capsule.jpg"), 0);
        assert_eq!(numero_da_capa_fixa("https://images.launchbox-app.com/x/library_600x900.jpg"), 0);
        assert_eq!(numero_da_capa_fixa(""), 0);
    }

    /// Um GET ao servidor de teste com a chave no cookie, como a página faz; a resposta crua.
    fn pedir(porta: u16, chave: &str, caminho: &str) -> String {
        let mut c = std::net::TcpStream::connect(("127.0.0.1", porta)).unwrap();
        std::io::Write::write_all(&mut c, format!("GET {caminho} HTTP/1.1\r\nHost: x\r\nCookie: t={chave}\r\n\r\n").as_bytes()).unwrap();
        let mut r = String::new();
        let _ = std::io::Read::read_to_string(&mut c, &mut r);
        r
    }

    #[test]
    fn a_capa_da_loja_so_aceita_numero_e_quem_tem_a_chave() {
        const P: u16 = 18371;
        let s = Servidor::start_na(P).expect("porta de teste livre");
        let (chave, _aberto) = (celular_base::chave(), &s);
        for ruim in ["/capa-da-loja/", "/capa-da-loja/0", "/capa-da-loja/abc", "/capa-da-loja/..%2Fcelular.txt", "/capa-da-loja/99999999999"] {
            let r = pedir(P, &chave, ruim);
            assert!(r.starts_with("HTTP/1.1 404"), "{ruim}: {r}");
        }
        assert!(pedir(P, "errada", "/capa-da-loja/4115450").starts_with("HTTP/1.1 401"));
    }

    /// O celular mostrando o Phantom Blade Zero: `cargo test a_capa_do_jogo_novo_vem_da_loja -- --ignored`.
    #[test]
    #[ignore = "usa a rede"]
    fn a_capa_do_jogo_novo_vem_da_loja() {
        const P: u16 = 18372;
        let s = Servidor::start_na(P).expect("porta de teste livre");
        let (chave, _aberto) = (celular_base::chave(), &s);
        let r = pedir(P, &chave, "/capa-da-loja/4115450");
        println!("{r}");
        assert!(r.starts_with("HTTP/1.1 302"), "{r}");
        let destino = r.lines().find_map(|l| l.strip_prefix("Location: ")).expect("para onde ir");
        assert!(destino.contains("/store_item_assets/steam/apps/4115450/") && destino.ends_with("/library_capsule_2x.jpg"), "{destino}");
        // A segunda vez sai da memória, igual.
        assert!(pedir(P, &chave, "/capa-da-loja/4115450").contains(&format!("Location: {destino}\r\n")));
    }

    /// Desligar em Configurações > Celular fecha a porta na hora, e ligar de novo abre.
    #[test]
    fn desligar_fecha_a_porta() {
        const P: u16 = 18370;
        let s = Servidor::start_na(P).expect("porta de teste livre");
        assert!(TcpListener::bind((Ipv4Addr::LOCALHOST, P)).is_err(), "ligado: a porta é dele");
        drop(s);
        let livre = (0..50).any(|_| { std::thread::sleep(std::time::Duration::from_millis(20)); TcpListener::bind((Ipv4Addr::LOCALHOST, P)).is_ok() });
        assert!(livre, "desligado: a porta tem de soltar");
        assert!(Servidor::start_na(P).is_some(), "ligar de novo abre");
    }

    /// A rota do celular vira o pedido certo, e o que não existe é recusado.
    #[test]
    fn os_pedidos_novos() {
        let pede = |rota: &str, corpo: serde_json::Value| pedido_de(&Requisicao::nova("POST", rota, corpo));
        assert!(matches!(pede("/api/matrix", serde_json::json!({ "acao": "esconder" })), Ok(Pedido::Janela(Janela::Esconder))));
        assert!(matches!(pede("/api/botao", serde_json::json!({ "botao": "guia" })), Ok(Pedido::Botao(crate::input::Kind::Guide))));
        assert!(matches!(pede("/api/tela-do-matrix", serde_json::json!({ "id": "x" })), Ok(Pedido::Tela { id }) if id == "x"));
        for (rota, corpo) in [("/api/matrix", serde_json::json!({ "acao": "explodir" })), ("/api/botao", serde_json::json!({ "botao": "enter" })), ("/api/nada", serde_json::Value::Null)] {
            assert!(pede(rota, corpo).is_err(), "{rota}");
        }
    }

    /// A porta de dentro é só para o que é do Matrix: nem a página, nem o código passam por ela.
    #[test]
    fn a_porta_de_dentro_nao_da_a_pagina() {
        let (s, envia) = Servidor::novo(0);
        let ouvinte = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        let porta = ouvinte.local_addr().unwrap().port();
        s.abrir(ouvinte, Casa { chave: "abc123".into(), matrix: pela_tela(envia), publica: false });
        assert!(pedir(porta, "abc123", "/").starts_with("HTTP/1.1 404"));
        assert!(pedir(porta, "errada", "/api/agora").starts_with("HTTP/1.1 401"));
    }
}
