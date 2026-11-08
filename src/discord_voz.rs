//! A voz das chamadas do Discord: o gateway de voz, o UDP e a cifra de ponta a ponta.
//!
//! AS REFERÊNCIAS SÃO ABERTAS: a página "Voice Connections" do Discord Userdoccers
//! (o protocolo), o Songbird (o cliente de voz em Rust do Serenity: a cifra do
//! transporte e o laço do gateway) e o `davey` com o guia de uso dele (o DAVE, a
//! criptografia de ponta a ponta que o Discord exige em toda chamada desde 1º de
//! março de 2026 — sem ela a conexão cai com o código 4017).
//!
//! O CAMINHO, depois que o gateway principal entregou sessão, token e servidor:
//!
//!   1. WebSocket de voz (v8) → Identify (com `max_dave_protocol_version`) → Ready
//!      (SSRC, IP e porta) → UDP + descoberta do IP de fora → Select Protocol →
//!      Session Description (a chave do transporte e a versão do DAVE).
//!   2. DAVE: um grupo MLS com quem está na chamada. O servidor de voz repassa as
//!      propostas, os commits e as boas-vindas (mensagens binárias 25 a 30); o
//!      `davey` cuida do MLS e das chaves por remetente. Aqui só se segue o
//!      roteiro das transições (21 a 24), como o guia do `davey` descreve.
//!   3. Mídia: microfone → Opus → DAVE → RTP → AES-256-GCM (ou XChaCha20) → UDP.
//!      Na volta, o mesmo ao contrário, e a soma de quem fala vai para a caixa.
//!
//! O SOM USA O MESMO MOTOR DO WHATSAPP (`whatsapp_audio`): 16 kHz mono. O Opus não
//! liga para a taxa de quem codifica; o relógio do RTP é que é sempre 48 kHz, então
//! cada quadro de 20 ms anda 960 no carimbo.
//!
//! SÓ MANDA QUANDO HÁ VOZ: um detector simples de nível liga e desliga a fala
//! (o anel verde do Discord), e cinco quadros de silêncio fecham cada trecho,
//! como o protocolo pede.

use std::collections::{HashMap, HashSet, VecDeque};
use std::num::NonZeroU16;
use std::sync::atomic::{AtomicBool, AtomicU16, AtomicU32, Ordering};
use std::sync::{mpsc as std_mpsc, Arc, Mutex};
use std::time::{Duration, Instant};

use aes_gcm::aead::{Aead, AeadInPlace, KeyInit, Payload};
use futures_util::{SinkExt, StreamExt};
use serde_json::{json, Value};
use tokio::net::UdpSocket;
use tokio::sync::mpsc;
use tokio_tungstenite::tungstenite::Message;

use crate::discord_video as video;
use crate::whatsapp_audio as som;

const VERSAO_GATEWAY: u8 = 8;
/// O tipo de carga do Opus no RTP do Discord.
const PT_OPUS: u8 = 120;
const TAXA: u32 = 16_000;
/// 20 ms a 16 kHz.
const QUADRO: usize = 320;
/// O relógio do RTP é de 48 kHz: 20 ms = 960.
const PASSO_RTP: u32 = 960;
const SILENCIO: [u8; 3] = [0xF8, 0xFF, 0xFE];
/// O nível (RMS) a partir do qual o microfone conta como fala.
const LIMIAR_VOZ: f32 = 420.0;
/// Quanto a fala fica ligada depois do último quadro com voz (15 × 20 ms).
const SEGURA_VOZ: u32 = 15;

/// Para onde conectar: o que o gateway principal entregou.
#[derive(Clone, Debug)]
pub struct Destino {
    /// O servidor de voz, sem `wss://`.
    pub endpoint: String,
    pub token: String,
    pub sessao: String,
    /// O servidor (guild) ou, numa DM, o próprio canal.
    pub servidor: String,
    pub canal: String,
    pub eu: u64,
    /// O grupo do DAVE: o canal, numa chamada; numa transmissão, o id do servidor dela menos 1.
    pub dave_canal: u64,
    /// É a transmissão da tela (Go Live): só manda vídeo, sem microfone nem alto-falante.
    pub transmissao: bool,
    /// É a transmissão de outra pessoa: só recebe (o vídeo e o som dela).
    pub assistir: bool,
}

pub enum Ordem {
    Mudo(bool),
    /// Liga ou desliga a câmera desta conta.
    Camera(bool),
    Sair,
}

#[derive(Debug)]
pub enum Aviso {
    /// O áudio está passando.
    Conectada,
    /// Entrou na chamada (ou já estava): o id.
    Entrou(u64),
    Saiu(u64),
    Falando { usuario: u64, falando: bool },
    /// O código de verificação da cifra de ponta a ponta (o mesmo do Discord).
    Privacidade(String),
    /// Há (ou deixou de haver) vídeo para mostrar: de alguém ou desta câmera.
    Video(bool),
    /// A câmera ligou (`Ok(true)`), desligou (`Ok(false)`) ou não deu.
    Camera(Result<bool, String>),
    /// A conexão acabou: vazio quando foi a pessoa que saiu.
    Fim(String),
}

/* ------------------------------------------------------------------------ */
/* A cifra do transporte (entre este PC e o servidor de voz)                  */
/* ------------------------------------------------------------------------ */

/// Os modos "rtpsize": o cabeçalho RTP é dado autenticado, a carga vai cifrada
/// com a etiqueta de 16 bytes e um contador de 4 bytes no fim faz de nonce.
enum Cifra {
    Aes(Box<aes_gcm::Aes256Gcm>),
    Chacha(chacha20poly1305::XChaCha20Poly1305),
}

impl Cifra {
    fn nova(modo: &str, chave: &[u8]) -> Option<Self> {
        match modo {
            "aead_aes256_gcm_rtpsize" => aes_gcm::Aes256Gcm::new_from_slice(chave).ok().map(|c| Cifra::Aes(Box::new(c))),
            "aead_xchacha20_poly1305_rtpsize" => chacha20poly1305::XChaCha20Poly1305::new_from_slice(chave).ok().map(Cifra::Chacha),
            _ => None,
        }
    }

    /// cabeçalho ‖ carga cifrada ‖ etiqueta ‖ contador.
    fn selar(&self, cabecalho: &[u8], carga: &[u8], contador: u32) -> Option<Vec<u8>> {
        let n4 = contador.to_be_bytes();
        let mut corpo = carga.to_vec();
        let etiqueta = match self {
            Cifra::Aes(c) => {
                let mut nonce = aes_gcm::Nonce::default();
                nonce[..4].copy_from_slice(&n4);
                c.encrypt_in_place_detached(&nonce, cabecalho, &mut corpo).ok()?.to_vec()
            }
            Cifra::Chacha(c) => {
                let mut nonce = chacha20poly1305::XNonce::default();
                nonce[..4].copy_from_slice(&n4);
                c.encrypt_in_place_detached(&nonce, cabecalho, &mut corpo).ok()?.to_vec()
            }
        };
        let mut pacote = Vec::with_capacity(cabecalho.len() + corpo.len() + etiqueta.len() + 4);
        pacote.extend_from_slice(cabecalho);
        pacote.extend_from_slice(&corpo);
        pacote.extend_from_slice(&etiqueta);
        pacote.extend_from_slice(&n4);
        Some(pacote)
    }

    /// `cifrado` traz a etiqueta no fim; `n4` é o contador que veio no pacote.
    fn abrir(&self, aad: &[u8], cifrado: &[u8], n4: &[u8]) -> Option<Vec<u8>> {
        match self {
            Cifra::Aes(c) => {
                let mut nonce = aes_gcm::Nonce::default();
                nonce[..4].copy_from_slice(n4);
                c.decrypt(&nonce, Payload { msg: cifrado, aad }).ok()
            }
            Cifra::Chacha(c) => {
                let mut nonce = chacha20poly1305::XNonce::default();
                nonce[..4].copy_from_slice(n4);
                c.decrypt(&nonce, Payload { msg: cifrado, aad }).ok()
            }
        }
    }
}

/// O modo do transporte: AES-GCM quando o servidor oferece (mais rápido), senão o
/// XChaCha20, que todo servidor tem.
fn escolher_modo(modos: &[String]) -> &'static str {
    if modos.iter().any(|m| m == "aead_aes256_gcm_rtpsize") { "aead_aes256_gcm_rtpsize" } else { "aead_xchacha20_poly1305_rtpsize" }
}

/* ------------------------------------------------------------------------ */
/* RTP                                                                        */
/* ------------------------------------------------------------------------ */

fn cabecalho_rtp(seq: u16, carimbo: u32, ssrc: u32) -> [u8; 12] {
    cabecalho(PT_OPUS, false, seq, carimbo, ssrc)
}

fn cabecalho(pt: u8, marca: bool, seq: u16, carimbo: u32, ssrc: u32) -> [u8; 12] {
    let mut h = [0u8; 12];
    h[0] = 0x80;
    h[1] = pt | if marca { 0x80 } else { 0 };
    h[2..4].copy_from_slice(&seq.to_be_bytes());
    h[4..8].copy_from_slice(&carimbo.to_be_bytes());
    h[8..12].copy_from_slice(&ssrc.to_be_bytes());
    h
}

/// Um pacote RTP que chegou, já sem a cifra do transporte e sem as extensões.
struct Rtp {
    pt: u8,
    marca: bool,
    seq: u16,
    carimbo: u32,
    ssrc: u32,
    carga: Vec<u8>,
}

/// Um pacote de voz que chegou: (SSRC, Opus).
#[cfg(test)]
fn abrir_rtp(cifra: &Cifra, p: &[u8]) -> Option<(u32, Vec<u8>)> {
    ler_rtp(cifra, p).filter(|r| r.pt == PT_OPUS).map(|r| (r.ssrc, r.carga))
}

fn ler_rtp(cifra: &Cifra, p: &[u8]) -> Option<Rtp> {
    if p.len() < 12 || p[0] >> 6 != 2 {
        return None; // a resposta do ping e o que não é RTP
    }
    if (200..=206).contains(&p[1]) {
        return None; // RTCP
    }
    let pt = p[1] & 0x7F;
    if pt != PT_OPUS && pt != video::PT_H264 {
        return None; // a retransmissão e o resto
    }
    let cc = (p[0] & 0x0F) as usize;
    let extensao = p[0] & 0x10 != 0;
    let enchimento = p[0] & 0x20 != 0;
    // No "rtpsize", o preâmbulo da extensão (4 bytes) fica às claras; os elementos vão cifrados.
    let aad = 12 + cc * 4 + if extensao { 4 } else { 0 };
    if p.len() < aad + 16 + 4 {
        return None;
    }
    let ssrc = u32::from_be_bytes([p[8], p[9], p[10], p[11]]);
    let fim = p.len() - 4;
    let mut claro = cifra.abrir(&p[..aad], &p[aad..fim], &p[fim..])?;
    if enchimento {
        let k = *claro.last()? as usize;
        claro.truncate(claro.len().checked_sub(k)?);
    }
    let pular = if extensao { u16::from_be_bytes([p[aad - 2], p[aad - 1]]) as usize * 4 } else { 0 };
    if claro.len() < pular {
        return None;
    }
    claro.drain(..pular);
    Some(Rtp { pt, marca: p[1] & 0x80 != 0, seq: u16::from_be_bytes([p[2], p[3]]), carimbo: u32::from_be_bytes([p[4], p[5], p[6], p[7]]), ssrc, carga: claro })
}

/// Um RTCP que chegou pede quadro-chave (PLI ou FIR)?
fn rtcp_pede_chave(cifra: &Cifra, p: &[u8]) -> bool {
    if p.len() < 8 + 16 + 4 || p[0] >> 6 != 2 || p[1] != 206 {
        return false;
    }
    let fmt = p[0] & 0x1F;
    // No "rtpsize", o cabeçalho e o SSRC de quem manda (8 bytes) ficam às claras.
    (fmt == 1 || fmt == 4) && cifra.abrir(&p[..8], &p[8..p.len() - 4], &p[p.len() - 4..]).is_some()
}

/// O PLI: pede a `para` um quadro-chave.
fn rtcp_pli(cifra: &Cifra, contador: u32, de: u32, para: u32) -> Option<Vec<u8>> {
    let mut h = [0x81u8, 206, 0, 2, 0, 0, 0, 0];
    h[4..8].copy_from_slice(&de.to_be_bytes());
    cifra.selar(&h, &para.to_be_bytes(), contador)
}

/// O pedido de descoberta do IP: tipo 1, tamanho 70, o SSRC e 66 zeros.
fn pedido_descoberta(ssrc: u32) -> [u8; 74] {
    let mut b = [0u8; 74];
    b[0..2].copy_from_slice(&1u16.to_be_bytes());
    b[2..4].copy_from_slice(&70u16.to_be_bytes());
    b[4..8].copy_from_slice(&ssrc.to_be_bytes());
    b
}

/// A resposta: (IP de fora, porta de fora).
fn ler_descoberta(b: &[u8]) -> Option<(String, u16)> {
    if b.len() < 74 || u16::from_be_bytes([b[0], b[1]]) != 2 {
        return None;
    }
    let ip = &b[8..72];
    let fim = ip.iter().position(|c| *c == 0).unwrap_or(ip.len());
    let ip = std::str::from_utf8(&ip[..fim]).ok()?.to_string();
    Some((ip, u16::from_be_bytes([b[72], b[73]])))
}

fn rms(q: &[i16]) -> f32 {
    if q.is_empty() {
        return 0.0;
    }
    let soma: f64 = q.iter().map(|s| (*s as f64) * (*s as f64)).sum();
    (soma / q.len() as f64).sqrt() as f32
}

/* ------------------------------------------------------------------------ */
/* O estado que as tarefas dividem                                            */
/* ------------------------------------------------------------------------ */

struct Comum {
    vivo: AtomicBool,
    mudo: AtomicBool,
    dave: Mutex<Option<davey::DaveSession>>,
    /// A versão do DAVE em uso (0 = só a cifra do transporte).
    versao: AtomicU16,
    /// A chamada desceu para só a cifra do transporte (alguém sem DAVE entrou).
    rebaixado: AtomicBool,
    /// SSRC → usuário, pelo Speaking (5) e pelo Video (12).
    donos: Mutex<HashMap<u32, u64>>,
    /// O que cada SSRC falou e ainda não tocou.
    filas: Mutex<HashMap<u32, VecDeque<i16>>>,
    /// Para o WebSocket (o Speaking sai da tarefa do microfone).
    ws: mpsc::UnboundedSender<Message>,
    /// O contador que faz de nonce na cifra do transporte. Um só para áudio, vídeo e
    /// RTCP: a chave é a mesma, então nonce nenhum pode repetir.
    contador: AtomicU32,
    ssrc: AtomicU32,
    /// Os SSRCs de vídeo que o Ready deu a esta conta.
    video_ssrc: AtomicU32,
    rtx_ssrc: AtomicU32,
    /// A câmera desta conta está ligada (a linha dela roda enquanto isto vale).
    camera: AtomicBool,
    /// O servidor pediu quadro-chave (PLI/FIR).
    pedir_chave: AtomicBool,
    /// Para a linha do vídeo (os pacotes de vídeo que chegam).
    video: Mutex<Option<std_mpsc::Sender<Entrada>>>,
    /// O som que chega é de uma transmissão (48 kHz estéreo), não de voz.
    estereo: bool,
}

/// O que a linha do vídeo recebe.
enum Entrada {
    Rtp(Rtp),
    /// A prévia da câmera desta conta (ou `None`: desligou).
    Eu(Option<video::Nv12>),
    /// Este usuário desligou a câmera.
    SemVideo(u64),
}

impl Comum {
    fn dave_pronto(&self, s: &davey::DaveSession) -> bool {
        self.versao.load(Ordering::Relaxed) != 0 && !self.rebaixado.load(Ordering::Relaxed) && s.is_ready()
    }
}

fn travar<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/* ------------------------------------------------------------------------ */
/* A conexão                                                                  */
/* ------------------------------------------------------------------------ */

type Ws = tokio_tungstenite::WebSocketStream<tokio_tungstenite::MaybeTlsStream<tokio::net::TcpStream>>;

async fn abrir_ws(endpoint: &str) -> Result<Ws, String> {
    let host = endpoint.trim_start_matches("wss://").trim_end_matches('/');
    let url = format!("wss://{host}/?v={VERSAO_GATEWAY}");
    let (ws, _) = tokio_tungstenite::connect_async(url.as_str()).await.map_err(|e| format!("O servidor de voz não respondeu ({e})."))?;
    Ok(ws)
}

fn texto(v: Value) -> Message {
    Message::Text(v.to_string())
}

fn binario(op: u8, partes: &[&[u8]]) -> Message {
    let mut b = vec![op];
    for p in partes {
        b.extend_from_slice(p);
    }
    Message::Binary(b)
}

fn agora_ms() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0)
}

/// Os códigos de fechamento em que dá para retomar a mesma sessão.
fn retomavel(codigo: Option<u16>) -> bool {
    match codigo {
        None => true,
        Some(c) => matches!(c, 1000 | 1001 | 1006 | 4015) || !(4000..5000).contains(&c),
    }
}

fn frase_fechamento(codigo: u16) -> String {
    match codigo {
        4014 => String::new(), // saiu, foi tirado da chamada ou a chamada acabou
        4004 | 4006 => "A sessão de voz expirou.".into(),
        4011 => "O servidor de voz não foi encontrado.".into(),
        4016 => "A cifra de voz não foi aceita.".into(),
        4017 => "O Discord exige a criptografia de ponta a ponta nesta chamada.".into(),
        4022 => "A chamada não aceita esta conexão.".into(),
        c => format!("A voz caiu (código {c})."),
    }
}

pub async fn rodar(d: Destino, ordens: mpsc::UnboundedReceiver<Ordem>, avisos: mpsc::UnboundedSender<Aviso>, mudo: bool) {
    let (ws_tx, ws_rx) = mpsc::unbounded_channel::<Message>();
    let comum = Arc::new(Comum {
        vivo: AtomicBool::new(true),
        mudo: AtomicBool::new(mudo),
        dave: Mutex::new(None),
        versao: AtomicU16::new(0),
        rebaixado: AtomicBool::new(true),
        donos: Mutex::default(),
        filas: Mutex::default(),
        ws: ws_tx,
        contador: AtomicU32::new(rand::random()),
        ssrc: AtomicU32::new(0),
        video_ssrc: AtomicU32::new(0),
        rtx_ssrc: AtomicU32::new(0),
        camera: AtomicBool::new(false),
        pedir_chave: AtomicBool::new(false),
        video: Mutex::new(None),
        estereo: d.assistir,
    });
    let mut v = Voz {
        reconhecidos: HashSet::from([d.eu]),
        d,
        comum: comum.clone(),
        avisos: avisos.clone(),
        seq_ack: -1,
        pendentes: HashMap::new(),
        ssrc: 0,
        udp: None,
        udp_std: None,
        cifra: None,
        intervalo: Duration::from_millis(13_750),
        privacidade: String::new(),
        tarefas: Vec::new(),
    };
    let motivo = v.laco(ordens, ws_rx).await.err().unwrap_or_default();
    comum.vivo.store(false, Ordering::Relaxed);
    comum.camera.store(false, Ordering::Relaxed);
    *travar(&comum.video) = None;
    video::publicar(Vec::new());
    for t in v.tarefas.drain(..) {
        t.abort();
    }
    let _ = avisos.send(Aviso::Fim(motivo));
}

struct Voz {
    d: Destino,
    comum: Arc<Comum>,
    avisos: mpsc::UnboundedSender<Aviso>,
    seq_ack: i64,
    /// Quem o servidor de voz disse que está na chamada (e esta conta).
    reconhecidos: HashSet<u64>,
    /// Transições do DAVE preparadas: id → versão.
    pendentes: HashMap<u16, u16>,
    ssrc: u32,
    udp: Option<Arc<UdpSocket>>,
    /// O mesmo socket, para as linhas do vídeo (que não são tarefas do tokio).
    udp_std: Option<Arc<std::net::UdpSocket>>,
    cifra: Option<Arc<Cifra>>,
    intervalo: Duration,
    privacidade: String,
    tarefas: Vec<tokio::task::JoinHandle<()>>,
}

impl Voz {
    fn mandar(&self, m: Message) {
        let _ = self.comum.ws.send(m);
    }

    fn identify(&self) -> Message {
        texto(json!({"op": 0, "d": {
            "server_id": self.d.servidor,
            "channel_id": self.d.canal,
            "user_id": self.d.eu.to_string(),
            "session_id": self.d.sessao,
            "token": self.d.token,
            "video": true,
            "streams": [{"type": if self.d.transmissao || self.d.assistir { "screen" } else { "video" }, "rid": "100", "quality": 100}],
            "max_dave_protocol_version": davey::DAVE_PROTOCOL_VERSION,
        }}))
    }

    fn resume(&self) -> Message {
        texto(json!({"op": 7, "d": {
            "server_id": self.d.servidor,
            "channel_id": self.d.canal,
            "session_id": self.d.sessao,
            "token": self.d.token,
            "seq_ack": self.seq_ack,
        }}))
    }

    async fn laco(&mut self, mut ordens: mpsc::UnboundedReceiver<Ordem>, mut saida: mpsc::UnboundedReceiver<Message>) -> Result<(), String> {
        let mut ws = abrir_ws(&self.d.endpoint).await?;
        ws.send(self.identify()).await.map_err(|e| e.to_string())?;
        let mut proxima = tokio::time::Instant::now() + Duration::from_secs(3600);
        let mut retomadas = 0u32;
        loop {
            let caiu: Option<u16>;
            tokio::select! {
                biased;
                m = ws.next() => {
                    match m {
                        Some(Ok(Message::Text(t))) => {
                            let Ok(v) = serde_json::from_str::<Value>(&t) else { continue };
                            if let Some(n) = v["seq"].as_i64() { self.seq_ack = n; }
                            if v["op"].as_u64() == Some(8) {
                                self.intervalo = Duration::from_millis(v["d"]["heartbeat_interval"].as_f64().unwrap_or(13_750.0) as u64);
                                proxima = tokio::time::Instant::now() + self.intervalo;
                            }
                            if v["op"].as_u64() == Some(9) { retomadas = 0; }
                            if v["op"].as_u64() == Some(3) { proxima = tokio::time::Instant::now(); }
                            self.texto(&v).await?;
                            continue;
                        }
                        Some(Ok(Message::Binary(b))) => { self.binario(&b); continue; }
                        Some(Ok(Message::Close(f))) => caiu = Some(f.map(|f| u16::from(f.code)).unwrap_or(1006)),
                        Some(Ok(_)) => continue,
                        Some(Err(_)) | None => caiu = None,
                    }
                }
                _ = tokio::time::sleep_until(proxima) => {
                    let hb = texto(json!({"op": 3, "d": {"t": agora_ms(), "seq_ack": self.seq_ack}}));
                    proxima = tokio::time::Instant::now() + self.intervalo;
                    if ws.send(hb).await.is_ok() { continue; }
                    caiu = None;
                }
                Some(m) = saida.recv() => {
                    if ws.send(m).await.is_ok() { continue; }
                    caiu = None;
                }
                o = ordens.recv() => {
                    match o {
                        Some(Ordem::Mudo(m)) => { self.comum.mudo.store(m, Ordering::Relaxed); continue; }
                        Some(Ordem::Camera(ligar)) => { self.fonte(ligar, self.d.transmissao); continue; }
                        Some(Ordem::Sair) | None => {
                            let _ = ws.close(None).await;
                            return Ok(());
                        }
                    }
                }
            }
            /* CAIU: retoma a mesma sessão (o servidor reenvia o que se perdeu) quando
             * o código deixa; senão a chamada acaba com o motivo. */
            if !retomavel(caiu) || retomadas >= 3 || self.udp.is_none() {
                return Err(caiu.map(frase_fechamento).unwrap_or_else(|| "A conexão de voz caiu.".into()));
            }
            retomadas += 1;
            tokio::time::sleep(Duration::from_millis(500 * retomadas as u64)).await;
            ws = abrir_ws(&self.d.endpoint).await?;
            ws.send(self.resume()).await.map_err(|e| e.to_string())?;
        }
    }

    async fn texto(&mut self, v: &Value) -> Result<(), String> {
        let d = &v["d"];
        match v["op"].as_u64().unwrap_or(99) {
            2 => self.pronto(d).await?,
            4 => self.descricao(d),
            5 => {
                let (Some(ssrc), Some(uid)) = (d["ssrc"].as_u64(), d["user_id"].as_str().and_then(|u| u.parse::<u64>().ok())) else { return Ok(()) };
                travar(&self.comum.donos).insert(ssrc as u32, uid);
                let _ = self.avisos.send(Aviso::Falando { usuario: uid, falando: d["speaking"].as_u64().unwrap_or(0) & 1 != 0 });
            }
            11 => {
                for u in d["user_ids"].as_array().into_iter().flatten() {
                    if let Some(uid) = u.as_str().and_then(|u| u.parse::<u64>().ok()) {
                        self.reconhecidos.insert(uid);
                        let _ = self.avisos.send(Aviso::Entrou(uid));
                    }
                }
            }
            12 => {
                let Some(uid) = d["user_id"].as_str().and_then(|u| u.parse::<u64>().ok()) else { return Ok(()) };
                let mut donos = travar(&self.comum.donos);
                if let Some(ssrc) = d["audio_ssrc"].as_u64().filter(|s| *s != 0) {
                    donos.insert(ssrc as u32, uid);
                }
                // As camadas de vídeo (e a principal) também são dele.
                let mut ativo = d["video_ssrc"].as_u64().unwrap_or(0) != 0;
                if let Some(ssrc) = d["video_ssrc"].as_u64().filter(|s| *s != 0) {
                    donos.insert(ssrc as u32, uid);
                }
                for st in d["streams"].as_array().into_iter().flatten() {
                    if let Some(ssrc) = st["ssrc"].as_u64().filter(|s| *s != 0) {
                        donos.insert(ssrc as u32, uid);
                        ativo |= st["active"].as_bool().unwrap_or(false);
                    }
                }
                drop(donos);
                if !ativo {
                    if let Some(tx) = travar(&self.comum.video).as_ref() {
                        let _ = tx.send(Entrada::SemVideo(uid));
                    }
                }
            }
            13 => {
                if let Some(uid) = d["user_id"].as_str().and_then(|u| u.parse::<u64>().ok()) {
                    self.reconhecidos.remove(&uid);
                    let seus: Vec<u32> = travar(&self.comum.donos).iter().filter(|(_, u)| **u == uid).map(|(s, _)| *s).collect();
                    for s in seus {
                        travar(&self.comum.donos).remove(&s);
                        travar(&self.comum.filas).remove(&s);
                    }
                    let _ = self.avisos.send(Aviso::Saiu(uid));
                }
            }
            21 => {
                let tid = d["transition_id"].as_u64().unwrap_or(0) as u16;
                let pv = d["protocol_version"].as_u64().unwrap_or(0) as u16;
                self.pendentes.insert(tid, pv);
                if let Some(s) = travar(&self.comum.dave).as_mut() {
                    let _ = s.prepare_transition(tid, pv);
                }
                if tid == 0 {
                    self.executar(0);
                } else {
                    // Na descida, aceita quadros sem DAVE enquanto a troca acontece.
                    if pv == 0 {
                        if let Some(s) = travar(&self.comum.dave).as_mut() {
                            s.set_passthrough_mode(true, None);
                        }
                    }
                    self.mandar(texto(json!({"op": 23, "d": {"transition_id": tid}})));
                }
            }
            22 => self.executar(d["transition_id"].as_u64().unwrap_or(0) as u16),
            24 => {
                if d["epoch"].as_u64() == Some(1) {
                    self.comum.versao.store(d["protocol_version"].as_u64().unwrap_or(0) as u16, Ordering::Relaxed);
                    self.reiniciar_dave();
                }
            }
            _ => {}
        }
        Ok(())
    }

    /// Ready: abre o UDP, descobre o IP de fora e escolhe o protocolo.
    async fn pronto(&mut self, d: &Value) -> Result<(), String> {
        self.ssrc = d["ssrc"].as_u64().unwrap_or(0) as u32;
        let ip = d["ip"].as_str().unwrap_or("").to_string();
        let porta = d["port"].as_u64().unwrap_or(0) as u16;
        let modos: Vec<String> = d["modes"].as_array().into_iter().flatten().filter_map(|m| m.as_str().map(String::from)).collect();
        // Os SSRCs do vídeo desta conta (a camada "100" que o Identify ofereceu).
        if let Some(st) = d["streams"].as_array().and_then(|a| a.first()) {
            self.comum.video_ssrc.store(st["ssrc"].as_u64().unwrap_or(0) as u32, Ordering::Relaxed);
            self.comum.rtx_ssrc.store(st["rtx_ssrc"].as_u64().unwrap_or(0) as u32, Ordering::Relaxed);
        }
        self.comum.ssrc.store(self.ssrc, Ordering::Relaxed);
        // Um socket só, em duas alças: a do tokio (voz) e a padrão (vídeo, em linhas próprias).
        let padrao = std::net::UdpSocket::bind("0.0.0.0:0").map_err(|e| format!("O UDP da voz não abriu ({e})."))?;
        padrao.connect((ip.as_str(), porta)).map_err(|e| format!("O servidor de voz não responde por UDP ({e})."))?;
        padrao.set_nonblocking(true).map_err(|e| e.to_string())?;
        let copia = padrao.try_clone().map_err(|e| e.to_string())?;
        let udp = UdpSocket::from_std(padrao).map_err(|e| format!("O UDP da voz não abriu ({e})."))?;
        self.udp_std = Some(Arc::new(copia));
        let mut fora = None;
        for _ in 0..3 {
            let _ = udp.send(&pedido_descoberta(self.ssrc)).await;
            let mut b = [0u8; 128];
            if let Ok(Ok(n)) = tokio::time::timeout(Duration::from_secs(2), udp.recv(&mut b)).await {
                fora = ler_descoberta(&b[..n]);
                if fora.is_some() {
                    break;
                }
            }
        }
        let Some((meu_ip, minha_porta)) = fora else {
            return Err("A voz não passou pela rede (UDP bloqueado?).".into());
        };
        self.udp = Some(Arc::new(udp));
        self.mandar(texto(json!({"op": 1, "d": {
            "protocol": "udp",
            "data": {"address": meu_ip, "port": minha_porta, "mode": escolher_modo(&modos)},
            "codecs": [
                {"name": "opus", "type": "audio", "priority": 1000, "payload_type": PT_OPUS},
                {"name": "H264", "type": "video", "priority": 1000, "payload_type": video::PT_H264, "rtx_payload_type": video::PT_RTX, "encode": true, "decode": true},
            ],
        }})));
        Ok(())
    }

    /// Session Description: a chave do transporte e a versão do DAVE. Daqui o som anda.
    fn descricao(&mut self, d: &Value) {
        let chave: Vec<u8> = d["secret_key"].as_array().into_iter().flatten().filter_map(|b| b.as_u64().map(|b| b as u8)).collect();
        let modo = d["mode"].as_str().unwrap_or("");
        let Some(cifra) = Cifra::nova(modo, &chave) else {
            let _ = self.avisos.send(Aviso::Fim(format!("Modo de cifra desconhecido: {modo}")));
            return;
        };
        let versao = d["dave_protocol_version"].as_u64().unwrap_or(0) as u16;
        self.comum.versao.store(versao, Ordering::Relaxed);
        self.comum.rebaixado.store(versao == 0, Ordering::Relaxed);
        self.reiniciar_dave();
        // Sem um Speaking antes, o servidor derruba por SSRC inválido.
        self.mandar(texto(json!({"op": 5, "d": {"speaking": 0, "delay": 0, "ssrc": self.ssrc}})));
        // Sem um Video antes, o servidor não entrega o vídeo dos outros; e o Media Sink
        // Wants pede todos na melhor camada.
        self.mandar(texto(json!({"op": 12, "d": {"audio_ssrc": self.ssrc, "video_ssrc": 0, "rtx_ssrc": 0, "streams": []}})));
        self.mandar(texto(json!({"op": 15, "d": {"any": 100}})));
        if let (Some(udp), Some(padrao)) = (self.udp.clone(), self.udp_std.clone()) {
            for t in self.tarefas.drain(..) {
                t.abort();
            }
            let cifra = Arc::new(cifra);
            self.cifra = Some(cifra.clone());
            if self.d.transmissao {
                // A transmissão só manda a tela; a recepção fica para o RTCP (quem assiste
                // pede quadro-chave por ali).
                self.tarefas.push(tokio::spawn(receber(self.comum.clone(), udp, cifra)));
                let _ = self.avisos.send(Aviso::Conectada);
                self.fonte(true, true);
                return;
            }
            let (vtx, vrx) = std_mpsc::channel::<Entrada>();
            *travar(&self.comum.video) = Some(vtx);
            let (c, a, cf, principal) = (self.comum.clone(), self.avisos.clone(), cifra.clone(), self.d.assistir);
            let _ = std::thread::Builder::new().name("vitrine-discord-video".into()).spawn(move || linha_do_video(c, vrx, padrao, cf, a, principal));
            let eco = som::Eco::default();
            self.tarefas.push(tokio::spawn(receber(self.comum.clone(), udp.clone(), cifra.clone())));
            self.tarefas.push(tokio::spawn(misturar(self.comum.clone(), eco.clone())));
            // Quem assiste não fala na transmissão: sem microfone.
            if !self.d.assistir {
                self.tarefas.push(tokio::spawn(enviar(self.comum.clone(), udp, cifra, self.ssrc, eco)));
            }
        }
        let _ = self.avisos.send(Aviso::Conectada);
    }

    fn binario(&mut self, b: &[u8]) {
        // Do servidor: [sequência u16][opcode u8][carga].
        if b.len() < 3 {
            return;
        }
        self.seq_ack = u16::from_be_bytes([b[0], b[1]]) as i64;
        let carga = &b[3..];
        match b[2] {
            25 => {
                if let Some(s) = travar(&self.comum.dave).as_mut() {
                    if let Err(e) = s.set_external_sender(carga) {
                        eprintln!("discord voz: remetente externo do MLS: {e:?}");
                    }
                }
            }
            27 => {
                if carga.is_empty() {
                    return;
                }
                let op = if carga[0] == 1 { davey::ProposalsOperationType::REVOKE } else { davey::ProposalsOperationType::APPEND };
                let ids: Vec<u64> = self.reconhecidos.iter().copied().collect();
                let r = travar(&self.comum.dave).as_mut().map(|s| s.process_proposals(op, &carga[1..], Some(&ids)));
                match r {
                    Some(Ok(Some(cw))) => {
                        let boas_vindas = cw.welcome.unwrap_or_default();
                        self.mandar(binario(28, &[&cw.commit, &boas_vindas]));
                    }
                    Some(Err(e)) => eprintln!("discord voz: propostas do MLS: {e:?}"),
                    _ => {}
                }
            }
            29 | 30 => {
                if carga.len() < 2 {
                    return;
                }
                let tid = u16::from_be_bytes([carga[0], carga[1]]);
                let msg = &carga[2..];
                let ids: Vec<u64> = self.reconhecidos.iter().copied().collect();
                let r = {
                    let mut g = travar(&self.comum.dave);
                    let Some(s) = g.as_mut() else { return };
                    let r = if b[2] == 29 { s.process_commit(msg).map_err(|e| format!("{e:?}")) } else { s.process_welcome(msg, Some(&ids)).map(|_| true).map_err(|e| format!("{e:?}")) };
                    match r {
                        Ok(true) => {
                            let pv = s.protocol_version().get();
                            let _ = s.prepare_transition(tid, pv);
                            Ok(true)
                        }
                        outro => outro,
                    }
                };
                match r {
                    Ok(true) => {
                        if tid != 0 {
                            self.pendentes.insert(tid, self.comum.versao.load(Ordering::Relaxed));
                            self.mandar(texto(json!({"op": 23, "d": {"transition_id": tid}})));
                        }
                        self.ver_privacidade();
                    }
                    Ok(false) => {}
                    Err(e) => {
                        eprintln!("discord voz: {} inválido do MLS: {e}", if b[2] == 29 { "commit" } else { "welcome" });
                        self.mandar(texto(json!({"op": 31, "d": {"transition_id": tid}})));
                        self.reiniciar_dave();
                    }
                }
            }
            _ => {}
        }
    }

    /// Cria (ou recria) a sessão do DAVE e manda o pacote de chaves; na versão 0,
    /// zera o grupo e deixa passar o que chega sem DAVE.
    fn reiniciar_dave(&mut self) {
        let versao = self.comum.versao.load(Ordering::Relaxed);
        let canal = self.d.dave_canal;
        let mut g = travar(&self.comum.dave);
        if let Some(v) = NonZeroU16::new(versao) {
            let pronta = match g.as_mut() {
                Some(s) => s.reinit(v, self.d.eu, canal, None).is_ok(),
                None => match davey::DaveSession::new(v, self.d.eu, canal, None) {
                    Ok(s) => {
                        *g = Some(s);
                        true
                    }
                    Err(e) => {
                        eprintln!("discord voz: o DAVE não iniciou: {e:?}");
                        false
                    }
                },
            };
            let Some(s) = g.as_mut().filter(|_| pronta) else { return };
            if self.comum.rebaixado.load(Ordering::Relaxed) {
                s.set_passthrough_mode(true, None);
            }
            match s.create_key_package() {
                Ok(kp) => {
                    drop(g);
                    self.mandar(binario(26, &[&kp]));
                }
                Err(e) => eprintln!("discord voz: pacote de chaves do MLS: {e:?}"),
            }
        } else if let Some(s) = g.as_mut() {
            let _ = s.reset();
            s.set_passthrough_mode(true, None);
        }
    }

    fn executar(&mut self, tid: u16) {
        let Some(nova) = self.pendentes.remove(&tid) else { return };
        if tid != 0 {
            if let Some(s) = travar(&self.comum.dave).as_mut() {
                let _ = s.execute_transition(tid);
            }
        }
        let antiga = self.comum.versao.swap(nova, Ordering::Relaxed);
        if antiga != nova && nova == 0 {
            self.comum.rebaixado.store(true, Ordering::Relaxed);
        } else if tid > 0 && self.comum.rebaixado.load(Ordering::Relaxed) {
            self.comum.rebaixado.store(false, Ordering::Relaxed);
            if let Some(s) = travar(&self.comum.dave).as_mut() {
                s.set_passthrough_mode(false, Some(10));
            }
        }
        self.ver_privacidade();
    }

    /// Liga a câmera (ou a tela, numa transmissão) numa linha própria, que lê, codifica
    /// e manda; ou pede para parar.
    fn fonte(&mut self, ligar: bool, tela: bool) {
        if !ligar {
            self.comum.camera.store(false, Ordering::Relaxed);
            return;
        }
        let (Some(udp), Some(cifra)) = (self.udp_std.clone(), self.cifra.clone()) else {
            let _ = self.avisos.send(Aviso::Camera(Err("A chamada ainda está conectando.".into())));
            return;
        };
        if self.comum.camera.swap(true, Ordering::Relaxed) {
            return;
        }
        let (c, a) = (self.comum.clone(), self.avisos.clone());
        if tela {
            // Junto da tela vai o som do PC (sem a própria Vitrine), como no Discord.
            let (c2, u2, cf2) = (self.comum.clone(), udp.clone(), cifra.clone());
            let _ = std::thread::Builder::new().name("vitrine-discord-som-tela".into()).spawn(move || linha_do_som_da_tela(c2, u2, cf2));
        }
        let _ = std::thread::Builder::new().name("vitrine-discord-camera".into()).spawn(move || linha_da_camera(c, udp, cifra, a, tela));
    }

    fn ver_privacidade(&mut self) {
        let codigo = travar(&self.comum.dave).as_ref().and_then(|s| s.voice_privacy_code().map(String::from)).unwrap_or_default();
        if !codigo.is_empty() && codigo != self.privacidade {
            self.privacidade = codigo.clone();
            let _ = self.avisos.send(Aviso::Privacidade(codigo));
        }
    }
}

/* ------------------------------------------------------------------------ */
/* As tarefas do som                                                          */
/* ------------------------------------------------------------------------ */

/// UDP → transporte → DAVE → Opus → a fila de quem falou.
async fn receber(c: Arc<Comum>, udp: Arc<UdpSocket>, cifra: Arc<Cifra>) {
    let mut b = vec![0u8; 2048];
    let mut decodificadores: HashMap<u32, opus::Decoder> = HashMap::new();
    let (taxa, canais, opus_canais) = if c.estereo { (48_000u32, 2usize, opus::Channels::Stereo) } else { (TAXA, 1, opus::Channels::Mono) };
    let mut pcm = vec![0i16; taxa as usize / 5 * canais];
    while c.vivo.load(Ordering::Relaxed) {
        let Ok(Ok(n)) = tokio::time::timeout(Duration::from_secs(1), udp.recv(&mut b)).await else { continue };
        if n >= 2 && (200..=206).contains(&b[1]) {
            if c.camera.load(Ordering::Relaxed) && rtcp_pede_chave(&cifra, &b[..n]) {
                c.pedir_chave.store(true, Ordering::Relaxed);
            }
            continue;
        }
        let Some(rtp) = ler_rtp(&cifra, &b[..n]) else { continue };
        if rtp.pt == video::PT_H264 {
            if let Some(tx) = travar(&c.video).as_ref() {
                let _ = tx.send(Entrada::Rtp(rtp));
            }
            continue;
        }
        let (ssrc, mut quadro) = (rtp.ssrc, rtp.carga);
        if quadro == SILENCIO || quadro.is_empty() {
            continue;
        }
        let dono = travar(&c.donos).get(&ssrc).copied();
        {
            let mut g = travar(&c.dave);
            if let Some(s) = g.as_mut() {
                match dono {
                    Some(uid) => {
                        if s.is_ready() && (c.dave_pronto(s) || s.can_passthrough(uid)) {
                            match s.decrypt(uid, davey::MediaType::AUDIO, &quadro) {
                                Ok(claro) => quadro = claro,
                                Err(_) => continue,
                            }
                        }
                    }
                    // Sem saber de quem é, não dá para abrir o DAVE: espera o Speaking.
                    None if c.dave_pronto(s) => continue,
                    None => {}
                }
            }
        }
        let dec = match decodificadores.entry(ssrc) {
            std::collections::hash_map::Entry::Occupied(e) => e.into_mut(),
            std::collections::hash_map::Entry::Vacant(e) => match opus::Decoder::new(taxa, opus_canais) {
                Ok(d) => e.insert(d),
                Err(_) => continue,
            },
        };
        if let Ok(k) = dec.decode(&quadro, &mut pcm, false) {
            let mut filas = travar(&c.filas);
            let fila = filas.entry(ssrc).or_default();
            fila.extend(&pcm[..k * canais]);
            // Mais de meio segundo atrasado: joga fora o velho (melhor que ficar para trás).
            while fila.len() > taxa as usize / 2 * canais {
                fila.pop_front();
            }
        }
    }
}

/// A cada 20 ms, soma o que cada pessoa falou e manda para o alto-falante.
async fn misturar(c: Arc<Comum>, eco: som::Eco) {
    // Voz: 20 ms de 16 kHz mono. Transmissão: 20 ms de 48 kHz estéreo.
    let (caixa, quadro_n) = if c.estereo { (som::alto_falante_estereo(), 960 * 2) } else { (som::alto_falante(eco), QUADRO) };
    let Ok(caixa) = caixa else {
        eprintln!("discord voz: sem alto-falante");
        return;
    };
    let mut passo = tokio::time::interval(Duration::from_millis(20));
    while c.vivo.load(Ordering::Relaxed) {
        passo.tick().await;
        let mut soma = vec![0i32; quadro_n];
        let mut alguem = false;
        {
            let mut filas = travar(&c.filas);
            for fila in filas.values_mut() {
                if fila.len() < quadro_n {
                    continue;
                }
                alguem = true;
                for s in soma.iter_mut() {
                    *s += fila.pop_front().unwrap_or(0) as i32;
                }
            }
        }
        if alguem {
            let quadro: Vec<i16> = soma.iter().map(|s| (*s).clamp(i16::MIN as i32, i16::MAX as i32) as i16).collect();
            let _ = caixa.try_send(quadro);
        }
    }
}

/// Microfone → Opus → DAVE → RTP → transporte → UDP, só enquanto há voz.
async fn enviar(c: Arc<Comum>, udp: Arc<UdpSocket>, cifra: Arc<Cifra>, ssrc: u32, eco: som::Eco) {
    let Ok(mut codificador) = opus::Encoder::new(TAXA, opus::Channels::Mono, opus::Application::Voip) else { return };
    let mic = match som::microfone(eco) {
        Ok(m) => m,
        Err(e) => {
            eprintln!("discord voz: {e}");
            return;
        }
    };
    let mut seq: u16 = rand::random();
    let mut carimbo: u32 = rand::random();
    let mut resto: Vec<i16> = Vec::with_capacity(QUADRO * 4);
    let mut opus_buf = vec![0u8; 1500];
    let mut segura = 0u32;
    let mut falando = false;
    let mut ping = tokio::time::interval(Duration::from_secs(5));
    let mut ping_seq = 0u32;
    let contador = &c.contador;
    let mandar = |seq: &mut u16, carimbo: &mut u32, carga: &[u8]| -> Option<Vec<u8>> {
        let h = cabecalho_rtp(*seq, *carimbo, ssrc);
        let p = cifra.selar(&h, carga, contador.fetch_add(1, Ordering::Relaxed));
        *seq = seq.wrapping_add(1);
        *carimbo = carimbo.wrapping_add(PASSO_RTP);
        p
    };
    while c.vivo.load(Ordering::Relaxed) {
        let quadro = tokio::select! {
            q = mic.recv() => match q { Ok(q) => q, Err(_) => return },
            _ = ping.tick() => {
                // O ping do UDP mantém o caminho aberto no roteador enquanto ninguém fala.
                let mut b = [0u8; 8];
                b[..4].copy_from_slice(&0x1337_CAFEu32.to_be_bytes());
                b[4..].copy_from_slice(&ping_seq.to_be_bytes());
                ping_seq = ping_seq.wrapping_add(1);
                let _ = udp.send(&b).await;
                continue;
            }
        };
        resto.extend_from_slice(&quadro);
        while resto.len() >= QUADRO {
            let pedaco: Vec<i16> = resto.drain(..QUADRO).collect();
            let mudo = c.mudo.load(Ordering::Relaxed) && !som::falando();
            if !mudo && (rms(&pedaco) > LIMIAR_VOZ || som::falando()) {
                segura = SEGURA_VOZ;
            } else {
                segura = segura.saturating_sub(1);
            }
            let ativo = segura > 0 && !mudo;
            if ativo && !falando {
                falando = true;
                let _ = c.ws.send(texto(json!({"op": 5, "d": {"speaking": 1, "delay": 0, "ssrc": ssrc}})));
            }
            if ativo {
                let Ok(n) = codificador.encode(&pedaco, &mut opus_buf) else { continue };
                let mut carga = opus_buf[..n].to_vec();
                {
                    let mut g = travar(&c.dave);
                    if let Some(s) = g.as_mut().filter(|s| c.dave_pronto(s)) {
                        // Depois de uma boas-vindas, até a transição não há chave: melhor calar que vazar.
                        if !s.can_encrypt() {
                            continue;
                        }
                        match s.encrypt_opus(&carga) {
                            Ok(cifrado) => carga = cifrado.into_owned(),
                            Err(_) => continue,
                        }
                    }
                }
                if let Some(p) = mandar(&mut seq, &mut carimbo, &carga) {
                    let _ = udp.send(&p).await;
                }
            } else if falando {
                falando = false;
                for _ in 0..5 {
                    if let Some(p) = mandar(&mut seq, &mut carimbo, &SILENCIO) {
                        let _ = udp.send(&p).await;
                    }
                }
                let _ = c.ws.send(texto(json!({"op": 5, "d": {"speaking": 0, "delay": 0, "ssrc": ssrc}})));
            }
        }
    }
}

/* ------------------------------------------------------------------------ */
/* As linhas do vídeo                                                         */
/* ------------------------------------------------------------------------ */

/// Abre o DAVE de um quadro de vídeo; `None` quando não dá (e o quadro sai).
fn abrir_dave_video(c: &Comum, dono: Option<u64>, quadro: Vec<u8>) -> Option<Vec<u8>> {
    let mut g = travar(&c.dave);
    let Some(s) = g.as_mut() else { return Some(quadro) };
    match dono {
        Some(uid) if s.is_ready() && (c.dave_pronto(s) || s.can_passthrough(uid)) => s.decrypt(uid, davey::MediaType::VIDEO, &quadro).ok(),
        None if c.dave_pronto(s) => None,
        _ => Some(quadro),
    }
}

/// Os pacotes de vídeo que chegam viram quadros na tela: remonta, abre o DAVE,
/// decodifica e compõe com a prévia da câmera daqui.
/// `principal`: é a transmissão que esta conta assiste, e ela toma a tela; o vídeo da
/// chamada só publica quando ninguém está assistindo uma transmissão.
fn linha_do_video(c: Arc<Comum>, rx: std_mpsc::Receiver<Entrada>, udp: Arc<std::net::UdpSocket>, cifra: Arc<Cifra>, avisos: mpsc::UnboundedSender<Aviso>, principal: bool) {
    video::iniciar();
    if principal {
        video::marcar_assistindo(true);
    }
    struct Fluxo {
        montador: video::Montador,
        dec: Option<video::Decodificador>,
        pli: Option<Instant>,
    }
    let mut fluxos: HashMap<u32, Fluxo> = HashMap::new();
    let mut telas: HashMap<u64, (video::Nv12, Instant)> = HashMap::new();
    let mut eu: Option<video::Nv12> = None;
    let mut sujo = false;
    let mut composto = Instant::now();
    let mut havia = false;
    let pli = |para: u32| {
        let de = c.video_ssrc.load(Ordering::Relaxed).max(c.ssrc.load(Ordering::Relaxed));
        if let Some(p) = rtcp_pli(&cifra, c.contador.fetch_add(1, Ordering::Relaxed), de, para) {
            let _ = udp.send(&p);
        }
    };
    while c.vivo.load(Ordering::Relaxed) {
        let mut chegou = match rx.recv_timeout(Duration::from_millis(30)) {
            Ok(e) => vec![e],
            Err(std_mpsc::RecvTimeoutError::Timeout) => Vec::new(),
            Err(std_mpsc::RecvTimeoutError::Disconnected) => break,
        };
        chegou.extend(rx.try_iter().take(512));
        for e in chegou {
            match e {
                Entrada::Rtp(r) => {
                    let novo = !fluxos.contains_key(&r.ssrc);
                    let f = fluxos.entry(r.ssrc).or_insert_with(|| Fluxo { montador: video::Montador::default(), dec: None, pli: None });
                    if novo {
                        // Começou a chegar: pede um quadro-chave para não esperar o próximo.
                        pli(r.ssrc);
                        f.pli = Some(Instant::now());
                    }
                    let m = f.montador.pacote(r.seq, r.carimbo, r.marca, &r.carga);
                    if m.perda && f.pli.is_none_or(|t| t.elapsed() > Duration::from_millis(800)) {
                        pli(r.ssrc);
                        f.pli = Some(Instant::now());
                    }
                    let Some(q) = m.quadro else { continue };
                    let dono = travar(&c.donos).get(&r.ssrc).copied();
                    let Some(q) = abrir_dave_video(&c, dono, q) else { continue };
                    if f.dec.is_none() {
                        match video::Decodificador::novo() {
                            Ok(d) => f.dec = Some(d),
                            Err(e) => {
                                eprintln!("discord vídeo: {e}");
                                continue;
                            }
                        }
                    }
                    if let Some(ultimo) = f.dec.as_mut().and_then(|d| d.decodificar(&q).pop()) {
                        telas.insert(dono.unwrap_or(r.ssrc as u64), (ultimo, Instant::now()));
                        sujo = true;
                    }
                }
                Entrada::Eu(q) => {
                    eu = q;
                    sujo = true;
                }
                Entrada::SemVideo(uid) => {
                    sujo |= telas.remove(&uid).is_some();
                }
            }
        }
        // Quem parou de mandar há 3 s sai da tela.
        let antes = telas.len();
        telas.retain(|_, (_, t)| t.elapsed() < Duration::from_secs(3));
        sujo |= telas.len() != antes;
        let ha = !telas.is_empty() || eu.is_some();
        if ha != havia {
            havia = ha;
            let _ = avisos.send(Aviso::Video(ha));
        }
        if sujo && ha && composto.elapsed() >= Duration::from_millis(33) && (principal || !video::assistindo()) {
            let mut ordem: Vec<(&u64, &(video::Nv12, Instant))> = telas.iter().collect();
            ordem.sort_by_key(|(k, _)| **k);
            let remotos: Vec<&video::Nv12> = ordem.iter().map(|(_, (q, _))| q).collect();
            video::publicar(video::compor(&remotos, eu.as_ref()));
            composto = Instant::now();
            sujo = false;
        }
    }
    if principal {
        video::marcar_assistindo(false);
    }
    let _ = avisos.send(Aviso::Video(false));
}

/// O que vai no cabeçalho de todo pacote de vídeo: playout-delay zerado (id 6, o
/// Discord espera em todo vídeo) e o RID "100" (id 11), numa extensão de 2 palavras.
const EXTENSAO_VIDEO: [u8; 8] = [0x62, 0, 0, 0, 0xB2, b'1', b'0', b'0'];

/// A câmera desta conta: lê, mostra a prévia, codifica, cifra e manda.
fn linha_da_camera(c: Arc<Comum>, udp: Arc<std::net::UdpSocket>, cifra: Arc<Cifra>, avisos: mpsc::UnboundedSender<Aviso>, tela: bool) {
    video::iniciar();
    let falhou = |e: String| {
        c.camera.store(false, Ordering::Relaxed);
        let _ = avisos.send(Aviso::Camera(Err(e)));
    };
    let vs = c.video_ssrc.load(Ordering::Relaxed);
    let rtx = c.rtx_ssrc.load(Ordering::Relaxed);
    if vs == 0 {
        return falhou("O servidor desta chamada não abriu vídeo.".into());
    }
    let aberta = if tela { video::CapturaTela::abrir().map(video::Fonte::Tela) } else { video::Camera::abrir().map(video::Fonte::Camera) };
    let mut cam = match aberta {
        Ok(cam) => cam,
        Err(e) => return falhou(e),
    };
    let (cw, ch, cfps) = cam.dimensoes();
    // A tela tem texto: vai com mais bits que a câmera.
    let bits = if tela { 2_500_000 } else { ((cw * ch * cfps) / 18).clamp(300_000, 2_500_000) };
    let mut cod = match video::Codificador::novo(cw, ch, cfps, bits) {
        Ok(cod) => cod,
        Err(e) => return falhou(e),
    };
    let audio = c.ssrc.load(Ordering::Relaxed);
    let _ = c.ws.send(texto(json!({"op": 12, "d": {
        "audio_ssrc": audio, "video_ssrc": vs, "rtx_ssrc": rtx,
        "streams": [{"type": "video", "rid": "100", "ssrc": vs, "rtx_ssrc": rtx, "active": true, "quality": 100,
            "max_bitrate": bits, "max_framerate": cfps,
            "max_resolution": {"type": "fixed", "width": cw, "height": ch}}],
    }})));
    let _ = avisos.send(Aviso::Camera(Ok(true)));
    let tx_video = travar(&c.video).clone();
    let inicio = Instant::now();
    let base: u32 = rand::random();
    let mut seq: u16 = rand::random();
    let mut primeiro = true;
    let mut previa = Instant::now() - Duration::from_secs(1);
    let mut relatorio = Instant::now();
    let (mut pacotes, mut bytes) = (0u32, 0u32);
    let mut ultimo_carimbo: u32;
    while c.vivo.load(Ordering::Relaxed) && c.camera.load(Ordering::Relaxed) {
        let q = match cam.ler() {
            Ok(Some(q)) => q,
            Ok(None) => continue,
            Err(e) => {
                falhou(e);
                break;
            }
        };
        // A prévia daqui, a uns 15 quadros por segundo (é só o canto da tela).
        if previa.elapsed() >= Duration::from_millis(66) {
            if let Some(tx) = &tx_video {
                let _ = tx.send(Entrada::Eu(Some(q.clone())));
            }
            previa = Instant::now();
        }
        let chave = primeiro || c.pedir_chave.swap(false, Ordering::Relaxed);
        primeiro = false;
        let carimbo = base.wrapping_add((inicio.elapsed().as_micros() * 90 / 1000) as u32);
        ultimo_carimbo = carimbo;
        for f in cod.codificar(&q.dados, chave) {
            let mut f = f;
            {
                let mut g = travar(&c.dave);
                if let Some(s) = g.as_mut().filter(|s| c.dave_pronto(s)) {
                    if !s.can_encrypt() {
                        continue;
                    }
                    match s.encrypt(davey::MediaType::VIDEO, davey::Codec::H264, &f) {
                        Ok(cifrado) => f = cifrado.into_owned(),
                        Err(_) => continue,
                    }
                }
            }
            let partes = video::empacotar(&f, video::MTU);
            for (k, parte) in partes.iter().enumerate() {
                let mut h = cabecalho(video::PT_H264, k + 1 == partes.len(), seq, carimbo, vs).to_vec();
                h[0] |= 0x10;
                h.extend_from_slice(&[0xBE, 0xDE, 0, (EXTENSAO_VIDEO.len() / 4) as u8]);
                let mut corpo = EXTENSAO_VIDEO.to_vec();
                corpo.extend_from_slice(parte);
                if let Some(p) = cifra.selar(&h, &corpo, c.contador.fetch_add(1, Ordering::Relaxed)) {
                    let _ = udp.send(&p);
                }
                seq = seq.wrapping_add(1);
                pacotes = pacotes.wrapping_add(1);
                bytes = bytes.wrapping_add(parte.len() as u32);
            }
        }
        // O relatório de quem manda (RTCP SR), a cada 5 s.
        if relatorio.elapsed() >= Duration::from_secs(5) {
            relatorio = Instant::now();
            let agora = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default();
            let ntp_s = agora.as_secs() + 2_208_988_800;
            let ntp_f = ((agora.subsec_nanos() as u64) << 32) / 1_000_000_000;
            let mut h = [0x80u8, 200, 0, 6, 0, 0, 0, 0];
            h[4..8].copy_from_slice(&vs.to_be_bytes());
            let mut corpo = Vec::with_capacity(20);
            corpo.extend_from_slice(&(ntp_s as u32).to_be_bytes());
            corpo.extend_from_slice(&(ntp_f as u32).to_be_bytes());
            corpo.extend_from_slice(&ultimo_carimbo.to_be_bytes());
            corpo.extend_from_slice(&pacotes.to_be_bytes());
            corpo.extend_from_slice(&bytes.to_be_bytes());
            if let Some(p) = cifra.selar(&h, &corpo, c.contador.fetch_add(1, Ordering::Relaxed)) {
                let _ = udp.send(&p);
            }
        }
    }
    let _ = c.ws.send(texto(json!({"op": 12, "d": {"audio_ssrc": audio, "video_ssrc": 0, "rtx_ssrc": 0, "streams": []}})));
    if let Some(tx) = &tx_video {
        let _ = tx.send(Entrada::Eu(None));
    }
    c.camera.store(false, Ordering::Relaxed);
    let _ = avisos.send(Aviso::Camera(Ok(false)));
}

/// O som do PC na transmissão: captura (sem a Vitrine), Opus de 48 kHz estéreo,
/// DAVE e RTP, marcado como SOUNDSHARE (o som de contexto do Go Live, sem o anel
/// de quem fala).
fn linha_do_som_da_tela(c: Arc<Comum>, udp: Arc<std::net::UdpSocket>, cifra: Arc<Cifra>) {
    video::iniciar();
    let mut pc = match video::SomDoPc::abrir() {
        Ok(s) => s,
        Err(e) => {
            eprintln!("discord transmissão: {e}");
            return;
        }
    };
    let Ok(mut cod) = opus::Encoder::new(video::TAXA_TELA, opus::Channels::Stereo, opus::Application::Audio) else { return };
    let _ = cod.set_bitrate(opus::Bitrate::Bits(128_000));
    let ssrc = c.ssrc.load(Ordering::Relaxed);
    let _ = c.ws.send(texto(json!({"op": 5, "d": {"speaking": 2, "delay": 0, "ssrc": ssrc}})));
    let mut seq: u16 = rand::random();
    let mut carimbo: u32 = rand::random();
    let mut resto: Vec<i16> = Vec::with_capacity(9600);
    let mut saida = vec![0u8; 4000];
    // 20 ms de 48 kHz estéreo.
    const PASSO: usize = 960 * 2;
    while c.vivo.load(Ordering::Relaxed) && c.camera.load(Ordering::Relaxed) {
        match pc.ler(100) {
            Ok(a) => resto.extend(a),
            Err(e) => {
                eprintln!("discord transmissão: {e}");
                break;
            }
        }
        while resto.len() >= PASSO {
            let pedaco: Vec<i16> = resto.drain(..PASSO).collect();
            let Ok(n) = cod.encode(&pedaco, &mut saida) else { continue };
            let mut carga = saida[..n].to_vec();
            {
                let mut g = travar(&c.dave);
                if let Some(s) = g.as_mut().filter(|s| c.dave_pronto(s)) {
                    if !s.can_encrypt() {
                        continue;
                    }
                    match s.encrypt_opus(&carga) {
                        Ok(cifrado) => carga = cifrado.into_owned(),
                        Err(_) => continue,
                    }
                }
            }
            let h = cabecalho_rtp(seq, carimbo, ssrc);
            if let Some(p) = cifra.selar(&h, &carga, c.contador.fetch_add(1, Ordering::Relaxed)) {
                let _ = udp.send(&p);
            }
            seq = seq.wrapping_add(1);
            carimbo = carimbo.wrapping_add(PASSO_RTP);
        }
    }
    let _ = c.ws.send(texto(json!({"op": 5, "d": {"speaking": 0, "delay": 0, "ssrc": ssrc}})));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn video_com_extensao_volta_pelo_rtp() {
        let cifra = Cifra::nova("aead_aes256_gcm_rtpsize", &[9u8; 32]).unwrap();
        let mut h = cabecalho(video::PT_H264, true, 7, 90_000, 55).to_vec();
        h[0] |= 0x10;
        h.extend_from_slice(&[0xBE, 0xDE, 0, 2]);
        let mut corpo = EXTENSAO_VIDEO.to_vec();
        corpo.extend_from_slice(&[0x65, 1, 2, 3]);
        let p = cifra.selar(&h, &corpo, 3).unwrap();
        let r = ler_rtp(&cifra, &p).unwrap();
        assert_eq!((r.pt, r.marca, r.seq, r.carimbo, r.ssrc), (video::PT_H264, true, 7, 90_000, 55));
        assert_eq!(r.carga, [0x65, 1, 2, 3]);
    }

    #[test]
    fn pli_e_reconhecido() {
        let cifra = Cifra::nova("aead_xchacha20_poly1305_rtpsize", &[4u8; 32]).unwrap();
        let p = rtcp_pli(&cifra, 1, 10, 20).unwrap();
        assert_eq!(&p[..2], &[0x81, 206]);
        assert!(rtcp_pede_chave(&cifra, &p));
        assert!(ler_rtp(&cifra, &p).is_none(), "RTCP não passa por RTP");
    }

    #[test]
    fn rtp_vai_e_volta_pelas_duas_cifras() {
        for modo in ["aead_aes256_gcm_rtpsize", "aead_xchacha20_poly1305_rtpsize"] {
            let cifra = Cifra::nova(modo, &[7u8; 32]).unwrap();
            let h = cabecalho_rtp(10, 960, 4242);
            let p = cifra.selar(&h, b"opus", 0xDEADBEEF).unwrap();
            assert_eq!(&p[p.len() - 4..], &0xDEADBEEFu32.to_be_bytes());
            assert_eq!(p.len(), 12 + 4 + 16 + 4);
            let (ssrc, carga) = abrir_rtp(&cifra, &p).unwrap();
            assert_eq!(ssrc, 4242);
            assert_eq!(carga, b"opus");
        }
    }

    #[test]
    fn rtp_com_extensao_tira_os_elementos() {
        let cifra = Cifra::nova("aead_aes256_gcm_rtpsize", &[1u8; 32]).unwrap();
        // Cabeçalho com X ligado e o preâmbulo 0xBEDE de 1 palavra, às claras.
        let mut h = cabecalho_rtp(1, 2, 99).to_vec();
        h[0] |= 0x10;
        h.extend_from_slice(&[0xBE, 0xDE, 0x00, 0x01]);
        // A palavra da extensão vai cifrada junto com o Opus.
        let corpo = [0x10, 0xAA, 0x00, 0x00, b'o', b'p'];
        let p = cifra.selar(&h, &corpo, 5).unwrap();
        let (_, carga) = abrir_rtp(&cifra, &p).unwrap();
        assert_eq!(carga, b"op");
    }

    #[test]
    fn pacote_adulterado_nao_abre() {
        let cifra = Cifra::nova("aead_aes256_gcm_rtpsize", &[3u8; 32]).unwrap();
        let mut p = cifra.selar(&cabecalho_rtp(1, 1, 1), b"abc", 1).unwrap();
        p[13] ^= 1;
        assert!(abrir_rtp(&cifra, &p).is_none());
    }

    #[test]
    fn descoberta_de_ip() {
        let pedido = pedido_descoberta(0x01020304);
        assert_eq!(&pedido[..8], &[0, 1, 0, 70, 1, 2, 3, 4]);
        let mut r = [0u8; 74];
        r[1] = 2;
        r[3] = 70;
        r[8..19].copy_from_slice(b"203.0.113.9");
        r[72..74].copy_from_slice(&50000u16.to_be_bytes());
        assert_eq!(ler_descoberta(&r), Some(("203.0.113.9".to_string(), 50000)));
    }

    #[test]
    fn modo_prefere_aes() {
        assert_eq!(escolher_modo(&["aead_xchacha20_poly1305_rtpsize".into(), "aead_aes256_gcm_rtpsize".into()]), "aead_aes256_gcm_rtpsize");
        assert_eq!(escolher_modo(&["aead_xchacha20_poly1305_rtpsize".into()]), "aead_xchacha20_poly1305_rtpsize");
    }

    #[test]
    fn retoma_so_quando_pode() {
        assert!(retomavel(None));
        assert!(retomavel(Some(4015)));
        assert!(!retomavel(Some(4014)));
        assert!(!retomavel(Some(4006)));
    }

    /// A sessão do DAVE nasce sem chave (espera o grupo) e gera o pacote de chaves
    /// que vai no opcode 26.
    #[test]
    fn dave_cria_pacote_de_chaves() {
        let v = NonZeroU16::new(davey::DAVE_PROTOCOL_VERSION).unwrap();
        let mut a = davey::DaveSession::new(v, 1, 77, None).unwrap();
        assert!(!a.is_ready());
        assert!(!a.can_encrypt());
        assert!(!a.create_key_package().unwrap().is_empty());
        let m = binario(26, &[b"kp"]);
        assert_eq!(m, Message::Binary(vec![26, b'k', b'p']));
    }
}
