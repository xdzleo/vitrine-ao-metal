//! O Discord dentro da tela de amigos: conversas, grupos e servidores.
//!
//! A REFERÊNCIA É O DISCORD USERDOCCERS (`discord-userdoccers`), a documentação
//! comunitária da API que o próprio app do Discord usa, e o Abaddon como exemplo
//! de cliente nativo. Três partes:
//!
//! - ENTRAR PELO QR CODE, como o app do PC faz: a Vitrine abre o gateway de
//!   autenticação remota, troca uma chave RSA-OAEP de 2048 bits, mostra o QR e o
//!   celular (já logado) aprova. A senha nunca passa por aqui. O token volta
//!   cifrado com a nossa chave e fica guardado com DPAPI, só para este usuário
//!   do Windows.
//! - O GATEWAY em tempo real: a lista de conversas, servidores e canais chega no
//!   `READY`; mensagens novas chegam em `MESSAGE_CREATE`.
//! - A API REST para o que a pessoa faz: ler as últimas mensagens de um canal,
//!   enviar e marcar como lida.
//!
//! SÓ O QUE A PESSOA FAZ: nenhuma ação automática, nenhum envio sem um aperto de
//! botão. É um cliente, não um robô — e é isso que mantém a conta fora de risco
//! tanto quanto um cliente não oficial pode.
//!
//! O FORMATO DO `READY` VARIA com as "capabilities" e com o tempo; a leitura
//! aceita as duas formas que a documentação descreve (objetos completos ou
//! `users`/`merged_members` à parte) e ignora o que não reconhece.
use crate::whatsapp::{Chamada, Fase};
use crate::xbox_social::{Mensagem, Pessoa};
use futures_util::{SinkExt, StreamExt};
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use std::sync::{mpsc as std_mpsc, Arc, Mutex};
use std::time::Duration;
use tokio::sync::mpsc;
use tokio_tungstenite::tungstenite::{client::IntoClientRequest, Message};
use zeroize::Zeroizing;

pub const LIMITE_MENSAGEM: usize = 2000;
const API: &str = "https://discord.com/api/v9";
const BUILD_RESERVA: u64 = 667_580;
const UA: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/141.0.0.0 Safari/537.36";
const VIEW_CHANNEL: u64 = 1 << 10;
const ADMINISTRATOR: u64 = 1 << 3;

#[derive(Clone, Debug, Default, PartialEq)]
pub enum Estado {
    #[default]
    Desconectado,
    /// Gerando a chave e falando com o Discord.
    Gerando,
    /// O QR está na tela, esperando o celular.
    Qr,
    /// O celular leu: falta tocar em "Entrar" nele.
    Confirme(String),
    Conectando,
    Pronto,
}

#[derive(Clone, Debug, Default)]
pub struct Retrato {
    pub estado: Estado,
    /// Os módulos do QR, linha a linha, e o lado.
    pub qr: Vec<bool>,
    pub qr_lado: usize,
    pub eu: String,
    /// "Conversas" ou o nome do servidor aberto.
    pub titulo: String,
    pub no_servidor: bool,
    pub lista: Vec<Pessoa>,
    pub conversa_com: String,
    pub mensagens: Vec<Mensagem>,
    pub conversa_carregando: bool,
    pub enviando: bool,
    /// A linha sob o nome na conversa aberta: "online", "digitando...", "visto por último..." (WhatsApp).
    pub presenca: String,
    pub aviso: String,
    pub fotos: u64,
    /// As mídias (pela chave da arte) que não deu para baixar.
    pub midias_falharam: std::collections::HashSet<String>,
}

pub enum Comando {
    /// A aba abriu: conecta se há conta guardada.
    Abrir,
    /// Gera o QR para entrar.
    Entrar,
    /// Esquece a conta.
    Sair,
    /// Abre um servidor (`g:`) ou volta da lista dele (`voltar`).
    Item(String),
    /// Carrega a conversa de `dm:`/`c:`.
    Conversa(String),
    /// Mostra a conversa selecionada na lista, sem abrir: não marca como lida.
    Espiar(String),
    Enviar { chave: String, texto: String },
    /// Liga para a DM (`dm:`) ou entra no canal de voz (`v:`).
    Ligar(String),
    Atender,
    Recusar,
    /// Sai da chamada, ou cancela a que está chamando.
    Desligar,
    /// Liga ou desliga o microfone.
    Mudo,
    /// Liga ou desliga a câmera.
    Camera,
    /// Começa ou para a transmissão da tela (Go Live).
    Transmitir,
    /// Começa ou para de assistir a transmissão de quem está ao vivo na chamada.
    Assistir,
}

pub struct Servico {
    comandos: mpsc::UnboundedSender<Comando>,
    retrato: Arc<Mutex<(u64, Retrato)>>,
    chamada: Arc<Mutex<(u64, Chamada)>>,
}

/// O programa roda só para tirar uma captura de teste.
pub(crate) fn em_captura() -> bool {
    std::env::args().any(|a| a == "--shot")
}

impl Servico {
    /// Só nos testes: ninguém do outro lado, os pedidos ficam em quem recebe.
    #[cfg(test)]
    pub fn mudo() -> (Self, mpsc::UnboundedReceiver<Comando>) {
        let (comandos, fim) = mpsc::unbounded_channel();
        (Self { comandos, retrato: Arc::default(), chamada: Arc::default() }, fim)
    }

    pub fn start() -> Self {
        let (comandos, entrada) = mpsc::unbounded_channel::<Comando>();
        let retrato: Arc<Mutex<(u64, Retrato)>> = Arc::default();
        let chamada: Arc<Mutex<(u64, Chamada)>> = Arc::default();
        let compartilhado = retrato.clone();
        let chamada_partilha = chamada.clone();
        // Uma captura de tela (`--shot`) nunca lê as conversas de verdade: só as inventadas.
        if em_captura() { return Self { comandos, retrato, chamada }; }
        let _ = std::thread::Builder::new().name("vitrine-discord".into()).spawn(move || {
            let Ok(rt) = tokio::runtime::Builder::new_current_thread().enable_all().build() else { return };
            rt.block_on(laco(entrada, compartilhado, chamada_partilha));
        });
        Self { comandos, retrato, chamada }
    }

    /// A chamada do Discord, quando mudou (a tela usa a mesma da do WhatsApp).
    pub fn poll_chamada(&self, visto: &mut u64) -> Option<Chamada> {
        let r = self.chamada.lock().unwrap_or_else(|e| e.into_inner());
        if r.0 == *visto {
            return None;
        }
        *visto = r.0;
        Some(r.1.clone())
    }

    pub fn send(&self, comando: Comando) {
        let _ = self.comandos.send(comando);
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

/* ------------------------------------------------------------------------ */
/* O estado de dentro                                                       */
/* ------------------------------------------------------------------------ */

#[derive(Clone, Default)]
struct Usuario {
    nome: String,
    avatar: String,
}

#[derive(Clone, Default)]
struct Canal {
    id: String,
    nome: String,
    tipo: u64,
    posicao: i64,
    pai: String,
    ultima: u64,
    sobrescritas: Vec<(String, u64, u64, u64)>, // (id, tipo, allow, deny)
}

#[derive(Clone, Default)]
struct Servidor {
    id: String,
    nome: String,
    icone: String,
    dono: String,
    cargos: HashMap<String, u64>,
    meus_cargos: Option<Vec<String>>,
    canais: Vec<Canal>,
}

#[derive(Clone, Default)]
struct Dm {
    id: String,
    nome: String,
    icone: String,
    grupo: bool,
    pessoas: Vec<String>,
    ultima: u64,
}

enum Ev {
    Qr(String),
    Confirme(String),
    Token(String),
    QrFim(String),
    Pronto(Value),
    Despacho(String, Value),
    Caiu(Option<u16>),
    /// Da conexão de voz (pela geração dela).
    Voz(u64, crate::discord_voz::Aviso),
    /// Tira da tela a chamada encerrada, se nada mudou desde então.
    LimparChamada(u64),
    /// As mensagens da conversa espiada: (canal, mensagens da mais nova à mais velha);
    /// `None` quando o pedido falhou (sem rede, sem permissão).
    Espiada(String, Option<Vec<Value>>),
    /// Da conexão da transmissão da tela (pela geração dela).
    Transmissao(u64, crate::discord_voz::Aviso),
}

/// A transmissão da tela (Go Live): uma segunda conexão de voz, só com o vídeo.
struct Transmissao {
    geracao: u64,
    /// "call:CANAL:EU" ou "guild:SERVIDOR:CANAL:EU".
    chave: String,
    /// Do STREAM_CREATE: onde a transmissão mora.
    servidor: String,
    canal: String,
    /// Do STREAM_SERVER_UPDATE: (token, servidor de voz).
    rede: Option<(String, String)>,
    ordens: Option<mpsc::UnboundedSender<crate::discord_voz::Ordem>>,
}

/* O QUE FICA GUARDADO NESTE PC, cifrado: a lista de conversas e servidores e as
 * últimas mensagens de cada conversa vista. Abrir a aba mostra tudo na hora; o
 * Discord atualiza por trás. */
fn arquivo_conversas() -> std::path::PathBuf {
    crate::emulators::directory().join("discord-conversas.dpapi")
}

/// Quantas conversas e quantas mensagens de cada ficam guardadas.
const GUARDA_CONVERSAS: usize = 40;
const GUARDA_MENSAGENS: usize = 50;
/// A conversa espiada guardada há menos disso não é pedida de novo.
const ESPIADA_FRESCA: u64 = 60;

#[derive(Default, serde::Serialize, serde::Deserialize)]
#[serde(default)]
struct Guardado {
    lista: Vec<Pessoa>,
    /// canal → (quando foi lida, em segundos Unix; mensagens da mais velha à mais nova).
    conversas: HashMap<String, (u64, Vec<Mensagem>)>,
}

fn agora_s() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

/// A chamada em que esta conta está (ou entrando).
struct VozAtiva {
    geracao: u64,
    /// O servidor, num canal de voz; `None` numa DM.
    guild: Option<String>,
    canal: String,
    /// Do VOICE_STATE_UPDATE desta conta.
    sessao: String,
    /// Do VOICE_SERVER_UPDATE: (token, servidor de voz).
    servidor: Option<(String, String)>,
    ordens: Option<mpsc::UnboundedSender<crate::discord_voz::Ordem>>,
    /// Já tocou para os outros da DM.
    tocou: bool,
}

struct Mundo {
    partilha: Arc<Mutex<(u64, Retrato)>>,
    r: Retrato,
    token: Option<Zeroizing<String>>,
    http: reqwest::Client,
    props: Value,
    eu_id: String,
    usuarios: HashMap<String, Usuario>,
    status: HashMap<String, String>,
    servidores: Vec<Servidor>,
    dms: Vec<Dm>,
    lidas: HashMap<String, u64>,
    aberto: Option<String>,
    conversa: String,
    gateway: Option<tokio::task::JoinHandle<()>>,
    qr: Option<tokio::task::JoinHandle<()>>,
    fotos: std_mpsc::Sender<Vec<String>>,
    fotos_pedidas: HashSet<String>,
    /// Para o gateway: o que esta conta manda (o Update Voice State).
    saida_gw: Option<mpsc::UnboundedSender<String>>,
    ev: mpsc::UnboundedSender<Ev>,
    voz: Option<VozAtiva>,
    geracao: u64,
    /// Quem está em qual canal de voz (usuário → canal), para a lista.
    na_voz: HashMap<String, String>,
    chamada: Chamada,
    chamada_partilha: Arc<Mutex<(u64, Chamada)>>,
    /// O toque que está tocando (chegando ou chamando), pela fase.
    toque: Option<(Fase, crate::whatsapp_audio::Tocando)>,
    /// O guardado no disco (ver `Guardado`) e se mudou desde a última gravação.
    guardado: Guardado,
    sujo: bool,
    /// A conversa na tela foi aberta com A (conta como lida), não só espiada.
    lendo: bool,
    /// Sobe a cada conversa espiada: o pedido de quem já saiu da seleção não sai.
    espiada: Arc<std::sync::atomic::AtomicU64>,
    transmissao: Option<Transmissao>,
    /// A transmissão de outra pessoa que esta conta assiste.
    assistindo: Option<Transmissao>,
    /// Quem está transmitindo a tela, e em qual canal (usuário → canal).
    ao_vivo: HashMap<String, String>,
    /// Há vídeo da chamada / da transmissão assistida (a tela mostra se um dos dois).
    tela_chamada: bool,
    tela_assistida: bool,
}

fn arquivo_token() -> std::path::PathBuf {
    crate::emulators::directory().join("discord.dpapi")
}

fn s(v: &Value) -> String {
    match v {
        Value::String(t) => t.clone(),
        Value::Number(n) => n.to_string(),
        _ => String::new(),
    }
}

fn snow(v: &Value) -> u64 {
    s(v).parse().unwrap_or(0)
}

fn nome_de(u: &Value) -> String {
    let global = s(&u["global_name"]);
    if !global.is_empty() { global } else { s(&u["username"]) }
}

fn uuid4() -> String {
    let b: [u8; 16] = rand::random();
    format!(
        "{:08x}-{:04x}-4{:03x}-{:04x}-{:012x}",
        u32::from_be_bytes([b[0], b[1], b[2], b[3]]),
        u16::from_be_bytes([b[4], b[5]]),
        u16::from_be_bytes([b[6], b[7]]) & 0x0fff,
        (u16::from_be_bytes([b[8], b[9]]) & 0x3fff) | 0x8000,
        u64::from_be_bytes([0, 0, b[10], b[11], b[12], b[13], b[14], b[15]])
    )
}

/// As "client properties" de um navegador comum, com o build atual do site.
async fn propriedades(http: &reqwest::Client) -> Value {
    let build = async {
        let pagina = http.get("https://discord.com/app").header("User-Agent", UA).timeout(Duration::from_secs(6)).send().await.ok()?.text().await.ok()?;
        let resto = pagina.split("\"BUILD_NUMBER\":\"").nth(1)?;
        resto.split('"').next()?.parse::<u64>().ok()
    }
    .await
    .unwrap_or(BUILD_RESERVA);
    json!({
        "os": "Windows", "browser": "Chrome", "device": "", "system_locale": "pt-BR",
        "browser_user_agent": UA, "browser_version": "141.0.0.0", "os_version": "10",
        "referrer": "", "referring_domain": "", "referrer_current": "", "referring_domain_current": "",
        "release_channel": "stable", "client_build_number": build, "client_event_source": null,
        "has_client_mods": false, "client_launch_id": uuid4(), "client_heartbeat_session_id": uuid4()
    })
}

impl Mundo {
    fn publicar(&mut self) {
        let mut p = self.partilha.lock().unwrap_or_else(|e| e.into_inner());
        p.1 = self.r.clone();
        p.0 += 1;
        drop(p);
        crate::wake::notify();
    }

    fn pedido(&self, metodo: reqwest::Method, caminho: &str) -> reqwest::RequestBuilder {
        use base64::Engine;
        let props = base64::engine::general_purpose::STANDARD.encode(self.props.to_string());
        let mut b = self
            .http
            .request(metodo, format!("{API}{caminho}"))
            .header("User-Agent", UA)
            .header("X-Super-Properties", props)
            .header("X-Discord-Locale", "pt-BR")
            .header("X-Discord-Timezone", "America/Sao_Paulo")
            .header("Origin", "https://discord.com")
            .header("Referer", "https://discord.com/channels/@me");
        if let Some(t) = &self.token {
            b = b.header("Authorization", t.as_str());
        }
        b
    }

    fn foto(&mut self, url: String) -> String {
        if !url.is_empty() && self.fotos_pedidas.insert(url.clone()) {
            let _ = self.fotos.send(vec![url.clone()]);
        }
        url
    }

    fn avatar(&mut self, uid: &str) -> String {
        let a = self.usuarios.get(uid).map(|u| u.avatar.clone()).unwrap_or_default();
        if a.is_empty() {
            return String::new();
        }
        self.foto(format!("https://cdn.discordapp.com/avatars/{uid}/{a}.png?size=128"))
    }

    fn guardar_usuario(&mut self, u: &Value) {
        let id = s(&u["id"]);
        if !id.is_empty() {
            self.usuarios.insert(id, Usuario { nome: nome_de(u), avatar: s(&u["avatar"]) });
        }
    }

    /* -------------------- a lista que a tela mostra -------------------- */

    fn montar_lista(&mut self) {
        let mut lista = Vec::new();
        if let Some(gid) = self.aberto.clone() {
            let Some(g) = self.servidores.iter().find(|g| g.id == gid).cloned() else {
                self.aberto = None;
                return self.montar_lista();
            };
            self.r.titulo = g.nome.clone();
            self.r.no_servidor = true;
            lista.push(Pessoa {
                xuid: "voltar".into(),
                gamertag: "Voltar às conversas".into(),
                presenca: g.nome.clone(),
                ..Default::default()
            });
            let categorias: HashMap<&str, (&str, i64)> =
                g.canais.iter().filter(|c| c.tipo == 4).map(|c| (c.id.as_str(), (c.nome.as_str(), c.posicao))).collect();
            // Texto (0), anúncios (5) e voz (2): A num canal de voz entra nele.
            let mut canais: Vec<&Canal> = g.canais.iter().filter(|c| matches!(c.tipo, 0 | 2 | 5) && pode_ver(&g, c, &self.eu_id)).collect();
            canais.sort_by_key(|c| {
                let cat = categorias.get(c.pai.as_str()).map(|x| x.1 + 1).unwrap_or(0);
                (cat, c.posicao, snow(&Value::String(c.id.clone())))
            });
            for c in canais {
                let cat = categorias.get(c.pai.as_str()).map(|x| x.0.to_string());
                if c.tipo == 2 {
                    let n = self.na_voz.values().filter(|v| **v == c.id).count();
                    let quem = match n { 0 => "vazio".to_string(), 1 => "1 pessoa".to_string(), n => format!("{n} pessoas") };
                    lista.push(Pessoa {
                        xuid: format!("v:{}", c.id),
                        gamertag: c.nome.clone(),
                        presenca: format!("Canal de voz · {quem}"),
                        online: n > 0,
                        ..Default::default()
                    });
                    continue;
                }
                let lida = self.lidas.get(&c.id).copied();
                lista.push(Pessoa {
                    xuid: format!("c:{}", c.id),
                    gamertag: format!("# {}", c.nome),
                    presenca: cat.unwrap_or_else(|| if c.tipo == 5 { "Anúncios".into() } else { "Canal de texto".into() }),
                    nao_lida: lida.is_some_and(|l| c.ultima > l),
                    ..Default::default()
                });
            }
        } else {
            self.r.titulo = "Conversas".into();
            self.r.no_servidor = false;
            let mut dms = self.dms.clone();
            dms.sort_by(|a, b| b.ultima.cmp(&a.ultima));
            for d in dms.iter().take(80) {
                let (online, presenca, foto) = if d.grupo {
                    let icone = if d.icone.is_empty() {
                        String::new()
                    } else {
                        self.foto(format!("https://cdn.discordapp.com/channel-icons/{}/{}.png?size=128", d.id, d.icone))
                    };
                    (false, format!("Grupo · {} pessoas", d.pessoas.len() + 1), icone)
                } else {
                    let uid = d.pessoas.first().cloned().unwrap_or_default();
                    let st = self.status.get(&uid).cloned().unwrap_or_default();
                    (matches!(st.as_str(), "online" | "idle" | "dnd"), status_pt(&st).to_string(), self.avatar(&uid))
                };
                lista.push(Pessoa {
                    xuid: format!("dm:{}", d.id),
                    gamertag: d.nome.clone(),
                    online,
                    presenca,
                    foto,
                    nao_lida: self.lidas.get(&d.id).is_some_and(|l| d.ultima > *l) && d.id != self.conversa,
                    ..Default::default()
                });
            }
            for g in self.servidores.clone() {
                let n = g.canais.iter().filter(|c| matches!(c.tipo, 0 | 5) && pode_ver(&g, c, &self.eu_id)).count();
                let foto = if g.icone.is_empty() {
                    String::new()
                } else {
                    self.foto(format!("https://cdn.discordapp.com/icons/{}/{}.png?size=128", g.id, g.icone))
                };
                lista.push(Pessoa {
                    xuid: format!("g:{}", g.id),
                    gamertag: g.nome.clone(),
                    presenca: format!("Servidor · {n} canais"),
                    foto,
                    ..Default::default()
                });
            }
        }
        // Só a lista de verdade (conectado, fora de um servidor) vai para o disco.
        if self.r.estado == Estado::Pronto && !self.r.no_servidor && self.guardado.lista != lista {
            self.guardado.lista = lista.clone();
            self.sujo = true;
        }
        self.r.lista = lista;
    }

    /// Grava o guardado, se mudou: só as conversas lidas mais recentemente.
    fn guardar(&mut self) {
        if !self.sujo || self.token.is_none() {
            return;
        }
        self.sujo = false;
        if self.guardado.conversas.len() > GUARDA_CONVERSAS {
            let mut ordem: Vec<(String, u64)> = self.guardado.conversas.iter().map(|(k, v)| (k.clone(), v.0)).collect();
            ordem.sort_by(|a, b| b.1.cmp(&a.1));
            for (k, _) in ordem.into_iter().skip(GUARDA_CONVERSAS) {
                self.guardado.conversas.remove(&k);
            }
        }
        if let Ok(json) = serde_json::to_vec(&self.guardado) {
            let _ = crate::secrets::save_large(&arquivo_conversas(), &json);
        }
    }

    /// Guarda as mensagens de um canal (as últimas `GUARDA_MENSAGENS`).
    fn guardar_conversa(&mut self, cid: &str, mensagens: &[Mensagem]) {
        let corte = mensagens.len().saturating_sub(GUARDA_MENSAGENS);
        self.guardado.conversas.insert(cid.to_string(), (agora_s(), mensagens[corte..].to_vec()));
        self.sujo = true;
    }

    /// Mostra a conversa selecionada na hora, pelo guardado, sem marcar como lida. Se o
    /// guardado é velho, pede a versão nova depois de a seleção parar um instante.
    fn espiar(&mut self, chave: &str) {
        let cid = chave.split_once(':').map(|x| x.1).unwrap_or("").to_string();
        if cid.is_empty() {
            return;
        }
        let guardada = self.guardado.conversas.get(&cid).cloned();
        self.conversa = cid.clone();
        self.lendo = false;
        self.r.conversa_com = chave.to_string();
        self.r.conversa_carregando = guardada.is_none() && self.token.is_some();
        let fresca = guardada.as_ref().is_some_and(|(quando, _)| agora_s().saturating_sub(*quando) < ESPIADA_FRESCA);
        self.r.mensagens = guardada.map(|(_, m)| m).unwrap_or_default();
        self.publicar();
        if fresca || self.token.is_none() || self.props.is_null() {
            return;
        }
        let minha = self.espiada.fetch_add(1, std::sync::atomic::Ordering::Relaxed) + 1;
        let vez = self.espiada.clone();
        let pedido = self.pedido(reqwest::Method::GET, &format!("/channels/{cid}/messages?limit=50"));
        let ev = self.ev.clone();
        tokio::spawn(async move {
            // Andar pela lista não vira um pedido por linha: só a que fica selecionada.
            tokio::time::sleep(Duration::from_millis(350)).await;
            if vez.load(std::sync::atomic::Ordering::Relaxed) != minha {
                return;
            }
            // A falha também avisa: antes, a prévia sem guardado ficava em "carregando" para sempre.
            let lista = match pedido.send().await {
                Ok(r) if r.status().is_success() => r.json::<Value>().await.ok().and_then(|v| v.as_array().cloned()),
                _ => None,
            };
            let _ = ev.send(Ev::Espiada(cid, lista));
        });
    }

    /* -------------------- o READY e os eventos -------------------- */

    fn ler_pronto(&mut self, d: &Value) {
        self.eu_id = s(&d["user"]["id"]);
        self.r.eu = nome_de(&d["user"]);
        for u in d["users"].as_array().into_iter().flatten() {
            self.guardar_usuario(u);
        }
        self.servidores.clear();
        let membros = d["merged_members"].as_array().cloned().unwrap_or_default();
        for (i, g) in d["guilds"].as_array().into_iter().flatten().enumerate() {
            let mut sv = servidor(g);
            let meus = membros
                .get(i)
                .and_then(|m| m.as_array())
                .and_then(|m| m.iter().find(|x| s(&x["user_id"]) == self.eu_id).cloned())
                .or_else(|| {
                    g["members"].as_array().and_then(|m| m.iter().find(|x| s(&x["user"]["id"]) == self.eu_id || s(&x["user_id"]) == self.eu_id).cloned())
                });
            sv.meus_cargos = meus.map(|m| m["roles"].as_array().into_iter().flatten().map(s).collect());
            self.servidores.push(sv);
            self.ler_vozes(&g["voice_states"]);
        }
        self.dms.clear();
        for c in d["private_channels"].as_array().into_iter().flatten() {
            if let Some(dm) = self.dm(c) {
                self.dms.push(dm);
            }
        }
        for r in d["relationships"].as_array().into_iter().flatten() {
            if r["user"].is_object() {
                self.guardar_usuario(&r["user"]);
            }
        }
        // O que já foi lido, nas duas formas (lista ou `{entries}`).
        let entradas = if d["read_state"].is_array() { d["read_state"].clone() } else { d["read_state"]["entries"].clone() };
        for e in entradas.as_array().into_iter().flatten() {
            self.lidas.insert(s(&e["id"]), snow(&e["last_message_id"]));
        }
        self.ler_presencas(&d["merged_presences"]["friends"]);
        self.ler_presencas(&d["presences"]);
    }

    fn ler_presencas(&mut self, v: &Value) {
        for p in v.as_array().into_iter().flatten() {
            let uid = if p["user_id"].is_null() { s(&p["user"]["id"]) } else { s(&p["user_id"]) };
            if !uid.is_empty() {
                self.status.insert(uid, s(&p["status"]));
            }
        }
    }

    fn dm(&mut self, c: &Value) -> Option<Dm> {
        let tipo = c["type"].as_u64()?;
        if tipo != 1 && tipo != 3 {
            return None;
        }
        let mut pessoas = Vec::new();
        for u in c["recipients"].as_array().into_iter().flatten() {
            self.guardar_usuario(u);
            pessoas.push(s(&u["id"]));
        }
        for u in c["recipient_ids"].as_array().into_iter().flatten() {
            pessoas.push(s(u));
        }
        pessoas.retain(|p| p != &self.eu_id);
        let mut nome = s(&c["name"]);
        if nome.is_empty() {
            nome = pessoas
                .iter()
                .map(|p| self.usuarios.get(p).map(|u| u.nome.clone()).unwrap_or_else(|| "Alguém".into()))
                .collect::<Vec<_>>()
                .join(", ");
        }
        Some(Dm { id: s(&c["id"]), nome, icone: s(&c["icon"]), grupo: tipo == 3, pessoas, ultima: snow(&c["last_message_id"]) })
    }

    fn mensagem(&mut self, m: &Value) -> Mensagem {
        self.guardar_usuario(&m["author"]);
        let mut texto = s(&m["content"]);
        for a in m["attachments"].as_array().into_iter().flatten() {
            if !texto.is_empty() {
                texto.push('\n');
            }
            texto.push_str(&format!("[anexo: {}]", s(&a["filename"])));
        }
        if texto.is_empty() && m["sticker_items"].is_array() {
            texto = "(figurinha)".into();
        }
        if texto.is_empty() && m["embeds"].as_array().is_some_and(|e| !e.is_empty()) {
            texto = "(link ou conteúdo incorporado)".into();
        }
        if texto.is_empty() {
            texto = "(mensagem do sistema)".into();
        }
        Mensagem {
            texto,
            minha: s(&m["author"]["id"]) == self.eu_id,
            hora: crate::xbox_social::hora_local(&s(&m["timestamp"])),
            autor: nome_de(&m["author"]),
            id: s(&m["id"]),
            ..Default::default()
        }
    }

    fn despacho(&mut self, t: &str, d: &Value) -> bool {
        match t {
            "READY_SUPPLEMENTAL" => {
                self.ler_presencas(&d["merged_presences"]["friends"]);
                true
            }
            "PRESENCE_UPDATE" if d["guild_id"].is_null() => {
                self.ler_presencas(&Value::Array(vec![d.clone()]));
                true
            }
            "MESSAGE_CREATE" => {
                let cid = s(&d["channel_id"]);
                let mid = snow(&d["id"]);
                let minha = s(&d["author"]["id"]) == self.eu_id;
                if let Some(dm) = self.dms.iter_mut().find(|x| x.id == cid) {
                    dm.ultima = dm.ultima.max(mid);
                }
                for g in &mut self.servidores {
                    if let Some(c) = g.canais.iter_mut().find(|c| c.id == cid) {
                        c.ultima = c.ultima.max(mid);
                    }
                }
                if minha {
                    self.lidas.insert(cid.clone(), mid);
                }
                let guardada = self.guardado.conversas.contains_key(&cid);
                if cid == self.conversa || guardada {
                    let m = self.mensagem(d);
                    // A que chegou enquanto a conversa carregava já pode estar na lista
                    // baixada (o evento é tratado depois): não entra duas vezes.
                    let ja_tem = |l: &[Mensagem]| !m.id.is_empty() && l.iter().any(|x| x.id == m.id);
                    if guardada {
                        let mut lista = self.guardado.conversas.get(&cid).map(|x| x.1.clone()).unwrap_or_default();
                        if !ja_tem(&lista) {
                            lista.push(m.clone());
                            self.guardar_conversa(&cid, &lista);
                        }
                    }
                    if cid == self.conversa && !ja_tem(&self.r.mensagens) {
                        self.r.mensagens.push(m);
                        // Só a aberta com A conta como lida; a espiada, não.
                        if self.lendo {
                            self.lidas.insert(cid, mid);
                        }
                    }
                }
                true
            }
            "MESSAGE_ACK" => {
                self.lidas.insert(s(&d["channel_id"]), snow(&d["message_id"]));
                true
            }
            "CHANNEL_CREATE" | "CHANNEL_UPDATE" => {
                if let Some(dm) = self.dm(d) {
                    self.dms.retain(|x| x.id != dm.id);
                    self.dms.push(dm);
                } else if let Some(g) = self.servidores.iter_mut().find(|g| g.id == s(&d["guild_id"])) {
                    let c = canal(d);
                    g.canais.retain(|x| x.id != c.id);
                    g.canais.push(c);
                }
                true
            }
            "CHANNEL_DELETE" => {
                let id = s(&d["id"]);
                self.dms.retain(|x| x.id != id);
                for g in &mut self.servidores {
                    g.canais.retain(|c| c.id != id);
                }
                true
            }
            "VOICE_STATE_UPDATE" if !d["guild_id"].is_null() => {
                let (uid, cid) = (s(&d["user_id"]), s(&d["channel_id"]));
                if cid.is_empty() { self.na_voz.remove(&uid); } else { self.na_voz.insert(uid, cid); }
                self.aberto.is_some()
            }
            "GUILD_CREATE" => {
                self.ler_vozes(&d["voice_states"]);
                let sv = servidor(d);
                self.servidores.retain(|g| g.id != sv.id);
                self.servidores.push(sv);
                true
            }
            "GUILD_DELETE" => {
                let id = s(&d["id"]);
                self.servidores.retain(|g| g.id != id);
                true
            }
            _ => false,
        }
    }

    /* -------------------- o que a pessoa pede -------------------- */

    async fn abrir_conversa(&mut self, chave: &str) {
        let cid = chave.split_once(':').map(|x| x.1).unwrap_or("").to_string();
        if cid.is_empty() {
            return;
        }
        self.conversa = cid.clone();
        self.lendo = true;
        self.r.conversa_com = chave.to_string();
        // O guardado aparece na hora; a versão nova vem por trás.
        let guardada = self.guardado.conversas.get(&cid).map(|x| x.1.clone());
        self.r.conversa_carregando = guardada.is_none();
        self.r.mensagens = guardada.unwrap_or_default();
        self.publicar();
        let resposta = self.pedido(reqwest::Method::GET, &format!("/channels/{cid}/messages?limit=50")).send().await;
        let mut mensagens = Vec::new();
        let mut aviso = String::new();
        match resposta {
            Ok(r) if r.status().is_success() => {
                let v: Value = r.json().await.unwrap_or(Value::Null);
                let lista: Vec<Value> = v.as_array().cloned().unwrap_or_default();
                for m in lista.iter().rev() {
                    let msg = self.mensagem(m);
                    mensagens.push(msg);
                }
                if let Some(ultima) = lista.first() {
                    let mid = s(&ultima["id"]);
                    self.lidas.insert(cid.clone(), snow(&ultima["id"]));
                    let _ = self.pedido(reqwest::Method::POST, &format!("/channels/{cid}/messages/{mid}/ack")).json(&json!({"token": null})).send().await;
                }
            }
            Ok(r) => aviso = frase_http(r.status().as_u16(), "abrir este canal"),
            Err(_) => aviso = "Sem conexão com o Discord.".into(),
        }
        if aviso.is_empty() {
            self.guardar_conversa(&cid, &mensagens);
        }
        if self.conversa == cid {
            if aviso.is_empty() {
                self.r.mensagens = mensagens;
            }
            self.r.conversa_carregando = false;
            self.r.aviso = aviso;
            self.montar_lista();
            self.publicar();
        }
    }

    async fn enviar(&mut self, chave: &str, texto: &str) {
        let cid = chave.split_once(':').map(|x| x.1).unwrap_or("");
        if cid.is_empty() || texto.trim().is_empty() {
            return;
        }
        self.r.enviando = true;
        self.publicar();
        let agora = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0);
        let nonce = ((agora.saturating_sub(1_420_070_400_000)) << 22).to_string();
        let corpo = json!({"content": texto, "nonce": nonce, "tts": false, "flags": 0});
        let r = self.pedido(reqwest::Method::POST, &format!("/channels/{cid}/messages")).json(&corpo).send().await;
        self.r.enviando = false;
        self.r.aviso = match r {
            Ok(r) if r.status().is_success() => String::new(),
            Ok(r) => {
                let status = r.status().as_u16();
                let corpo: Value = r.json().await.unwrap_or(Value::Null);
                if corpo["captcha_key"].is_array() || corpo["captcha_sitekey"].is_string() {
                    "O Discord pediu uma verificação (captcha). Envie uma mensagem pelo app oficial e tente de novo.".into()
                } else {
                    frase_http(status, "enviar")
                }
            }
            Err(_) => "Sem conexão: a mensagem não foi enviada.".into(),
        };
        self.publicar();
    }

    fn sair(&mut self) {
        self.desligar_voz(true);
        if self.chamada.fase != Fase::Nenhuma {
            self.chamada = Chamada::default();
            self.publicar_chamada();
        }
        if let Some(g) = self.gateway.take() {
            g.abort();
        }
        self.saida_gw = None;
        self.na_voz.clear();
        self.token = None;
        let _ = std::fs::remove_file(arquivo_token());
        let _ = std::fs::remove_file(arquivo_conversas());
        self.guardado = Guardado::default();
        self.sujo = false;
        let fotos = self.r.fotos;
        self.r = Retrato { fotos, ..Default::default() };
        self.servidores.clear();
        self.dms.clear();
        self.aberto = None;
        self.conversa.clear();
    }
}

/* ------------------------------------------------------------------------ */
/* As chamadas (voz)                                                         */
/* ------------------------------------------------------------------------ */

/* UMA CHAMADA NO DISCORD é "estar num canal de voz": numa DM, o próprio canal da
 * conversa; num servidor, um canal de voz. Esta conta pede para entrar pelo
 * gateway (opcode 4), o gateway responde com a sessão (VOICE_STATE_UPDATE) e o
 * servidor de voz (VOICE_SERVER_UPDATE), e com os dois a `discord_voz` conecta.
 * Quem entra primeiro numa DM cria a chamada (CALL_CREATE) e toca para os outros. */
impl Mundo {
    fn ligar_gateway(&mut self, espera: Duration) {
        let (tx, rx) = mpsc::unbounded_channel::<String>();
        self.saida_gw = Some(tx);
        let token = self.token.clone().unwrap_or_default();
        let props = self.props.clone();
        let ev = self.ev.clone();
        self.gateway = Some(tokio::spawn(async move {
            if !espera.is_zero() {
                tokio::time::sleep(espera).await;
            }
            gateway(token, props, ev, rx).await;
        }));
    }

    fn publicar_chamada(&mut self) {
        // O toque segue a fase: dois bipes chegando, o "tuu... tuu" chamando, nada depois.
        use crate::whatsapp_audio::{tocar, Toque};
        let fase = self.chamada.fase;
        let quer = match fase {
            Fase::Chegando => Some(Toque::Chegando),
            Fase::Chamando => Some(Toque::Chamando),
            _ => None,
        };
        if self.toque.as_ref().map(|t| t.0) != quer.map(|_| fase) {
            self.toque = quer.filter(|_| !cfg!(test)).and_then(tocar).map(|t| (fase, t));
        }
        let mut p = self.chamada_partilha.lock().unwrap_or_else(|e| e.into_inner());
        p.1 = self.chamada.clone();
        p.0 += 1;
        drop(p);
        crate::wake::notify();
    }

    /// O Update Voice State: entra (`canal`), muda o mudo ou sai (`None`).
    fn estado_de_voz(&self, guild: Option<String>, canal: Option<String>, mudo: bool, video: bool) {
        if let Some(tx) = &self.saida_gw {
            let _ = tx.send(
                json!({"op": 4, "d": {
                    "guild_id": guild, "channel_id": canal,
                    "self_mute": mudo, "self_deaf": false, "self_video": video,
                }})
                .to_string(),
            );
        }
    }

    /// (nome, grupo, servidor, canal) de `dm:` ou `v:`.
    fn alvo(&self, chave: &str) -> Option<(String, bool, Option<String>, String)> {
        if let Some(id) = chave.strip_prefix("dm:") {
            let dm = self.dms.iter().find(|d| d.id == id)?;
            return Some((dm.nome.clone(), dm.grupo, None, dm.id.clone()));
        }
        let id = chave.strip_prefix("v:")?;
        let g = self.servidores.iter().find(|g| g.canais.iter().any(|c| c.id == id))?;
        let c = g.canais.iter().find(|c| c.id == id)?;
        Some((format!("{} · {}", c.nome, g.nome), true, Some(g.id.clone()), c.id.clone()))
    }

    fn ligar(&mut self, chave: &str, atendendo: bool) {
        if self.r.estado != Estado::Pronto || self.saida_gw.is_none() {
            return;
        }
        let Some((nome, grupo, guild, canal)) = self.alvo(chave) else { return };
        if self.voz.as_ref().is_some_and(|v| v.canal == canal) {
            return;
        }
        // Já numa chamada: o pedido novo muda de canal sem sair antes.
        self.desligar_voz(false);
        self.geracao += 1;
        let num_servidor = guild.is_some();
        self.voz = Some(VozAtiva {
            geracao: self.geracao,
            guild: guild.clone(),
            canal: canal.clone(),
            sessao: String::new(),
            servidor: None,
            ordens: None,
            tocou: atendendo || num_servidor,
        });
        self.estado_de_voz(guild, Some(canal), false, false);
        self.chamada = Chamada {
            fase: if atendendo || num_servidor { Fase::Conectando } else { Fase::Chamando },
            chave: chave.to_string(),
            com: nome,
            grupo,
            minha: !atendendo,
            discord: true,
            ..Default::default()
        };
        self.publicar_chamada();
    }

    /// Com a sessão e o servidor de voz em mãos, sobe a conexão de voz.
    fn tentar_conectar(&mut self) {
        let eu = self.eu_id.parse::<u64>().unwrap_or(0);
        let mudo = self.chamada.mudo;
        let ev = self.ev.clone();
        let Some(v) = self.voz.as_mut() else { return };
        if v.ordens.is_some() || v.sessao.is_empty() {
            return;
        }
        let Some((token, endpoint)) = v.servidor.clone() else { return };
        let destino = crate::discord_voz::Destino {
            endpoint,
            token,
            sessao: v.sessao.clone(),
            servidor: v.guild.clone().unwrap_or_else(|| v.canal.clone()),
            canal: v.canal.clone(),
            eu,
            dave_canal: v.canal.parse().unwrap_or(0),
            transmissao: false,
            assistir: false,
        };
        let (otx, orx) = mpsc::unbounded_channel();
        let (atx, mut arx) = mpsc::unbounded_channel();
        let g = v.geracao;
        tokio::spawn(async move {
            while let Some(a) = arx.recv().await {
                if ev.send(Ev::Voz(g, a)).is_err() {
                    break;
                }
            }
        });
        tokio::spawn(crate::discord_voz::rodar(destino, orx, atx, mudo));
        v.ordens = Some(otx);
    }

    /// Larga a conexão de voz atual, para trocar de servidor de voz ou de sessão.
    fn trocar_conexao(&mut self) {
        self.geracao += 1;
        let g = self.geracao;
        if let Some(v) = self.voz.as_mut() {
            if let Some(o) = v.ordens.take() {
                let _ = o.send(crate::discord_voz::Ordem::Sair);
            }
            v.geracao = g;
        }
    }

    /// Larga a conexão de voz; `sair` também avisa o gateway (opcode 4 sem canal).
    fn desligar_voz(&mut self, sair: bool) {
        self.parar_transmissao(sair);
        self.parar_de_assistir(sair);
        if let Some(v) = self.voz.take() {
            if let Some(o) = &v.ordens {
                let _ = o.send(crate::discord_voz::Ordem::Sair);
            }
            if sair {
                self.estado_de_voz(v.guild, None, false, false);
            }
        }
    }

    /// A chamada acabou: o motivo fica uns segundos na pílula.
    fn encerrar(&mut self, motivo: &str) {
        self.geracao += 1;
        self.chamada.fase = Fase::Encerrada;
        self.chamada.aviso = motivo.to_string();
        self.chamada.inicio = None;
        self.publicar_chamada();
        let (g, ev) = (self.geracao, self.ev.clone());
        tokio::spawn(async move {
            tokio::time::sleep(Duration::from_secs(4)).await;
            let _ = ev.send(Ev::LimparChamada(g));
        });
    }

    async fn tocar(&mut self, cid: &str) {
        let _ = self.pedido(reqwest::Method::POST, &format!("/channels/{cid}/call/ring")).json(&json!({"recipients": null})).send().await;
    }

    /// Para de tocar para esta conta: recusa a chamada que chega.
    async fn parar_de_tocar(&mut self, cid: &str) {
        let _ = self.pedido(reqwest::Method::POST, &format!("/channels/{cid}/call/stop-ringing")).json(&json!({})).send().await;
    }

    fn nome(&self, uid: &str) -> String {
        self.usuarios.get(uid).map(|u| u.nome.clone()).filter(|n| !n.is_empty()).unwrap_or_else(|| "Alguém".into())
    }

    fn ler_vozes(&mut self, estados: &Value) {
        for e in estados.as_array().into_iter().flatten() {
            let (uid, cid) = (s(&e["user_id"]), s(&e["channel_id"]));
            if !uid.is_empty() && !cid.is_empty() {
                if e["self_stream"].as_bool() == Some(true) {
                    self.ao_vivo.insert(uid.clone(), cid.clone());
                } else {
                    self.ao_vivo.remove(&uid);
                }
                self.na_voz.insert(uid, cid);
            }
        }
    }

    /// Quem está ao vivo na chamada desta conta, para a tela oferecer "assistir".
    fn atualizar_ao_vivo(&mut self) {
        let canal = self.voz.as_ref().map(|v| v.canal.clone()).unwrap_or_default();
        let mut nomes: Vec<String> = self.ao_vivo.iter().filter(|(u, c)| !canal.is_empty() && **c == canal && **u != self.eu_id).map(|(u, _)| self.nome(u)).collect();
        nomes.sort();
        if nomes != self.chamada.ao_vivo {
            self.chamada.ao_vivo = nomes;
            self.publicar_chamada();
        }
    }

    fn recalcular_tela(&mut self) {
        let tela = self.tela_chamada || self.tela_assistida;
        if tela != self.chamada.tela {
            self.chamada.tela = tela;
            self.publicar_chamada();
        }
    }

    /// Os eventos do gateway que mexem na chamada.
    async fn despacho_de_voz(&mut self, t: &str, d: &Value) {
        match t {
            "VOICE_STATE_UPDATE" => {
                let (uid, cid) = (s(&d["user_id"]), s(&d["channel_id"]));
                if uid != self.eu_id {
                    // Alguém começou ou parou de transmitir a tela (ou saiu do canal).
                    if cid.is_empty() {
                        self.ao_vivo.remove(&uid);
                    } else {
                        self.ler_vozes(&Value::Array(vec![d.clone()]));
                    }
                    self.atualizar_ao_vivo();
                    return;
                }
                let Some(v) = self.voz.as_mut() else { return };
                if cid == v.canal {
                    let sessao = s(&d["session_id"]);
                    let nova = sessao != v.sessao && v.ordens.is_some();
                    v.sessao = sessao;
                    if nova {
                        // Sessão nova: a conexão velha não vale mais.
                        self.trocar_conexao();
                    }
                    self.tentar_conectar();
                } else if cid.is_empty() && !v.sessao.is_empty() {
                    // Tirada da chamada (por outro aparelho, por alguém do servidor...).
                    self.desligar_voz(false);
                    self.encerrar("Chamada encerrada");
                }
            }
            "VOICE_SERVER_UPDATE" => {
                let id = if d["guild_id"].is_null() { s(&d["channel_id"]) } else { s(&d["guild_id"]) };
                let token = s(&d["token"]);
                let endpoint = s(&d["endpoint"]);
                let Some(v) = self.voz.as_ref() else { return };
                if v.guild.as_deref().unwrap_or(&v.canal) != id {
                    return;
                }
                let rodando = v.ordens.is_some();
                if rodando || endpoint.is_empty() {
                    self.trocar_conexao();
                }
                if let Some(v) = self.voz.as_mut() {
                    // Sem servidor: o de antes foi embora, espera o próximo.
                    v.servidor = if endpoint.is_empty() { None } else { Some((token, endpoint)) };
                }
                self.tentar_conectar();
            }
            "CALL_CREATE" | "CALL_UPDATE" => {
                self.ler_vozes(&d["voice_states"]);
                self.atualizar_ao_vivo();
                let cid = s(&d["channel_id"]);
                let tocando = d["ringing"].as_array().into_iter().flatten().any(|u| s(u) == self.eu_id);
                let chave = format!("dm:{cid}");
                let estou = self.voz.as_ref().is_some_and(|v| v.canal == cid);
                if tocando && !estou && !self.chamada.ativa() {
                    let (nome, grupo) = self.dms.iter().find(|x| x.id == cid).map(|x| (x.nome.clone(), x.grupo)).unwrap_or_else(|| ("Discord".into(), false));
                    let quem: Vec<String> = d["voice_states"].as_array().into_iter().flatten().map(|e| self.nome(&s(&e["user_id"]))).collect();
                    self.chamada = Chamada { fase: Fase::Chegando, chave, com: nome, grupo, participantes: quem, discord: true, ..Default::default() };
                    self.publicar_chamada();
                } else if !tocando && self.chamada.fase == Fase::Chegando && self.chamada.chave == chave {
                    // Atendeu em outro aparelho, ou quem ligou desistiu.
                    self.chamada = Chamada::default();
                    self.publicar_chamada();
                }
            }
            "STREAM_CREATE" | "STREAM_UPDATE" => {
                let chave = s(&d["stream_key"]);
                let Some(minha) = self.qual_transmissao(&chave) else { return };
                let Some(t) = self.vaga(minha).as_mut() else { return };
                t.servidor = s(&d["rtc_server_id"]);
                t.canal = s(&d["rtc_channel_id"]);
                self.tentar_transmitir(minha);
            }
            "STREAM_SERVER_UPDATE" => {
                let chave = s(&d["stream_key"]);
                let Some(minha) = self.qual_transmissao(&chave) else { return };
                self.geracao += 1;
                let g = self.geracao;
                let endpoint = s(&d["endpoint"]);
                let Some(t) = self.vaga(minha).as_mut() else { return };
                if let Some(o) = t.ordens.take() {
                    // Trocou de servidor (ou ele foi embora): a conexão velha sai.
                    let _ = o.send(crate::discord_voz::Ordem::Sair);
                }
                t.rede = if endpoint.is_empty() { None } else { Some((s(&d["token"]), endpoint)) };
                t.geracao = g;
                self.tentar_transmitir(minha);
            }
            "STREAM_DELETE" => {
                if self.assistindo.as_ref().is_some_and(|t| t.chave == s(&d["stream_key"])) {
                    // Quem transmitia parou (ou não deu para assistir).
                    self.parar_de_assistir(false);
                    let motivo = s(&d["reason"]);
                    self.chamada.aviso = match motivo.as_str() {
                        "user_requested" | "stream_ended" => String::new(),
                        "stream_full" => "A transmissão está cheia.".into(),
                        "unauthorized" => "Sem permissão para assistir.".into(),
                        outro => format!("A transmissão acabou ({outro})."),
                    };
                    self.publicar_chamada();
                } else if self.transmissao.as_ref().is_some_and(|t| t.chave == s(&d["stream_key"])) {
                    self.parar_transmissao(false);
                    self.chamada.aviso = match s(&d["reason"]).as_str() {
                        "user_requested" | "stream_ended" => String::new(),
                        "unauthorized" => "Sem permissão para transmitir aqui.".into(),
                        "invalid_channel" => "Este canal não aceita transmissão.".into(),
                        outro => format!("A transmissão acabou ({outro})."),
                    };
                    self.publicar_chamada();
                }
            }
            "CALL_DELETE" => {
                let cid = s(&d["channel_id"]);
                let chave = format!("dm:{cid}");
                if self.chamada.fase == Fase::Chegando && self.chamada.chave == chave {
                    self.chamada = Chamada::default();
                    self.publicar_chamada();
                } else if self.voz.as_ref().is_some_and(|v| v.canal == cid) {
                    self.desligar_voz(true);
                    self.encerrar("Chamada encerrada");
                }
            }
            _ => {}
        }
    }

    /// Pede ao Discord para transmitir a tela na chamada em curso.
    fn transmitir(&mut self) {
        let Some(v) = self.voz.as_ref().filter(|v| !v.sessao.is_empty()) else { return };
        let (guild, canal) = (v.guild.clone(), v.canal.clone());
        let chave = match &guild {
            Some(g) => format!("guild:{g}:{canal}:{}", self.eu_id),
            None => format!("call:{canal}:{}", self.eu_id),
        };
        if let Some(tx) = &self.saida_gw {
            let tipo = if guild.is_some() { "guild" } else { "call" };
            let _ = tx.send(json!({"op": 18, "d": {"type": tipo, "guild_id": guild, "channel_id": canal, "preferred_region": null}}).to_string());
            let _ = tx.send(json!({"op": 22, "d": {"stream_key": chave, "paused": false}}).to_string());
        }
        self.geracao += 1;
        self.transmissao = Some(Transmissao { geracao: self.geracao, chave, servidor: String::new(), canal: String::new(), rede: None, ordens: None });
        self.chamada.transmitindo = true;
        self.chamada.aviso.clear();
        self.publicar_chamada();
    }

    /// Com o lugar (STREAM_CREATE) e o servidor (STREAM_SERVER_UPDATE), sobe a conexão
    /// da transmissão: a mesma sessão de voz, mas no servidor e no grupo do DAVE dela.
    fn tentar_transmitir(&mut self, minha: bool) {
        let eu = self.eu_id.parse::<u64>().unwrap_or(0);
        let sessao = self.voz.as_ref().map(|v| v.sessao.clone()).unwrap_or_default();
        let ev = self.ev.clone();
        let Some(t) = self.vaga(minha).as_mut() else { return };
        if t.ordens.is_some() || t.servidor.is_empty() || sessao.is_empty() {
            return;
        }
        let Some((token, endpoint)) = t.rede.clone() else { return };
        let destino = crate::discord_voz::Destino {
            endpoint,
            token,
            sessao,
            servidor: t.servidor.clone(),
            canal: t.canal.clone(),
            eu,
            // O grupo do DAVE da transmissão é o id da sessão de mídia: o do servidor menos 1.
            dave_canal: t.servidor.parse::<u64>().unwrap_or(1).saturating_sub(1),
            transmissao: minha,
            assistir: !minha,
        };
        let (otx, orx) = mpsc::unbounded_channel();
        let (atx, mut arx) = mpsc::unbounded_channel();
        let g = t.geracao;
        tokio::spawn(async move {
            while let Some(a) = arx.recv().await {
                if ev.send(Ev::Transmissao(g, a)).is_err() {
                    break;
                }
            }
        });
        tokio::spawn(crate::discord_voz::rodar(destino, orx, atx, true));
        t.ordens = Some(otx);
    }

    /// De quem é esta chave: `Some(true)` a minha, `Some(false)` a que assisto.
    fn qual_transmissao(&self, chave: &str) -> Option<bool> {
        if self.transmissao.as_ref().is_some_and(|t| t.chave == chave) {
            Some(true)
        } else if self.assistindo.as_ref().is_some_and(|t| t.chave == chave) {
            Some(false)
        } else {
            None
        }
    }

    fn vaga(&mut self, minha: bool) -> &mut Option<Transmissao> {
        if minha { &mut self.transmissao } else { &mut self.assistindo }
    }

    /// Assiste a transmissão de quem está ao vivo na chamada (a primeira, por nome).
    fn assistir(&mut self) {
        let Some(v) = self.voz.as_ref().filter(|v| !v.sessao.is_empty()) else { return };
        let (guild, canal) = (v.guild.clone(), v.canal.clone());
        let mut quem: Vec<&String> = self.ao_vivo.iter().filter(|(u, c)| **c == canal && **u != self.eu_id).map(|(u, _)| u).collect();
        quem.sort_by_key(|u| self.nome(u));
        let Some(uid) = quem.first().map(|u| u.to_string()) else { return };
        let chave = match &guild {
            Some(g) => format!("guild:{g}:{canal}:{uid}"),
            None => format!("call:{canal}:{uid}"),
        };
        if let Some(tx) = &self.saida_gw {
            let _ = tx.send(json!({"op": 20, "d": {"stream_key": chave}}).to_string());
        }
        self.geracao += 1;
        self.assistindo = Some(Transmissao { geracao: self.geracao, chave, servidor: String::new(), canal: String::new(), rede: None, ordens: None });
        self.chamada.assistindo = self.nome(&uid);
        self.chamada.aviso.clear();
        self.publicar_chamada();
    }

    /// Para de assistir; `avisar` também sai da transmissão no Discord.
    fn parar_de_assistir(&mut self, avisar: bool) {
        let Some(t) = self.assistindo.take() else { return };
        if let Some(o) = &t.ordens {
            let _ = o.send(crate::discord_voz::Ordem::Sair);
        }
        if avisar {
            if let Some(tx) = &self.saida_gw {
                let _ = tx.send(json!({"op": 19, "d": {"stream_key": t.chave}}).to_string());
            }
        }
        self.chamada.assistindo.clear();
        self.tela_assistida = false;
        self.recalcular_tela();
    }

    /// Para a transmissão; `avisar` também diz ao Discord que ela acabou.
    fn parar_transmissao(&mut self, avisar: bool) {
        let Some(t) = self.transmissao.take() else { return };
        if let Some(o) = &t.ordens {
            let _ = o.send(crate::discord_voz::Ordem::Sair);
        }
        if avisar {
            if let Some(tx) = &self.saida_gw {
                let _ = tx.send(json!({"op": 19, "d": {"stream_key": t.chave}}).to_string());
            }
        }
        self.chamada.transmitindo = false;
    }

    fn aviso_da_transmissao(&mut self, g: u64, aviso: crate::discord_voz::Aviso) {
        use crate::discord_voz::Aviso;
        if self.assistindo.as_ref().is_some_and(|t| t.geracao == g) {
            match aviso {
                Aviso::Video(ha) => {
                    self.tela_assistida = ha;
                    self.recalcular_tela();
                }
                Aviso::Fim(motivo) => {
                    self.parar_de_assistir(true);
                    self.chamada.aviso = if motivo.is_empty() { String::new() } else { format!("Transmissão: {motivo}") };
                    self.publicar_chamada();
                }
                _ => {}
            }
            return;
        }
        if self.transmissao.as_ref().is_none_or(|t| t.geracao != g) {
            return;
        }
        match aviso {
            Aviso::Camera(Err(e)) => {
                self.parar_transmissao(true);
                self.chamada.aviso = e;
            }
            Aviso::Fim(motivo) => {
                self.parar_transmissao(true);
                self.chamada.aviso = if motivo.is_empty() { String::new() } else { format!("Transmissão: {motivo}") };
            }
            Aviso::Camera(Ok(true)) => self.chamada.aviso.clear(),
            _ => return,
        }
        self.publicar_chamada();
    }

    /// O que a conexão de voz conta.
    async fn aviso_de_voz(&mut self, g: u64, aviso: crate::discord_voz::Aviso) {
        use crate::discord_voz::Aviso;
        let Some(v) = self.voz.as_mut().filter(|v| v.geracao == g) else { return };
        match aviso {
            Aviso::Conectada => {
                if !v.tocou {
                    v.tocou = true;
                    let cid = v.canal.clone();
                    self.tocar(&cid).await;
                }
                if self.chamada.fase == Fase::Conectando {
                    self.chamada.fase = Fase::EmCurso;
                    self.chamada.inicio = Some(std::time::Instant::now());
                }
                self.publicar_chamada();
            }
            Aviso::Entrou(uid) => {
                if uid.to_string() == self.eu_id {
                    return;
                }
                let nome = self.nome(&uid.to_string());
                if !self.chamada.participantes.contains(&nome) {
                    self.chamada.participantes.push(nome);
                }
                if matches!(self.chamada.fase, Fase::Chamando | Fase::Conectando) {
                    self.chamada.fase = Fase::EmCurso;
                    self.chamada.inicio = Some(std::time::Instant::now());
                }
                self.publicar_chamada();
            }
            Aviso::Saiu(uid) => {
                let nome = self.nome(&uid.to_string());
                self.chamada.participantes.retain(|p| *p != nome);
                // Numa DM a dois, quando o outro desliga a chamada acaba aqui também.
                if !self.chamada.grupo && self.chamada.participantes.is_empty() {
                    self.desligar_voz(true);
                    self.encerrar(&format!("{nome} desligou"));
                    return;
                }
                self.publicar_chamada();
            }
            Aviso::Falando { .. } => {}
            Aviso::Video(ha) => {
                self.tela_chamada = ha;
                self.recalcular_tela();
            }
            Aviso::Camera(r) => {
                match r {
                    Ok(ligada) => {
                        self.chamada.camera = ligada;
                        self.chamada.aviso.clear();
                    }
                    Err(e) => {
                        self.chamada.camera = false;
                        self.chamada.aviso = e;
                    }
                }
                // O Discord mostra o ícone de câmera de quem está com ela ligada.
                let (guild, canal) = (v.guild.clone(), v.canal.clone());
                self.estado_de_voz(guild, Some(canal), self.chamada.mudo, self.chamada.camera);
                self.publicar_chamada();
            }
            Aviso::Privacidade(codigo) => eprintln!("discord voz: código de privacidade {codigo}"),
            Aviso::Fim(motivo) => {
                self.desligar_voz(true);
                self.encerrar(if motivo.is_empty() { "Chamada encerrada" } else { &motivo });
            }
        }
    }
}

fn status_pt(st: &str) -> &'static str {
    match st {
        "online" => "Online",
        "idle" => "Ausente",
        "dnd" => "Não perturbe",
        _ => "Offline",
    }
}

fn frase_http(status: u16, o_que: &str) -> String {
    match status {
        401 => "A sessão do Discord expirou: entre de novo.".into(),
        403 => format!("Sem permissão para {o_que} aqui."),
        404 => "Este canal não existe mais.".into(),
        429 => "Devagar: o Discord pediu uma pausa. Tente daqui a pouco.".into(),
        _ => format!("O Discord recusou ({status})."),
    }
}

fn canal(c: &Value) -> Canal {
    Canal {
        id: s(&c["id"]),
        nome: s(&c["name"]),
        tipo: c["type"].as_u64().unwrap_or(0),
        posicao: c["position"].as_i64().unwrap_or(0),
        pai: s(&c["parent_id"]),
        ultima: snow(&c["last_message_id"]),
        sobrescritas: c["permission_overwrites"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|o| (s(&o["id"]), o["type"].as_u64().unwrap_or(0), snow(&o["allow"]), snow(&o["deny"])))
            .collect(),
    }
}

fn servidor(g: &Value) -> Servidor {
    let p = if g["properties"].is_object() { &g["properties"] } else { g };
    Servidor {
        id: s(&g["id"]),
        nome: s(&p["name"]),
        icone: s(&p["icon"]),
        dono: s(&p["owner_id"]),
        cargos: g["roles"].as_array().into_iter().flatten().map(|r| (s(&r["id"]), snow(&r["permissions"]))).collect(),
        meus_cargos: None,
        canais: g["channels"].as_array().into_iter().flatten().map(canal).collect(),
    }
}

/// VIEW_CHANNEL pela regra do Discord: @everyone, cargos, sobrescritas do canal
/// (@everyone, depois cargos somados, depois o membro). Sem saber os cargos,
/// mostra o canal — é melhor um "sem permissão" ao abrir do que sumir com tudo.
fn pode_ver(g: &Servidor, c: &Canal, eu: &str) -> bool {
    let Some(meus) = &g.meus_cargos else { return true };
    if g.dono == eu {
        return true;
    }
    let mut base = g.cargos.get(&g.id).copied().unwrap_or(0);
    for r in meus {
        base |= g.cargos.get(r).copied().unwrap_or(0);
    }
    if base & ADMINISTRATOR != 0 {
        return true;
    }
    let mut p = base;
    if let Some(o) = c.sobrescritas.iter().find(|o| o.0 == g.id) {
        p = (p & !o.3) | o.2;
    }
    let (mut allow, mut deny) = (0, 0);
    for o in c.sobrescritas.iter().filter(|o| o.1 == 0 && meus.contains(&o.0)) {
        allow |= o.2;
        deny |= o.3;
    }
    p = (p & !deny) | allow;
    if let Some(o) = c.sobrescritas.iter().find(|o| o.1 == 1 && o.0 == eu) {
        p = (p & !o.3) | o.2;
    }
    p & VIEW_CHANNEL != 0
}

/* ------------------------------------------------------------------------ */
/* O laço                                                                    */
/* ------------------------------------------------------------------------ */

fn linha_das_fotos(partilha: Arc<Mutex<(u64, Retrato)>>) -> std_mpsc::Sender<Vec<String>> {
    let (tx, rx) = std_mpsc::channel::<Vec<String>>();
    let _ = std::thread::Builder::new().name("vitrine-discord-fotos".into()).spawn(move || {
        let Ok(rt) = tokio::runtime::Builder::new_current_thread().enable_all().build() else { return };
        let raiz = crate::covers::Cache::icons().root().to_path_buf();
        while let Ok(mut lote) = rx.recv() {
            // Junta o que chegou junto, para baixar em paralelo.
            while let Ok(mais) = rx.try_recv() {
                lote.extend(mais);
            }
            for parte in lote.chunks(24) {
                rt.block_on(crate::covers::fetch_and_store(parte, raiz.clone(), crate::covers::ICON_SIDE, crate::covers::ICON_SIDE, |_, _| {}));
                let mut p = partilha.lock().unwrap_or_else(|e| e.into_inner());
                p.1.fotos += 1;
                p.0 += 1;
                drop(p);
                crate::wake::notify();
            }
        }
    });
    tx
}

async fn laco(mut entrada: mpsc::UnboundedReceiver<Comando>, partilha: Arc<Mutex<(u64, Retrato)>>, chamada_partilha: Arc<Mutex<(u64, Chamada)>>) {
    let http = reqwest::Client::builder().timeout(Duration::from_secs(30)).build().unwrap_or_default();
    let (ev_tx, mut ev_rx) = mpsc::unbounded_channel::<Ev>();
    let mut m = Mundo {
        fotos: linha_das_fotos(partilha.clone()),
        partilha,
        r: Retrato::default(),
        token: crate::secrets::load(&arquivo_token()).ok().filter(|t| !t.is_empty()),
        props: Value::Null,
        http,
        eu_id: String::new(),
        usuarios: HashMap::new(),
        status: HashMap::new(),
        servidores: Vec::new(),
        dms: Vec::new(),
        lidas: HashMap::new(),
        aberto: None,
        conversa: String::new(),
        gateway: None,
        qr: None,
        fotos_pedidas: HashSet::new(),
        saida_gw: None,
        ev: ev_tx.clone(),
        voz: None,
        geracao: 0,
        na_voz: HashMap::new(),
        chamada: Chamada::default(),
        chamada_partilha,
        toque: None,
        guardado: Guardado::default(),
        sujo: false,
        lendo: false,
        espiada: Arc::default(),
        transmissao: None,
        assistindo: None,
        ao_vivo: HashMap::new(),
        tela_chamada: false,
        tela_assistida: false,
    };
    // O guardado aparece antes de conectar; com conta salva, a tela nunca mostra o QR.
    if m.token.is_some() {
        m.r.estado = Estado::Conectando;
        m.guardado = crate::secrets::load_large(&arquivo_conversas()).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
        m.r.lista = m.guardado.lista.clone();
        m.r.titulo = "Conversas".into();
    }
    let mut salvar = tokio::time::interval(Duration::from_secs(10));
    salvar.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
    let mut tentativas = 0u32;
    loop {
        tokio::select! {
            c = entrada.recv() => {
                let Some(c) = c else { return };
                match c {
                    Comando::Abrir => {
                        if m.token.is_some() && m.gateway.is_none() {
                            // "Conectando" vai para a tela ANTES de esperar a rede: antes, quem
                            // já estava logado via a tela de entrar pelo QR enquanto isso.
                            m.r.estado = Estado::Conectando;
                            m.publicar();
                            if m.props.is_null() { m.props = propriedades(&m.http).await; }
                            m.ligar_gateway(Duration::ZERO);
                        } else if m.token.is_none() && m.r.estado == Estado::Desconectado {
                            m.publicar();
                        }
                    }
                    Comando::Entrar => {
                        // Um QR já em andamento não recomeça: o A repetido enquanto a tela
                        // ainda não mudou derrubava o QR anterior e gerava outro.
                        let em_andamento = m.qr.as_ref().is_some_and(|q| !q.is_finished());
                        if m.token.is_none() && !em_andamento {
                            m.r.estado = Estado::Gerando;
                            m.r.aviso.clear();
                            m.publicar();
                            if m.props.is_null() { m.props = propriedades(&m.http).await; }
                            m.qr = Some(tokio::spawn(entrar_por_qr(m.http.clone(), m.props.clone(), ev_tx.clone())));
                        }
                    }
                    Comando::Sair => { m.sair(); m.publicar(); }
                    Comando::Item(chave) => {
                        if chave == "voltar" { m.aberto = None; }
                        else if let Some(g) = chave.strip_prefix("g:") { m.aberto = Some(g.to_string()); }
                        m.montar_lista();
                        m.publicar();
                    }
                    Comando::Conversa(chave) => m.abrir_conversa(&chave).await,
                    Comando::Espiar(chave) => m.espiar(&chave),
                    Comando::Enviar { chave, texto } => m.enviar(&chave, &texto).await,
                    Comando::Ligar(chave) => m.ligar(&chave, false),
                    Comando::Atender => {
                        if m.chamada.fase == Fase::Chegando {
                            let chave = m.chamada.chave.clone();
                            m.ligar(&chave, true);
                        }
                    }
                    Comando::Recusar => {
                        if m.chamada.fase == Fase::Chegando {
                            let cid = m.chamada.chave.trim_start_matches("dm:").to_string();
                            m.parar_de_tocar(&cid).await;
                            m.chamada = Chamada::default();
                            m.publicar_chamada();
                        }
                    }
                    Comando::Desligar => {
                        if m.voz.is_some() {
                            let cancelada = m.chamada.fase == Fase::Chamando;
                            m.desligar_voz(true);
                            m.encerrar(if cancelada { "Chamada cancelada" } else { "Chamada encerrada" });
                        }
                    }
                    Comando::Mudo => {
                        if m.voz.is_some() {
                            m.chamada.mudo = !m.chamada.mudo;
                            let mudo = m.chamada.mudo;
                            if let Some(v) = &m.voz {
                                if let Some(o) = &v.ordens { let _ = o.send(crate::discord_voz::Ordem::Mudo(mudo)); }
                                m.estado_de_voz(v.guild.clone(), Some(v.canal.clone()), mudo, m.chamada.camera);
                            }
                            m.publicar_chamada();
                        }
                    }
                    Comando::Camera => {
                        if let Some(o) = m.voz.as_ref().and_then(|v| v.ordens.clone()) {
                            let _ = o.send(crate::discord_voz::Ordem::Camera(!m.chamada.camera));
                        }
                    }
                    Comando::Transmitir => {
                        if m.transmissao.is_some() {
                            m.parar_transmissao(true);
                            m.publicar_chamada();
                        } else {
                            m.transmitir();
                        }
                    }
                    Comando::Assistir => {
                        if m.assistindo.is_some() {
                            m.parar_de_assistir(true);
                            m.publicar_chamada();
                        } else {
                            m.assistir();
                        }
                    }
                }
            }
            _ = salvar.tick() => m.guardar(),
            ev = ev_rx.recv() => {
                let Some(ev) = ev else { continue };
                match ev {
                    Ev::Espiada(cid, lista) => {
                        let mensagens: Option<Vec<Mensagem>> = lista.map(|l| l.iter().rev().map(|x| m.mensagem(x)).collect());
                        if let Some(mensagens) = &mensagens {
                            m.guardar_conversa(&cid, mensagens);
                        }
                        if m.conversa == cid && !m.lendo {
                            if let Some(mensagens) = mensagens {
                                m.r.mensagens = mensagens;
                            }
                            m.r.conversa_carregando = false;
                            m.publicar();
                        }
                    }
                    Ev::Qr(url) => {
                        if let Ok(q) = qrcodegen::QrCode::encode_text(&url, qrcodegen::QrCodeEcc::Medium) {
                            let lado = q.size() as usize;
                            m.r.qr = (0..lado * lado).map(|i| q.get_module((i % lado) as i32, (i / lado) as i32)).collect();
                            m.r.qr_lado = lado;
                            m.r.estado = Estado::Qr;
                        }
                        m.publicar();
                    }
                    Ev::Confirme(nome) => { m.r.estado = Estado::Confirme(nome); m.publicar(); }
                    Ev::QrFim(motivo) => {
                        if m.token.is_none() {
                            m.r.estado = Estado::Desconectado;
                            m.r.qr.clear();
                            m.r.aviso = motivo;
                            m.publicar();
                        }
                    }
                    Ev::Token(t) => {
                        let t = Zeroizing::new(t);
                        let _ = crate::secrets::save_account(&arquivo_token(), t.as_str());
                        m.token = Some(t);
                        m.r.qr.clear();
                        m.r.estado = Estado::Conectando;
                        m.r.aviso.clear();
                        m.ligar_gateway(Duration::ZERO);
                        m.publicar();
                    }
                    Ev::Pronto(d) => {
                        tentativas = 0;
                        m.ler_pronto(&d);
                        m.r.estado = Estado::Pronto;
                        m.r.aviso.clear();
                        m.montar_lista();
                        m.publicar();
                    }
                    Ev::Despacho(t, d) => {
                        if m.despacho(&t, &d) {
                            m.montar_lista();
                            m.publicar();
                        }
                        m.despacho_de_voz(&t, &d).await;
                    }
                    Ev::Voz(g, aviso) => m.aviso_de_voz(g, aviso).await,
                    Ev::Transmissao(g, aviso) => m.aviso_da_transmissao(g, aviso),
                    Ev::LimparChamada(g) => {
                        if g == m.geracao && m.chamada.fase == Fase::Encerrada {
                            m.chamada = Chamada::default();
                            m.publicar_chamada();
                        }
                    }
                    Ev::Caiu(codigo) => {
                        m.gateway = None;
                        match queda(codigo, tentativas) {
                            Queda::Sair => {
                                m.sair();
                                m.r.aviso = "A sessão do Discord expirou: entre de novo pelo QR code.".into();
                                m.publicar();
                            }
                            _ if m.token.is_none() => {}
                            // O Discord pediu: reconecta sem aviso e sem tirar a lista da tela.
                            Queda::Rotina(espera) => m.ligar_gateway(espera),
                            Queda::Falha(espera) => {
                                tentativas += 1;
                                m.r.estado = Estado::Conectando;
                                m.r.aviso = "Reconectando ao Discord...".into();
                                m.publicar();
                                m.ligar_gateway(espera);
                            }
                        }
                    }
                }
            }
        }
    }
}

/* ------------------------------------------------------------------------ */
/* O gateway                                                                 */
/* ------------------------------------------------------------------------ */

/// Códigos internos de `Ev::Caiu`: o Discord pediu reconexão (op 7) ou disse que a
/// sessão não vale mais (op 9). Os dois são rotina: acontecem com a conta em ordem.
const RECONECTAR: u16 = 4900;
const SESSAO_INVALIDA: u16 = 4901;

/// O que fazer quando o gateway cai.
#[derive(Debug, PartialEq)]
enum Queda {
    /// O token não vale mais (4004): sai da conta.
    Sair,
    /// O Discord pediu: reconecta logo, sem aviso na tela.
    Rotina(Duration),
    /// Caiu de verdade (rede, sem resposta): avisa e espera cada vez mais, até 1 min.
    Falha(Duration),
}

fn queda(codigo: Option<u16>, tentativas: u32) -> Queda {
    match codigo {
        Some(4004) => Queda::Sair,
        Some(RECONECTAR) => Queda::Rotina(Duration::ZERO),
        // A documentação pede de 1 a 5 s antes de identificar de novo.
        Some(SESSAO_INVALIDA) => Queda::Rotina(Duration::from_millis(1000 + rand::random::<u64>() % 4000)),
        _ => Queda::Falha(Duration::from_secs((2u64 << (tentativas + 1).min(5)).min(60))),
    }
}

async fn gateway(token: Zeroizing<String>, props: Value, ev: mpsc::UnboundedSender<Ev>, mut saida: mpsc::UnboundedReceiver<String>) {
    let Ok(mut pedido) = "wss://gateway.discord.gg/?v=9&encoding=json".into_client_request() else { return };
    pedido.headers_mut().insert("User-Agent", UA.parse().unwrap());
    pedido.headers_mut().insert("Origin", "https://discord.com".parse().unwrap());
    let Ok((ws, _)) = tokio_tungstenite::connect_async(pedido).await else {
        let _ = ev.send(Ev::Caiu(None));
        return;
    };
    let (mut tx, mut rx) = ws.split();
    let mut seq: Option<u64> = None;
    let mut intervalo = Duration::from_millis(41_250);
    let mut proxima = tokio::time::Instant::now() + Duration::from_secs(3600);
    let mut ack = true;
    loop {
        tokio::select! {
            msg = rx.next() => {
                let texto = match msg {
                    Some(Ok(Message::Text(t))) => t,
                    Some(Ok(Message::Close(f))) => { let _ = ev.send(Ev::Caiu(f.map(|f| u16::from(f.code)))); return; }
                    Some(Ok(_)) => continue,
                    _ => { let _ = ev.send(Ev::Caiu(None)); return; }
                };
                let Ok(v) = serde_json::from_str::<Value>(&texto) else { continue };
                if let Some(n) = v["s"].as_u64() { seq = Some(n); }
                match v["op"].as_u64() {
                    Some(10) => {
                        intervalo = Duration::from_millis(v["d"]["heartbeat_interval"].as_u64().unwrap_or(41_250));
                        proxima = tokio::time::Instant::now() + intervalo.mul_f64(rand::random::<f64>());
                        let identify = json!({"op": 2, "d": {
                            "token": token.as_str(), "capabilities": 0, "properties": props,
                            "presence": {"status": "unknown", "since": 0, "activities": [], "afk": false},
                            "compress": false, "client_state": {"guild_versions": {}}
                        }});
                        if tx.send(Message::Text(identify.to_string())).await.is_err() { let _ = ev.send(Ev::Caiu(None)); return; }
                    }
                    Some(11) => ack = true,
                    Some(1) => { let _ = tx.send(Message::Text(json!({"op": 1, "d": seq}).to_string())).await; }
                    // Pedido de reconexão (7) e sessão inválida (9) são rotina, não queda.
                    Some(7) => { let _ = ev.send(Ev::Caiu(Some(RECONECTAR))); return; }
                    Some(9) => { let _ = ev.send(Ev::Caiu(Some(SESSAO_INVALIDA))); return; }
                    Some(0) => {
                        let t = s(&v["t"]);
                        let d = v["d"].clone();
                        let _ = ev.send(if t == "READY" { Ev::Pronto(d) } else { Ev::Despacho(t, d) });
                    }
                    _ => {}
                }
            }
            Some(texto) = saida.recv() => {
                if tx.send(Message::Text(texto)).await.is_err() { let _ = ev.send(Ev::Caiu(None)); return; }
            }
            _ = tokio::time::sleep_until(proxima) => {
                if !ack { let _ = ev.send(Ev::Caiu(None)); return; }
                ack = false;
                if tx.send(Message::Text(json!({"op": 1, "d": seq}).to_string())).await.is_err() { let _ = ev.send(Ev::Caiu(None)); return; }
                proxima = tokio::time::Instant::now() + intervalo;
            }
        }
    }
}

/* ------------------------------------------------------------------------ */
/* Entrar pelo QR code (autenticação remota v2)                              */
/* ------------------------------------------------------------------------ */

async fn entrar_por_qr(http: reqwest::Client, props: Value, ev: mpsc::UnboundedSender<Ev>) {
    let fim = match qr_sessao(&http, &props, &ev).await {
        Ok(()) => return,
        Err(e) => e,
    };
    let _ = ev.send(Ev::QrFim(fim));
}

fn b64url(bytes: &[u8]) -> String {
    use base64::Engine;
    base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(bytes)
}

fn decifrar(chave: &rsa::RsaPrivateKey, b64: &str) -> Result<Vec<u8>, String> {
    use base64::Engine;
    let bytes = base64::engine::general_purpose::STANDARD.decode(b64).map_err(|_| "resposta ilegível do Discord")?;
    chave.decrypt(rsa::Oaep::new::<sha2::Sha256>(), &bytes).map_err(|_| "não deu para decifrar a resposta do Discord".to_string())
}

async fn qr_sessao(http: &reqwest::Client, props: &Value, ev: &mpsc::UnboundedSender<Ev>) -> Result<(), String> {
    use base64::Engine;
    use rsa::pkcs8::EncodePublicKey;
    use sha2::Digest;
    let chave = tokio::task::spawn_blocking(|| rsa::RsaPrivateKey::new(&mut rand::rngs::OsRng, 2048))
        .await
        .map_err(|e| e.to_string())?
        .map_err(|e| e.to_string())?;
    let spki = chave.to_public_key().to_public_key_der().map_err(|e| e.to_string())?;
    let spki = spki.as_bytes().to_vec();
    let mut pedido = "wss://remote-auth-gateway.discord.gg/?v=2".into_client_request().map_err(|e| e.to_string())?;
    pedido.headers_mut().insert("Origin", "https://discord.com".parse().unwrap());
    pedido.headers_mut().insert("User-Agent", UA.parse().unwrap());
    let (ws, _) = tokio_tungstenite::connect_async(pedido).await.map_err(|_| "Sem conexão com o Discord.".to_string())?;
    let (mut tx, mut rx) = ws.split();
    let mut intervalo = Duration::from_secs(40);
    let mut proxima = tokio::time::Instant::now() + Duration::from_secs(3600);
    loop {
        tokio::select! {
            msg = rx.next() => {
                let texto = match msg {
                    Some(Ok(Message::Text(t))) => t,
                    Some(Ok(Message::Close(f))) => {
                        return Err(match f.map(|f| u16::from(f.code)) {
                            Some(4003) => "O QR code expirou: aperte A para gerar outro.".into(),
                            _ => "O Discord encerrou o login: aperte A para tentar de novo.".into(),
                        });
                    }
                    Some(Ok(_)) => continue,
                    _ => return Err("A conexão com o Discord caiu: aperte A para tentar de novo.".into()),
                };
                let v: Value = serde_json::from_str(&texto).unwrap_or(Value::Null);
                match v["op"].as_str().unwrap_or("") {
                    "hello" => {
                        intervalo = Duration::from_millis(v["heartbeat_interval"].as_u64().unwrap_or(40_000));
                        proxima = tokio::time::Instant::now() + intervalo;
                        let init = json!({"op": "init", "encoded_public_key": base64::engine::general_purpose::STANDARD.encode(&spki)});
                        tx.send(Message::Text(init.to_string())).await.map_err(|e| e.to_string())?;
                    }
                    "nonce_proof" => {
                        let nonce = decifrar(&chave, &s(&v["encrypted_nonce"]))?;
                        let prova = json!({"op": "nonce_proof", "nonce": b64url(&nonce)});
                        tx.send(Message::Text(prova.to_string())).await.map_err(|e| e.to_string())?;
                    }
                    "pending_remote_init" => {
                        let digital = s(&v["fingerprint"]);
                        if digital != b64url(&sha2::Sha256::digest(&spki)[..]) {
                            return Err("A resposta do Discord não confere: aperte A para tentar de novo.".into());
                        }
                        let _ = ev.send(Ev::Qr(format!("https://discord.com/ra/{digital}")));
                    }
                    "pending_ticket" => {
                        let dados = decifrar(&chave, &s(&v["encrypted_user_payload"]))?;
                        let texto = String::from_utf8_lossy(&dados).to_string();
                        let nome = texto.rsplit(':').next().unwrap_or("").to_string();
                        let _ = ev.send(Ev::Confirme(nome));
                    }
                    "pending_login" => {
                        let ticket = s(&v["ticket"]);
                        let props64 = base64::engine::general_purpose::STANDARD.encode(props.to_string());
                        let r = http
                            .post(format!("{API}/users/@me/remote-auth/login"))
                            .header("User-Agent", UA)
                            .header("X-Super-Properties", props64)
                            .header("Origin", "https://discord.com")
                            .header("Referer", "https://discord.com/login")
                            .json(&json!({"ticket": ticket}))
                            .send()
                            .await
                            .map_err(|_| "Sem conexão com o Discord.".to_string())?;
                        let status = r.status();
                        let corpo: Value = r.json().await.unwrap_or(Value::Null);
                        if !status.is_success() {
                            return Err(if corpo["captcha_key"].is_array() || corpo["captcha_sitekey"].is_string() {
                                "O Discord pediu uma verificação (captcha). Tente de novo mais tarde.".into()
                            } else {
                                format!("O Discord recusou o login ({}).", status.as_u16())
                            });
                        }
                        let token = decifrar(&chave, &s(&corpo["encrypted_token"]))?;
                        let _ = ev.send(Ev::Token(String::from_utf8_lossy(&token).to_string()));
                        return Ok(());
                    }
                    "cancel" => return Err("O login foi cancelado no celular.".into()),
                    _ => {}
                }
            }
            _ = tokio::time::sleep_until(proxima) => {
                tx.send(Message::Text(json!({"op": "heartbeat"}).to_string())).await.map_err(|e| e.to_string())?;
                proxima = tokio::time::Instant::now() + intervalo;
            }
        }
    }
}

#[cfg(test)]
mod tests {

    #[test]
    fn reconexao_pedida_pelo_discord_nao_e_queda() {
        assert_eq!(queda(Some(4004), 0), Queda::Sair);
        assert_eq!(queda(Some(RECONECTAR), 3), Queda::Rotina(Duration::ZERO));
        match queda(Some(SESSAO_INVALIDA), 0) {
            Queda::Rotina(d) => assert!(d >= Duration::from_secs(1) && d < Duration::from_secs(5)),
            q => panic!("{q:?}"),
        }
        assert_eq!(queda(None, 0), Queda::Falha(Duration::from_secs(4)));
        assert_eq!(queda(Some(1006), 9), Queda::Falha(Duration::from_secs(60)), "teto de 1 min");
    }

    #[test]
    fn espiar_mostra_o_guardado_e_nao_marca_como_lida() {
        let (mut m, _ev) = mundo_de_teste();
        m.eu_id = "1".into();
        let guardadas = vec![Mensagem { texto: "guardada".into(), ..Default::default() }];
        m.guardar_conversa("20", &guardadas);
        m.espiar("dm:20");
        assert_eq!(m.r.conversa_com, "dm:20");
        assert_eq!(m.r.mensagens, guardadas, "o guardado aparece na hora");
        assert!(!m.r.conversa_carregando);
        m.despacho("MESSAGE_CREATE", &json!({"channel_id": "20", "id": "100", "author": {"id": "2", "username": "ana"}, "content": "nova"}));
        assert_eq!(m.r.mensagens.len(), 2);
        assert!(!m.lidas.contains_key("20"), "a espiada não conta como lida");
        assert_eq!(m.guardado.conversas["20"].1.len(), 2, "a nova entra no guardado");
        // O mesmo evento de novo (a mensagem já veio na lista baixada): não duplica.
        m.despacho("MESSAGE_CREATE", &json!({"channel_id": "20", "id": "100", "author": {"id": "2", "username": "ana"}, "content": "nova"}));
        assert_eq!(m.r.mensagens.len(), 2, "a mesma mensagem não aparece duas vezes");
        assert_eq!(m.guardado.conversas["20"].1.len(), 2);
        let json = serde_json::to_vec(&m.guardado).unwrap();
        let volta: Guardado = serde_json::from_slice(&json).unwrap();
        assert_eq!(volta.conversas["20"].1[1].texto, "nova");
    }
    use super::*;

    fn sv(cargos: &[(&str, u64)], meus: &[&str]) -> Servidor {
        Servidor {
            id: "g".into(),
            cargos: cargos.iter().map(|(a, b)| (a.to_string(), *b)).collect(),
            meus_cargos: Some(meus.iter().map(|x| x.to_string()).collect()),
            ..Default::default()
        }
    }

    #[test]
    fn permissao_de_ver_segue_a_ordem_do_discord() {
        let g = sv(&[("g", VIEW_CHANNEL), ("mod", 0)], &["mod"]);
        let livre = Canal::default();
        assert!(pode_ver(&g, &livre, "eu"));
        // @everyone negado, cargo liberado: vê.
        let fechado = Canal { sobrescritas: vec![("g".into(), 0, 0, VIEW_CHANNEL), ("mod".into(), 0, VIEW_CHANNEL, 0)], ..Default::default() };
        assert!(pode_ver(&g, &fechado, "eu"));
        // Sem o cargo: não vê.
        let g2 = sv(&[("g", VIEW_CHANNEL)], &[]);
        assert!(!pode_ver(&g2, &fechado, "eu"));
        // Sobrescrita do membro ganha de tudo.
        let meu = Canal { sobrescritas: vec![("g".into(), 0, 0, VIEW_CHANNEL), ("eu".into(), 1, VIEW_CHANNEL, 0)], ..Default::default() };
        assert!(pode_ver(&g2, &meu, "eu"));
        // Administrador vê tudo; cargos desconhecidos mostram o canal.
        assert!(pode_ver(&sv(&[("g", 0), ("adm", ADMINISTRATOR)], &["adm"]), &fechado, "eu"));
        assert!(pode_ver(&Servidor::default(), &fechado, "eu"));
    }

    fn mundo_de_teste() -> (Mundo, mpsc::UnboundedReceiver<Ev>) {
        let (tx, _rx) = std_mpsc::channel();
        let (ev, ev_rx) = mpsc::unbounded_channel();
        let m = Mundo {
            partilha: Arc::default(),
            r: Retrato::default(),
            token: None,
            http: reqwest::Client::new(),
            props: Value::Null,
            eu_id: String::new(),
            usuarios: HashMap::new(),
            status: HashMap::new(),
            servidores: Vec::new(),
            dms: Vec::new(),
            lidas: HashMap::new(),
            aberto: None,
            conversa: String::new(),
            gateway: None,
            qr: None,
            fotos: tx,
            fotos_pedidas: HashSet::new(),
            saida_gw: None,
            ev,
            voz: None,
            geracao: 0,
            na_voz: HashMap::new(),
            chamada: Chamada::default(),
            chamada_partilha: Arc::default(),
            toque: None,
            guardado: Guardado::default(),
            sujo: false,
            lendo: false,
            espiada: Arc::default(),
            transmissao: None,
            assistindo: None,
            ao_vivo: HashMap::new(),
            tela_chamada: false,
            tela_assistida: false,
        };
        (m, ev_rx)
    }

    #[test]
    fn ready_nas_duas_formas_vira_a_mesma_lista() {
        let (mut m, _ev) = mundo_de_teste();
        let ready = json!({
            "user": {"id": "1", "username": "eu"},
            "users": [{"id": "2", "username": "ana", "global_name": "Ana"}],
            "guilds": [{"id": "9", "properties": {"name": "Servidor", "owner_id": "5"},
                "roles": [{"id": "9", "permissions": "1024"}],
                "channels": [{"id": "10", "type": 4, "name": "Geral", "position": 0},
                             {"id": "11", "type": 0, "name": "chat", "position": 1, "parent_id": "10", "last_message_id": "50"},
                             {"id": "12", "type": 2, "name": "voz", "position": 2}],
                "voice_states": [{"user_id": "2", "channel_id": "12"}]}],
            "merged_members": [[{"user_id": "1", "roles": []}]],
            "private_channels": [{"id": "20", "type": 1, "recipient_ids": ["2"], "last_message_id": "99"}],
            "read_state": {"entries": [{"id": "20", "last_message_id": "90"}, {"id": "11", "last_message_id": "50"}]}
        });
        m.ler_pronto(&ready);
        m.montar_lista();
        assert_eq!(m.r.lista.len(), 2);
        assert_eq!(m.r.lista[0].gamertag, "Ana");
        assert!(m.r.lista[0].nao_lida, "mensagem 99 depois da lida 90");
        assert_eq!(m.r.lista[1].xuid, "g:9");
        m.aberto = Some("9".into());
        m.montar_lista();
        let nomes: Vec<_> = m.r.lista.iter().map(|p| p.gamertag.as_str()).collect();
        // Sem categoria vem antes, como no Discord.
        assert_eq!(nomes, ["Voltar às conversas", "voz", "# chat"]);
        assert_eq!(m.r.lista[2].presenca, "Geral");
        assert!(!m.r.lista[2].nao_lida);
        assert_eq!(m.r.lista[1].xuid, "v:12");
        assert_eq!(m.r.lista[1].presenca, "Canal de voz · 1 pessoa");
    }

    /// Ligar pede a voz ao gateway (opcode 4); a chamada que chega toca; desligar
    /// sai do canal.
    #[test]
    fn chamada_pelo_gateway() {
        let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        rt.block_on(async {
            let (mut m, _ev) = mundo_de_teste();
            let (gw, mut gw_rx) = mpsc::unbounded_channel::<String>();
            m.saida_gw = Some(gw);
            m.ler_pronto(&json!({
                "user": {"id": "1", "username": "eu"},
                "users": [{"id": "2", "username": "ana", "global_name": "Ana"}],
                "private_channels": [{"id": "20", "type": 1, "recipient_ids": ["2"]}],
            }));
            m.r.estado = Estado::Pronto;

            m.ligar("dm:20", false);
            let op: Value = serde_json::from_str(&gw_rx.try_recv().unwrap()).unwrap();
            assert_eq!(op["op"], 4);
            assert_eq!(op["d"]["channel_id"], "20");
            assert!(op["d"]["guild_id"].is_null());
            assert_eq!(m.chamada.fase, Fase::Chamando);
            assert_eq!(m.chamada.com, "Ana");
            assert!(m.chamada.discord);

            // A sessão chega antes do servidor de voz: ainda não conecta.
            m.despacho_de_voz("VOICE_STATE_UPDATE", &json!({"user_id": "1", "channel_id": "20", "session_id": "s1"})).await;
            assert!(m.voz.as_ref().unwrap().ordens.is_none());
            m.despacho_de_voz("VOICE_SERVER_UPDATE", &json!({"channel_id": "20", "guild_id": null, "token": "t", "endpoint": "127.0.0.1:9"})).await;
            assert!(m.voz.as_ref().unwrap().ordens.is_some(), "com sessão e servidor, a voz sobe");

            m.desligar_voz(true);
            m.encerrar("Chamada encerrada");
            let op: Value = serde_json::from_str(&gw_rx.try_recv().unwrap()).unwrap();
            assert!(op["d"]["channel_id"].is_null());
            assert_eq!(m.chamada.fase, Fase::Encerrada);

            // Alguém liga: a chamada toca; atendida em outro aparelho, some.
            m.chamada = Chamada::default();
            m.despacho_de_voz("CALL_CREATE", &json!({"channel_id": "20", "ringing": ["1"], "voice_states": [{"user_id": "2"}]})).await;
            assert_eq!(m.chamada.fase, Fase::Chegando);
            assert_eq!(m.chamada.chave, "dm:20");
            assert_eq!(m.chamada.participantes, ["Ana"]);
            m.despacho_de_voz("CALL_UPDATE", &json!({"channel_id": "20", "ringing": []})).await;
            assert_eq!(m.chamada.fase, Fase::Nenhuma);
        });
    }

    /// Transmitir a tela: pede ao gateway (18 e 22), sobe com STREAM_CREATE e
    /// STREAM_SERVER_UPDATE, e para quando o Discord apaga a transmissão.
    #[test]
    fn transmissao_pelo_gateway() {
        let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        rt.block_on(async {
            let (mut m, _ev) = mundo_de_teste();
            let (gw, mut gw_rx) = mpsc::unbounded_channel::<String>();
            m.saida_gw = Some(gw);
            m.eu_id = "1".into();
            m.r.estado = Estado::Pronto;
            m.geracao = 1;
            m.voz = Some(VozAtiva { geracao: 1, guild: None, canal: "20".into(), sessao: "s1".into(), servidor: None, ordens: None, tocou: true });

            m.transmitir();
            let op: Value = serde_json::from_str(&gw_rx.try_recv().unwrap()).unwrap();
            assert_eq!(op["op"], 18);
            assert_eq!(op["d"]["type"], "call");
            assert_eq!(op["d"]["channel_id"], "20");
            let op: Value = serde_json::from_str(&gw_rx.try_recv().unwrap()).unwrap();
            assert_eq!((op["op"].as_u64(), op["d"]["stream_key"].as_str()), (Some(22), Some("call:20:1")));
            assert!(m.chamada.transmitindo);

            // De outra pessoa: não mexe.
            m.despacho_de_voz("STREAM_CREATE", &json!({"stream_key": "call:20:9", "rtc_server_id": "500", "rtc_channel_id": "501"})).await;
            assert!(m.transmissao.as_ref().unwrap().servidor.is_empty());
            m.despacho_de_voz("STREAM_CREATE", &json!({"stream_key": "call:20:1", "rtc_server_id": "500", "rtc_channel_id": "501"})).await;
            assert!(m.transmissao.as_ref().unwrap().ordens.is_none(), "falta o servidor de voz");
            m.despacho_de_voz("STREAM_SERVER_UPDATE", &json!({"stream_key": "call:20:1", "token": "t", "endpoint": "127.0.0.1:9"})).await;
            assert!(m.transmissao.as_ref().unwrap().ordens.is_some(), "a conexão da transmissão sobe");

            m.despacho_de_voz("STREAM_DELETE", &json!({"stream_key": "call:20:1", "reason": "unauthorized"})).await;
            assert!(m.transmissao.is_none());
            assert!(!m.chamada.transmitindo);
            assert_eq!(m.chamada.aviso, "Sem permissão para transmitir aqui.");
        });
    }

    /// Assistir: quem entra ao vivo aparece na chamada; LT pede a transmissão dele
    /// (opcode 20) e a conexão sobe com STREAM_CREATE e STREAM_SERVER_UPDATE.
    #[test]
    fn assistir_pelo_gateway() {
        let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        rt.block_on(async {
            let (mut m, _ev) = mundo_de_teste();
            let (gw, mut gw_rx) = mpsc::unbounded_channel::<String>();
            m.saida_gw = Some(gw);
            m.eu_id = "1".into();
            m.usuarios.insert("2".into(), Usuario { nome: "Ana".into(), avatar: String::new() });
            m.voz = Some(VozAtiva { geracao: 1, guild: None, canal: "20".into(), sessao: "s1".into(), servidor: None, ordens: None, tocou: true });

            m.despacho_de_voz("VOICE_STATE_UPDATE", &json!({"user_id": "2", "channel_id": "20", "self_stream": true})).await;
            assert_eq!(m.chamada.ao_vivo, ["Ana"]);
            m.assistir();
            let op: Value = serde_json::from_str(&gw_rx.try_recv().unwrap()).unwrap();
            assert_eq!((op["op"].as_u64(), op["d"]["stream_key"].as_str()), (Some(20), Some("call:20:2")));
            assert_eq!(m.chamada.assistindo, "Ana");
            m.despacho_de_voz("STREAM_CREATE", &json!({"stream_key": "call:20:2", "rtc_server_id": "700", "rtc_channel_id": "701"})).await;
            m.despacho_de_voz("STREAM_SERVER_UPDATE", &json!({"stream_key": "call:20:2", "token": "t", "endpoint": "127.0.0.1:9"})).await;
            assert!(m.assistindo.as_ref().unwrap().ordens.is_some(), "a conexão de quem assiste sobe");
            assert!(m.transmissao.is_none(), "não mexe na transmissão desta conta");

            // Ana parou: some da chamada e a transmissão fecha.
            m.despacho_de_voz("VOICE_STATE_UPDATE", &json!({"user_id": "2", "channel_id": "20", "self_stream": false})).await;
            assert!(m.chamada.ao_vivo.is_empty());
            m.despacho_de_voz("STREAM_DELETE", &json!({"stream_key": "call:20:2", "reason": "stream_ended"})).await;
            assert!(m.assistindo.is_none());
            assert!(m.chamada.assistindo.is_empty());
            assert!(m.chamada.aviso.is_empty());
        });
    }

    /// Rede de verdade: chega até o QR e para. `VITRINE_DISCORD_REAL=1`.
    #[test]
    #[ignore = "fala com o Discord de verdade"]
    fn qr_chega_ate_o_codigo() {
        assert!(std::env::var_os("VITRINE_DISCORD_REAL").is_some());
        let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        rt.block_on(async {
            let http = reqwest::Client::new();
            let props = propriedades(&http).await;
            eprintln!("build {}", props["client_build_number"]);
            let (tx, mut rx) = mpsc::unbounded_channel();
            let tarefa = tokio::spawn(entrar_por_qr(http, props, tx));
            let ev = tokio::time::timeout(Duration::from_secs(30), rx.recv()).await.expect("sem resposta").unwrap();
            tarefa.abort();
            match ev {
                Ev::Qr(url) => { eprintln!("QR: {url}"); assert!(url.starts_with("https://discord.com/ra/")); }
                Ev::QrFim(e) => panic!("falhou: {e}"),
                _ => panic!("evento inesperado"),
            }
        });
    }

    #[test]
    fn uuid_tem_o_formato_v4() {
        let u = uuid4();
        assert_eq!(u.len(), 36);
        assert_eq!(&u[14..15], "4");
    }
}
