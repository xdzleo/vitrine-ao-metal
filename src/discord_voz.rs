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
use std::sync::atomic::{AtomicBool, AtomicU16, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use aes_gcm::aead::{Aead, AeadInPlace, KeyInit, Payload};
use futures_util::{SinkExt, StreamExt};
use serde_json::{json, Value};
use tokio::net::UdpSocket;
use tokio::sync::mpsc;
use tokio_tungstenite::tungstenite::Message;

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
}

pub enum Ordem {
    Mudo(bool),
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
    let mut h = [0u8; 12];
    h[0] = 0x80;
    h[1] = PT_OPUS;
    h[2..4].copy_from_slice(&seq.to_be_bytes());
    h[4..8].copy_from_slice(&carimbo.to_be_bytes());
    h[8..12].copy_from_slice(&ssrc.to_be_bytes());
    h
}

/// Um pacote de voz que chegou: (SSRC, Opus), já sem a cifra do transporte e sem
/// as extensões do cabeçalho.
fn abrir_rtp(cifra: &Cifra, p: &[u8]) -> Option<(u32, Vec<u8>)> {
    if p.len() < 12 || p[0] >> 6 != 2 {
        return None; // a resposta do ping e o que não é RTP
    }
    if (200..=206).contains(&p[1]) {
        return None; // RTCP
    }
    if p[1] & 0x7F != PT_OPUS {
        return None; // vídeo e o resto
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
    Some((ssrc, claro))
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
        intervalo: Duration::from_millis(13_750),
        privacidade: String::new(),
        tarefas: Vec::new(),
    };
    let motivo = v.laco(ordens, ws_rx).await.err().unwrap_or_default();
    comum.vivo.store(false, Ordering::Relaxed);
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
            "video": false,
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
                if let (Some(ssrc), Some(uid)) = (d["audio_ssrc"].as_u64(), d["user_id"].as_str().and_then(|u| u.parse::<u64>().ok())) {
                    if ssrc != 0 {
                        travar(&self.comum.donos).insert(ssrc as u32, uid);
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
        let udp = UdpSocket::bind("0.0.0.0:0").await.map_err(|e| format!("O UDP da voz não abriu ({e})."))?;
        udp.connect((ip.as_str(), porta)).await.map_err(|e| format!("O servidor de voz não responde por UDP ({e})."))?;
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
            "codecs": [{"name": "opus", "type": "audio", "priority": 1000, "payload_type": PT_OPUS}],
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
        if let Some(udp) = self.udp.clone() {
            for t in self.tarefas.drain(..) {
                t.abort();
            }
            let cifra = Arc::new(cifra);
            let eco = som::Eco::default();
            self.tarefas.push(tokio::spawn(receber(self.comum.clone(), udp.clone(), cifra.clone())));
            self.tarefas.push(tokio::spawn(misturar(self.comum.clone(), eco.clone())));
            self.tarefas.push(tokio::spawn(enviar(self.comum.clone(), udp, cifra, self.ssrc, eco)));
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
        let canal = self.d.canal.parse::<u64>().unwrap_or(0);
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
    let mut pcm = vec![0i16; TAXA as usize / 10];
    while c.vivo.load(Ordering::Relaxed) {
        let Ok(Ok(n)) = tokio::time::timeout(Duration::from_secs(1), udp.recv(&mut b)).await else { continue };
        let Some((ssrc, mut quadro)) = abrir_rtp(&cifra, &b[..n]) else { continue };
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
            std::collections::hash_map::Entry::Vacant(e) => match opus::Decoder::new(TAXA, opus::Channels::Mono) {
                Ok(d) => e.insert(d),
                Err(_) => continue,
            },
        };
        if let Ok(k) = dec.decode(&quadro, &mut pcm, false) {
            let mut filas = travar(&c.filas);
            let fila = filas.entry(ssrc).or_default();
            fila.extend(&pcm[..k]);
            // Mais de meio segundo atrasado: joga fora o velho (melhor que ficar para trás).
            while fila.len() > TAXA as usize / 2 {
                fila.pop_front();
            }
        }
    }
}

/// A cada 20 ms, soma o que cada pessoa falou e manda para o alto-falante.
async fn misturar(c: Arc<Comum>, eco: som::Eco) {
    let Ok(caixa) = som::alto_falante(eco) else {
        eprintln!("discord voz: sem alto-falante");
        return;
    };
    let mut passo = tokio::time::interval(Duration::from_millis(20));
    while c.vivo.load(Ordering::Relaxed) {
        passo.tick().await;
        let mut soma = [0i32; QUADRO];
        let mut alguem = false;
        {
            let mut filas = travar(&c.filas);
            for fila in filas.values_mut() {
                if fila.len() < QUADRO {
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
    let mut contador: u32 = rand::random();
    let mut resto: Vec<i16> = Vec::with_capacity(QUADRO * 4);
    let mut opus_buf = vec![0u8; 1500];
    let mut segura = 0u32;
    let mut falando = false;
    let mut ping = tokio::time::interval(Duration::from_secs(5));
    let mut ping_seq = 0u32;
    let mandar = |seq: &mut u16, carimbo: &mut u32, contador: &mut u32, carga: &[u8]| -> Option<Vec<u8>> {
        let h = cabecalho_rtp(*seq, *carimbo, ssrc);
        let p = cifra.selar(&h, carga, *contador);
        *seq = seq.wrapping_add(1);
        *carimbo = carimbo.wrapping_add(PASSO_RTP);
        *contador = contador.wrapping_add(1);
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
                if let Some(p) = mandar(&mut seq, &mut carimbo, &mut contador, &carga) {
                    let _ = udp.send(&p).await;
                }
            } else if falando {
                falando = false;
                for _ in 0..5 {
                    if let Some(p) = mandar(&mut seq, &mut carimbo, &mut contador, &SILENCIO) {
                        let _ = udp.send(&p).await;
                    }
                }
                let _ = c.ws.send(texto(json!({"op": 5, "d": {"speaking": 0, "delay": 0, "ssrc": ssrc}})));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
