//! Cliente lowlat: sinalização autenticada, leases de vídeo, WASAPI e entrada.
//! Executado por --remote-client antes da inicialização do painel.
use super::{Result, WS, protocol, view::View};
use lowlat_client::{Client, Config, Event, Peer, Transport, config::{Decoding, FrameKind, Port}, input::{Input, PadState}};
use lowlat_kessel::{Client as Signal, Connect, Role, message::{CandexRelay, Credentials, Relayed}};
use serde::{Deserialize, Serialize};
use std::{io::Read, sync::{Arc, atomic::{AtomicBool,Ordering}}, time::{Duration,Instant}};
use zeroize::{Zeroize, Zeroizing};

#[derive(Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Request { pub session:String,pub peer:String,pub hevc:bool }
impl Drop for Request {fn drop(&mut self){self.session.zeroize();}}
pub(super) fn main()->Result<()> {
    let mut bytes=Zeroizing::new(Vec::new());
    std::io::stdin().take(16385).read_to_end(&mut bytes).map_err(|_|"Não foi possível receber a sessão pelo pipe.")?;
    if bytes.len()>16384{return Err("Pedido de conexão maior que o limite.".into());}
    let request:Request=serde_json::from_slice(&bytes).map_err(|_|"Pedido de conexão inválido.")?;
    if request.session.is_empty()||request.session.len()>4096||!super::valid_peer(&request.peer){return Err("Sessão ou computador inválido.".into());}
    tokio::runtime::Builder::new_current_thread().enable_all().build().map_err(|e|e.to_string())?.block_on(run(request))
}
async fn run(request:Request)->Result<()> {
    let mut client=Client::new(&Decoding {kind:FrameKind::Handle,..Default::default()},Port::Any)
        .map_err(|e|format!("Nenhum decoder de vídeo compatível abriu: {e:?}"))?;
    let view=View::open()?;
    let attempt=format!("{:032x}",rand::random::<u128>());
    let config=Config {servers:protocol::servers().await,video:lowlat_client::config::Video {hevc:request.hevc,..Default::default()},..Default::default()};
    let ours=client.new_attempt(&attempt,config,Transport::Bud).map_err(|e|format!("Não foi possível criar a conexão: {e:?}"))?;
    let params=Connect {server:WS.into(),session_id:request.session.clone(),role:Role::Client,build:"lowlat-client".into(),sdk_version:0,keepalive:lowlat_kessel::client::KEEPALIVE};
    let mut tick=tokio::time::interval(Duration::from_millis(4));tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
    let opening=tokio::time::timeout(Duration::from_secs(12),Signal::connect(&params));tokio::pin!(opening);
    let mut signal=loop{tokio::select!{
        result=&mut opening=>break result.map_err(|_|"O Parsec não respondeu à conexão.")?.map_err(|_|"A sessão foi recusada pelo Parsec. Entre novamente na conta.")?,
        _=tick.tick()=>if !view.poll(&mut client){client.end_connection(&attempt);return Ok(());}
    }};
    let creds=Credentials {aes256:Some(ours.aes256.clone()),fingerprint:ours.fingerprint.clone(),ice_ufrag:ours.ufrag.clone(),ice_pwd:ours.pwd.clone()};
    signal.send("offer",&serde_json::json!({"to":request.peer,"attempt_id":attempt,"secret":"","data":{"ver_data":1,"versions":lowlat_kessel::message::Versions::default(),"mode":1,"creds":creds}}))
        .map_err(|_|"Não foi possível solicitar acesso ao PC.")?;
    let mut connected=false;let mut signaling=true;let mut answered=false;let started=Instant::now();
    let mut audio=None;let mut pads=Pads::default();let mut relative=false;
    let result:Result<()>=async {
        loop {
            tokio::select! {
                message=signal.recv(),if signaling=>{
                    match message {
                        Some(message)=>{
                            // Never act on a reply for an earlier/different attempt.
                            if message.payload.get("attempt_id").and_then(serde_json::Value::as_str).is_some_and(|id|id!=attempt){continue;}
                            match message.action.as_str(){
                                "answer_relay"=>{
                                    if answered{continue;}
                                    if message.payload.get("approved").and_then(serde_json::Value::as_bool)!=Some(true){return Err("O outro PC recusou a conexão.".into());}
                                    let c:Credentials=serde_json::from_value(message.payload.pointer("/data/creds").cloned().ok_or("O host não enviou as credenciais.")?).map_err(|_|"Credenciais de conexão inválidas.")?;
                                    client.begin_p2p(&attempt,&Peer{ufrag:c.ice_ufrag,pwd:c.ice_pwd,fingerprint:c.fingerprint,aes256:c.aes256}).map_err(|e|format!("O caminho de mídia não pôde ser iniciado: {e:?}"))?;
                                    answered=true;
                                }
                                "candex_relay"=>if let Ok(relay)=serde_json::from_value::<CandexRelay>(message.payload){
                                    match relay.data.read(){
                                        Relayed::Ready=>client.add_candidate(&attempt,protocol::MARKER,true,lowlat_host::admission::Kind::Direct),
                                        Relayed::Probe(addr)=>client.add_candidate(&attempt,addr,false,lowlat_host::admission::Kind::marked(relay.data.lan,relay.data.from_stun)),
                                        Relayed::Unreadable=>{}
                                    }
                                },
                                "close"=>{signaling=false;if !connected{return Err("O serviço encerrou a tentativa de conexão.".into());}}
                                _=>{}
                            }
                        }
                        None=>{signaling=false;if !connected{return Err("A sinalização foi interrompida antes de conectar.".into());}}
                    }
                }
                _=tick.tick()=>{}
            }
            if !view.poll(&mut client){return Ok(());}
            view.relative(relative&&connected);
            while let Some(received)=client.poll_event(){
                match received.event {
                    // Com a sessão já ligada, o canal do Parsec cair não a encerra: só não há mais o que combinar.
                    Event::Candidate{addr,from_stun,lan}=>if signaling{if let Err(e)=protocol::candidate(&signal,&attempt,&request.peer,addr,lan,from_stun,false){if !connected{return Err(e);}signaling=false;}},
                    Event::Ready=>if signaling{if let Err(e)=protocol::candidate(&signal,&attempt,&request.peer,protocol::MARKER,false,false,true){if !connected{return Err(e);}signaling=false;}},
                    Event::Established{..}=>{
                        connected=true;pads=Pads::default();
                        client.send_user_data(9,b"");client.send_user_data(10,b"");
                        if let Some(listening)=client.sound(){match Audio::start(listening){Ok(out)=>audio=Some(out),Err(e)=>eprintln!("remote-audio: {e}")}}
                    }
                    // Depois de conectada, a sessão que o outro PC encerra é um fim normal, e não uma falha.
                    Event::Ended{outcome} if connected=>{eprintln!("remote-client: sessão encerrada pelo outro PC: {outcome:?}");return Ok(());}
                    Event::Ended{outcome}=>return Err(format!("A sessão remota foi encerrada: {outcome:?}.")),
                    Event::StreamEnded{status,..}=>return Err(format!("O host encerrou o vídeo (código {status}).")),
                    Event::Rumble{pad,low,high}=>pads.rumble(pad,low,high),
                    Event::Relative{relative:on,..}=>relative=on,
                    _=>{}
                }
            }
            if !connected&&started.elapsed()>Duration::from_secs(45){return Err("O PC não respondeu. Confira a aprovação, o firewall e a conexão UDP dos dois lados.".into());}
            if connected{
                if !pads.poll(&mut client,view.focused()){return Ok(());}
                if let Some(frame)=client.acquire_frame(Duration::ZERO).map_err(|e|format!("Não foi possível obter o quadro: {e:?}"))?{
                    let rendered=view.draw(&frame);client.release_frame(frame.index);rendered?;
                }
            }
        }
    }.await;
    let _=client.send_input(Input::ReleaseAll);
    let _=signal.send("offer_cancel",&serde_json::json!({"to":request.peer,"attempt_id":attempt}));
    drop(audio);pads.stop();client.end_connection(&attempt);
    result
}

#[derive(Default)]
struct Pads { previous:[Option<PadState>;4],chord:Option<Instant>,focused:bool }
impl Pads {
    fn poll(&mut self,client:&mut Client,focused:bool)->bool{
        use windows::Win32::UI::Input::XboxController::{XInputGetState,XINPUT_STATE};
        if !focused{
            if self.focused{let _=client.send_input(Input::ReleaseAll);self.stop();self.previous=[None;4];}
            self.focused=false;self.chord=None;return true;
        }
        self.focused=true;let mut chord=false;
        for pad in 0..4{
            let mut state=XINPUT_STATE::default();
            let next=if unsafe{XInputGetState(pad,&mut state)}==0{
                let g=state.Gamepad;Some(PadState{buttons:g.wButtons.0,lx:g.sThumbLX,ly:g.sThumbLY,rx:g.sThumbRX,ry:g.sThumbRY,lt:g.bLeftTrigger,rt:g.bRightTrigger})
            }else{None};
            chord|=next.is_some_and(|s|s.buttons&0x0030==0x0030);
            if next!=self.previous[pad as usize]{
                let input=match next{Some(state)=>Input::PadState{pad,state},None=>Input::PadUnplug{pad}};
                if client.send_input(input).is_ok(){self.previous[pad as usize]=next;}
            }
        }
        if chord{if self.chord.get_or_insert_with(Instant::now).elapsed()>=Duration::from_secs(1){return false;}}else{self.chord=None;}
        true
    }
    fn rumble(&self,pad:u32,low:u8,high:u8){
        if pad>=4||!self.focused{return;}
        use windows::Win32::UI::Input::XboxController::{XInputSetState,XINPUT_VIBRATION};
        let vibration=XINPUT_VIBRATION{wLeftMotorSpeed:low as u16*257,wRightMotorSpeed:high as u16*257};
        unsafe{XInputSetState(pad,&vibration);}
    }
    fn stop(&self){for pad in 0..4{self.rumble(pad,0,0);}}
}
struct Audio { stop:Arc<AtomicBool>,thread:Option<std::thread::JoinHandle<()>> }
impl Audio {
    fn start(listening:lowlat_client::seam::Listening)->Result<Self>{
        use cpal::traits::{DeviceTrait,HostTrait,StreamTrait};
        let device=cpal::default_host().default_output_device().ok_or("Nenhuma saída de som disponível.")?;
        let supported=device.default_output_config().map_err(|e|e.to_string())?;
        let format=supported.sample_format();let config:cpal::StreamConfig=supported.into();
        let stop=Arc::new(AtomicBool::new(false));let done=stop.clone();
        let thread=std::thread::Builder::new().name("lowlat-som".into()).spawn(move||{
            use ringbuf::traits::{Split,Producer,Consumer,Observer};
            use cpal::Sample;
            let channels=config.channels as usize;let rate=config.sample_rate as usize;
            let (mut producer,mut consumer)=ringbuf::HeapRb::<f32>::new(rate*channels/10).split();
            macro_rules! output{($sample:ty)=>{device.build_output_stream(config.clone(),move|out:&mut[$sample],_|{
                for sample in out{*sample=<$sample>::from_sample(consumer.try_pop().unwrap_or(0.0));}
            },|error|eprintln!("remote-audio: {error}"),None)}}
            let stream=match format{
                cpal::SampleFormat::F32=>output!(f32),cpal::SampleFormat::I16=>output!(i16),cpal::SampleFormat::U16=>output!(u16),
                cpal::SampleFormat::I32=>output!(i32),cpal::SampleFormat::F64=>output!(f64),_=>{eprintln!("remote-audio: formato de saída não suportado");return;}
            };
            let Ok(stream)=stream else{eprintln!("remote-audio: a saída não abriu");return;};
            if stream.play().is_err(){return;}
            let mut pcm=vec![0i16;lowlat_client::sound::FRAMES_MAX*2];let mut phase=0.0;
            while !done.load(Ordering::Acquire){
                match listening.acquire(Duration::from_millis(20),&mut pcm){
                    Ok(Some(packet))=>{
                        let frames=packet.frames;
                        while phase<(frames as f64){
                            let at=phase as usize;let next=(at+1).min(frames-1);let frac=(phase-at as f64) as f32;
                            let left=(pcm[at*2] as f32+(pcm[next*2] as f32-pcm[at*2] as f32)*frac)/32768.0;
                            let right=(pcm[at*2+1] as f32+(pcm[next*2+1] as f32-pcm[at*2+1] as f32)*frac)/32768.0;
                            // Bounded to 100 ms; an overloaded output drops a
                            // new sample instead of growing a delayed queue.
                            if producer.vacant_len()>=channels{for channel in 0..channels{let value=if channels==1{(left+right)*0.5}else if channel==0{left}else if channel==1{right}else{0.0};let _=producer.try_push(value);}}
                            phase+=48000.0/rate as f64;
                        }
                        phase-=frames as f64;
                    }
                    Ok(None)=>{}
                    Err(_)=>break,
                }
            }
        }).map_err(|e|e.to_string())?;
        Ok(Self{stop,thread:Some(thread)})
    }
}
impl Drop for Audio{fn drop(&mut self){self.stop.store(true,Ordering::Release);if let Some(thread)=self.thread.take(){let _=thread.join();}}}

#[cfg(test)]
mod tests{
    use super::*;
    #[test]
    fn request_is_bounded_by_schema_and_has_no_command_line_fields(){
        assert!(serde_json::from_str::<Request>(r#"{"session":"s","peer":"pc","hevc":false,"exe":"bad"}"#).is_err());
    }
}
