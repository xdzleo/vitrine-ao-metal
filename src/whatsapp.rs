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
//! - ENVIAR é texto. Mídia aparece como "[Áudio]", "[Documento]"..., com a
//!   legenda; a FIGURINHA, a FOTO e o VÍDEO aparecem desenhados (o vídeo pela
//!   miniatura que vem na própria mensagem). Tudo é baixado em segundo plano, de
//!   todas as conversas: a arte pequena no cache de ícones e o original em
//!   `whatsapp\midia`, para abrir na tela cheia (o vídeo com som). A conversa
//!   aberta passa na frente da fila; vídeo grande só baixa quando é aberto.
//! - FOTOS DE PERFIL, das conversas e de quem escreve nos grupos, vêm uma por
//!   uma, numa fila que respeita o limite do servidor, e ficam no cache de
//!   ícones; mudam quando a pessoa troca a foto.
//! - NOMES: o da agenda do celular primeiro, depois o do perfil, depois o número.
//!   Quem aparece só pelo LID (o endereço novo, sem número) tem o número achado
//!   pelo mapeamento que o próprio WhatsApp manda.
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
use whatsapp_rust::download::DownloadLimits;
use whatsapp_rust::{ProfilePictureLookup, ProfilePictureRequest, ProfilePictureTarget, ProfilePictureType};
use crate::whatsapp_audio as som;

pub const LIMITE_MENSAGEM: usize = 4096;
/// Quantas mensagens cada conversa guarda, e quantas conversas a lista mostra.
const POR_CONVERSA: usize = 120;
const CONVERSAS: usize = 300;
/// O maior arquivo de foto ou figurinha que vale baixar.
const MIDIA_MAX: u64 = 32 << 20;
/// O maior vídeo que abre (ele passa pela memória ao baixar).
const VIDEO_MAX: u64 = 256 << 20;
/// O maior vídeo baixado sozinho, em segundo plano; maior que isso, só ao abrir.
const VIDEO_FUNDO: u64 = 48 << 20;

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
    /// Mostra a conversa selecionada na lista, sem abrir: não marca como lida nem
    /// manda confirmação de leitura.
    Espiar(String),
    /// `responde`: o id da mensagem citada (resposta), se houver.
    Enviar { chave: String, texto: String, responde: Option<String> },
    /// Baixa já a foto ou o vídeo que a pessoa abriu: (conversa, chave da arte).
    BaixarMidia(String, String),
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
    /// A chamada é do Discord (a tela e os botões são os mesmos).
    pub discord: bool,
    /// A câmera desta conta está ligada (Discord).
    pub camera: bool,
    /// Há vídeo para mostrar (de alguém ou da câmera daqui): a tela da chamada vira vídeo.
    pub tela: bool,
    /// Esta conta está transmitindo a tela (Go Live, Discord).
    pub transmitindo: bool,
    /// Quem mais está transmitindo a tela nesta chamada (Discord).
    pub ao_vivo: Vec<String>,
    /// De quem é a transmissão que esta conta está assistindo (vazio: nenhuma).
    pub assistindo: String,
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
    /// Só nos testes: ninguém do outro lado, os pedidos ficam em quem recebe.
    #[cfg(test)]
    pub fn mudo() -> (Self, mpsc::UnboundedReceiver<Comando>) {
        let (comandos, fim) = mpsc::unbounded_channel();
        (Self { comandos, retrato: Arc::default(), chamada: Arc::default(), avisos: std::sync::mpsc::channel().1 }, fim)
    }

    pub fn start() -> Self {
        let (comandos, entrada) = mpsc::unbounded_channel::<Comando>();
        let retrato: Arc<Mutex<(u64, Retrato)>> = Arc::default();
        let chamada: Arc<Mutex<(u64, Chamada)>> = Arc::default();
        let (avisos_tx, avisos) = std::sync::mpsc::channel();
        let compartilhado = retrato.clone();
        let chamada_partilha = chamada.clone();
        // Como no Discord: uma captura de tela nunca lê as conversas de verdade.
        if crate::discord::em_captura() { return Self { comandos, retrato, chamada, avisos }; }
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
    /// A figurinha ou a foto desta mensagem, para baixar em segundo plano.
    #[serde(default, alias = "figurinha", skip_serializing_if = "Option::is_none")]
    midia: Option<Midia>,
    /// Nas minhas: 1 enviada, 2 entregue, 3 lida (0: sem informação).
    #[serde(default, skip_serializing_if = "zero")]
    estado: u8,
    /// A mensagem que esta responde: o id, o JID de quem a escreveu e o começo do texto.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    cita_id: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    cita_de: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    cita_texto: String,
}

fn zero(v: &u8) -> bool {
    *v == 0
}

/// O status guardado no histórico → o estado das minhas (1 enviada, 2 entregue, 3 lida).
fn estado_do_status(s: Option<i32>) -> u8 {
    match s {
        Some(1 | 2) => 1,
        Some(3) => 2,
        Some(4 | 5) => 3,
        _ => 0,
    }
}

/// A mensagem citada numa resposta: (id, JID de quem escreveu, texto).
fn citacao_de(m: &wa::Message) -> (String, String, String) {
    use whatsapp_rust::wacore::proto_helpers::MessageExt;
    let Some(ctx) = m.get_base_message().context_info() else { return Default::default() };
    let Some(citada) = ctx.quoted_message.as_option() else { return Default::default() };
    let texto = texto_de(citada).unwrap_or_default();
    (ctx.stanza_id.clone().unwrap_or_default(), ctx.participant.clone().unwrap_or_default(), texto.chars().take(200).collect())
}

/// O que é preciso para baixar uma figurinha ou foto de novo do servidor do WhatsApp.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
struct Midia {
    caminho: String,
    chave: Vec<u8>,
    enc: Vec<u8>,
    sha: Vec<u8>,
    tamanho: u64,
    /// Foto mandada; falso: figurinha (ou vídeo).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    foto: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    video: bool,
}

impl Midia {
    /// A chave no cache de ícones, pelo conteúdo: a mesma imagem em várias
    /// conversas baixa uma vez só.
    fn arte(&self) -> String {
        let base = if self.sha.is_empty() { &self.enc } else { &self.sha };
        let tipo = if self.video { "video" } else if self.foto { "foto" } else { "figurinha" };
        format!("whatsapp-{tipo}:{}", base.iter().map(|b| format!("{b:02x}")).collect::<String>())
    }

    /// Onde o original fica depois de baixado.
    fn arquivo(&self) -> PathBuf {
        let ext = if self.video { "mp4" } else if self.foto { "jpg" } else { "webp" };
        pasta_midia().join(format!("{}.{ext}", crate::covers::Cache::file_name(&self.arte())))
    }

    fn limite(&self) -> u64 {
        if self.video { VIDEO_MAX } else { MIDIA_MAX }
    }
}

/// "[Foto] legenda" → "legenda" (e o mesmo com "[Vídeo]").
fn legenda(texto: &str) -> String {
    let t = texto.strip_prefix("[Foto]").or_else(|| texto.strip_prefix("[Vídeo]")).unwrap_or(texto);
    t.trim().to_string()
}

/// A chave da foto de perfil no cache de ícones: muda quando a foto muda.
fn chave_foto(jid: &str, id: &str) -> String {
    format!("whatsapp-foto:{jid}:{id}")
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
    /// Os nomes salvos na agenda do celular, por JID (número e LID).
    #[serde(default)]
    agenda: HashMap<String, String>,
    /// O número de quem aparece só pelo LID: "123@lid" → "5511...@s.whatsapp.net".
    #[serde(default)]
    numeros: HashMap<String, String>,
    /// O id da foto de perfil já baixada de cada conversa; vazio: não tem foto.
    #[serde(default)]
    fotos: HashMap<String, String>,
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
/// Os originais das fotos, figurinhas e vídeos.
fn pasta_midia() -> PathBuf {
    pasta().join("midia")
}

/// As conversas guardadas, e se dá para gravar por cima delas. O WhatsApp não
/// manda o histórico de novo, então um arquivo que existe mas não abre (DPAPI,
/// disco preso, JSON estragado) não pode virar uma lista vazia gravada em cima:
/// ele vai para o lado (`.ilegivel`) antes; se nem isso der, esta sessão não grava.
fn ler_arquivo() -> (Arquivo, bool) {
    ler_arquivo_em(&arquivo_conversas())
}

fn ler_arquivo_em(caminho: &std::path::Path) -> (Arquivo, bool) {
    if let Err(e) = std::fs::symlink_metadata(caminho) {
        if e.kind() == std::io::ErrorKind::NotFound {
            return (Arquivo::default(), true);
        }
    }
    match crate::secrets::load_large(caminho).ok().and_then(|b| serde_json::from_slice(&b).ok()) {
        Some(a) => (a, true),
        None => {
            let nome = caminho.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            let lado = caminho.with_file_name(format!("{nome}.ilegivel"));
            (Arquivo::default(), std::fs::rename(caminho, lado).is_ok())
        }
    }
}

/// Quantas conversas ficam no arquivo (a lista mostra `CONVERSAS`; a folga é para
/// a que volta a ter mensagem chegar com o histórico) e o tamanho que ele não
/// passa: acima do teto do `save_large` nada mais seria gravado.
const GUARDA_CONVERSAS: usize = 4 * CONVERSAS;
const GUARDA_BYTES: usize = 48 << 20;

/// Tira as conversas mais antigas além de `limite`, menos as de `manter`.
fn podar_conversas(chats: &mut HashMap<String, Chat>, limite: usize, manter: &[&str]) {
    if chats.len() <= limite {
        return;
    }
    let mut ordem: Vec<(String, u64)> = chats.iter().map(|(k, c)| (k.clone(), c.ts)).collect();
    ordem.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    for (k, _) in ordem.into_iter().skip(limite) {
        if !manter.contains(&k.as_str()) {
            chats.remove(&k);
        }
    }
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
    Historico(Vec<(String, Chat)>, Vec<(String, String)>, Vec<(String, String)>),
    /// Um contato da agenda do celular: os JIDs dele e o nome salvo.
    Contato(Vec<String>, String),
    /// LID → número.
    Numeros(Vec<(String, String)>),
    /// A foto de perfil baixada (o id), ou `None` quando não há foto para ver.
    Foto(String, Option<String>),
    /// A pessoa ou o grupo trocou a foto.
    FotoMudou(String),
    /// Uma figurinha, foto ou vídeo chegou ao cache.
    Arte,
    /// As miniaturas que vieram dentro das mensagens: (chave da arte, JPEG).
    Miniaturas(Vec<(String, Vec<u8>)>),
    /// Não deu para baixar esta mídia (pela chave da arte).
    MidiaFalhou(String),
    NomeGrupo(String, String),
    /// Enviada: (conversa, id citado, texto) e o id que o servidor deu.
    Enviada(String, Result<String, String>),
    /// Confirmação de entrega ou leitura de mensagens minhas: (conversa, ids, estado).
    Recibo(String, Vec<String>, u8),
    /// Alguém ficou online ou saiu: (JID, online, visto por último em segundos Unix).
    Presenca(String, bool, u64),
    /// Digitando (1) ou gravando áudio (2) numa conversa, ou parou (0): (conversa, quem, tipo).
    Digitando(String, String, u8),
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

/// A figurinha ou a foto da mensagem, com o que é preciso para baixá-la depois.
fn midia_de(m: &wa::Message) -> Option<Midia> {
    let b = m.get_base_message();
    let midia = if let Some(f) = b.sticker_message.as_option() {
        Midia {
            caminho: f.direct_path.clone().filter(|c| !c.is_empty())?,
            chave: f.media_key.as_deref()?.to_vec(),
            enc: f.file_enc_sha256.as_deref().map(<[u8]>::to_vec).unwrap_or_default(),
            sha: f.file_sha256.as_deref().map(<[u8]>::to_vec).unwrap_or_default(),
            tamanho: f.file_length.unwrap_or(0),
            foto: false,
            ..Default::default()
        }
    } else if let Some(f) = b.video_message.as_option() {
        Midia {
            caminho: f.direct_path.clone().filter(|c| !c.is_empty())?,
            chave: f.media_key.as_deref()?.to_vec(),
            enc: f.file_enc_sha256.as_deref().map(<[u8]>::to_vec).unwrap_or_default(),
            sha: f.file_sha256.as_deref().map(<[u8]>::to_vec).unwrap_or_default(),
            tamanho: f.file_length.unwrap_or(0),
            video: true,
            ..Default::default()
        }
    } else {
        let f = b.image_message.as_option()?;
        Midia {
            caminho: f.direct_path.clone().filter(|c| !c.is_empty())?,
            chave: f.media_key.as_deref()?.to_vec(),
            enc: f.file_enc_sha256.as_deref().map(<[u8]>::to_vec).unwrap_or_default(),
            sha: f.file_sha256.as_deref().map(<[u8]>::to_vec).unwrap_or_default(),
            tamanho: f.file_length.unwrap_or(0),
            foto: true,
            ..Default::default()
        }
    };
    let cabe = midia.tamanho <= midia.limite();
    ((!midia.sha.is_empty() || !midia.enc.is_empty()) && cabe).then_some(midia)
}

/// A miniatura que a foto e o vídeo trazem dentro da própria mensagem: aparece
/// na hora, antes de baixar qualquer coisa (e fica, se o original sumir do
/// servidor). A chave é a mesma da arte; o original baixado a substitui.
fn miniatura_de(m: &wa::Message) -> Option<(String, Vec<u8>)> {
    let midia = midia_de(m)?;
    let b = m.get_base_message();
    let mini = if midia.video {
        b.video_message.as_option()?.jpeg_thumbnail.as_deref()?
    } else if midia.foto {
        b.image_message.as_option()?.jpeg_thumbnail.as_deref()?
    } else {
        return None;
    };
    (!mini.is_empty()).then(|| (midia.arte(), mini.to_vec()))
}

/// As miniaturas de um lote do histórico.
fn miniaturas_do_historico(h: &wa::HistorySync) -> Vec<(String, Vec<u8>)> {
    h.conversations
        .iter()
        .flat_map(|c| c.messages.iter())
        .filter_map(|hm| miniatura_de(hm.message.as_option()?.message.as_option()?))
        .collect()
}

/// Status, listas de transmissão e canais não são conversa.
fn conversa_valida(jid: &str) -> bool {
    !jid.is_empty() && !jid.ends_with("@broadcast") && !jid.ends_with("@newsletter")
}

fn eh_grupo(jid: &str) -> bool {
    jid.ends_with("@g.us")
}

fn eh_lid(jid: &str) -> bool {
    jid.ends_with("@lid")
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

/// "visto por último hoje às 14:32", "ontem às 09:10", "em 03/11 às 22:05".
fn visto_por_ultimo(visto: u64, agora: u64) -> String {
    let hora = crate::xbox_social::hora_local(&iso(visto));
    // `hora_local` devolve "14:32" para hoje e "03/11 14:32" para outro dia.
    match hora.split_once(' ') {
        None => format!("visto por último hoje às {hora}"),
        Some((dia, h)) if agora.saturating_sub(visto) < 2 * 86_400 && crate::xbox_social::hora_local(&iso(visto + 86_400)).split_once(' ').is_none() => {
            let _ = dia;
            format!("visto por último ontem às {h}")
        }
        Some((dia, h)) => format!("visto por último em {dia} às {h}"),
    }
}

fn agora() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

/// Lê um lote do histórico: as conversas e os nomes de perfil.
fn ler_historico(h: &wa::HistorySync) -> (Vec<(String, Chat)>, Vec<(String, String)>, Vec<(String, String)>) {
    let mut chats = Vec::new();
    let mut numeros: Vec<(String, String)> = h
        .phone_number_to_lid_mappings
        .iter()
        .filter_map(|m| Some((m.lid_jid.clone().filter(|j| eh_lid(j))?, m.pn_jid.clone().filter(|j| !j.is_empty())?)))
        .collect();
    for c in &h.conversations {
        let id = c.id.clone();
        if !conversa_valida(&id) {
            continue;
        }
        let grupo = eh_grupo(&id);
        if eh_lid(&id) {
            if let Some(pn) = c.pn_jid.clone().filter(|j| !j.is_empty()) {
                numeros.push((id.clone(), pn));
            }
        }
        let mut msgs: Vec<Msg> = c
            .messages
            .iter()
            .filter_map(|hm| {
                let w = hm.message.as_option()?;
                let mensagem = w.message.as_option()?;
                let texto = texto_de(mensagem)?;
                let key = w.key.as_option();
                let minha = key.and_then(|k| k.from_me).unwrap_or(false);
                let de = w.participant.clone().or_else(|| key.and_then(|k| k.participant.clone())).unwrap_or_else(|| id.clone());
                let (cita_id, cita_de, cita_texto) = citacao_de(mensagem);
                Some(Msg {
                    id: key.and_then(|k| k.id.clone()).unwrap_or_default(),
                    texto,
                    minha,
                    ts: w.message_timestamp.unwrap_or(0),
                    autor: if grupo && !minha { w.push_name.clone().unwrap_or_default() } else { String::new() },
                    de,
                    midia: midia_de(mensagem),
                    estado: if minha { estado_do_status(w.status.map(|s| s as i32)).max(1) } else { 0 },
                    cita_id,
                    cita_de,
                    cita_texto,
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
    (chats, nomes, numeros)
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
            let _ = ev.send(Ev::Caiu("O WhatsApp pede uma versão mais nova do Tungsten.".into()));
        }
        Event::LoggedOut(_) => {
            let _ = ev.send(Ev::Desconectado("Este PC foi desconectado no celular.".into()));
        }
        Event::Messages(lote) => {
            let mut novas = Vec::new();
            let mut numeros = Vec::new();
            let mut minis = Vec::new();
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
                // Quem fala pelo LID costuma vir com o número junto.
                let alt = if i.source.is_from_me { i.source.recipient_alt.as_ref() } else { i.source.sender_alt.as_ref() };
                if let Some(pn) = alt.map(|j| j.to_non_ad_string()).filter(|j| j.ends_with("@s.whatsapp.net")) {
                    if !grupo && eh_lid(&chat) {
                        numeros.push((chat.clone(), pn.clone()));
                    }
                    if !i.source.is_from_me && eh_lid(&de) && de != chat {
                        numeros.push((de.clone(), pn));
                    }
                }
                minis.extend(miniatura_de(&m.message));
                let (cita_id, cita_de, cita_texto) = citacao_de(&m.message);
                novas.push((
                    chat,
                    Msg {
                        id: i.id.to_string(),
                        texto,
                        minha: i.source.is_from_me,
                        ts: i.timestamp.timestamp().max(0) as u64,
                        autor: if grupo && !i.source.is_from_me { nome.clone() } else { String::new() },
                        de,
                        midia: midia_de(&m.message),
                        estado: if i.source.is_from_me { 1 } else { 0 },
                        cita_id,
                        cita_de,
                        cita_texto,
                    },
                    nome,
                ));
            }
            if !numeros.is_empty() {
                let _ = ev.send(Ev::Numeros(numeros));
            }
            if !minis.is_empty() {
                let _ = ev.send(Ev::Miniaturas(minis));
            }
            if !novas.is_empty() {
                let _ = ev.send(Ev::Mensagens(novas));
            }
        }
        Event::ContactUpdate(c) => {
            let a = &c.action;
            let jid = c.jid.to_non_ad_string();
            let lid = a.lid_jid.clone().filter(|j| eh_lid(j)).or_else(|| eh_lid(&jid).then(|| jid.clone()));
            let pn = a.pn_jid.clone().filter(|j| !j.is_empty()).or_else(|| (!eh_lid(&jid)).then(|| jid.clone()));
            if let (Some(l), Some(n)) = (&lid, &pn) {
                let _ = ev.send(Ev::Numeros(vec![(l.clone(), n.clone())]));
            }
            let nome = [&a.full_name, &a.first_name].into_iter().flatten().map(|n| n.trim()).find(|n| !n.is_empty()).map(str::to_string);
            if let Some(nome) = nome {
                let mut jids = vec![jid];
                jids.extend(lid);
                jids.extend(pn);
                jids.dedup();
                let _ = ev.send(Ev::Contato(jids, nome));
            }
        }
        Event::PictureUpdate(p) => {
            let _ = ev.send(Ev::FotoMudou(p.jid.to_non_ad_string()));
        }
        Event::Receipt(r) => {
            use whatsapp_rust::wacore::types::presence::ReceiptType;
            let estado = match r.r#type {
                ReceiptType::Delivered => 2,
                ReceiptType::Read | ReceiptType::Played => 3,
                _ => 0,
            };
            // `is_from_me`: a confirmação é deste mesmo usuário (leu no celular), não da outra pessoa.
            if estado > 0 && !r.source.is_from_me {
                let ids = r.message_ids.iter().map(|i| i.to_string()).collect();
                let _ = ev.send(Ev::Recibo(r.source.chat.to_non_ad_string(), ids, estado));
            }
        }
        Event::Presence(p) => {
            use whatsapp_rust::wacore::types::presence::PresenceStatus;
            let visto = p.last_seen.map(|t| t.timestamp().max(0) as u64).unwrap_or(0);
            let _ = ev.send(Ev::Presenca(p.from.to_non_ad_string(), p.status == PresenceStatus::Available, visto));
        }
        Event::ChatPresence(c) => {
            use whatsapp_rust::wacore::types::presence::ChatActivity;
            let tipo = match c.state {
                ChatActivity::Typing => 1,
                ChatActivity::RecordingAudio => 2,
                _ => 0,
            };
            let _ = ev.send(Ev::Digitando(c.source.chat.to_non_ad_string(), c.source.sender.to_non_ad_string(), tipo));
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
                let (chats, nomes, numeros) = ler_historico(h);
                let minis = miniaturas_do_historico(h);
                if !minis.is_empty() {
                    let _ = ev.send(Ev::Miniaturas(minis));
                }
                let _ = ev.send(Ev::Historico(chats, nomes, numeros));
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
    /// A conversa na tela (selecionada ou aberta). Vazia: a aberta.
    vista: String,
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
    /// As filas das fotos de perfil, enquanto conectado.
    fotos_fila: Option<Filas<String>>,
    /// Os JIDs cuja foto já foi posta na fila de fundo / na da frente nesta conexão.
    fotos_vistas: std::collections::HashSet<String>,
    fotos_ja: std::collections::HashSet<String>,
    /// As filas das figurinhas e fotos mandadas, enquanto conectado.
    midias_fila: Option<Filas<Midia>>,
    /// As imagens já postas na fila de fundo / na da frente nesta conexão.
    midias_pedidas: std::collections::HashSet<String>,
    midias_ja: std::collections::HashSet<String>,
    /// Online e visto por último (segundos Unix) por JID, desta conexão.
    presencas: HashMap<String, (bool, u64)>,
    /// Quem está digitando (1) ou gravando (2) em cada conversa.
    digitando: HashMap<String, (String, u8)>,
    /// As conversas cuja presença já foi pedida nesta conexão.
    presenca_pedida: std::collections::HashSet<String>,
    /// Falso quando o arquivo de conversas existe, não abriu e nem deu para pô-lo
    /// de lado: gravar agora trocaria o histórico por uma lista vazia.
    gravavel: bool,
}

/// Duas filas para o mesmo trabalhador: a da frente (o que está na tela) passa
/// antes da de fundo (todo o resto, para já estar no cache depois).
struct Filas<T> {
    ja: mpsc::UnboundedSender<T>,
    fundo: mpsc::UnboundedSender<T>,
}

fn filas<T>() -> (Filas<T>, mpsc::UnboundedReceiver<T>, mpsc::UnboundedReceiver<T>) {
    let (ja, rja) = mpsc::unbounded_channel();
    let (fundo, rfundo) = mpsc::unbounded_channel();
    (Filas { ja, fundo }, rja, rfundo)
}

/// O próximo da fila: a da frente primeiro.
async fn proximo<T>(ja: &mut mpsc::UnboundedReceiver<T>, fundo: &mut mpsc::UnboundedReceiver<T>) -> Option<T> {
    if let Ok(x) = ja.try_recv() {
        return Some(x);
    }
    tokio::select! {
        biased;
        Some(x) = ja.recv() => Some(x),
        Some(x) = fundo.recv() => Some(x),
        else => None,
    }
}

impl Mundo {
    fn novo(partilha: Arc<Mutex<(u64, Retrato)>>, chamada_partilha: Arc<Mutex<(u64, Chamada)>>, ev: mpsc::UnboundedSender<Ev>, avisos: std::sync::mpsc::Sender<Aviso>, a: Arquivo) -> Self {
        Self {
            partilha,
            r: Retrato::default(),
            a,
            aberta: String::new(),
            vista: String::new(),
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
            fotos_fila: None,
            fotos_vistas: Default::default(),
            fotos_ja: Default::default(),
            midias_fila: None,
            midias_pedidas: Default::default(),
            midias_ja: Default::default(),
            presencas: Default::default(),
            digitando: Default::default(),
            presenca_pedida: Default::default(),
            gravavel: true,
        }
    }

    /// "online", "digitando...", "visto por último hoje às 14:32"... para a conversa.
    fn linha_de_presenca(&self, jid: &str, grupo: bool) -> String {
        if let Some((quem, tipo)) = self.digitando.get(jid).filter(|d| d.1 > 0) {
            let acao = if *tipo == 2 { "gravando áudio..." } else { "digitando..." };
            if grupo {
                let nome = self.nome_de(quem, false);
                return format!("{nome} está {acao}");
            }
            return acao.to_string();
        }
        if grupo {
            return String::new();
        }
        let p = self.ids(jid).find_map(|id| self.presencas.get(id)).copied();
        match p {
            Some((true, _)) => "online".into(),
            Some((false, visto)) if visto > 0 => visto_por_ultimo(visto, agora()),
            _ => String::new(),
        }
    }

    /// Esta conta aparece online enquanto a aba do WhatsApp está aberta, como o WhatsApp Web:
    /// é o que faz o WhatsApp mandar a presença dos outros.
    fn presenca_propria(&self, online: bool) {
        let Some(cliente) = self.cliente.clone() else { return };
        tokio::spawn(async move {
            use whatsapp_rust::wacore::types::presence::PresenceStatus;
            let _ = cliente.presence().set(if online { PresenceStatus::Available } else { PresenceStatus::Unavailable }).await;
        });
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
            None => self.nome_de(jid, eh_grupo(jid)),
        }
    }

    /// O JID e, para quem só aparece pelo LID, o JID do número.
    fn ids<'a>(&'a self, jid: &'a str) -> impl Iterator<Item = &'a str> + Clone {
        std::iter::once(jid).chain(self.a.numeros.get(jid).map(String::as_str))
    }

    /// O nome sem a conversa: agenda, perfil, número.
    fn nome_de(&self, jid: &str, grupo: bool) -> String {
        let ids = self.ids(jid);
        ids.clone()
            .find_map(|id| self.a.agenda.get(id))
            .or_else(|| ids.clone().find_map(|id| self.a.nomes.get(id)))
            .cloned()
            .or_else(|| ids.map(numero).find(|n| !n.is_empty()))
            .unwrap_or_else(|| if grupo { "Grupo".into() } else { "Contato".into() })
    }

    /// Quem escreveu, num grupo: o nome da agenda vence o do perfil.
    fn autor(&self, m: &Msg) -> String {
        if m.de.is_empty() {
            return m.autor.clone();
        }
        if let Some(n) = self.ids(&m.de).find_map(|id| self.a.agenda.get(id)) {
            return n.clone();
        }
        if !m.autor.is_empty() {
            return m.autor.clone();
        }
        self.nome_de(&m.de, false)
    }

    /// Uma linha na conversa: "[Chamada de voz · 02:31]", "[Chamada de voz perdida]"...
    fn registrar_no_chat(&mut self, jid: &str, texto: String, minha: bool) {
        if jid.is_empty() {
            return;
        }
        let ts = agora();
        let grupo = eh_grupo(jid);
        let msg = Msg { id: format!("vitrine-chamada-{ts}-{}", self.geracao), texto, minha, ts, ..Default::default() };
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
        self.pedir_fotos();
        self.pedir_midias();
    }

    /// A foto de perfil já guardada de alguém (pelo JID ou pelo número dele).
    fn foto_de(&self, jid: &str) -> String {
        self.ids(jid)
            .find_map(|id| self.a.fotos.get(id).filter(|f| !f.is_empty()).map(|f| chave_foto(id, f)))
            .unwrap_or_default()
    }

    /// Põe na fila a foto de perfil de todas as conversas e de quem escreve nos
    /// grupos, quando ainda não está no cache. A conversa aberta vai na frente.
    /// Cada JID é olhado uma vez por conexão.
    fn pedir_fotos(&mut self) {
        if self.r.estado != Estado::Pronto {
            return;
        }
        let Some(fila) = self.fotos_fila.as_ref() else { return };
        let icones = crate::covers::Cache::icons();
        let fotos = &self.a.fotos;
        let falta = |jid: &str| !fotos.get(jid).is_some_and(|id| id.is_empty() || icones.get_exists(&chave_foto(jid, id)));
        let vista = if self.vista.is_empty() { self.aberta.clone() } else { self.vista.clone() };
        if let Some(c) = self.a.chats.get(&vista) {
            for jid in std::iter::once(vista.as_str()).chain(autores(c)) {
                if !self.fotos_ja.contains(jid) {
                    self.fotos_ja.insert(jid.to_string());
                    if falta(jid) {
                        let _ = fila.ja.send(jid.to_string());
                    }
                }
            }
        }
        let chats = &self.a.chats;
        let fundo = self.r.lista.iter().map(|p| p.xuid.as_str())
            .chain(self.r.lista.iter().filter_map(|p| chats.get(&p.xuid)).flat_map(autores));
        for jid in fundo {
            if self.fotos_ja.contains(jid) || self.fotos_vistas.contains(jid) {
                continue;
            }
            self.fotos_vistas.insert(jid.to_string());
            if falta(jid) {
                let _ = fila.fundo.send(jid.to_string());
            }
        }
    }

    /// Põe na fila as figurinhas e fotos que ainda não estão no cache: as da
    /// conversa aberta na frente, as de todas as outras no fundo.
    fn pedir_midias(&mut self) {
        if self.r.estado != Estado::Pronto {
            return;
        }
        let Some(fila) = self.midias_fila.as_ref() else { return };
        // A conversa na tela: as imagens na frente; o vídeo, só a miniatura (que já
        // veio) até a pessoa abrir.
        let vista = self.na_tela();
        if let Some(c) = self.a.chats.get(&vista) {
            for f in c.msgs.iter().rev().filter_map(|m| m.midia.as_ref()).filter(|f| !f.video) {
                let arte = f.arte();
                if !self.midias_ja.contains(&arte) {
                    if !f.arquivo().exists() {
                        let _ = fila.ja.send(f.clone());
                    }
                    self.midias_ja.insert(arte);
                }
            }
        }
        let mut ordem: Vec<&Chat> = self.a.chats.values().collect();
        ordem.sort_by(|a, b| b.ts.cmp(&a.ts));
        for c in ordem {
            for f in c.msgs.iter().rev().filter_map(|m| m.midia.as_ref()) {
                let arte = f.arte();
                if self.midias_ja.contains(&arte) || self.midias_pedidas.contains(&arte) {
                    continue;
                }
                let grande = f.video && f.tamanho > VIDEO_FUNDO;
                if !grande && !f.arquivo().exists() {
                    let _ = fila.fundo.send(f.clone());
                }
                self.midias_pedidas.insert(arte);
            }
        }
    }

    fn nome(&self, jid: &str, chat: &Chat) -> String {
        // Numa conversa a dois, o nome salvo na agenda é o que a pessoa reconhece.
        if !chat.grupo {
            if let Some(n) = self.ids(jid).find_map(|id| self.a.agenda.get(id)) {
                return n.clone();
            }
        }
        if !chat.nome.is_empty() {
            return chat.nome.clone();
        }
        self.nome_de(jid, chat.grupo)
    }

    /// A conversa na tela: a espiada na lista, senão a aberta.
    fn na_tela(&self) -> String {
        if self.vista.is_empty() { self.aberta.clone() } else { self.vista.clone() }
    }

    /// Mostra a conversa selecionada sem abrir: nada vai para o WhatsApp. Se ela não é a
    /// aberta, a aberta deixa de ser (o que chega nela volta a contar como não lida).
    fn espiar(&mut self, jid: String) {
        if self.aberta != jid {
            self.aberta.clear();
        }
        self.vista = jid;
        self.publicar();
    }

    /// O retrato da tela a partir do que está guardado.
    fn montar(&mut self) {
        let vista = self.na_tela();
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
                let tel = self.ids(jid).map(numero).find(|n| !n.is_empty()).unwrap_or_default();
                let foto = self.a.fotos.get(*jid).filter(|id| !id.is_empty()).map(|id| chave_foto(jid, id)).unwrap_or_default();
                Pessoa {
                    xuid: (*jid).clone(),
                    gamertag: self.nome(jid, c),
                    online: !c.grupo && self.ids(jid).any(|id| self.presencas.get(id).is_some_and(|p| p.0)),
                    presenca: if c.grupo { "Grupo".into() } else if tel.is_empty() { "Conversa".into() } else { tel },
                    foto,
                    favorito: false,
                    nao_lida: c.nao_lidas > 0,
                    ultima,
                }
            })
            .collect();
        self.r.titulo = "WhatsApp".into();
        self.r.eu = self.a.eu.clone();
        self.r.conversa_com = vista.clone();
        self.r.presenca = self.linha_de_presenca(&vista, eh_grupo(&vista));
        self.r.mensagens = self
            .a
            .chats
            .get(&vista)
            .map(|c| {
                c.msgs
                    .iter()
                    .map(|m| Mensagem {
                        texto: m.texto.clone(),
                        minha: m.minha,
                        hora: crate::xbox_social::hora_local(&iso(m.ts)),
                        autor: if c.grupo && !m.minha { self.autor(m) } else { m.autor.clone() },
                        imagem: m.midia.as_ref().map(Midia::arte).unwrap_or_default(),
                        foto: m.midia.as_ref().is_some_and(|f| f.foto),
                        video: m.midia.as_ref().is_some_and(|f| f.video),
                        legenda: if m.midia.as_ref().is_some_and(|f| f.foto || f.video) { legenda(&m.texto) } else { String::new() },
                        foto_autor: if c.grupo && !m.minha { self.foto_de(&m.de) } else { String::new() },
                        arquivo: m.midia.as_ref().filter(|f| f.foto || f.video).map(|f| f.arquivo().to_string_lossy().into_owned()).unwrap_or_default(),
                        id: m.id.clone(),
                        estado: if m.minha { m.estado } else { 0 },
                        cita_autor: if m.cita_texto.is_empty() { String::new() } else { self.autor_citado(c, m) },
                        cita_texto: m.cita_texto.clone(),
                    })
                    .collect()
            })
            .unwrap_or_default();
    }

    /// Quem escreveu a mensagem citada: "Você", o autor guardado ou o nome pelo JID.
    fn autor_citado(&self, c: &Chat, m: &Msg) -> String {
        if let Some(q) = c.msgs.iter().find(|q| !m.cita_id.is_empty() && q.id == m.cita_id) {
            return if q.minha { "Você".into() } else if c.grupo { self.autor(q) } else { self.nome_de(&q.de, false) };
        }
        if m.cita_de.is_empty() {
            return String::new();
        }
        if !c.grupo && !self.ids(&self.na_tela()).any(|id| id == m.cita_de) {
            return "Você".into();
        }
        self.nome_de(&m.cita_de, false)
    }

    fn guardar(&mut self) {
        if !self.sujo || self.a.eu.is_empty() || !self.gravavel {
            return;
        }
        self.sujo = false;
        let manter = [self.aberta.clone(), self.vista.clone()];
        let manter = [manter[0].as_str(), manter[1].as_str()];
        let mut limite = GUARDA_CONVERSAS;
        loop {
            podar_conversas(&mut self.a.chats, limite, &manter);
            let Ok(json) = serde_json::to_vec(&self.a) else { return };
            if json.len() > GUARDA_BYTES && limite > CONVERSAS / 4 {
                limite /= 2;
                continue;
            }
            // Não gravou (arquivo preso pelo antivírus...): tenta de novo na próxima
            // volta e na saída, em vez de dar por guardado.
            if crate::secrets::save_large(&arquivo_conversas(), &json).is_err() {
                self.sujo = true;
            }
            return;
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
                let (fila, ja, fundo) = filas();
                tokio::spawn(baixar_fotos(h.client(), ja, fundo, self.ev.clone()));
                self.fotos_fila = Some(fila);
                let (fila, ja, fundo) = filas();
                tokio::spawn(baixar_midias(h.client(), ja, fundo, self.ev.clone()));
                self.midias_fila = Some(fila);
                self.limpar_filas();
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
        self.fotos_fila = None;
        self.midias_fila = None;
        self.limpar_filas();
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
            match c.msgs.iter_mut().find(|x| !m.id.is_empty() && x.id == m.id) {
                // Já guardada: só o estado de entrega pode ter andado.
                Some(x) => x.estado = x.estado.max(m.estado),
                None => c.msgs.push(m),
            }
        }
        c.msgs.sort_by_key(|m| m.ts);
        let sobra = c.msgs.len().saturating_sub(POR_CONVERSA);
        c.msgs.drain(..sobra);
    }

    /// As conversas que só têm LID: o número pode estar no mapeamento que a
    /// biblioteca guardou (ela aprende com cada mensagem e com o histórico).
    fn procurar_numeros(&mut self) {
        let Some(cliente) = self.cliente.clone() else { return };
        let faltam: Vec<String> = self.a.chats.keys().filter(|j| eh_lid(j) && !self.a.numeros.contains_key(*j)).cloned().collect();
        if faltam.is_empty() {
            return;
        }
        let ev = self.ev.clone();
        tokio::spawn(async move {
            let mut achados = Vec::new();
            for lid in faltam {
                let Ok(j) = lid.parse::<Jid>() else { continue };
                if let Ok(Some(e)) = cliente.get_lid_pn_entry(&j).await {
                    achados.push((lid, format!("{}@s.whatsapp.net", e.phone_number)));
                }
            }
            if !achados.is_empty() {
                let _ = ev.send(Ev::Numeros(achados));
            }
        });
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
        self.vista = jid.clone();
        if !eh_grupo(&jid) && self.presenca_pedida.insert(jid.clone()) {
            if let (Some(cliente), Ok(alvo)) = (self.cliente.clone(), jid.parse::<Jid>()) {
                tokio::spawn(async move {
                    let _ = cliente.presence().subscribe(alvo).await;
                });
            }
        }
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

    /// A pessoa abriu uma foto ou vídeo: baixa agora, na frente de tudo, mesmo
    /// que tenha falhado antes.
    fn baixar_agora(&mut self, jid: &str, arte: &str) {
        let Some(f) = self.a.chats.get(jid).and_then(|c| c.msgs.iter().filter_map(|m| m.midia.as_ref()).find(|f| f.arte() == arte)).cloned() else { return };
        if f.arquivo().exists() {
            return;
        }
        if self.r.midias_falharam.remove(arte) {
            self.publicar();
        }
        match &self.midias_fila {
            Some(fila) => {
                let _ = fila.ja.send(f.clone());
            }
            None => {
                self.r.midias_falharam.insert(arte.to_string());
                self.publicar();
            }
        }
    }

    fn limpar_filas(&mut self) {
        self.fotos_vistas.clear();
        self.fotos_ja.clear();
        self.midias_pedidas.clear();
        self.midias_ja.clear();
    }

    fn enviar(&mut self, jid: String, texto: String, responde: Option<String>) {
        let texto = texto.trim().to_string();
        if texto.is_empty() {
            return;
        }
        // A mensagem citada: o id, quem escreveu (eu, no meu número) e o texto.
        let citada = responde.and_then(|id| {
            let c = self.a.chats.get(&jid)?;
            let q = c.msgs.iter().find(|q| q.id == id)?;
            let de = if q.minha {
                self.cliente.as_ref().and_then(|c| c.persistence_manager().get_device_snapshot().pn.clone()).map(|j| j.to_non_ad_string()).unwrap_or_default()
            } else if c.grupo {
                q.de.clone()
            } else {
                jid.clone()
            };
            Some((q.id.clone(), de, q.texto.clone()))
        });
        let (Some(cliente), Ok(destino)) = (self.cliente.clone(), jid.parse::<Jid>()) else {
            self.r.aviso = "Sem conexão com o WhatsApp agora.".into();
            self.publicar();
            return;
        };
        self.r.enviando = true;
        self.publicar();
        let ev = self.ev.clone();
        let cita_id = citada.as_ref().map(|c| c.0.clone()).unwrap_or_default();
        tokio::spawn(async move {
            let envio = match citada {
                Some((id, de, citado)) => {
                    use whatsapp_rust::waproto::buffa::MessageField;
                    let mut original = wa::Message::default();
                    original.conversation = Some(citado);
                    let contexto = whatsapp_rust::wacore::proto_helpers::build_quote_context(id, de, &original);
                    let mut corpo = wa::message::ExtendedTextMessage::default();
                    corpo.text = Some(texto.clone());
                    corpo.context_info = MessageField::some(contexto);
                    let mut msg = wa::Message::default();
                    msg.extended_text_message = MessageField::some(corpo);
                    cliente.send_message(destino, msg).await
                }
                None => cliente.send_text(destino, texto.clone()).await,
            };
            let r = match envio {
                Ok(feito) => Ok(feito.message_id.to_string()),
                Err(e) => Err(format!("Não enviou: {e}")),
            };
            let _ = ev.send(Ev::Enviada(format!("{jid}\n{cita_id}\n{texto}"), r));
        });
    }
}

/// Comprime a imagem para o cache de ícones, com a chave dada: o quadrado do
/// meio, sem esticar.
async fn guardar_arte(bytes: Vec<u8>, chave: String, raiz: PathBuf) -> bool {
    tokio::task::spawn_blocking(move || {
        crate::covers::init_com();
        let cache = crate::covers::Cache::sized(raiz, crate::covers::ICON_BYTES);
        crate::covers::prepare_square(&bytes, crate::covers::ICON_SIDE).is_ok_and(|b| cache.put(&chave, &b).is_ok())
    })
    .await
    .unwrap_or(false)
}

/// Quem escreveu numa conversa de grupo, das mensagens mais novas para as
/// mais velhas, sem repetir.
fn autores(c: &Chat) -> impl Iterator<Item = &str> + '_ {
    let mut vistos = std::collections::HashSet::new();
    c.msgs.iter().rev().filter(move |m| c.grupo && !m.minha && !m.de.is_empty() && vistos.insert(m.de.as_str())).map(|m| m.de.as_str())
}

/// Baixa as figurinhas, fotos e vídeos um por vez, a fila da frente primeiro.
/// O original vai para `whatsapp\midia` e a arte pequena para o cache de
/// ícones. O que já está no disco (pedido nas duas filas) é pulado.
async fn baixar_midias(cliente: Arc<Client>, mut ja: mpsc::UnboundedReceiver<Midia>, mut fundo: mpsc::UnboundedReceiver<Midia>, ev: mpsc::UnboundedSender<Ev>) {
    let raiz = crate::covers::Cache::icons().root().to_path_buf();
    let _ = std::fs::create_dir_all(pasta_midia());
    while let Some(f) = proximo(&mut ja, &mut fundo).await {
        let arte = f.arte();
        let destino = f.arquivo();
        if destino.exists() {
            continue;
        }
        let limite = DownloadLimits::new(f.limite(), f.limite());
        let espera = Duration::from_secs(if f.video { 600 } else { 60 });
        let enc = (!f.enc.is_empty()).then(|| f.enc.clone().into());
        let sha = (!f.sha.is_empty()).then(|| f.sha.clone().into());
        let tamanho = (f.tamanho > 0).then_some(f.tamanho);
        let baixado = if f.video {
            let mut pedido = wa::message::VideoMessage::default();
            pedido.direct_path = Some(f.caminho.clone());
            pedido.media_key = Some(f.chave.clone().into());
            pedido.file_enc_sha256 = enc;
            pedido.file_sha256 = sha;
            pedido.file_length = tamanho;
            tokio::time::timeout(espera, cliente.download(&pedido, limite)).await
        } else if f.foto {
            let mut pedido = wa::message::ImageMessage::default();
            pedido.direct_path = Some(f.caminho.clone());
            pedido.media_key = Some(f.chave.clone().into());
            pedido.file_enc_sha256 = enc;
            pedido.file_sha256 = sha;
            pedido.file_length = tamanho;
            tokio::time::timeout(espera, cliente.download(&pedido, limite)).await
        } else {
            let mut pedido = wa::message::StickerMessage::default();
            pedido.direct_path = Some(f.caminho.clone());
            pedido.media_key = Some(f.chave.clone().into());
            pedido.file_enc_sha256 = enc;
            pedido.file_sha256 = sha;
            pedido.file_length = tamanho;
            tokio::time::timeout(espera, cliente.download(&pedido, limite)).await
        };
        // Mídia velha some do servidor: fica a miniatura (ou o texto "[Foto]").
        let Ok(Ok(bytes)) = baixado else {
            let _ = ev.send(Ev::MidiaFalhou(arte));
            continue;
        };
        let parcial = destino.with_extension("parcial");
        let gravou = tokio::fs::write(&parcial, &bytes).await.is_ok() && tokio::fs::rename(&parcial, &destino).await.is_ok();
        if !gravou {
            let _ = tokio::fs::remove_file(&parcial).await;
        }
        // O vídeo fica com a miniatura que veio na mensagem.
        if !f.video {
            guardar_arte(bytes, arte.clone(), raiz.clone()).await;
        }
        let _ = ev.send(if gravou { Ev::Arte } else { Ev::MidiaFalhou(arte) });
        tokio::time::sleep(Duration::from_millis(60)).await;
    }
}

/// A fila das fotos de perfil: uma por vez, com folga entre elas. Um "devagar"
/// do servidor (429) pausa a fila em vez de insistir.
async fn baixar_fotos(cliente: Arc<Client>, mut ja: mpsc::UnboundedReceiver<String>, mut fundo: mpsc::UnboundedReceiver<String>, ev: mpsc::UnboundedSender<Ev>) {
    let http = reqwest::Client::builder().timeout(Duration::from_secs(20)).build().unwrap_or_default();
    let raiz = crate::covers::Cache::icons().root().to_path_buf();
    while let Some(jid) = proximo(&mut ja, &mut fundo).await {
        let Ok(j) = jid.parse::<Jid>() else { continue };
        let alvo = if eh_grupo(&jid) { ProfilePictureTarget::Group(&j) } else { ProfilePictureTarget::Contact(&j) };
        let pedido = ProfilePictureRequest::new(alvo, ProfilePictureType::Full).timeout(Some(Duration::from_secs(15)));
        match cliente.pictures().lookup(pedido).await {
            Ok(ProfilePictureLookup::Found(f)) => {
                let chave = chave_foto(&jid, &f.id);
                let mut pronta = crate::covers::Cache::icons().get_exists(&chave);
                if !pronta {
                    if let Ok(r) = http.get(&f.url).send().await {
                        if r.status().is_success() {
                            if let Ok(b) = r.bytes().await {
                                pronta = guardar_arte(b.to_vec(), chave, raiz.clone()).await;
                            }
                        }
                    }
                }
                if pronta {
                    let _ = ev.send(Ev::Foto(jid, Some(f.id)));
                }
            }
            // Sem foto, ou a privacidade da pessoa não deixa ver.
            Ok(_) => {
                let _ = ev.send(Ev::Foto(jid, None));
            }
            Err(_) => tokio::time::sleep(Duration::from_secs(20)).await,
        }
        tokio::time::sleep(Duration::from_millis(350)).await;
    }
}

async fn laco(mut entrada: mpsc::UnboundedReceiver<Comando>, partilha: Arc<Mutex<(u64, Retrato)>>, chamada_partilha: Arc<Mutex<(u64, Chamada)>>, avisos: std::sync::mpsc::Sender<Aviso>) {
    let (ev_tx, mut ev_rx) = mpsc::unbounded_channel::<Ev>();
    let (arquivo, gravavel) = ler_arquivo();
    let mut m = Mundo::novo(partilha, chamada_partilha, ev_tx, avisos, arquivo);
    m.gravavel = gravavel;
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
                        if m.r.estado == Estado::Pronto {
                            m.presenca_propria(true);
                        }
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
                        m.presenca_propria(false);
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
                        m.gravavel = true;
                        m.aberta.clear(); m.vista.clear();
                        m.r = Retrato { aviso: "Você saiu do WhatsApp neste PC.".into(), ..Default::default() };
                        m.publicar();
                    }
                    Comando::Conversa(jid) => m.abrir_conversa(jid).await,
                    Comando::Espiar(jid) => m.espiar(jid),
                    Comando::Enviar { chave, texto, responde } => m.enviar(chave, texto, responde),
                    Comando::BaixarMidia(jid, arte) => m.baixar_agora(&jid, &arte),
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
                        m.presenca_pedida.clear();
                        m.publicar();
                        m.procurar_numeros();
                        if aba_aberta {
                            m.presenca_propria(true);
                        }
                    }
                    Ev::Recibo(chat, ids, estado) => {
                        // A conversa pode estar guardada pelo número e o recibo vir pelo LID (ou o contrário).
                        let alvos: Vec<String> = m.ids(&chat).map(str::to_string).chain(m.a.numeros.iter().filter(|(_, n)| **n == chat).map(|(l, _)| l.clone())).collect();
                        let mut mudou = false;
                        for alvo in alvos {
                            if let Some(c) = m.a.chats.get_mut(&alvo) {
                                for msg in c.msgs.iter_mut().filter(|x| x.minha && ids.contains(&x.id)) {
                                    if estado > msg.estado {
                                        msg.estado = estado;
                                        mudou = true;
                                    }
                                }
                            }
                        }
                        if mudou {
                            m.sujo = true;
                            m.publicar();
                        }
                    }
                    Ev::Presenca(jid, online, visto) => {
                        let anterior = m.presencas.get(&jid).copied();
                        let visto = if visto == 0 && !online { anterior.map_or(0, |p| if p.0 { agora() } else { p.1 }) } else { visto };
                        m.presencas.insert(jid, (online, visto));
                        m.publicar();
                    }
                    Ev::Digitando(chat, quem, tipo) => {
                        if tipo == 0 {
                            m.digitando.remove(&chat);
                        } else {
                            m.digitando.insert(chat, (quem, tipo));
                        }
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
                        m.gravavel = true;
                        m.aberta.clear(); m.vista.clear();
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
                    Ev::Historico(chats, nomes, numeros) => {
                        m.a.nomes.extend(nomes);
                        m.a.numeros.extend(numeros);
                        for (jid, c) in chats {
                            m.juntar(jid, c);
                        }
                        m.sujo = true;
                        m.publicar();
                    }
                    Ev::Contato(jids, nome) => {
                        for jid in jids {
                            m.a.agenda.insert(jid, nome.clone());
                        }
                        m.sujo = true;
                        m.publicar();
                    }
                    Ev::Numeros(pares) => {
                        let novos = pares.into_iter().filter(|(lid, pn)| m.a.numeros.insert(lid.clone(), pn.clone()).as_ref() != Some(pn)).count();
                        if novos > 0 {
                            m.sujo = true;
                            m.publicar();
                        }
                    }
                    Ev::Foto(jid, id) => {
                        m.a.fotos.insert(jid, id.unwrap_or_default());
                        m.sujo = true;
                        m.r.fotos += 1;
                        m.publicar();
                    }
                    Ev::FotoMudou(jid) => {
                        let conhecida = m.a.fotos.remove(&jid).is_some() || m.a.chats.contains_key(&jid);
                        m.fotos_ja.remove(&jid);
                        m.fotos_vistas.remove(&jid);
                        if let Some(fila) = &m.fotos_fila {
                            if conhecida {
                                m.fotos_vistas.insert(jid.clone());
                                let _ = fila.fundo.send(jid);
                            }
                        }
                    }
                    Ev::Arte => {
                        m.r.fotos += 1;
                        m.publicar();
                    }
                    Ev::Miniaturas(minis) => {
                        let raiz = crate::covers::Cache::icons().root().to_path_buf();
                        let ev = m.ev.clone();
                        tokio::spawn(async move {
                            let icones = crate::covers::Cache::icons();
                            let mut novas = false;
                            for (arte, jpeg) in minis {
                                if !icones.get_exists(&arte) {
                                    novas |= guardar_arte(jpeg, arte, raiz.clone()).await;
                                }
                            }
                            if novas {
                                let _ = ev.send(Ev::Arte);
                            }
                        });
                    }
                    Ev::MidiaFalhou(arte) => {
                        m.r.midias_falharam.insert(arte);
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
                        let mut partes = chave.splitn(3, '\n');
                        let (jid, cita_id, texto) = (partes.next().unwrap_or("").to_string(), partes.next().unwrap_or("").to_string(), partes.next().unwrap_or("").to_string());
                        match r {
                            Ok(id) => {
                                let grupo = eh_grupo(&jid);
                                let citada = m.a.chats.get(&jid).and_then(|c| c.msgs.iter().find(|q| !cita_id.is_empty() && q.id == cita_id)).map(|q| (q.de.clone(), q.texto.chars().take(200).collect::<String>()));
                                let (cita_de, cita_texto) = citada.unwrap_or_default();
                                let msg = Msg { id, texto, minha: true, ts: agora(), estado: 1, cita_id, cita_de, cita_texto, ..Default::default() };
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

    #[test]
    fn espiar_mostra_a_conversa_sem_marcar_como_lida() {
        let mut m = mundo();
        let (a, b) = ("a@s.whatsapp.net", "b@s.whatsapp.net");
        m.juntar(a.into(), Chat { ts: 1, msgs: vec![Msg { id: "1".into(), texto: "oi".into(), ts: 1, ..Default::default() }], ..Default::default() });
        m.juntar(b.into(), Chat { ts: 2, msgs: vec![Msg { id: "2".into(), texto: "e aí".into(), ts: 2, ..Default::default() }], ..Default::default() });
        m.a.chats.get_mut(a).unwrap().nao_lidas = 1;
        m.aberta = b.into();
        m.espiar(a.into());
        assert_eq!(m.r.conversa_com, a);
        assert_eq!(m.r.mensagens[0].texto, "oi");
        assert_eq!(m.a.chats[a].nao_lidas, 1, "espiar não lê");
        assert!(m.aberta.is_empty(), "a aberta deixa de ser: o que chega nela volta a contar como não lida");
    }
    use super::*;

    #[test]
    fn conversas_que_nao_abrem_vao_para_o_lado_em_vez_de_sumir() {
        let dir = std::env::temp_dir().join(format!("vitrine-whatsapp-ler-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let caminho = dir.join("conversas.dpapi");
        // Não existe: começa vazio e pode gravar.
        let (a, gravavel) = ler_arquivo_em(&caminho);
        assert!(a.chats.is_empty() && gravavel);
        // Guardado direito: volta inteiro.
        let mut certo = Arquivo { eu: "eu".into(), ..Default::default() };
        certo.chats.insert("a".into(), Chat { ts: 1, ..Default::default() });
        crate::secrets::save_large(&caminho, &serde_json::to_vec(&certo).unwrap()).unwrap();
        let (a, gravavel) = ler_arquivo_em(&caminho);
        assert!(a.chats.contains_key("a") && a.eu == "eu" && gravavel);
        // Existe e não abre: não é trocado por uma lista vazia; fica do lado, intacto.
        std::fs::write(&caminho, b"nao e dpapi").unwrap();
        let (a, gravavel) = ler_arquivo_em(&caminho);
        assert!(a.eu.is_empty() && gravavel);
        assert!(!caminho.exists());
        assert_eq!(std::fs::read(dir.join("conversas.dpapi.ilegivel")).unwrap(), b"nao e dpapi");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn podar_fica_com_as_mais_novas_e_com_a_da_tela() {
        let mut chats: HashMap<String, Chat> = (0..10).map(|i| (format!("c{i}"), Chat { ts: i, ..Default::default() })).collect();
        podar_conversas(&mut chats, 3, &["c0", ""]);
        let mut ficou: Vec<&str> = chats.keys().map(String::as_str).collect();
        ficou.sort();
        assert_eq!(ficou, ["c0", "c7", "c8", "c9"]);
    }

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
    fn sinais_de_entrega_nunca_voltam_para_tras() {
        assert_eq!((estado_do_status(Some(2)), estado_do_status(Some(3)), estado_do_status(Some(4)), estado_do_status(Some(5)), estado_do_status(None)), (1, 2, 3, 3, 0));
        let (tx, _rx) = mpsc::unbounded_channel();
        let (avisos, _a) = std::sync::mpsc::channel();
        let mut m = Mundo::novo(Arc::default(), Arc::default(), tx, avisos, Arquivo::default());
        let msg = |estado| Msg { id: "x".into(), texto: "oi".into(), minha: true, ts: 1, estado, ..Default::default() };
        m.juntar("a".into(), Chat { msgs: vec![msg(3)], ..Default::default() });
        // O histórico chega depois com um status mais velho: a lida continua lida.
        m.juntar("a".into(), Chat { msgs: vec![msg(1)], ..Default::default() });
        assert_eq!(m.a.chats["a"].msgs[0].estado, 3);
        m.juntar("b".into(), Chat { msgs: vec![msg(1)], ..Default::default() });
        m.juntar("b".into(), Chat { msgs: vec![msg(2)], ..Default::default() });
        assert_eq!(m.a.chats["b"].msgs[0].estado, 2);
    }

    #[test]
    fn visto_por_ultimo_diz_hoje_ou_a_data() {
        let agora = agora();
        assert!(visto_por_ultimo(agora - 60, agora).starts_with("visto por último hoje às "));
        assert!(visto_por_ultimo(agora - 9 * 86_400, agora).starts_with("visto por último em "));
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

    fn mundo() -> Mundo {
        let (tx, _rx) = mpsc::unbounded_channel();
        let (avisos, _a) = std::sync::mpsc::channel();
        Mundo::novo(Arc::default(), Arc::default(), tx, avisos, Arquivo::default())
    }

    #[test]
    fn quem_so_tem_lid_aparece_pelo_numero_e_pela_agenda() {
        let mut m = mundo();
        let lid = "987654321012345@lid";
        let pn = "5511987654321@s.whatsapp.net";
        m.juntar(lid.into(), Chat { msgs: vec![Msg { id: "1".into(), texto: "oi".into(), ts: 1, ..Default::default() }], ..Default::default() });
        m.montar();
        assert_eq!(m.r.lista[0].gamertag, "Contato", "sem mapeamento não há o que mostrar");
        m.a.numeros.insert(lid.into(), pn.into());
        m.montar();
        assert_eq!(m.r.lista[0].gamertag, "+55 11 98765-4321");
        assert_eq!(m.r.lista[0].presenca, "+55 11 98765-4321");
        m.a.nomes.insert(pn.into(), "Perfil".into());
        m.montar();
        assert_eq!(m.r.lista[0].gamertag, "Perfil");
        m.a.agenda.insert(pn.into(), "Mãe".into());
        m.montar();
        assert_eq!(m.r.lista[0].gamertag, "Mãe", "a agenda vence o nome do perfil");
    }

    #[test]
    fn agenda_vence_o_nome_do_historico_so_em_conversa_a_dois() {
        let mut m = mundo();
        m.juntar("5511@s.whatsapp.net".into(), Chat { nome: "Antigo".into(), ts: 2, msgs: vec![Msg { id: "1".into(), ts: 2, ..Default::default() }], ..Default::default() });
        m.juntar("1203@g.us".into(), Chat { nome: "Família".into(), grupo: true, ts: 1, msgs: vec![Msg { id: "2".into(), ts: 1, ..Default::default() }], ..Default::default() });
        m.a.agenda.insert("5511@s.whatsapp.net".into(), "Novo".into());
        m.a.agenda.insert("1203@g.us".into(), "Não usar".into());
        m.montar();
        assert_eq!(m.r.lista[0].gamertag, "Novo");
        assert_eq!(m.r.lista[1].gamertag, "Família");
    }

    #[test]
    fn autor_do_grupo_usa_a_agenda_e_a_foto_usa_o_id_guardado() {
        let mut m = mundo();
        let g = "1203@g.us";
        let de = "111@lid";
        m.a.numeros.insert(de.into(), "5511999998888@s.whatsapp.net".into());
        m.a.agenda.insert("5511999998888@s.whatsapp.net".into(), "Tia".into());
        m.a.fotos.insert(g.into(), "abc".into());
        m.juntar(g.into(), Chat { grupo: true, msgs: vec![Msg { id: "1".into(), texto: "oi".into(), ts: 1, autor: "~tia".into(), de: de.into(), ..Default::default() }], ..Default::default() });
        m.aberta = g.into();
        m.montar();
        assert_eq!(m.r.mensagens[0].autor, "Tia");
        assert_eq!(m.r.lista[0].foto, chave_foto(g, "abc"));
        m.a.fotos.insert(g.into(), String::new());
        m.montar();
        assert_eq!(m.r.lista[0].foto, "", "sem foto, sem chave");
    }

    #[test]
    fn figurinha_vira_imagem_pela_chave_do_conteudo() {
        let mut m = mundo();
        let f = Midia { caminho: "/v/t62".into(), chave: vec![1; 32], enc: vec![2; 32], sha: vec![0xab, 0x01], tamanho: 10, ..Default::default() };
        assert_eq!(f.arte(), "whatsapp-figurinha:ab01");
        m.juntar("a@s.whatsapp.net".into(), Chat { msgs: vec![Msg { id: "1".into(), texto: "[Figurinha]".into(), ts: 1, midia: Some(f.clone()), ..Default::default() }], ..Default::default() });
        m.aberta = "a@s.whatsapp.net".into();
        m.montar();
        assert_eq!(m.r.mensagens[0].imagem, f.arte());
        assert_eq!(m.r.mensagens[0].texto, "[Figurinha]", "o texto fica para quando a imagem não baixar");
        // E sobrevive ao arquivo guardado.
        let json = serde_json::to_vec(&m.a).unwrap();
        let volta: Arquivo = serde_json::from_slice(&json).unwrap();
        assert_eq!(volta.chats["a@s.whatsapp.net"].msgs[0].midia.as_ref(), Some(&f));
    }

    #[test]
    fn arquivo_antigo_sem_campos_novos_ainda_abre() {
        let a: Arquivo = serde_json::from_str(r#"{"eu":"x","nomes":{},"chats":{"a":{"nome":"","grupo":false,"ts":1,"nao_lidas":0,"msgs":[{"id":"1","texto":"oi","minha":false,"ts":1,"autor":"","de":""}]}}}"#).unwrap();
        assert!(a.agenda.is_empty() && a.numeros.is_empty() && a.fotos.is_empty());
        assert!(a.chats["a"].msgs[0].midia.is_none());
        // E a figurinha guardada antes do nome novo do campo.
        let a: Arquivo = serde_json::from_str(r#"{"eu":"x","nomes":{},"chats":{"a":{"nome":"","grupo":false,"ts":1,"nao_lidas":0,"msgs":[{"id":"1","texto":"[Figurinha]","minha":false,"ts":1,"autor":"","de":"","figurinha":{"caminho":"/v","chave":[1],"enc":[],"sha":[171],"tamanho":1}}]}}}"#).unwrap();
        let f = a.chats["a"].msgs[0].midia.as_ref().unwrap();
        assert!(!f.foto);
        assert_eq!(f.arte(), "whatsapp-figurinha:ab");
    }

    #[test]
    fn foto_mandada_vai_no_balao_com_a_legenda() {
        let mut m = mundo();
        let f = Midia { caminho: "/v".into(), chave: vec![1], sha: vec![0xcd], tamanho: 10, foto: true, ..Default::default() };
        assert_eq!(f.arte(), "whatsapp-foto:cd");
        m.juntar("a@s.whatsapp.net".into(), Chat { msgs: vec![
            Msg { id: "1".into(), texto: "[Foto] na praia".into(), ts: 1, midia: Some(f.clone()), ..Default::default() },
            Msg { id: "2".into(), texto: "[Foto]".into(), ts: 2, midia: Some(f.clone()), ..Default::default() },
        ], ..Default::default() });
        m.aberta = "a@s.whatsapp.net".into();
        m.montar();
        assert!(m.r.mensagens[0].foto);
        assert_eq!(m.r.mensagens[0].legenda, "na praia");
        assert_eq!(m.r.mensagens[1].legenda, "");
        assert_eq!(m.r.mensagens[0].foto_autor, "", "conversa a dois não tem foto ao lado");
    }

    #[test]
    fn video_mostra_a_miniatura_e_abre_o_original() {
        let mut m = mundo();
        let v = Midia { caminho: "/v".into(), chave: vec![1], sha: vec![0xee], tamanho: 10, video: true, ..Default::default() };
        let f = Midia { foto: true, video: false, ..v.clone() };
        let g = Midia { video: false, ..v.clone() };
        assert_eq!(v.arte(), "whatsapp-video:ee");
        assert!(v.arquivo().to_string_lossy().ends_with(".mp4"));
        assert!(f.arquivo().to_string_lossy().ends_with(".jpg"));
        assert_ne!(v.arquivo(), f.arquivo(), "o mesmo conteúdo em tipos diferentes não se mistura");
        m.juntar("a@s.whatsapp.net".into(), Chat { msgs: vec![
            Msg { id: "1".into(), texto: "[Vídeo] gol".into(), ts: 1, midia: Some(v.clone()), ..Default::default() },
            Msg { id: "2".into(), texto: "[Figurinha]".into(), ts: 2, midia: Some(g), ..Default::default() },
        ], ..Default::default() });
        m.aberta = "a@s.whatsapp.net".into();
        m.montar();
        let r = &m.r.mensagens;
        assert!(r[0].video && !r[0].foto);
        assert_eq!(r[0].legenda, "gol");
        assert_eq!(r[0].imagem, v.arte());
        assert_eq!(r[0].arquivo, v.arquivo().to_string_lossy());
        assert_eq!(r[1].arquivo, "", "figurinha não abre na tela cheia");
    }

    #[test]
    fn video_grande_demais_nem_entra() {
        let v = Midia { tamanho: VIDEO_MAX + 1, video: true, ..Default::default() };
        assert!(v.tamanho > v.limite());
        assert!(VIDEO_FUNDO < VIDEO_MAX && MIDIA_MAX < VIDEO_MAX);
    }

    #[test]
    fn no_grupo_cada_um_tem_a_propria_foto() {
        let mut m = mundo();
        let g = "1203@g.us";
        m.a.numeros.insert("111@lid".into(), "5511999998888@s.whatsapp.net".into());
        m.a.fotos.insert("5511999998888@s.whatsapp.net".into(), "f1".into());
        m.a.fotos.insert("222@lid".into(), String::new());
        m.juntar(g.into(), Chat { grupo: true, msgs: vec![
            Msg { id: "1".into(), texto: "oi".into(), ts: 1, de: "111@lid".into(), ..Default::default() },
            Msg { id: "2".into(), texto: "olá".into(), ts: 2, de: "222@lid".into(), ..Default::default() },
            Msg { id: "3".into(), texto: "eu".into(), ts: 3, minha: true, de: "eu@lid".into(), ..Default::default() },
        ], ..Default::default() });
        m.aberta = g.into();
        m.montar();
        assert_eq!(m.r.mensagens[0].foto_autor, chave_foto("5511999998888@s.whatsapp.net", "f1"), "a foto achada pelo número de quem só tem LID");
        assert_eq!(m.r.mensagens[1].foto_autor, "", "sem foto (ou escondida): fica a inicial");
        assert_eq!(m.r.mensagens[2].foto_autor, "");
        let quem: Vec<&str> = autores(&m.a.chats[g]).collect();
        assert_eq!(quem, ["222@lid", "111@lid"], "os autores, sem a gente e sem repetir");
    }

    #[test]
    fn proximo_da_fila_da_frente_primeiro() {
        let rt = tokio::runtime::Builder::new_current_thread().build().unwrap();
        rt.block_on(async {
            let (f, mut ja, mut fundo) = filas::<u32>();
            f.fundo.send(1).unwrap();
            f.fundo.send(2).unwrap();
            f.ja.send(9).unwrap();
            assert_eq!(proximo(&mut ja, &mut fundo).await, Some(9));
            assert_eq!(proximo(&mut ja, &mut fundo).await, Some(1));
            f.ja.send(8).unwrap();
            assert_eq!(proximo(&mut ja, &mut fundo).await, Some(8));
            assert_eq!(proximo(&mut ja, &mut fundo).await, Some(2));
            drop(f);
            assert_eq!(proximo(&mut ja, &mut fundo).await, None);
        });
    }
}
