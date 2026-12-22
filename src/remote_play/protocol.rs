//! Mensagens da aplicação Parsec conforme lowlat/crates/daemon/src/app.rs.
//! Wire, cifra, recuperação, congestionamento e mídia pertencem ao lowlat.
use super::{Config, Result};
use lowlat_host::{Admission, display::{self, Display}};
use lowlat_kessel::{Client, message::{Answer, AnswerData, Candex, CandidateData, Credentials, HostDataBase}};
use serde_json::{json, Value};
use std::net::{SocketAddr, IpAddr, Ipv6Addr};

pub(super) const MARKER: SocketAddr = SocketAddr::new(IpAddr::V6(Ipv6Addr::UNSPECIFIED), 0);
/* A SINALIZAÇÃO CAIR NÃO É O FIM DA SESSÃO. O canal com o Parsec só serve para combinar a
 * conexão; quem já está conectado fala direto com o outro PC. Um envio que falha porque o
 * canal caiu tem estas mensagens, e quem chama reconecta em vez de encerrar tudo. */
pub(super) const SEM_CANDIDATO: &str = "Não foi possível enviar o candidato de conexão.";
pub(super) const SEM_RESPOSTA: &str = "Não foi possível responder à conexão.";
pub(super) const SEM_SINAL: &str = "A sinalização do host foi interrompida.";
pub(super) fn sinal_caiu(erro: &str) -> bool { [SEM_CANDIDATO, SEM_RESPOSTA, SEM_SINAL].contains(&erro) }
pub(super) async fn servers() -> Vec<SocketAddr> {
    let mut result = Vec::new();
    for name in ["stun.l.google.com:19302", "stun.cloudflare.com:3478"] {
        if let Ok(Ok(found)) = tokio::time::timeout(std::time::Duration::from_secs(3), tokio::net::lookup_host(name)).await {
            let found: Vec<_> = found.collect();
            for v6 in [false, true] { if let Some(addr) = found.iter().find(|a| a.is_ipv6() == v6) { if result.len() < 4 { result.push(*addr); } } }
        }
    }
    result
}
pub(super) fn candidate(signal: &Client, attempt: &str, to: &str, addr: SocketAddr, lan: bool, stun: bool, ready: bool) -> Result<()> {
    signal.send("candex", &Candex { attempt_id: attempt, to, data: CandidateData {
        base: HostDataBase::default(), ip: if ready { "1.2.3.4".into() } else { addr.ip().to_string() },
        port: if ready { 1234 } else { addr.port() }, lan, from_stun: stun, sync: ready,
    }}).map_err(|_| SEM_CANDIDATO.into())
}
pub(super) fn answer(signal: &Client, attempt: &str, to: &str, creds: Option<&Credentials>) -> Result<()> {
    let empty = lowlat_kessel::message::no_credentials();
    signal.send("answer", &Answer { approved: creds.is_some(), attempt_id: attempt, to,
        data: AnswerData { base: HostDataBase::default(), creds: creds.unwrap_or(&empty) },
    }).map_err(|_| SEM_RESPOSTA.into())
}

fn video(seam: &Admission, config: &Config) -> Value {
    let listed = Display::outputs();
    let output = display::captured(&listed, seam.captured()).map(|o| o.id.clone())
        .or_else(|| config.output.clone()).or_else(Display::preferred).unwrap_or_default();
    let (width, height, refresh) = Display::shape_of_display(Some(&output)).unwrap_or((0,0,60));
    let size = seam.picture().unwrap_or((width,height));
    let live = seam.video();
    json!({"virtualTablet":0,"virtualMicrophone":0,"video":[{
        "output":output, "encoderMaxBitrate":live.map_or(config.bitrate, |v| v.bitrate_mbps.round() as u32),
        "encoderFPS":live.map_or(if config.fps == 0 { refresh } else { config.fps.min(refresh.max(1)) }, |v| v.fps),
        "resolutionX":size.0,"resolutionY":size.1,"rotated":seam.rotation() != lowlat_host::video::Rotation::None,
        "fullFPS":false,"hostOS":0
    }]})
}
fn outputs() -> Value {
    Value::Array(Display::outputs().iter().map(|o| json!({"id":o.id,"name":format!("{} ({}×{})",o.connector,o.width,o.height),"adapterName":o.id.split(':').next().unwrap_or("")})).collect())
}
pub(super) fn tell_video(seam: &mut Admission, config: &Config, guest: Option<u32>) {
    let video = video(seam, config).to_string(); let outputs = outputs().to_string();
    for number in seam.guests().iter().map(|g| g.number).filter(|n| guest.is_none_or(|g| g == *n)) {
        seam.send_user_data(number,11,video.as_bytes()); seam.send_user_data(number,12,outputs.as_bytes());
    }
}
pub(super) fn user_data(seam: &mut Admission, config: &Config, guest: u32, id: u32, body: &[u8]) {
    match id {
        9 | 10 => tell_video(seam,config,Some(guest)),
        11 if seam.guests().iter().any(|g| g.number == guest && g.owner) => {
            // A seleção local continua sendo o limite. Somente o proprietário
            // altera taxa/FPS; nenhuma mensagem muda resolução ou gira o monitor.
            let Ok(parsed) = serde_json::from_slice::<Value>(body.strip_suffix(&[0]).unwrap_or(body)) else { return };
            let mut mudou = false;
            if let (Some(first), Some(live), Some(pedidos)) = (parsed.pointer("/video/0"), seam.video(), seam.asked_fps()) {
                let novo = pedido(first, live, pedidos, config);
                // `live.fps` é o ritmo em que a transmissão está; o que se compara e se guarda
                // é o que foi PEDIDO (0 = acompanhar a tela).
                mudou = novo != (lowlat_host::stream::LiveVideo { fps: pedidos, ..live });
                if mudou { seam.set_video(novo); }
            }
            // Mudou para todos: o painel dos outros convidados também mostra o valor novo.
            tell_video(seam,config,if mudou { None } else { Some(guest) });
        }
        _ => {} // Clipboard e atenção segura não são habilitados nesta integração.
    }
}
/// O vídeo que o dono pediu, dentro do que este PC escolheu.
/* ZERO É "NÃO MEXA". O painel do Parsec manda zero nos campos em que a pessoa não tocou:
 * lido como pedido, mexer só na taxa derrubava a transmissão para 15 quadros, e mexer só nos
 * quadros, para 5 Mb/s. */
fn pedido(first: &Value, live: lowlat_host::stream::LiveVideo, pedidos: u32, config: &Config) -> lowlat_host::stream::LiveVideo {
    let mbps = first.get("encoderMaxBitrate").and_then(Value::as_f64).filter(|n| n.is_finite() && *n > 0.0)
        .map_or(live.bitrate_mbps, |n| n.clamp(5.0, config.bitrate.max(5) as f64));
    let fps = pedido_de_fps(first.get("encoderFPS").and_then(Value::as_u64), pedidos, config.fps);
    lowlat_host::stream::LiveVideo { bitrate_mbps: mbps, fps, min_mbps: live.min_mbps.min(mbps), ..live }
}
/// Os quadros pedidos: 0 ou nada mantém o `atual`; o resto fica entre 15 (menos que isso para
/// o codificador) e o que este PC escolheu (`limite`; 0 = acompanhar a tela).
fn pedido_de_fps(pedido: Option<u64>, atual: u32, limite: u32) -> u32 {
    let teto = if limite == 0 { 240 } else { limite.max(15) } as u64;
    match pedido { None | Some(0) => atual, Some(n) => n.clamp(15, teto) as u32 }
}
fn finite(n: f32) -> f32 { if n.is_finite() { n } else { 0.0 } }
fn metrics(c: &lowlat_host::admission::ChannelMetrics, network: f32, cg: u32) -> Value {
    json!({"packetsSent":c.packets_sent,"fastRTs":c.fast_rts,"slowRTs":c.slow_rts,"cgEvents":cg,
        "encodeLatency":finite(c.encode_ms),"decodeLatency":finite(c.decode_ms),"networkLatency":finite(network),"bitrate":finite(c.bitrate_mbps)})
}
pub(super) fn roster(seam: &mut Admission) {
    let zero = metrics(&Default::default(),0.0,0);
    let body = Value::Array(seam.guests().iter().map(|g| json!({
        "_version":2,"id":g.number,"userID":0,"name":format!("guest {}",g.number),"externalID":"","has_avatar":false,"owner":g.owner,
        "perms":{"gamepad":g.permissions.gamepad,"keyboard":g.permissions.keyboard,"mouse":g.permissions.pointer},
        "audio":metrics(&g.metrics.audio,g.metrics.network_ms,0),"control":metrics(&g.metrics.control,g.metrics.network_ms,0),
        "metrics":[metrics(&g.metrics.video,g.metrics.network_ms,g.metrics.cg_events),zero.clone(),zero.clone()]
    })).collect()).to_string();
    seam.send_roster(body.as_bytes());
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn mexer_num_campo_do_video_nao_mexe_nos_outros() {
        let live = lowlat_host::stream::LiveVideo { bitrate_mbps: 20.0, fps: 60, min_mbps: 1.0, ..Default::default() };
        let config = Config { bitrate: 50, fps: 0, ..Default::default() };
        let so_a_taxa = pedido(&json!({"encoderMaxBitrate":30,"encoderFPS":0}),live,0,&config);
        assert_eq!((so_a_taxa.bitrate_mbps,so_a_taxa.fps),(30.0,0));
        let so_os_quadros = pedido(&json!({"encoderMaxBitrate":0,"encoderFPS":30}),live,0,&config);
        assert_eq!((so_os_quadros.bitrate_mbps,so_os_quadros.fps),(20.0,30));
        assert_eq!(pedido(&json!({"encoderMaxBitrate":500}),live,0,&config).bitrate_mbps,50.0,"o limite deste PC vale");
        assert_eq!(pedido(&json!({}),live,60,&config),live,"nada pedido, nada muda");
    }
    #[test]
    fn telemetry_is_json_numeric_even_when_a_peer_has_no_samples() {
        let v = metrics(&Default::default(),f32::NAN,0);
        assert_eq!(v["networkLatency"].as_f64(),Some(0.0)); assert!(v["bitrate"].is_number());
    }
    #[test]
    fn o_pedido_de_quadros_nunca_para_o_codificador_e_a_queda_do_sinal_e_reconhecida() {
        assert_eq!(pedido_de_fps(Some(0),60,60),60,"zero é o campo em que ninguém mexeu");
        assert_eq!(pedido_de_fps(Some(0),0,0),0,"e quem acompanha a tela continua acompanhando");
        assert_eq!(pedido_de_fps(Some(1),60,60),15);
        assert_eq!(pedido_de_fps(Some(500),60,60),60);
        assert_eq!(pedido_de_fps(Some(500),60,0),240);
        assert_eq!(pedido_de_fps(None,90,120),90);
        assert!(sinal_caiu(SEM_SINAL) && sinal_caiu(SEM_CANDIDATO) && sinal_caiu(SEM_RESPOSTA));
        assert!(!sinal_caiu("O lowlat encerrou a transmissão (código 3)."));
    }
}
