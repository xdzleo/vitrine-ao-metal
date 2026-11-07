//! O WhatsApp dentro da tela de amigos: conversas e grupos, ao lado do Discord.
//!
//! A REFERÊNCIA É O ZAPFAST (github.com/crmne/zapfast), cliente nativo em Rust
//! que fala o protocolo do WhatsApp Web pela `whatsapp-rust`, sem navegador. A
//! Vitrine usa a mesma biblioteca, na mesma revisão:
//!
//! - ENTRAR PELO QR CODE, como um aparelho conectado: o celular abre Aparelhos
//!   conectados > Conectar um aparelho e lê o código. A sessão (chaves do Signal,
//!   identidade do aparelho) fica no SQLite da biblioteca, na pasta da Vitrine.
//! - O HISTÓRICO chega do celular uma vez, logo depois de parear; as mensagens
//!   novas chegam ao vivo. Como o WhatsApp não manda o histórico de novo, as
//!   conversas ficam guardadas aqui, cifradas com DPAPI só para este usuário do
//!   Windows — sem isso, a lista nasceria vazia a cada vez que a Vitrine abre.
//! - ENVIAR é texto. Mídia aparece como "[Foto]", "[Áudio]"..., com a legenda.
//! - CHAMADAS DE VOZ, a dois e em grupo, pela fachada `client.voip()` da
//!   biblioteca: ela cuida da sinalização, da chave da chamada, do relay e do
//!   codec; a Vitrine entrega o microfone e o alto-falante (`whatsapp_audio`),
//!   toca o toque e avisa (`notificacoes`). Vídeo fica de fora: uma chamada de
//!   vídeo é atendida só com voz.
//!
//! SÓ O QUE A PESSOA FAZ: nada é enviado sem um aperto de botão, e a confirmação
//! de leitura só sai quando a conversa é aberta. Cliente não oficial pode ir
//! contra os termos do WhatsApp; a tela avisa antes do QR.
use crate::discord::{Estado, Retrato};
use crate::xbox_social::{Mensagem, Pessoa};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::sync::mpsc;
use whatsapp_rust::prelude::*;
use whatsapp_rust::voip::{CallEvent, CallHandle};
use whatsapp_rust::wacore::types::call::{CallAction, IncomingCall};
use crate::whatsapp_audio as som;

pub const LIMITE_MENSAGEM: usize = 4096;
/// Quantas mensagens cada conversa guarda, e quantas conversas a lista mostra.
const POR_CONVERSA: usize = 120;
const CONVERSAS: usize = 300;

pub enum Comando {
    /// A aba abriu: conecta se já há aparelho pareado.
    Abrir,
    /// A aba fechou: novas mensagens voltam a contar como não lidas.
    Fechar,
    /// Gera o QR para parear.
    Entrar,
    /// Desconecta este aparelho do WhatsApp e apaga o que está aqui.
    Sair,
    /// Abre a conversa (o JID) e marca como lida.
    Conversa(String),
    Enviar { chave: String, texto: String },
    /// Liga para a conversa (pessoa ou grupo).
    Ligar(String),
    Atender,
    Recusar,
    /// Desliga a chamada em curso, ou cancela a que está chamando.
    Desligar,
    /// Liga ou desliga o microfone.
    Mudo,
}

/// Em que pé está a chamada.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Fase {
    #[default]
    Nenhuma,
    /// Alguém está ligando.
    Chegando,
    /// Esta conta ligou e espera atenderem.
    Chamando,
    /// Atendida, o áudio ainda conectando.
    Conectando,
    EmCurso,
    /// Acabou há pouco: a tela mostra o motivo por uns segundos.
    Encerrada,
}

/// A chamada, como a tela a desenha.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Chamada {
    pub fase: Fase,
    /// O id da chamada no WhatsApp.
    pub id: String,
    /// A conversa (pessoa ou grupo).
    pub chave: String,
    pub com: String,
    pub grupo: bool,
    /// Esta conta que ligou.
    pub minha: bool,
    /// Chegou como vídeo (atendida só com voz).
    pub video: bool,
    pub mudo: bool,
    pub inicio: Option<std::time::Instant>,
    /// Quem está na chamada em grupo, além desta conta.
    pub participantes: Vec<String>,
    pub aviso: String,
}

impl Chamada {
    pub fn ativa(&self) -> bool {
        !matches!(self.fase, Fase::Nenhuma | Fase::Encerrada)
    }
}

/// "02:31", ou "1:02:31" passando de uma hora.
pub fn duracao(d: Duration) -> String {
    let s = d.as_secs();
    if s >= 3600 { format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60) } else { format!("{:02}:{:02}", s / 60, s % 60) }
}

/// O que pede notificação.
#[derive(Clone, Debug, PartialEq)]
pub enum Aviso {
    Mensagem { chave: String, quem: String, texto: String },
    Chamada { quem: String, grupo: bool },
    Perdida { quem: String },
    /// A chamada foi atendida, recusada ou acabou: some com a notificação dela.
    FimDaChamada,
}

pub struct Servico {
    comandos: mpsc::UnboundedSender<Comando>,
    retrato: Arc<Mutex<(u64, Retrato)>>,
    chamada: Arc<Mutex<(u64, Chamada)>>,
    avisos: std::sync::mpsc::Receiver<Aviso>,
}

impl Servico {
    pub fn start() -> Self {
        let (comandos, entrada) = mpsc::unbounded_channel::<Comando>();
        let retrato: Arc<Mutex<(u64, Retrato)>> = Arc::default();
        let chamada: Arc<Mutex<(u64, Chamada)>> = Arc::default();
        let (avisos_tx, avisos) = std::sync::mpsc::channel();
        let compartilhado = retrato.clone();
        let chamada_partilha = chamada.clone();
        let _ = std::thread::Builder::new().name("vitrine-whatsapp".into()).spawn(move || {
            let Ok(rt) = tokio::runtime::Builder::new_multi_thread().worker_threads(3).thread_name("vitrine-whatsapp-rt").enable_all().build() else { return };
            rt.block_on(laco(entrada, compartilhado, chamada_partilha, avisos_tx));
        });
        Self { comandos, retrato, chamada, avisos }
    }

    pub fn poll_chamada(&self, visto: &mut u64) -> Option<Chamada> {
        let r = self.chamada.lock().unwrap_or_else(|e| e.into_inner());
        if r.0 == *visto {
            return None;
        }
        *visto = r.0;
        Some(r.1.clone())
    }

    /// O próximo pedido de notificação.
    pub fn aviso(&self) -> Option<Aviso> {
        self.avisos.try_recv().ok()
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
/* O que fica guardado                                                      */
/* ------------------------------------------------------------------------ */

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
struct Msg {
    id: String,
    texto: String,
    minha: bool,
    /// Segundos Unix.
    ts: u64,
    /// O nome de quem escreveu, nos grupos.
    autor: String,
    /// O JID de quem escreveu: a confirmação de leitura de grupo vai por ele.
    de: String,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
struct Chat {
    nome: String,
    grupo: bool,
    ts: u64,
    nao_lidas: u32,
    msgs: Vec<Msg>,
    /// Silenciada no celular até este instante (segundos Unix): não notifica.
    #[serde(default)]
    silenciada_ate: u64,
}

#[derive(Default, Serialize, Deserialize)]
struct Arquivo {
    /// O nome desta conta; vazio enquanto não pareou.
    eu: String,
    /// Os nomes que as pessoas puseram no próprio perfil, por JID.
    nomes: HashMap<String, String>,
    chats: HashMap<String, Chat>,
}

fn pasta() -> PathBuf {
    crate::emulators::directory().join("whatsapp")
}
fn arquivo_sessao() -> PathBuf {
    pasta().join("sessao.db")
}
fn arquivo_conversas() -> PathBuf {
    pasta().join("conversas.dpapi")
}

fn ler_arquivo() -> Arquivo {
    crate::secrets::load_large(&arquivo_conversas())
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default()
}

/// Apaga a sessão e as conversas: o aparelho deixou de existir para o WhatsApp.
fn apagar_tudo() {
    let _ = std::fs::remove_dir_all(pasta());
}

/* ------------------------------------------------------------------------ */
/* O que a biblioteca conta                                                 */
/* ------------------------------------------------------------------------ */

enum Ev {
    Qr(String),
    QrFim,
    Pareou,
    Conectou(String),
    Caiu(String),
    Desconectado(String),
    Mensagens(Vec<(String, Msg, String)>),
    Historico(Vec<(String, Chat)>, Vec<(String, String)>),
    NomeGrupo(String, String),
    Enviada(String, Result<String, String>),
    /// Uma chamada chegando.
    Oferta(Box<IncomingCall>),
    /// A chamada que tocava parou: (id, atendida em outro aparelho).
    OfertaAcabou(String, bool),
    /// Chamada perdida com a Vitrine fechada (chega na reconexão).
    Perdida(String),
    /// A chamada começou (atendida ou feita): a alça e o alto-falante dela.
    Comecou(Arc<CallHandle>, async_channel::Sender<Vec<i16>>),
    Falhou(String),
    /// O áudio conectou (a outra ponta atendeu).
    Conectada(String),
    Participantes(String, Vec<String>),
    Acabou(String),
    /// Tirar da tela a chamada encerrada, se nada mudou desde então.
    Limpar(u64),
}

/// O que dizer de uma mensagem: o texto, ou o tipo da mídia com a legenda. `None`
/// para o que não é conversa (reação, edição, chave de grupo...).
fn texto_de(m: &wa::Message) -> Option<String> {
    if let Some(t) = m.text_content().filter(|t| !t.trim().is_empty()) {
        return Some(t.to_string());
    }
    let b = m.get_base_message();
    let tipo = if b.image_message.is_set() {
        "Foto"
    } else if b.video_message.is_set() {
        "Vídeo"
    } else if b.audio_message.is_set() {
        "Áudio"
    } else if b.document_message.is_set() {
        "Documento"
    } else if b.sticker_message.is_set() {
        "Figurinha"
    } else if b.location_message.is_set() || b.live_location_message.is_set() {
        "Localização"
    } else if b.contact_message.is_set() || b.contacts_array_message.is_set() {
        "Contato"
    } else if b.poll_creation_message.is_set() || b.poll_creation_message_v2.is_set() || b.poll_creation_message_v3.is_set() {
        "Enquete"
    } else {
        return None;
    };
    Some(match m.get_caption().filter(|c| !c.trim().is_empty()) {
        Some(c) => format!("[{tipo}] {c}"),
        None => format!("[{tipo}]"),
    })
}

/// Status, listas de transmissão e canais não são conversa.
fn conversa_valida(jid: &str) -> bool {
    !jid.is_empty() && !jid.ends_with("@broadcast") && !jid.ends_with("@newsletter")
}

fn eh_grupo(jid: &str) -> bool {
    jid.ends_with("@g.us")
}

/// "5511987654321@s.whatsapp.net" → "+55 11 98765-4321"; o que não for número fica vazio.
fn numero(jid: &str) -> String {
    let (user, server) = jid.split_once('@').unwrap_or((jid, ""));
    let user = user.split([':', '.']).next().unwrap_or(user);
    if server != "s.whatsapp.net" || !user.bytes().all(|b| b.is_ascii_digit()) || user.len() < 8 {
        return String::new();
    }
    if user.len() == 13 && user.starts_with("55") {
        return format!("+55 {} {}-{}", &user[2..4], &user[4..9], &user[9..]);
    }
    if user.len() == 12 && user.starts_with("55") {
        return format!("+55 {} {}-{}", &user[2..4], &user[4..8], &user[8..]);
    }
    format!("+{user}")
}

/// Segundos Unix → "2026-11-07T17:32", o formato que `hora_local` lê.
fn iso(ts: u64) -> String {
    let dias = (ts / 86_400) as i64;
    let resto = ts % 86_400;
    // Dias desde 1970 → data civil (Howard Hinnant).
    let z = dias + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let dia = doy - (153 * mp + 2) / 5 + 1;
    let mes = if mp < 10 { mp + 3 } else { mp - 9 };
    let ano = yoe + era * 400 + i64::from(mes <= 2);
    format!("{ano:04}-{mes:02}-{dia:02}T{:02}:{:02}", resto / 3600, resto % 3600 / 60)
}

fn agora() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

/// Lê um lote do histórico: as conversas e os nomes de perfil.
fn ler_historico(h: &wa::HistorySync) -> (Vec<(String, Chat)>, Vec<(String, String)>) {
    let mut chats = Vec::new();
    for c in &h.conversations {
        let id = c.id.clone();
        if !conversa_valida(&id) {
            continue;
        }
        let grupo = eh_grupo(&id);
        let mut msgs: Vec<Msg> = c
            .messages
            .iter()
            .filter_map(|hm| {
                let w = hm.message.as_option()?;
                let texto = texto_de(w.message.as_option()?)?;
                let key = w.key.as_option();
                let minha = key.and_then(|k| k.from_me).unwrap_or(false);
                let de = w.participant.clone().or_else(|| key.and_then(|k| k.participant.clone())).unwrap_or_else(|| id.clone());
                Some(Msg {
                    id: key.and_then(|k| k.id.clone()).unwrap_or_default(),
                    texto,
                    minha,
                    ts: w.message_timestamp.unwrap_or(0),
                    autor: if grupo && !minha { w.push_name.clone().unwrap_or_default() } else { String::new() },
                    de,
                })
            })
            .collect();
        msgs.sort_by_key(|m| m.ts);
        let ts = c.conversation_timestamp.or(c.last_msg_timestamp).unwrap_or(0).max(msgs.last().map_or(0, |m| m.ts));
        chats.push((
            id,
            Chat {
                nome: c.name.clone().or_else(|| c.display_name.clone()).unwrap_or_default(),
                grupo,
                ts,
                nao_lidas: c.unread_count.unwrap_or(0),
                msgs,
                silenciada_ate: c.mute_end_time.unwrap_or(0),
            },
        ));
    }
    let nomes = h
        .pushnames
        .iter()
        .filter_map(|p| Some((p.id.clone()?, p.pushname.clone().filter(|n| !n.is_empty())?)))
        .collect();
    (chats, nomes)
}

/// O tradutor de eventos: roda nas tarefas da biblioteca e só repassa.
fn tratar(evento: &Event, cliente: &Arc<Client>, ev: &mpsc::UnboundedSender<Ev>) {
    match evento {
        Event::PairingQrCode(q) => {
            let _ = ev.send(Ev::Qr(q.code.clone()));
        }
        Event::PairingQrCodesExhausted(_) => {
            let _ = ev.send(Ev::QrFim);
        }
        Event::PairSuccess(_) => {
            let _ = ev.send(Ev::Pareou);
        }
        Event::Connected(_) => {
            let _ = ev.send(Ev::Conectou(cliente.push_name()));
        }
        Event::Disconnected(_) => {
            let _ = ev.send(Ev::Caiu("Reconectando ao WhatsApp...".into()));
        }
        Event::StreamReplaced(_) => {
            let _ = ev.send(Ev::Caiu("Outro aparelho tomou a conexão. Abra a aba de novo para reconectar.".into()));
        }
        Event::TemporaryBan(_) => {
            let _ = ev.send(Ev::Caiu("O WhatsApp suspendeu esta conta temporariamente.".into()));
        }
        Event::ClientOutdated(_) => {
            let _ = ev.send(Ev::Caiu("O WhatsApp pede uma versão mais nova da Vitrine.".into()));
        }
        Event::LoggedOut(_) => {
            let _ = ev.send(Ev::Desconectado("Este PC foi desconectado no celular.".into()));
        }
        Event::Messages(lote) => {
            let mut novas = Vec::new();
            for m in lote.messages.iter() {
                let i = &m.info;
                let chat = i.source.chat.to_non_ad_string();
                if !conversa_valida(&chat) {
                    continue;
                }
                let Some(texto) = texto_de(&m.message) else { continue };
                let grupo = i.source.is_group;
                let de = i.source.sender.to_non_ad_string();
                let nome = i.push_name.to_string();
                novas.push((
                    chat,
                    Msg {
                        id: i.id.to_string(),
                        texto,
                        minha: i.source.is_from_me,
                        ts: i.timestamp.timestamp().max(0) as u64,
                        autor: if grupo && !i.source.is_from_me { nome.clone() } else { String::new() },
                        de,
                    },
                    nome,
                ));
            }
            if !novas.is_empty() {
                let _ = ev.send(Ev::Mensagens(novas));
            }
        }
        Event::IncomingCall(c) => match &c.action {
            CallAction::Offer { .. } => {
                let _ = ev.send(Ev::Oferta(c.clone()));
            }
            CallAction::Terminate { call_id, .. } | CallAction::Reject { call_id, .. } => {
                let _ = ev.send(Ev::OfertaAcabou(call_id.clone(), false));
            }
            _ => {}
        },
        Event::CallEndedElsewhere(c) => {
            let _ = ev.send(Ev::OfertaAcabou(c.call_id.clone(), true));
        }
        Event::MissedCall(c) => {
            let _ = ev.send(Ev::Perdida(c.from.to_non_ad_string()));
        }
        Event::HistorySync(h) => {
            if let Some(h) = h.get() {
                let (chats, nomes) = ler_historico(h);
                let _ = ev.send(Ev::Historico(chats, nomes));
            }
        }
        _ => {}
    }
}

/* ------------------------------------------------------------------------ */
/* O laço                                                                   */
/* ------------------------------------------------------------------------ */

struct Mundo {
    partilha: Arc<Mutex<(u64, Retrato)>>,
    r: Retrato,
    a: Arquivo,
    aberta: String,
    sujo: bool,
    bot: Option<BotHandle>,
    cliente: Option<Arc<Client>>,
    grupos_pedidos: std::collections::HashSet<String>,
    ev: mpsc::UnboundedSender<Ev>,
    chamada_partilha: Arc<Mutex<(u64, Chamada)>>,
    chamada: Chamada,
    oferta: Option<IncomingCall>,
    ligacao: Option<Arc<CallHandle>>,
    toque: Option<som::Tocando>,
    avisos: std::sync::mpsc::Sender<Aviso>,
    geracao: u64,
}

impl Mundo {
    fn novo(partilha: Arc<Mutex<(u64, Retrato)>>, chamada_partilha: Arc<Mutex<(u64, Chamada)>>, ev: mpsc::UnboundedSender<Ev>, avisos: std::sync::mpsc::Sender<Aviso>, a: Arquivo) -> Self {
        Self {
            partilha,
            r: Retrato::default(),
            a,
            aberta: String::new(),
            sujo: false,
            bot: None,
            cliente: None,
            grupos_pedidos: Default::default(),
            ev,
            chamada_partilha,
            chamada: Chamada::default(),
            oferta: None,
            ligacao: None,
            toque: None,
            avisos,
            geracao: 0,
        }
    }

    fn publicar_chamada(&mut self) {
        let mut p = self.chamada_partilha.lock().unwrap_or_else(|e| e.into_inner());
        p.1 = self.chamada.clone();
        p.0 += 1;
        drop(p);
        crate::wake::notify();
    }

    /// O nome de alguém (ou de um grupo) pelo JID, mesmo sem conversa guardada.
    fn quem(&self, jid: &str) -> String {
        match self.a.chats.get(jid) {
            Some(c) => self.nome(jid, c),
            None => self.a.nomes.get(jid).cloned().unwrap_or_else(|| {
                let n = numero(jid);
                if n.is_empty() { if eh_grupo(jid) { "Grupo".into() } else { "Contato".into() } } else { n }
            }),
        }
    }

    /// Uma linha na conversa: "[Chamada de voz · 02:31]", "[Chamada de voz perdida]"...
    fn registrar_no_chat(&mut self, jid: &str, texto: String, minha: bool) {
        if jid.is_empty() {
            return;
        }
        let ts = agora();
        let grupo = eh_grupo(jid);
        let msg = Msg { id: format!("vitrine-chamada-{ts}-{}", self.geracao), texto, minha, ts, autor: String::new(), de: String::new() };
        self.juntar(jid.to_string(), Chat { grupo, ts, msgs: vec![msg], ..Default::default() });
        self.sujo = true;
    }

    /// Fecha a chamada: para o toque, registra na conversa e mostra o motivo um pouco.
    fn encerrar(&mut self, aviso: &str, registro: Option<String>) {
        if self.chamada.ativa() {
            let texto = registro.unwrap_or_else(|| match (self.chamada.inicio, self.chamada.fase) {
                (Some(i), _) => format!("[Chamada de voz · {}]", duracao(i.elapsed())),
                (None, Fase::Chegando) => "[Chamada de voz perdida]".into(),
                (None, _) => "[Chamada de voz não atendida]".into(),
            });
            let (chave, minha) = (self.chamada.chave.clone(), self.chamada.minha);
            self.registrar_no_chat(&chave, texto, minha);
        }
        self.toque = None;
        self.oferta = None;
        if let Some(h) = self.ligacao.take() {
            tokio::spawn(async move {
                let _ = tokio::time::timeout(Duration::from_secs(5), h.terminate()).await;
            });
        }
        self.chamada.fase = Fase::Encerrada;
        self.chamada.aviso = aviso.to_string();
        self.chamada.inicio = None;
        self.geracao += 1;
        let (g, ev) = (self.geracao, self.ev.clone());
        tokio::spawn(async move {
            tokio::time::sleep(Duration::from_secs(4)).await;
            let _ = ev.send(Ev::Limpar(g));
        });
        let _ = self.avisos.send(Aviso::FimDaChamada);
        self.publicar_chamada();
        self.publicar();
    }

    fn chegou_oferta(&mut self, c: IncomingCall) {
        let CallAction::Offer { call_id, caller_pn, is_video, group_jid, .. } = &c.action else { return };
        let de = c.from.to_non_ad_string();
        let pn = caller_pn.as_ref().map(|j| j.to_non_ad_string());
        if let (Some(n), false) = (c.notify.as_ref().filter(|n| !n.is_empty()), de.is_empty()) {
            self.a.nomes.entry(de.clone()).or_insert_with(|| n.clone());
        }
        // A conversa: o grupo, ou quem ligou (pelo JID que já tiver conversa guardada).
        let chave = match group_jid {
            Some(g) => g.to_non_ad_string(),
            None => [Some(de.clone()), pn.clone()].into_iter().flatten().find(|j| self.a.chats.contains_key(j)).or(pn.clone()).unwrap_or(de.clone()),
        };
        let quem_ligou = {
            let a = self.quem(&de);
            if a == "Contato" { pn.as_deref().map(|p| self.quem(p)).unwrap_or(a) } else { a }
        };
        if self.chamada.ativa() {
            // Ocupado: recusa e conta como perdida.
            if let Some(cliente) = self.cliente.clone() {
                tokio::spawn(async move {
                    let _ = cliente.voip().reject(&c).await;
                });
            }
            self.registrar_no_chat(&chave, "[Chamada de voz perdida: você estava em outra chamada]".into(), false);
            let _ = self.avisos.send(Aviso::Perdida { quem: quem_ligou });
            self.publicar();
            return;
        }
        let grupo = group_jid.is_some();
        self.chamada = Chamada {
            fase: Fase::Chegando,
            id: call_id.clone(),
            com: if grupo { self.quem(&chave) } else { quem_ligou.clone() },
            chave,
            grupo,
            minha: false,
            video: *is_video,
            participantes: if grupo { vec![quem_ligou] } else { Vec::new() },
            ..Default::default()
        };
        self.oferta = Some(c);
        self.toque = som::tocar(som::Toque::Chegando);
        let _ = self.avisos.send(Aviso::Chamada { quem: self.chamada.com.clone(), grupo });
        self.publicar_chamada();
    }

    fn atender(&mut self) {
        let (Some(oferta), Some(cliente)) = (self.oferta.take(), self.cliente.clone()) else { return };
        self.toque = None;
        self.chamada.fase = Fase::Conectando;
        let _ = self.avisos.send(Aviso::FimDaChamada);
        self.publicar_chamada();
        let ev = self.ev.clone();
        tokio::spawn(async move {
            let eco = som::Eco::default();
            let r = async {
                let mic = som::microfone(eco.clone())?;
                let caixa = som::alto_falante(eco)?;
                let h = cliente.voip().accept(&oferta).audio(mic, caixa.clone()).start().await.map_err(|e| format!("Não deu para atender: {e}"))?;
                Ok::<_, String>((h, caixa))
            }
            .await;
            match r {
                Ok((h, caixa)) => {
                    let _ = ev.send(Ev::Comecou(Arc::new(h), caixa));
                }
                Err(e) => {
                    let _ = cliente.voip().reject(&oferta).await;
                    let _ = ev.send(Ev::Falhou(e));
                }
            }
        });
    }

    fn recusar(&mut self) {
        let Some(oferta) = self.oferta.take() else { return };
        if let Some(cliente) = self.cliente.clone() {
            tokio::spawn(async move {
                let _ = cliente.voip().reject(&oferta).await;
            });
        }
        self.encerrar("Chamada recusada", Some("[Chamada de voz recusada]".into()));
    }

    fn ligar_para(&mut self, jid: String) {
        if self.chamada.ativa() {
            return;
        }
        let (Some(cliente), Ok(destino)) = (self.cliente.clone(), jid.parse::<Jid>()) else {
            self.chamada = Chamada { fase: Fase::Encerrada, aviso: "Sem conexão com o WhatsApp agora.".into(), ..Default::default() };
            self.publicar_chamada();
            return;
        };
        let grupo = eh_grupo(&jid);
        self.chamada = Chamada { fase: Fase::Chamando, com: self.quem(&jid), chave: jid, grupo, minha: true, ..Default::default() };
        self.toque = som::tocar(som::Toque::Chamando);
        self.publicar_chamada();
        let ev = self.ev.clone();
        tokio::spawn(async move {
            let eco = som::Eco::default();
            let r = async {
                let mic = som::microfone(eco.clone())?;
                let caixa = som::alto_falante(eco)?;
                let h = if grupo {
                    cliente.voip().group_call_by_id(&destino).audio(mic, caixa.clone()).start().await
                } else {
                    cliente.voip().call(&destino).audio(mic, caixa.clone()).start().await
                }
                .map_err(|e| format!("A chamada não saiu: {e}"))?;
                Ok::<_, String>((h, caixa))
            }
            .await;
            let _ = match r {
                Ok((h, caixa)) => ev.send(Ev::Comecou(Arc::new(h), caixa)),
                Err(e) => ev.send(Ev::Falhou(e)),
            };
        });
    }

    fn comecou(&mut self, h: Arc<CallHandle>, caixa: async_channel::Sender<Vec<i16>>) {
        // Desligaram enquanto a chamada subia: encerra a que acabou de nascer.
        if !matches!(self.chamada.fase, Fase::Chamando | Fase::Conectando) {
            tokio::spawn(async move {
                let _ = h.terminate().await;
            });
            return;
        }
        let id = h.call_id().to_string();
        self.chamada.id = id.clone();
        self.ligacao = Some(h.clone());
        let grupo = self.chamada.grupo;
        let eu: Vec<String> = self.cliente.as_ref().map(|c| [c.pn(), c.lid()].into_iter().flatten().map(|j| j.to_non_ad_string()).collect()).unwrap_or_default();
        if let Some(mut eventos) = h.take_events() {
            let (ev, id) = (self.ev.clone(), id.clone());
            tokio::spawn(async move {
                let mut opus = whatsapp_rust::voip::audio::WaOpusDecoder::new().ok();
                while let Ok(e) = eventos.recv().await {
                    match e {
                        CallEvent::MediaConnected => {
                            let _ = ev.send(Ev::Conectada(id.clone()));
                        }
                        CallEvent::RelayAllocated if grupo => {
                            let _ = ev.send(Ev::Conectada(id.clone()));
                        }
                        CallEvent::GroupUpdated(u) => {
                            let quem = u
                                .participants
                                .iter()
                                .map(|p| p.pn.as_ref().unwrap_or(&p.jid).to_non_ad_string())
                                .filter(|j| !eu.contains(j))
                                .collect();
                            let _ = ev.send(Ev::Participantes(id.clone(), quem));
                        }
                        // Opus no lugar do MLOW: decodifica aqui e manda para a caixa.
                        CallEvent::ForeignAudio(pacote) => {
                            if let Some(pcm) = opus.as_mut().and_then(|d| d.decode_mlow_escape(&pacote).ok()) {
                                let _ = caixa.try_send(pcm.to_vec());
                            }
                        }
                        _ => {}
                    }
                }
                let _ = ev.send(Ev::Acabou(id));
            });
        }
        let ev = self.ev.clone();
        tokio::spawn(async move {
            h.wait_ended().await;
            let _ = ev.send(Ev::Acabou(id));
        });
        self.publicar_chamada();
    }

    fn desligar_chamada(&mut self) {
        match self.chamada.fase {
            Fase::Chegando => self.recusar(),
            Fase::Chamando if self.ligacao.is_none() => self.encerrar("Chamada cancelada", Some("[Chamada de voz cancelada]".into())),
            Fase::Chamando | Fase::Conectando | Fase::EmCurso => self.encerrar("Chamada encerrada", None),
            _ => {}
        }
    }

    fn mudo(&mut self) {
        let Some(h) = self.ligacao.clone() else { return };
        let mudo = !self.chamada.mudo;
        self.chamada.mudo = mudo;
        self.publicar_chamada();
        tokio::spawn(async move {
            let _ = h.set_muted(mudo).await;
        });
    }

    fn publicar(&mut self) {
        self.montar();
        let mut p = self.partilha.lock().unwrap_or_else(|e| e.into_inner());
        p.1 = self.r.clone();
        p.0 += 1;
        drop(p);
        crate::wake::notify();
    }

    fn nome(&self, jid: &str, chat: &Chat) -> String {
        if !chat.nome.is_empty() {
            return chat.nome.clone();
        }
        if let Some(n) = self.a.nomes.get(jid) {
            return n.clone();
        }
        let n = numero(jid);
        if !n.is_empty() {
            return n;
        }
        if chat.grupo { "Grupo".into() } else { "Contato".into() }
    }

    /// O retrato da tela a partir do que está guardado.
    fn montar(&mut self) {
        let mut ordem: Vec<(&String, &Chat)> = self.a.chats.iter().filter(|(_, c)| !c.msgs.is_empty() || !c.nome.is_empty()).collect();
        ordem.sort_by(|a, b| b.1.ts.cmp(&a.1.ts).then_with(|| a.0.cmp(b.0)));
        self.r.lista = ordem
            .iter()
            .take(CONVERSAS)
            .map(|(jid, c)| {
                let ultima = c.msgs.last().map(|m| {
                    let quem = if m.minha { "Você: ".to_string() } else if c.grupo && !m.autor.is_empty() { format!("{}: ", m.autor) } else { String::new() };
                    format!("{quem}{}", m.texto.lines().next().unwrap_or(""))
                }).unwrap_or_default();
                let tel = numero(jid);
                Pessoa {
                    xuid: (*jid).clone(),
                    gamertag: self.nome(jid, c),
                    online: false,
                    presenca: if c.grupo { "Grupo".into() } else if tel.is_empty() { "Conversa".into() } else { tel },
                    foto: String::new(),
                    favorito: false,
                    nao_lida: c.nao_lidas > 0,
                    ultima,
                }
            })
            .collect();
        self.r.titulo = "WhatsApp".into();
        self.r.eu = self.a.eu.clone();
        self.r.conversa_com = self.aberta.clone();
        self.r.mensagens = self
            .a
            .chats
            .get(&self.aberta)
            .map(|c| {
                c.msgs
                    .iter()
                    .map(|m| Mensagem { texto: m.texto.clone(), minha: m.minha, hora: crate::xbox_social::hora_local(&iso(m.ts)), autor: m.autor.clone() })
                    .collect()
            })
            .unwrap_or_default();
    }

    fn guardar(&mut self) {
        if !self.sujo || self.a.eu.is_empty() {
            return;
        }
        self.sujo = false;
        if let Ok(json) = serde_json::to_vec(&self.a) {
            let _ = crate::secrets::save_large(&arquivo_conversas(), &json);
        }
    }

    async fn ligar(&mut self) {
        if self.bot.is_some() {
            return;
        }
        let _ = std::fs::create_dir_all(pasta());
        let caminho = arquivo_sessao().to_string_lossy().to_string();
        let loja = match SqliteStore::open(&caminho).await {
            Ok(l) => l,
            Err(e) => {
                self.r.estado = Estado::Desconectado;
                self.r.aviso = format!("Não deu para abrir a sessão do WhatsApp: {e}");
                self.publicar();
                return;
            }
        };
        let ev = self.ev.clone();
        let bot = Bot::builder()
            .with_backend(loja)
            .on_event(move |evento, cliente| {
                tratar(&evento, &cliente, &ev);
                async {}
            })
            .build()
            .await;
        match bot {
            Ok(bot) => {
                let h = bot.spawn();
                self.cliente = Some(h.client());
                self.bot = Some(h);
            }
            Err(e) => {
                self.r.estado = Estado::Desconectado;
                self.r.aviso = format!("Não deu para iniciar o WhatsApp: {e}");
                self.publicar();
            }
        }
    }

    async fn desligar(&mut self) {
        self.cliente = None;
        if let Some(h) = self.bot.take() {
            let _ = tokio::time::timeout(Duration::from_secs(5), h.shutdown()).await;
        }
    }

    fn juntar(&mut self, jid: String, mut novo: Chat) {
        let c = self.a.chats.entry(jid).or_default();
        if c.nome.is_empty() {
            c.nome = std::mem::take(&mut novo.nome);
        }
        c.grupo = novo.grupo;
        if novo.silenciada_ate > 0 {
            c.silenciada_ate = novo.silenciada_ate;
        }
        if c.msgs.is_empty() {
            c.nao_lidas = novo.nao_lidas;
        }
        c.ts = c.ts.max(novo.ts);
        for m in novo.msgs {
            if m.id.is_empty() || !c.msgs.iter().any(|x| x.id == m.id) {
                c.msgs.push(m);
            }
        }
        c.msgs.sort_by_key(|m| m.ts);
        let sobra = c.msgs.len().saturating_sub(POR_CONVERSA);
        c.msgs.drain(..sobra);
    }

    fn pedir_nome_do_grupo(&mut self, jid: &str) {
        let (Some(cliente), true) = (self.cliente.clone(), self.grupos_pedidos.insert(jid.to_string())) else { return };
        let Ok(j) = jid.parse::<Jid>() else { return };
        let ev = self.ev.clone();
        let jid = jid.to_string();
        tokio::spawn(async move {
            if let Ok(meta) = cliente.groups().fetch_metadata(&j).await {
                if let Some(nome) = meta.subject.filter(|s| !s.is_empty()) {
                    let _ = ev.send(Ev::NomeGrupo(jid, nome));
                }
            }
        });
    }

    async fn abrir_conversa(&mut self, jid: String) {
        self.aberta = jid.clone();
        let Some(c) = self.a.chats.get_mut(&jid) else {
            self.publicar();
            return;
        };
        let nao_lidas = std::mem::take(&mut c.nao_lidas) as usize;
        // As confirmações de leitura das que chegaram sem ninguém olhar, por remetente.
        let mut por_quem: HashMap<String, Vec<String>> = HashMap::new();
        for m in c.msgs.iter().rev().filter(|m| !m.minha).take(nao_lidas.max(1)) {
            if !m.id.is_empty() {
                por_quem.entry(m.de.clone()).or_default().push(m.id.clone());
            }
        }
        let grupo = c.grupo;
        self.sujo = true;
        self.publicar();
        if nao_lidas == 0 {
            return;
        }
        let (Some(cliente), Ok(chat)) = (self.cliente.clone(), jid.parse::<Jid>()) else { return };
        tokio::spawn(async move {
            for (de, ids) in por_quem {
                let quem = if grupo { de.parse::<Jid>().ok() } else { None };
                let ids: Vec<&str> = ids.iter().map(String::as_str).collect();
                let _ = cliente.mark_as_read(&chat, quem.as_ref(), &ids).await;
            }
        });
    }

    fn enviar(&mut self, jid: String, texto: String) {
        let texto = texto.trim().to_string();
        if texto.is_empty() {
            return;
        }
        let (Some(cliente), Ok(destino)) = (self.cliente.clone(), jid.parse::<Jid>()) else {
            self.r.aviso = "Sem conexão com o WhatsApp agora.".into();
            self.publicar();
            return;
        };
        self.r.enviando = true;
        self.publicar();
        let ev = self.ev.clone();
        tokio::spawn(async move {
            let r = match cliente.send_text(destino, texto.clone()).await {
                Ok(feito) => Ok(feito.message_id.to_string()),
                Err(e) => Err(format!("Não enviou: {e}")),
            };
            let _ = ev.send(Ev::Enviada(format!("{jid}\n{texto}"), r));
        });
    }
}

async fn laco(mut entrada: mpsc::UnboundedReceiver<Comando>, partilha: Arc<Mutex<(u64, Retrato)>>, chamada_partilha: Arc<Mutex<(u64, Chamada)>>, avisos: std::sync::mpsc::Sender<Aviso>) {
    let (ev_tx, mut ev_rx) = mpsc::unbounded_channel::<Ev>();
    let mut m = Mundo::novo(partilha, chamada_partilha, ev_tx, avisos, ler_arquivo());
    let mut aba_aberta = false;
    let mut salvar = tokio::time::interval(Duration::from_secs(5));
    salvar.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
    m.publicar();
    loop {
        tokio::select! {
            cmd = entrada.recv() => {
                let Some(cmd) = cmd else { break };
                match cmd {
                    Comando::Abrir => {
                        aba_aberta = true;
                        let pareado = !m.a.eu.is_empty() && arquivo_sessao().exists();
                        if pareado && m.bot.is_none() {
                            m.r.estado = Estado::Conectando;
                            m.r.aviso.clear();
                            m.publicar();
                            m.ligar().await;
                        } else {
                            m.publicar();
                        }
                    }
                    Comando::Fechar => {
                        aba_aberta = false;
                        m.aberta.clear();
                        m.publicar();
                    }
                    Comando::Entrar => {
                        if m.bot.is_none() {
                            m.r.estado = Estado::Gerando;
                            m.r.aviso.clear();
                            m.publicar();
                            m.ligar().await;
                        }
                    }
                    Comando::Sair => {
                        if m.chamada.ativa() { m.encerrar("Chamada encerrada", None); }
                        if let Some(c) = m.cliente.clone() {
                            let _ = tokio::time::timeout(Duration::from_secs(8), c.logout()).await;
                        }
                        m.desligar().await;
                        apagar_tudo();
                        m.a = Arquivo::default();
                        m.aberta.clear();
                        m.r = Retrato { aviso: "Você saiu do WhatsApp neste PC.".into(), ..Default::default() };
                        m.publicar();
                    }
                    Comando::Conversa(jid) => m.abrir_conversa(jid).await,
                    Comando::Enviar { chave, texto } => m.enviar(chave, texto),
                    Comando::Ligar(jid) => m.ligar_para(jid),
                    Comando::Atender => m.atender(),
                    Comando::Recusar => m.recusar(),
                    Comando::Desligar => m.desligar_chamada(),
                    Comando::Mudo => m.mudo(),
                }
            }
            ev = ev_rx.recv() => {
                let Some(ev) = ev else { continue };
                match ev {
                    Ev::Qr(codigo) => {
                        if let Ok(q) = qrcodegen::QrCode::encode_text(&codigo, qrcodegen::QrCodeEcc::Low) {
                            let lado = q.size() as usize;
                            m.r.qr = (0..lado * lado).map(|i| q.get_module((i % lado) as i32, (i / lado) as i32)).collect();
                            m.r.qr_lado = lado;
                            m.r.estado = Estado::Qr;
                        }
                        m.publicar();
                    }
                    Ev::QrFim => {
                        m.desligar().await;
                        apagar_tudo();
                        m.r.estado = Estado::Desconectado;
                        m.r.qr.clear();
                        m.r.aviso = "O código expirou. Aperte A para gerar outro.".into();
                        m.publicar();
                    }
                    Ev::Pareou => {
                        m.r.estado = Estado::Conectando;
                        m.r.qr.clear();
                        m.publicar();
                    }
                    Ev::Conectou(nome) => {
                        m.a.eu = if nome.is_empty() { "você".into() } else { nome };
                        m.sujo = true;
                        m.r.estado = Estado::Pronto;
                        m.r.aviso.clear();
                        m.publicar();
                    }
                    Ev::Caiu(aviso) => {
                        m.r.aviso = aviso;
                        m.publicar();
                    }
                    Ev::Desconectado(aviso) => {
                        if m.chamada.ativa() { m.encerrar("Chamada encerrada", None); }
                        m.desligar().await;
                        apagar_tudo();
                        m.a = Arquivo::default();
                        m.aberta.clear();
                        m.r = Retrato { aviso, ..Default::default() };
                        m.publicar();
                    }
                    Ev::Mensagens(novas) => {
                        for (jid, msg, nome) in novas {
                            if !msg.minha && !nome.is_empty() && !eh_grupo(&jid) {
                                m.a.nomes.insert(jid.clone(), nome);
                            }
                            let olhando = aba_aberta && m.aberta == jid;
                            let grupo = eh_grupo(&jid);
                            let conta = !msg.minha && !olhando;
                            let ts = msg.ts;
                            let silenciada = m.a.chats.get(&jid).is_some_and(|c| c.silenciada_ate > agora());
                            if conta && !silenciada && agora().saturating_sub(ts) < 120 {
                                let nome = m.quem(&jid);
                                let quem = if grupo && !msg.autor.is_empty() { format!("{} · {nome}", msg.autor) } else { nome };
                                let _ = m.avisos.send(Aviso::Mensagem { chave: jid.clone(), quem, texto: msg.texto.clone() });
                            }
                            m.juntar(jid.clone(), Chat { grupo, ts, msgs: vec![msg], ..Default::default() });
                            if let Some(c) = m.a.chats.get_mut(&jid) {
                                if conta { c.nao_lidas += 1; }
                                if grupo && c.nome.is_empty() { m.pedir_nome_do_grupo(&jid); }
                            }
                        }
                        m.sujo = true;
                        m.publicar();
                    }
                    Ev::Historico(chats, nomes) => {
                        m.a.nomes.extend(nomes);
                        for (jid, c) in chats {
                            m.juntar(jid, c);
                        }
                        m.sujo = true;
                        m.publicar();
                    }
                    Ev::NomeGrupo(jid, nome) => {
                        if let Some(c) = m.a.chats.get_mut(&jid) {
                            c.nome = nome;
                            m.sujo = true;
                            m.publicar();
                        }
                    }
                    Ev::Oferta(c) => m.chegou_oferta(*c),
                    Ev::OfertaAcabou(id, outro_aparelho) => {
                        if m.chamada.fase == Fase::Chegando && m.chamada.id == id {
                            if outro_aparelho {
                                m.encerrar("Atendida em outro aparelho", Some("[Chamada de voz atendida em outro aparelho]".into()));
                            } else {
                                let _ = m.avisos.send(Aviso::Perdida { quem: m.chamada.com.clone() });
                                if let Some(c) = m.a.chats.get_mut(&m.chamada.chave) { c.nao_lidas += 1; }
                                m.encerrar("Chamada perdida", None);
                            }
                        }
                    }
                    Ev::Perdida(de) => {
                        let quem = m.quem(&de);
                        m.registrar_no_chat(&de, "[Chamada de voz perdida]".into(), false);
                        if let Some(c) = m.a.chats.get_mut(&de) { c.nao_lidas += 1; }
                        let _ = m.avisos.send(Aviso::Perdida { quem });
                        m.publicar();
                    }
                    Ev::Comecou(h, caixa) => m.comecou(h, caixa),
                    Ev::Falhou(e) => m.encerrar(&e, Some("[Chamada de voz não completada]".into())),
                    Ev::Conectada(id) => {
                        if m.chamada.id == id && matches!(m.chamada.fase, Fase::Chamando | Fase::Conectando) {
                            m.toque = None;
                            m.chamada.fase = Fase::EmCurso;
                            m.chamada.inicio.get_or_insert_with(std::time::Instant::now);
                            m.publicar_chamada();
                        }
                    }
                    Ev::Participantes(id, jids) => {
                        if m.chamada.id == id {
                            m.chamada.participantes = jids.iter().map(|j| m.quem(j)).collect();
                            m.publicar_chamada();
                        }
                    }
                    Ev::Acabou(id) => {
                        if m.chamada.id == id && m.chamada.ativa() && m.chamada.fase != Fase::Chegando {
                            m.ligacao = None;
                            let motivo = if m.chamada.inicio.is_some() { "Chamada encerrada" } else if m.chamada.minha { "Ninguém atendeu" } else { "A chamada caiu" };
                            m.encerrar(motivo, None);
                        }
                    }
                    Ev::Limpar(g) => {
                        if m.geracao == g && m.chamada.fase == Fase::Encerrada {
                            m.chamada = Chamada::default();
                            m.publicar_chamada();
                        }
                    }
                    Ev::Enviada(chave, r) => {
                        m.r.enviando = false;
                        let (jid, texto) = chave.split_once('\n').map(|(a, b)| (a.to_string(), b.to_string())).unwrap_or_default();
                        match r {
                            Ok(id) => {
                                let grupo = eh_grupo(&jid);
                                let msg = Msg { id, texto, minha: true, ts: agora(), autor: String::new(), de: String::new() };
                                m.juntar(jid, Chat { grupo, ts: msg.ts, msgs: vec![msg], ..Default::default() });
                                m.sujo = true;
                            }
                            Err(e) => m.r.aviso = e,
                        }
                        m.publicar();
                    }
                }
            }
            _ = salvar.tick() => m.guardar(),
        }
    }
    m.guardar();
    m.desligar().await;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numero_brasileiro_formatado() {
        assert_eq!(numero("5511987654321@s.whatsapp.net"), "+55 11 98765-4321");
        assert_eq!(numero("551133334444@s.whatsapp.net"), "+55 11 3333-4444");
        assert_eq!(numero("14155550123@s.whatsapp.net"), "+14155550123");
        assert_eq!(numero("123456@lid"), "");
        assert_eq!(numero("1203630@g.us"), "");
    }

    #[test]
    fn data_iso_a_partir_de_unix() {
        assert_eq!(iso(0), "1970-01-01T00:00");
        assert_eq!(iso(1_794_076_330), "2026-11-07T18:32");
    }

    #[test]
    fn duracao_da_chamada() {
        assert_eq!(duracao(Duration::from_secs(151)), "02:31");
        assert_eq!(duracao(Duration::from_secs(3751)), "1:02:31");
    }

    #[test]
    fn status_e_canais_nao_entram() {
        assert!(!conversa_valida("status@broadcast"));
        assert!(!conversa_valida("123@newsletter"));
        assert!(conversa_valida("5511@s.whatsapp.net"));
    }

    #[test]
    fn juntar_nao_duplica_e_respeita_o_limite() {
        let (tx, _rx) = mpsc::unbounded_channel();
        let (avisos, _a) = std::sync::mpsc::channel();
        let mut m = Mundo::novo(Arc::default(), Arc::default(), tx, avisos, Arquivo::default());
        let msg = |id: &str, ts| Msg { id: id.into(), texto: "oi".into(), ts, ..Default::default() };
        m.juntar("a".into(), Chat { msgs: vec![msg("1", 1), msg("2", 2)], ..Default::default() });
        m.juntar("a".into(), Chat { msgs: vec![msg("2", 2), msg("3", 3)], ..Default::default() });
        assert_eq!(m.a.chats["a"].msgs.len(), 3);
        let muitas = (0..POR_CONVERSA as u64 + 10).map(|i| msg(&format!("x{i}"), 10 + i)).collect();
        m.juntar("a".into(), Chat { msgs: muitas, ..Default::default() });
        assert_eq!(m.a.chats["a"].msgs.len(), POR_CONVERSA);
        assert_eq!(m.a.chats["a"].msgs.last().unwrap().ts, 10 + POR_CONVERSA as u64 + 9);
    }
}
