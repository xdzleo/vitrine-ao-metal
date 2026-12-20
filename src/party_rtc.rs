//! O ÁUDIO DA PARTY DO XBOX EM RUST: WebRTC (webrtc-rs) e Opus, sem navegador.
//!
//! É o `xbox-voice.ts` do Xodus Nexus (domsvoboda/xodus-nexus, GPL-3.0) passo a passo:
//! - 15 trilhas de áudio só de chegada e uma só de saída, Opus, e o canal de dados
//!   `control` (ordenado, protocolo `controlV1`);
//! - a oferta vai como `transportConnectionRequestMessage` e a resposta do relay do Xbox
//!   traz o SDP e os candidatos ICE;
//! - no canal: `SessionConfiguration` ao abrir; chegam `RelayConnectionState`,
//!   `PeerAdded` (o `transportSinkId` é o `mid` da trilha daquela pessoa), `PeerRemoved`,
//!   `PrivacyChanged` e `CleanDisconnect`; vão `BlockState` e `MuteState` por pessoa,
//!   depois de conferir se a privacidade dela deixa ouvir.
//!
//! Fala com o trabalhador de `party_xbox` pelas MESMAS mensagens que a página falava
//! (`iniciar`, `confirmar`, `permissao`, `sair`, `estado`), então o resto não mudou.
//!
//! O áudio é o do WhatsApp (`whatsapp_audio`): microfone a 16 kHz (sem microfone, silêncio),
//! alto-falante, e `falar` para tocar um WAV no lugar do microfone.

use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use serde_json::{json, Value};
use tokio::sync::{mpsc, oneshot};

use rtc::media::Sample;
use rtc::media_stream::MediaStreamTrack;
use rtc::peer_connection::configuration::media_engine::MIME_TYPE_OPUS;
use rtc::rtp_transceiver::rtp_sender::{RTCRtpCodec, RTCRtpCodecParameters, RTCRtpCodingParameters, RTCRtpEncodingParameters, RtpCodecKind};
use rtc::rtp_transceiver::{RTCRtpTransceiverDirection, RTCRtpTransceiverInit};
use webrtc::data_channel::{DataChannel, DataChannelEvent};
use webrtc::media_stream::track_local::static_sample::TrackLocalStaticSample;
use webrtc::media_stream::track_local::TrackLocal;
use webrtc::media_stream::track_remote::{TrackRemote, TrackRemoteEvent};
use webrtc::peer_connection::{
    register_default_interceptors, MediaEngine, PeerConnection, PeerConnectionBuilder, PeerConnectionEventHandler, RTCConfigurationBuilder,
    RTCIceCandidateInit, RTCIceGatheringState, RTCPeerConnectionState, RTCSessionDescription, Registry,
};

use crate::party_xbox::Pedido;
use crate::whatsapp_audio as som;

/// O que o trabalhador da party pede ao áudio (antes eram scripts na página).
pub enum Ordem {
    Iniciar { party: Option<String>, convite: Option<String> },
    Sair,
    Fechar,
    Mudo(bool),
    /// Um WAV (16 kHz mono) no lugar do microfone, uma vez.
    Falar(std::path::PathBuf),
    /// A resposta de um pedido (`iniciar`, `confirmar`, `permissao`, `sair`).
    Resposta { id: u64, ok: bool, valor: Value },
}

const TAXA: u32 = 16_000;
/// 20 ms a 16 kHz: o quadro do Opus que vai para o Xbox.
const QUADRO: usize = 320;

type Pendentes = Arc<Mutex<HashMap<u64, oneshot::Sender<Result<Value, String>>>>>;

/// O caminho de volta ao trabalhador: mensagens "da página" e pedidos com resposta.
#[derive(Clone)]
struct Ponte {
    tx: mpsc::UnboundedSender<Pedido>,
    pendentes: Pendentes,
    seq: Arc<AtomicU64>,
}

impl Ponte {
    fn avisar(&self, v: Value) {
        let _ = self.tx.send(Pedido::Pagina(v));
    }
    /// "sair" SEM ESPERAR A RESPOSTA. A resposta de um pedido volta como `Ordem::Resposta`
    /// pelo mesmo canal que `rodar` lê: esperar por ela dentro de `rodar` (a ordem `Sair`, ou
    /// `falhou` na montagem) era esperar por si mesmo, e o áudio da party parava de vez (a
    /// party seguinte ficava em "conectando" para sempre). Ninguém usa a resposta do "sair".
    fn sair(&self) {
        self.avisar(json!({"t": "sair"}));
    }
    async fn pedir(&self, t: &str, mut dados: Value) -> Result<Value, String> {
        let id = self.seq.fetch_add(1, Ordering::Relaxed) + 1;
        let (otx, orx) = oneshot::channel();
        self.pendentes.lock().unwrap_or_else(|e| e.into_inner()).insert(id, otx);
        dados["t"] = json!(t);
        dados["id"] = json!(id);
        self.avisar(dados);
        orx.await.unwrap_or_else(|_| Err("a party fechou".into()))
    }
}

#[derive(Default, Clone)]
struct EstadoVoz {
    connected: bool,
    muted: bool,
    error: Option<String>,
    falando: bool,
    sem_mic: bool,
    peers: Vec<String>,
}

/// O que uma conexão divide entre as tarefas dela.
struct Conexao {
    geracao: u64,
    pc: Arc<dyn PeerConnection>,
    canal: Arc<dyn DataChannel>,
    party: Mutex<Option<String>>,
    relay: AtomicBool,
    pc_conectado: AtomicBool,
    canal_aberto: AtomicBool,
    confirmando: AtomicBool,
    /// xuid → (mid, permitido pela privacidade, versão da checagem).
    pessoas: Mutex<HashMap<String, (String, bool, u64)>>,
    /// As trilhas que tocam agora (mids de pessoas permitidas).
    tocam: Mutex<HashSet<String>>,
    /// O áudio decodificado de cada trilha, à espera do misturador.
    filas: Mutex<HashMap<String, VecDeque<i16>>>,
    mudo: AtomicBool,
    vivo: AtomicBool,
}

struct Manipulador {
    eventos: mpsc::UnboundedSender<Evento>,
}

enum Evento {
    ColetaPronta,
    Estado(RTCPeerConnectionState),
    Trilha(Arc<dyn TrackRemote>),
}

#[async_trait::async_trait]
impl PeerConnectionEventHandler for Manipulador {
    async fn on_ice_gathering_state_change(&self, state: RTCIceGatheringState) {
        if state == RTCIceGatheringState::Complete {
            let _ = self.eventos.send(Evento::ColetaPronta);
        }
    }
    async fn on_connection_state_change(&self, state: RTCPeerConnectionState) {
        let _ = self.eventos.send(Evento::Estado(state));
    }
    async fn on_track(&self, track: Arc<dyn TrackRemote>) {
        let _ = self.eventos.send(Evento::Trilha(track));
    }
}

/// O áudio da party: recebe as ordens do trabalhador e devolve "mensagens da página".
pub async fn rodar(mut ordens: mpsc::UnboundedReceiver<Ordem>, tx: mpsc::UnboundedSender<Pedido>) {
    let ponte = Ponte { tx, pendentes: Arc::default(), seq: Arc::default() };
    let estado = Arc::new(Mutex::new(EstadoVoz { muted: true, ..Default::default() }));
    let mut atual: Option<Arc<Conexao>> = None;
    let mut geracao = 0u64;
    ponte.avisar(json!({"t": "pronta"}));
    while let Some(o) = ordens.recv().await {
        match o {
            Ordem::Resposta { id, ok, valor } => {
                if let Some(p) = ponte.pendentes.lock().unwrap_or_else(|e| e.into_inner()).remove(&id) {
                    let _ = p.send(if ok { Ok(valor) } else { Err(valor.as_str().unwrap_or("o Xbox recusou").to_owned()) });
                }
            }
            Ordem::Iniciar { party, convite } => {
                if let Some(c) = atual.take() {
                    fechar(&c).await;
                }
                geracao += 1;
                atualizar(&ponte, &estado, |e| *e = EstadoVoz { muted: true, ..Default::default() });
                let (ponte2, estado2) = (ponte.clone(), estado.clone());
                match montar(geracao, ponte2.clone(), estado2.clone()).await {
                    Ok((c, eventos)) => {
                        atual = Some(c.clone());
                        tokio::spawn(conectar(c, eventos, party, convite, ponte2, estado2));
                    }
                    Err(e) => falhou(&ponte, &estado, None, &format!("O áudio da party não abriu: {e}")).await,
                }
            }
            Ordem::Sair => {
                if let Some(c) = atual.take() {
                    fechar(&c).await;
                }
                geracao += 1;
                atualizar(&ponte, &estado, |e| *e = EstadoVoz { muted: true, ..Default::default() });
                ponte.sair();
            }
            Ordem::Fechar => {
                if let Some(c) = atual.take() {
                    fechar(&c).await;
                }
                geracao += 1;
                atualizar(&ponte, &estado, |e| *e = EstadoVoz { muted: true, ..Default::default() });
            }
            Ordem::Mudo(m) => {
                let ligado = atual.as_ref().is_some_and(|c| c.vivo.load(Ordering::Relaxed));
                if let Some(c) = &atual {
                    c.mudo.store(m, Ordering::Relaxed);
                }
                let sem_mic = cpal_sem_microfone();
                atualizar(&ponte, &estado, |e| {
                    e.sem_mic = sem_mic;
                    e.muted = m || sem_mic || !ligado;
                });
            }
            Ordem::Falar(wav) => {
                if let Ok(bytes) = std::fs::read(&wav) {
                    let inicio = bytes.windows(4).position(|w| w == b"data").map(|p| p + 8).unwrap_or(44).min(bytes.len());
                    let amostras: Vec<i16> = bytes[inicio..].chunks_exact(2).map(|b| i16::from_le_bytes([b[0], b[1]])).collect();
                    som::falar(amostras);
                    atualizar(&ponte, &estado, |e| e.falando = true);
                    let (ponte2, estado2) = (ponte.clone(), estado.clone());
                    tokio::spawn(async move {
                        while som::falando() {
                            tokio::time::sleep(Duration::from_millis(100)).await;
                        }
                        atualizar(&ponte2, &estado2, |e| e.falando = false);
                    });
                }
            }
        }
    }
}

fn cpal_sem_microfone() -> bool {
    use cpal::traits::HostTrait;
    cpal::default_host().default_input_device().is_none()
}

fn atualizar(ponte: &Ponte, estado: &Arc<Mutex<EstadoVoz>>, f: impl FnOnce(&mut EstadoVoz)) {
    let e = {
        let mut e = estado.lock().unwrap_or_else(|e| e.into_inner());
        f(&mut e);
        e.clone()
    };
    ponte.avisar(json!({"t": "estado", "estado": {"connected": e.connected, "muted": e.muted, "error": e.error, "falando": e.falando, "semMic": e.sem_mic, "peers": e.peers}}));
}

async fn falhou(ponte: &Ponte, estado: &Arc<Mutex<EstadoVoz>>, c: Option<&Arc<Conexao>>, erro: &str) {
    if let Some(c) = c {
        if !c.vivo.swap(false, Ordering::Relaxed) {
            return;
        }
        fechar(c).await;
    }
    atualizar(ponte, estado, |e| *e = EstadoVoz { muted: true, error: Some(erro.to_owned()), ..Default::default() });
    ponte.sair();
}

async fn fechar(c: &Arc<Conexao>) {
    c.vivo.store(false, Ordering::Relaxed);
    let _ = c.canal.close().await;
    let _ = c.pc.close().await;
}

fn opus_codec() -> RTCRtpCodec {
    RTCRtpCodec { mime_type: MIME_TYPE_OPUS.to_owned(), clock_rate: 48_000, channels: 2, sdp_fmtp_line: "minptime=10;useinbandfec=1".to_owned(), rtcp_feedback: vec![] }
}

/// A conexão com as 16 trilhas e o canal `control`, como o Nexus monta.
async fn montar(geracao: u64, _ponte: Ponte, _estado: Arc<Mutex<EstadoVoz>>) -> Result<(Arc<Conexao>, mpsc::UnboundedReceiver<Evento>), String> {
    let mut media = MediaEngine::default();
    media
        .register_codec(RTCRtpCodecParameters { rtp_codec: opus_codec(), payload_type: 111, ..Default::default() }, RtpCodecKind::Audio)
        .map_err(|e| e.to_string())?;
    let registro = register_default_interceptors(Registry::new(), &mut media).map_err(|e| e.to_string())?;
    let (etx, erx) = mpsc::unbounded_channel();
    let pc: Arc<dyn PeerConnection> = Arc::new(
        PeerConnectionBuilder::new()
            .with_configuration(RTCConfigurationBuilder::new().build())
            .with_media_engine(media)
            .with_interceptor_registry(registro)
            .with_handler(Arc::new(Manipulador { eventos: etx }))
            .with_udp_addrs(vec!["0.0.0.0:0"])
            .build()
            .await
            .map_err(|e| e.to_string())?,
    );
    let canal = pc
        .create_data_channel("control", Some(webrtc::data_channel::RTCDataChannelInit { ordered: true, protocol: "controlV1".into(), ..Default::default() }))
        .await
        .map_err(|e| e.to_string())?;
    for _ in 0..15 {
        pc.add_transceiver_from_kind(RtpCodecKind::Audio, Some(RTCRtpTransceiverInit { direction: RTCRtpTransceiverDirection::Recvonly, ..Default::default() }))
            .await
            .map_err(|e| e.to_string())?;
    }
    let c = Arc::new(Conexao {
        geracao,
        pc,
        canal,
        party: Mutex::new(None),
        relay: AtomicBool::new(false),
        pc_conectado: AtomicBool::new(false),
        canal_aberto: AtomicBool::new(false),
        confirmando: AtomicBool::new(false),
        pessoas: Mutex::default(),
        tocam: Mutex::default(),
        filas: Mutex::default(),
        mudo: AtomicBool::new(true),
        vivo: AtomicBool::new(true),
    });
    Ok((c, erx))
}

fn enviar_canal(c: &Arc<Conexao>, tipo: &str, conteudo: Value) {
    let msg = json!({"type": tipo, "channelVersion": 1, "contentMessage": conteudo.to_string()}).to_string();
    let canal = c.canal.clone();
    tokio::spawn(async move {
        let _ = canal.send_text(&msg).await;
    });
}

/// `BlockState`/`MuteState` de uma pessoa e se a trilha dela toca.
fn aplicar_pessoa(c: &Arc<Conexao>, xuid: &str) {
    let Some((mid, permitido, _)) = c.pessoas.lock().unwrap_or_else(|e| e.into_inner()).get(xuid).cloned() else { return };
    let bloqueado = !permitido;
    enviar_canal(c, "BlockState", json!({"messageVersion": 1, "blocked": bloqueado, "xuid": xuid}));
    enviar_canal(c, "MuteState", json!({"messageVersion": 1, "muted": bloqueado, "xuid": xuid}));
    let mut tocam = c.tocam.lock().unwrap_or_else(|e| e.into_inner());
    if permitido {
        tocam.insert(mid);
    } else {
        tocam.remove(&mid);
    }
}

fn checar_privacidade(c: Arc<Conexao>, ponte: Ponte, xuid: String) {
    let versao = {
        let mut p = c.pessoas.lock().unwrap_or_else(|e| e.into_inner());
        let Some(e) = p.get_mut(&xuid) else { return };
        e.1 = false;
        e.2 += 1;
        e.2
    };
    aplicar_pessoa(&c, &xuid);
    tokio::spawn(async move {
        let ok = ponte.pedir("permissao", json!({"xuid": xuid})).await.map(|v| v == json!(true)).unwrap_or(false);
        if !c.vivo.load(Ordering::Relaxed) {
            return;
        }
        {
            let mut p = c.pessoas.lock().unwrap_or_else(|e| e.into_inner());
            match p.get_mut(&xuid) {
                Some(e) if e.2 == versao => e.1 = ok,
                _ => return,
            }
        }
        aplicar_pessoa(&c, &xuid);
    });
}

fn xuid_valido(v: &Value) -> Option<String> {
    v.as_str().filter(|s| !s.is_empty() && s.len() <= 20 && s.bytes().all(|b| b.is_ascii_digit()) && !s.starts_with('0')).map(str::to_owned)
}

fn publicar_pessoas(c: &Arc<Conexao>, ponte: &Ponte, estado: &Arc<Mutex<EstadoVoz>>) {
    let peers: Vec<String> = c.pessoas.lock().unwrap_or_else(|e| e.into_inner()).keys().cloned().collect();
    atualizar(ponte, estado, |e| e.peers = peers);
}

/// Confirma a party quando tudo está de pé: relay, conexão e canal (o `complete` do Nexus).
fn talvez_completar(c: &Arc<Conexao>, ponte: &Ponte, estado: &Arc<Mutex<EstadoVoz>>) {
    let party = c.party.lock().unwrap_or_else(|e| e.into_inner()).clone();
    let Some(party) = party else { return };
    if !c.vivo.load(Ordering::Relaxed) || !c.relay.load(Ordering::Relaxed) || !c.pc_conectado.load(Ordering::Relaxed) || !c.canal_aberto.load(Ordering::Relaxed) {
        return;
    }
    if c.confirmando.swap(true, Ordering::Relaxed) {
        return;
    }
    let (c, ponte, estado) = (c.clone(), ponte.clone(), estado.clone());
    tokio::spawn(async move {
        match ponte.pedir("confirmar", json!({"partyId": party})).await {
            Ok(_) if c.vivo.load(Ordering::Relaxed) => atualizar(&ponte, &estado, |e| e.connected = true),
            Ok(_) => {}
            Err(_) => falhou(&ponte, &estado, Some(&c), "O Xbox não confirmou a conexão da party.").await,
        }
    });
}

async fn conectar(c: Arc<Conexao>, mut eventos: mpsc::UnboundedReceiver<Evento>, party: Option<String>, convite: Option<String>, ponte: Ponte, estado: Arc<Mutex<EstadoVoz>>) {
    if let Err(e) = conectar_dentro(&c, &mut eventos, party, convite, &ponte, &estado).await {
        falhou(&ponte, &estado, Some(&c), &e).await;
    }
}

async fn conectar_dentro(
    c: &Arc<Conexao>,
    eventos: &mut mpsc::UnboundedReceiver<Evento>,
    party: Option<String>,
    convite: Option<String>,
    ponte: &Ponte,
    estado: &Arc<Mutex<EstadoVoz>>,
) -> Result<(), String> {
    // A trilha que sai: Opus, uma SSRC.
    let ssrc: u32 = rand_u32();
    let saida = Arc::new(
        TrackLocalStaticSample::new(
            Instant::now(),
            MediaStreamTrack::new(
                "vitrine".into(),
                "voz".into(),
                "voz".into(),
                RtpCodecKind::Audio,
                vec![RTCRtpEncodingParameters { rtp_coding_parameters: RTCRtpCodingParameters { ssrc: Some(ssrc), ..Default::default() }, codec: opus_codec(), ..Default::default() }],
            ),
        )
        .map_err(|e| e.to_string())?,
    );
    let transceptor = c
        .pc
        .add_transceiver_from_track(saida.clone() as Arc<dyn TrackLocal>, Some(RTCRtpTransceiverInit { direction: RTCRtpTransceiverDirection::Sendonly, ..Default::default() }))
        .await
        .map_err(|e| e.to_string())?;

    // O canal `control`.
    {
        let (c2, ponte2, estado2) = (c.clone(), ponte.clone(), estado.clone());
        tokio::spawn(async move { ler_canal(c2, ponte2, estado2).await });
    }

    // A oferta, com os candidatos locais já dentro.
    let oferta = c.pc.create_offer(None).await.map_err(|e| e.to_string())?;
    c.pc.set_local_description(oferta).await.map_err(|e| e.to_string())?;
    let limite = tokio::time::Instant::now() + Duration::from_secs(5);
    let mut cedo: Vec<Evento> = Vec::new();
    loop {
        match tokio::time::timeout_at(limite, eventos.recv()).await {
            Ok(Some(Evento::ColetaPronta)) | Err(_) | Ok(None) => break,
            Ok(Some(outro)) => cedo.push(outro),
        }
    }
    let sdp = c.pc.local_description().await.ok_or("sem descrição local")?.sdp;
    let cv = format!("{}.0", base64_sem_pad(&rand_bytes()));
    let offer = json!({"messageType": "transportConnectionRequestMessage", "sdp": sdp, "cv": cv, "configuration": {"control": {"minVersion": 1, "maxVersion": 1}}}).to_string();
    let mut pedido = json!({"offer": offer});
    if let Some(i) = &convite {
        pedido["inviteId"] = json!(i);
    } else if let Some(p) = &party {
        pedido["partyId"] = json!(p);
    }
    let r = ponte.pedir("iniciar", pedido).await?;
    if !c.vivo.load(Ordering::Relaxed) {
        return Ok(());
    }
    let id = r["id"].as_str().ok_or("o Xbox não deu o id da party")?.to_owned();
    *c.party.lock().unwrap_or_else(|e| e.into_inner()) = Some(id);
    let resposta = &r["answer"];
    let sdp = resposta["sdp"].as_str().ok_or("o relay não mandou o SDP")?;
    c.pc.set_remote_description(RTCSessionDescription::answer(sdp.to_owned()).map_err(|e| e.to_string())?).await.map_err(|e| format!("o SDP do Xbox não serviu: {e}"))?;
    for cand in resposta["iceCandidates"].as_array().into_iter().flatten() {
        let texto = cand["candidate"].as_str().unwrap_or("");
        if texto.is_empty() || texto == "a=end-of-candidates" {
            continue;
        }
        let init = RTCIceCandidateInit {
            candidate: texto.to_owned(),
            sdp_mid: cand["sdpMid"].as_str().map(str::to_owned),
            sdp_mline_index: cand["sdpMLineIndex"].as_u64().map(|n| n as u16),
            ..Default::default()
        };
        if let Err(e) = c.pc.add_ice_candidate(init).await {
            eprintln!("party: candidato recusado: {e}");
        }
    }

    // O payload type negociado para a saída, e o envio do microfone.
    let sender = transceptor.sender().await.ok().flatten().ok_or("sem a trilha de saída")?;
    let pt = sender.get_parameters().await.ok().and_then(|p| p.rtp_parameters.codecs.first().map(|c| c.payload_type)).unwrap_or(111);
    {
        let (c2, saida2) = (c.clone(), saida.clone());
        tokio::spawn(async move { enviar_microfone(c2, saida2, ssrc, pt).await });
    }
    {
        let c2 = c.clone();
        tokio::spawn(async move { misturar(c2).await });
    }

    // Os eventos da conexão até ela acabar.
    let mut pendentes = cedo.into_iter();
    loop {
        let ev = match pendentes.next() {
            Some(e) => e,
            None => match tokio::time::timeout(Duration::from_secs(60), eventos.recv()).await {
                Ok(Some(e)) => e,
                Ok(None) => return Ok(()),
                // Fechada por outro caminho: esta tarefa acaba (antes ficava acordando a cada
                // minuto para sempre, segurando a conexão velha).
                Err(_) if !c.vivo.load(Ordering::Relaxed) => return Ok(()),
                Err(_) if estado.lock().unwrap_or_else(|e| e.into_inner()).connected => continue,
                Err(_) => return Err("A conexão de áudio da party demorou demais.".into()),
            },
        };
        if !c.vivo.load(Ordering::Relaxed) {
            return Ok(());
        }
        match ev {
            Evento::ColetaPronta => {}
            Evento::Estado(s) => match s {
                RTCPeerConnectionState::Connected => {
                    c.pc_conectado.store(true, Ordering::Relaxed);
                    talvez_completar(c, ponte, estado);
                }
                RTCPeerConnectionState::Failed | RTCPeerConnectionState::Closed => return Err("O áudio da party caiu.".into()),
                _ => {}
            },
            Evento::Trilha(t) => {
                let c2 = c.clone();
                tokio::spawn(async move { ler_trilha(c2, t).await });
            }
        }
    }
}

async fn ler_canal(c: Arc<Conexao>, ponte: Ponte, estado: Arc<Mutex<EstadoVoz>>) {
    while let Some(ev) = c.canal.poll().await {
        if !c.vivo.load(Ordering::Relaxed) {
            return;
        }
        match ev {
            DataChannelEvent::OnOpen => {
                enviar_canal(&c, "SessionConfiguration", json!({"messageVersion": 1, "useSessionDocumentForPrivacy": false}));
                c.canal_aberto.store(true, Ordering::Relaxed);
                talvez_completar(&c, &ponte, &estado);
            }
            DataChannelEvent::OnClose => {
                falhou(&ponte, &estado, Some(&c), "O áudio da party caiu.").await;
                return;
            }
            DataChannelEvent::OnMessage(msg) => {
                if msg.data.len() > 256 * 1024 {
                    continue;
                }
                let Ok(m) = serde_json::from_slice::<Value>(&msg.data) else { continue };
                if m["channelVersion"] != 1 {
                    continue;
                }
                let conteudo: Value = m["contentMessage"].as_str().and_then(|s| serde_json::from_str(s).ok()).unwrap_or_default();
                match m["type"].as_str().unwrap_or("") {
                    "RelayConnectionState" => {
                        let ligado = conteudo["state"] == "Connected";
                        c.relay.store(ligado, Ordering::Relaxed);
                        if ligado {
                            talvez_completar(&c, &ponte, &estado);
                        } else if estado.lock().unwrap_or_else(|e| e.into_inner()).connected {
                            falhou(&ponte, &estado, Some(&c), "O relay da party caiu.").await;
                            return;
                        }
                    }
                    "PeerAdded" => {
                        let (Some(x), Some(mid)) = (xuid_valido(&conteudo["xuid"]), conteudo["transportSinkId"].as_str().filter(|s| s.len() <= 128)) else { continue };
                        c.pessoas.lock().unwrap_or_else(|e| e.into_inner()).insert(x.clone(), (mid.to_owned(), false, 0));
                        publicar_pessoas(&c, &ponte, &estado);
                        checar_privacidade(c.clone(), ponte.clone(), x);
                    }
                    "PeerRemoved" => {
                        let Some(x) = xuid_valido(&conteudo["xuid"]) else { continue };
                        if let Some((mid, _, _)) = c.pessoas.lock().unwrap_or_else(|e| e.into_inner()).remove(&x) {
                            c.tocam.lock().unwrap_or_else(|e| e.into_inner()).remove(&mid);
                        }
                        publicar_pessoas(&c, &ponte, &estado);
                    }
                    "PrivacyChanged" => {
                        let todos: Vec<String> = c.pessoas.lock().unwrap_or_else(|e| e.into_inner()).keys().cloned().collect();
                        for x in todos {
                            checar_privacidade(c.clone(), ponte.clone(), x);
                        }
                    }
                    "CleanDisconnect" => {
                        falhou(&ponte, &estado, Some(&c), "O Xbox encerrou o áudio da party.").await;
                        return;
                    }
                    _ => {}
                }
            }
            DataChannelEvent::OnError => {}
            _ => {}
        }
    }
}

/// O mid do transceptor que recebe esta trilha (`transportSinkId` de quem fala nela).
async fn mid_da_trilha(c: &Arc<Conexao>, receptor: &rtc::rtp_transceiver::RTCRtpReceiverId) -> Option<String> {
    for t in c.pc.get_transceivers().await {
        if let Ok(Some(r)) = t.receiver().await {
            if r.id() == *receptor {
                return t.mid().await.ok().flatten();
            }
        }
    }
    None
}

async fn ler_trilha(c: Arc<Conexao>, trilha: Arc<dyn TrackRemote>) {
    let Ok(mut decodificador) = opus::Decoder::new(TAXA, opus::Channels::Mono) else { return };
    let mut mid: Option<String> = None;
    let mut pcm = vec![0i16; TAXA as usize / 10];
    while let Some(ev) = trilha.poll().await {
        if !c.vivo.load(Ordering::Relaxed) {
            return;
        }
        match ev {
            TrackRemoteEvent::OnOpen(init) => {
                mid = mid_da_trilha(&c, &init.receiver_id).await;
            }
            TrackRemoteEvent::OnRtpPacket(pacote) => {
                let Some(m) = mid.as_ref() else { continue };
                if !c.tocam.lock().unwrap_or_else(|e| e.into_inner()).contains(m) || pacote.payload.is_empty() {
                    continue;
                }
                if let Ok(n) = decodificador.decode(&pacote.payload, &mut pcm, false) {
                    let mut filas = c.filas.lock().unwrap_or_else(|e| e.into_inner());
                    let fila = filas.entry(m.clone()).or_default();
                    fila.extend(&pcm[..n]);
                    // Mais de meio segundo atrasado: joga fora o velho (melhor que ficar para trás).
                    while fila.len() > TAXA as usize / 2 {
                        fila.pop_front();
                    }
                }
            }
            TrackRemoteEvent::OnEnded => return,
            _ => {}
        }
    }
}

/// A cada 20 ms, soma o que cada pessoa falou e manda para o alto-falante.
async fn misturar(c: Arc<Conexao>) {
    let Ok(caixa) = som::alto_falante(som::Eco::default()) else {
        eprintln!("party: sem alto-falante");
        return;
    };
    let mut passo = tokio::time::interval(Duration::from_millis(20));
    while c.vivo.load(Ordering::Relaxed) {
        passo.tick().await;
        let mut soma = [0i32; QUADRO];
        let mut alguem = false;
        {
            let mut filas = c.filas.lock().unwrap_or_else(|e| e.into_inner());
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

/// O microfone (ou o silêncio, ou a fala de `falar`), em Opus de 20 ms, para o Xbox.
async fn enviar_microfone(c: Arc<Conexao>, saida: Arc<TrackLocalStaticSample>, ssrc: u32, pt: u8) {
    let Ok(mut codificador) = opus::Encoder::new(TAXA, opus::Channels::Mono, opus::Application::Voip) else { return };
    let Ok(mic) = som::microfone(som::Eco::default()) else { return };
    let mut resto: Vec<i16> = Vec::with_capacity(QUADRO * 4);
    let mut saida_opus = vec![0u8; 1500];
    while c.vivo.load(Ordering::Relaxed) {
        let Ok(quadro) = tokio::time::timeout(Duration::from_secs(1), mic.recv()).await else { continue };
        let Ok(quadro) = quadro else { return };
        // Mudo zera o que sai, a não ser a fala do diagnóstico.
        if c.mudo.load(Ordering::Relaxed) && !som::falando() {
            resto.extend(std::iter::repeat_n(0, quadro.len()));
        } else {
            resto.extend_from_slice(&quadro);
        }
        while resto.len() >= QUADRO {
            let pedaco: Vec<i16> = resto.drain(..QUADRO).collect();
            let Ok(n) = codificador.encode(&pedaco, &mut saida_opus) else { continue };
            let amostra = Sample { data: bytes::Bytes::copy_from_slice(&saida_opus[..n]), timestamp: Instant::now(), duration: Duration::from_millis(20), packet_timestamp: 0, prev_dropped_packets: 0, prev_padding_packets: 0 };
            if saida.sample_writer(ssrc, pt).write_sample(&amostra).await.is_err() && !c.vivo.load(Ordering::Relaxed) {
                return;
            }
        }
    }
}

fn rand_bytes() -> [u8; 16] {
    let mut b = [0u8; 16];
    let mut x = rand_u64();
    for (i, v) in b.iter_mut().enumerate() {
        if i % 8 == 0 {
            x = rand_u64();
        }
        *v = (x >> ((i % 8) * 8)) as u8;
    }
    b
}

fn rand_u64() -> u64 {
    use std::hash::{BuildHasher, Hasher};
    let mut h = std::collections::hash_map::RandomState::new().build_hasher();
    h.write_u128(Instant::now().elapsed().as_nanos() ^ std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0));
    h.finish()
}

fn rand_u32() -> u32 {
    rand_u64() as u32
}

fn base64_sem_pad(b: &[u8]) -> String {
    use base64::Engine;
    base64::engine::general_purpose::STANDARD_NO_PAD.encode(b)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A próxima mensagem "da página", com prazo (sem prazo, um travamento vira teste parado).
    async fn proxima(rx: &mut mpsc::UnboundedReceiver<Pedido>) -> Option<Value> {
        match tokio::time::timeout(Duration::from_secs(5), rx.recv()).await {
            Ok(Some(Pedido::Pagina(v))) => Some(v),
            _ => None,
        }
    }

    #[test]
    fn sair_nao_trava_o_audio_da_party() {
        let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        rt.block_on(async {
            let (otx, orx) = mpsc::unbounded_channel();
            let (ptx, mut prx) = mpsc::unbounded_channel();
            let tarefa = tokio::spawn(rodar(orx, ptx));
            assert_eq!(proxima(&mut prx).await.unwrap()["t"], "pronta");
            otx.send(Ordem::Sair).unwrap();
            assert_eq!(proxima(&mut prx).await.unwrap()["t"], "estado");
            assert_eq!(proxima(&mut prx).await.unwrap()["t"], "sair");
            // Sem responder ao "sair": o áudio tem que seguir atendendo as ordens.
            otx.send(Ordem::Fechar).unwrap();
            let depois = proxima(&mut prx).await.expect("depois de sair, as ordens seguintes têm que ser atendidas");
            assert_eq!(depois["t"], "estado");
            drop(otx);
            tokio::time::timeout(Duration::from_secs(5), tarefa).await.expect("o áudio acaba quando o trabalhador fecha").unwrap();
        });
    }
}
