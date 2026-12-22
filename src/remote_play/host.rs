use super::{Config, Guest, HostEvent, Pending, Result, WS, protocol};
use lowlat_host::{Admission, Peer, Event, admission::{Transport, Kind}};
use lowlat_kessel::{Client, Connect, Role, message::{OfferRelay, CandexRelay, CancelRelay, Relayed, Credentials, ConnUpdate}};
use std::{collections::{HashMap,HashSet}, time::{Duration, Instant}};
use tokio::sync::mpsc;
use zeroize::Zeroizing;

pub(super) enum Command { Stop, Approve(String), Reject(String), Kick(u32) }
pub(super) struct Handle { tx: mpsc::Sender<Command>, task: tokio::task::JoinHandle<()> }
impl Handle {
    pub fn start(config: Config, session: Zeroizing<String>, events: mpsc::UnboundedSender<HostEvent>) -> Self {
        let (tx, rx) = mpsc::channel(16);
        let task = tokio::spawn(async move {
            /* A TRANSMISSÃO QUE CAI POR DENTRO TAMBÉM AVISA. Sem isto, uma falha interna
             * terminava a tarefa sem dizer "parou": a tela seguia em "Parar transmissão", o
             * botão respondia "o host já encerrou" e só reabrir o Tungsten resolvia. */
            let avisos = events.clone();
            let result = match tokio::spawn(async move { run(config,session,rx,&avisos).await }).await {
                Ok(result) => result,
                Err(_) => Err("A transmissão parou por uma falha interna. Inicie de novo.".into()),
            };
            let _ = events.send(HostEvent::Stopped(result));
        });
        Self { tx, task }
    }
    pub fn send(&self, command: Command) -> Result<()> { self.tx.try_send(command).map_err(|_| "O host está ocupado ou já encerrou.".into()) }
    /// Encerra com o Tungsten. Com prazo: um codificador preso não segura a saída do aplicativo.
    pub async fn close(self) {
        let _ = tokio::time::timeout(Duration::from_secs(3), async { let _ = self.tx.send(Command::Stop).await; let _ = self.task.await; }).await;
    }
}
/// Quanto um pedido de acesso espera pela resposta de quem está neste PC.
const ESPERA: Duration = Duration::from_secs(60);
struct Waiting { offer: OfferRelay, at: Instant, candidates: Vec<lowlat_kessel::message::RelayedCandidate> }
struct Host {
    seam: Admission,
    config: Config,
    peers: HashMap<String,(String,String)>,
    waiting: HashMap<String, Waiting>,
    /// As tentativas que viraram sessão. As outras ainda estão combinando o caminho.
    ligados: HashSet<String>,
}
impl Host {
    async fn new(config: Config) -> Result<Self> {
        use lowlat_host::{display::{Capturable,Display},stream};
        match Display::capturable() {
            Capturable::Yes => {}
            Capturable::NothingLit => return Err("Ligue uma tela antes de transmitir. Esta integração não instala um monitor virtual.".into()),
            Capturable::NotReachable => return Err("Abra o Tungsten na sessão local do Windows para transmitir a tela.".into()),
        }
        if let Some(output) = &config.output { if !Display::outputs().iter().any(|o| &o.id == output) { return Err("A tela escolhida foi desconectada. Selecione outra tela.".into()); } }
        let seam = Admission::new(lowlat_host::Config {
            base_port:config.port,max_guests:config.guests,servers:protocol::servers().await,
            shared_address_space:false,microphone:None,pad_sink:None,exclusive_pointer:false,
            exclusive_hold_ms:lowlat_host::floor::HOLD_MS,cg_level:1,rumble_probe:false,
            stream:Some(stream::Config {
                audio:config.audio.then(||lowlat_audio::Config { server:None,wanted:std::sync::Arc::new(lowlat_audio::Wanted::new(lowlat_audio::Live { device:None,mute_local:false })) }),
                audio_on:config.audio,audio_kbps:128,allow_raw_audio:false,accept_microphone:false,
                codec:if config.hevc {stream::Codec::H265}else{stream::Codec::H264},
                ten_bit:false,chroma_444:false,backend:None,prefer_vulkan:false,width:1920,height:1080,
                fps:config.fps,configured_mbps:config.bitrate as f64,min_mbps:1.0,detail_rows:0,
                output:config.output.clone(),convert:None,display:true,full_fps:false,quality:Default::default(),cg_level:1,
                virtual_fallback:false,wake_display:false,hold_memory_clock:false,own_display:Default::default(),
            }),
        });
        Ok(Self {seam,config,peers:HashMap::new(),waiting:HashMap::new(),ligados:HashSet::new()})
    }
    fn advertisement(&self) -> ConnUpdate {
        ConnUpdate { loader_v:0,service_v:0,os:"Windows".into(),os_v:"10".into(),platform:"windows".into(),
            app_v:"150-104a".into(),sdk_v:0x0006_0000,device_id:self.config.device_id.clone(),mode:"desktop".into(),
            name:self.config.name.clone(),desc:"Tungsten · lowlat".into(),game_id:String::new(),secret:String::new(),
            max_players:self.config.guests as u32,players:self.seam.guests().len() as u32,is_public:false,guests:Vec::new() }
    }
    fn advertise(&self, signal: &Client) -> Result<()> { signal.send("conn_update",&self.advertisement()).map_err(|_| protocol::SEM_SINAL.into()) }
    fn people(&self, events: &mpsc::UnboundedSender<HostEvent>) {
        let guests = self.seam.guests().iter().map(|g| Guest {number:g.number,name:self.peers.get(&g.attempt).map(|p|p.1.clone()).unwrap_or_else(||format!("convidado {}",g.number)),latency:g.metrics.network_ms,connected:self.ligados.contains(&g.attempt)}).collect();
        let mut pending:Vec<_> = self.waiting.values().map(|w|Pending {id:w.offer.attempt_id.clone(),name:display_name(&w.offer)}).collect();
        pending.sort_by(|a,b|a.id.cmp(&b.id));
        let _ = events.send(HostEvent::People(guests,pending));
    }
    /// Esquece uma tentativa e devolve o lugar dela: a lista de quem fica e o anúncio no Parsec
    /// são refeitos (sem isto, "cheio" continuava valendo para quem já tinha desistido).
    fn encerrar(&mut self, attempt: &str, signal: Option<&Client>) -> Result<()> {
        self.seam.end_connection(attempt); self.ligados.remove(attempt);
        if self.peers.remove(attempt).is_none() { return Ok(()); }
        protocol::roster(&mut self.seam);
        if let Some(signal) = signal { self.advertise(signal)?; }
        Ok(())
    }
    /// O canal com o Parsec caiu: quem ainda combinava a conexão por ele não tem como terminar,
    /// e ficava ocupando um lugar e uma porta. Quem já está ligado não depende dele.
    fn abandonar(&mut self) {
        for id in por_combinar(self.peers.keys(), &self.ligados) { let _ = self.encerrar(&id, None); }
        self.waiting.clear();
    }
    fn admit(&mut self, offer: OfferRelay, signal: &Client) -> Result<()> {
        let id = &offer.attempt_id;
        // Browser transport is intentionally not advertised by this native UI.
        let admitted = !offer.data.wants_web() && self.seam.new_attempt(id,Peer {
            ufrag:offer.data.creds.ice_ufrag,pwd:offer.data.creds.ice_pwd,aes256:offer.data.creds.aes256,
            fingerprint:offer.data.creds.fingerprint,transport:Transport::Bud,owner:offer.is_owner,
            permissions:lowlat_host::inject::Permissions { keyboard:offer.permissions.keyboard&&self.config.keyboard,pointer:offer.permissions.mouse&&self.config.mouse,gamepad:offer.permissions.gamepad&&self.config.gamepad },
        }).is_ok();
        if !admitted { return protocol::answer(signal,id,&offer.from,None); }
        match self.seam.begin_p2p(id,0) {
            Ok(host) => {
                let creds = Credentials {aes256:(!host.aes256.is_empty()).then_some(host.aes256),fingerprint:host.fingerprint,ice_ufrag:host.ufrag,ice_pwd:host.pwd};
                self.peers.insert(id.clone(),(offer.from.clone(),display_name_parts(&offer.user.name,offer.user.id)));
                protocol::answer(signal,id,&offer.from,Some(&creds))
            }
            Err(_) => { self.seam.end_connection(id); protocol::answer(signal,id,&offer.from,None) }
        }
    }
    fn candidate(&mut self, relay: CandexRelay) {
        if let Some(waiting) = self.waiting.get_mut(&relay.attempt_id) {
            if waiting.candidates.len()<32 { waiting.candidates.push(relay.data); }
            return;
        }
        if !self.peers.contains_key(&relay.attempt_id) { return; }
        match relay.data.read() {
            Relayed::Ready => self.seam.add_candidate(&relay.attempt_id,protocol::MARKER,true,Kind::Direct),
            Relayed::Probe(addr) => self.seam.add_candidate(&relay.attempt_id,addr,false,Kind::marked(relay.data.lan,relay.data.from_stun)),
            Relayed::Unreadable => {}
        }
    }
    fn command(&mut self, command: Command, signal: Option<&Client>) -> Result<bool> {
        match command {
            Command::Stop => return Ok(true),
            Command::Kick(number) => { self.seam.kick_guest(number,5); }
            Command::Reject(id) => if let Some(w) = self.waiting.remove(&id) { if let Some(signal) = signal { protocol::answer(signal,&id,&w.offer.from,None)?; } },
            Command::Approve(id) => if let Some(w) = self.waiting.remove(&id) {
                if let Some(signal) = signal {
                    if w.at.elapsed() < ESPERA {
                        self.admit(w.offer,signal)?;
                        for data in w.candidates { self.candidate(CandexRelay {attempt_id:id.clone(),data}); }
                    } else { protocol::answer(signal,&id,&w.offer.from,None)?; }
                }
            }
        }
        Ok(false)
    }
    fn drain(&mut self, signal: Option<&Client>) -> Result<()> {
        while let Some(received) = self.seam.poll_event() {
            match received.event {
                Event::Candidate {attempt,addr,from_stun,lan} => if let (Some(signal),Some(peer)) = (signal,self.peers.get(&attempt)) { protocol::candidate(signal,&attempt,&peer.0,addr,lan,from_stun,false)?; },
                Event::Ready {attempt} => if let (Some(signal),Some(peer)) = (signal,self.peers.get(&attempt)) { protocol::candidate(signal,&attempt,&peer.0,protocol::MARKER,false,false,true)?; },
                Event::Established {attempt,..} => { self.ligados.insert(attempt); protocol::roster(&mut self.seam); protocol::tell_video(&mut self.seam,&self.config,None); if let Some(signal) = signal { self.advertise(signal)?; } }
                Event::Ended {attempt,..} => self.encerrar(&attempt,signal)?,
                Event::UserData {guest,id,text} => protocol::user_data(&mut self.seam,&self.config,guest,id,&text),
                Event::CaptureChanged {..} => protocol::tell_video(&mut self.seam,&self.config,None),
                Event::InputOwnerChanged {..} => {}
                Event::Fatal {reason} => return Err(format!("O lowlat encerrou a transmissão (código {reason}). Confira a GPU, o codificador e a tela escolhida.")),
            }
        }
        Ok(())
    }
    async fn stop(&mut self, signal: Option<&Client>) {
        for guest in self.seam.guests() { self.seam.kick_guest(guest.number,5); }
        if let Some(signal) = signal {
            for (_,w) in self.waiting.drain() { let _ = protocol::answer(signal,&w.offer.attempt_id,&w.offer.from,None); }
        }
        tokio::time::sleep(Duration::from_millis(250)).await;
        for attempt in self.peers.keys() { self.seam.end_connection(attempt); }
    }
}
fn por_combinar<'a>(peers: impl Iterator<Item = &'a String>, ligados: &HashSet<String>) -> Vec<String> { peers.filter(|id| !ligados.contains(*id)).cloned().collect() }
fn display_name_parts(name: &str, id: u64) -> String { if name.trim().is_empty() {format!("convidado {id}")} else {name.chars().filter(|c|!c.is_control()).take(64).collect()} }
fn display_name(offer: &OfferRelay) -> String { display_name_parts(&offer.user.name,offer.user.id) }

async fn run(config: Config, session: Zeroizing<String>, mut commands: mpsc::Receiver<Command>, events: &mpsc::UnboundedSender<HostEvent>) -> Result<()> {
    let _ = events.send(HostEvent::Connecting);
    let _relogio = crate::prioridade::Relogio::fino();
    // The DNS/preflight start is cancellable before any capture is created.
    let mut host = tokio::select! {
        result = Host::new(config) => result?,
        _ = commands.recv() => return Ok(()),
    };
    let params = Connect {server:WS.into(),session_id:session.to_string(),role:Role::Host,build:"150-104a".into(),sdk_version:0x0006_0000,keepalive:lowlat_kessel::client::KEEPALIVE};
    let mut backoff = lowlat_kessel::Backoff::new();
    let mut tick = tokio::time::interval(Duration::from_millis(25));
    tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
    loop {
        let opening = tokio::time::timeout(Duration::from_secs(12),Client::connect(&params));
        tokio::pin!(opening);
        let opened = loop {
            tokio::select! {
                result = &mut opening => break result,
                command = commands.recv() => if command.is_none() || host.command(command.unwrap(),None)? { host.stop(None).await; return Ok(()); },
                _ = tick.tick() => { host.drain(None)?; }
            }
        };
        if let Ok(Err(lowlat_kessel::Error::Upgrade(Some(401|403)))) = &opened { host.stop(None).await; return Err("A sessão Parsec expirou ou foi recusada. Entre novamente na sua conta.".into()); }
        if let Ok(Ok(mut signal)) = opened {
            backoff.reset(); let _ = signal.send_text("__ping__");
            // `Ok(true)`: pediram para parar. `Ok(false)` ou um erro de envio: o canal com o
            // Parsec caiu, e o laço de fora reconecta com os convidados ainda ligados.
            let fim: Result<bool> = async {
            host.advertise(&signal)?;
            let _ = events.send(HostEvent::Online);
            let mut report = Instant::now();
            loop {
                tokio::select! {
                    command = commands.recv() => {
                        if command.is_none() || host.command(command.unwrap(),Some(&signal))? { host.stop(Some(&signal)).await; return Ok(true); }
                        host.people(events);
                    }
                    message = signal.recv() => {
                        let Some(message) = message else { return Ok(false) };
                        match message.action.as_str() {
                            "offer_relay" => if let Ok(offer) = serde_json::from_value::<OfferRelay>(message.payload) {
                                if host.peers.contains_key(&offer.attempt_id) || host.waiting.contains_key(&offer.attempt_id) { continue; }
                                if offer.attempt_id.is_empty() || offer.attempt_id.len()>128 || offer.from.len()>128 { continue; }
                                if offer.is_owner { host.admit(offer,&signal)?; }
                                else if host.waiting.len()<4 { host.waiting.insert(offer.attempt_id.clone(),Waiting {offer,at:Instant::now(),candidates:Vec::new()}); }
                                else { protocol::answer(&signal,&offer.attempt_id,&offer.from,None)?; }
                                host.people(events);
                            },
                            "candex_relay" => if let Ok(relay) = serde_json::from_value(message.payload) { host.candidate(relay); },
                            "offer_cancel_relay" => if let Ok(cancel) = serde_json::from_value::<CancelRelay>(message.payload) {
                                host.waiting.remove(&cancel.attempt_id);let fim=host.encerrar(&cancel.attempt_id,Some(&signal));host.people(events);fim?;
                            },
                            "close" => return Ok(false),
                            _ => {}
                        }
                    }
                    _ = tick.tick() => {}
                }
                host.drain(Some(&signal))?;
                let expired:Vec<_> = host.waiting.iter().filter(|(_,w)| w.at.elapsed()>=ESPERA).map(|(id,_)|id.clone()).collect();
                for id in expired { host.command(Command::Reject(id),Some(&signal))?;host.people(events); }
                if report.elapsed()>=Duration::from_secs(2) { protocol::roster(&mut host.seam);host.people(events);report=Instant::now(); }
            }
            }.await;
            match fim {
                Ok(true) => return Ok(()),
                Ok(false) => {}
                Err(erro) if protocol::sinal_caiu(&erro) => {}
                Err(erro) => return Err(erro),
            }
        }
        host.abandonar();host.people(events);
        let _ = events.send(HostEvent::Retrying);
        let delay = tokio::time::sleep(backoff.next_delay());tokio::pin!(delay);
        loop { tokio::select! {
            _ = &mut delay => break,
            command = commands.recv() => if command.is_none() || host.command(command.unwrap(),None)? {host.stop(None).await;return Ok(());},
            _ = tick.tick() => {host.drain(None)?;}
        }}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_queda_do_parsec_so_abandona_quem_ainda_combinava() {
        let peers: Vec<String> = ["a","b","c"].map(String::from).into();
        assert_eq!(por_combinar(peers.iter(), &HashSet::from(["b".to_string()])), ["a","c"]);
    }
    #[test]
    fn o_pedido_espera_menos_que_o_cliente_do_tungsten() {
        assert!(ESPERA < super::super::client::ESPERA_DO_PC, "quem pede ainda está lá quando a resposta chega");
    }
}
