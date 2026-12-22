//! Cliente lowlat: sinalização autenticada, leases de vídeo, WASAPI e entrada.
//! Executado por --remote-client antes da inicialização do painel.
use super::{Result, WS, protocol, view::View};
use crate::input as entrada;
use lowlat_client::{Client, Config, Event, Outcome, Peer, Transport, config::{Decoding, FrameKind, Port}, input::{Input, PadState}};
use lowlat_kessel::{Client as Signal, Connect, Role, message::{CandexRelay, Credentials, Relayed}};
use serde::{Deserialize, Serialize};
use std::{io::{BufRead, Read}, sync::{Arc, atomic::{AtomicBool,Ordering}}, time::{Duration,Instant}};
use zeroize::{Zeroize, Zeroizing};

/// Quanto se espera pelo outro PC (a pessoa de lá tem um minuto para permitir).
pub(super) const ESPERA_DO_PC: Duration = Duration::from_secs(75);
const COMO_SAIR: &str = "B cancela";

/// `tela`: um ponto da tela em que o Tungsten está.
#[derive(Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Request { pub session:String,pub peer:String,pub hevc:bool,#[serde(default)] pub tela:(i32,i32) }
impl Drop for Request {fn drop(&mut self){self.session.zeroize();}}
/// O pedido é a primeira linha da entrada. O pipe segue aberto enquanto o Tungsten quiser a
/// sessão: fechado (o "Desconectar", ou o Tungsten ter caído), ela se despede e termina.
fn ler_pedido(entrada:impl BufRead)->Result<Request>{
    let mut bytes=Zeroizing::new(Vec::new());
    entrada.take(16385).read_until(b'\n',&mut bytes).map_err(|_|"Não foi possível receber a sessão pelo pipe.")?;
    if bytes.len()>16384{return Err("Pedido de conexão maior que o limite.".into());}
    let request:Request=serde_json::from_slice(&bytes).map_err(|_|"Pedido de conexão inválido.")?;
    if request.session.is_empty()||request.session.len()>4096||!super::valid_peer(&request.peer){return Err("Sessão ou computador inválido.".into());}
    Ok(request)
}
pub(super) fn main()->Result<()> {
    // Sem isto o Windows esticava a janela pela escala da tela: numa TV 4K a 300%, a imagem
    // chegava em 720p, e o ponteiro errava o lugar.
    unsafe{let _=windows::Win32::UI::HiDpi::SetProcessDpiAwarenessContext(windows::Win32::UI::HiDpi::DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);}
    crate::prioridade::processo_sem_economia();
    let _relogio=crate::prioridade::Relogio::fino();
    let request=ler_pedido(std::io::stdin().lock())?;
    let fim=Arc::new(AtomicBool::new(false));let avisar=fim.clone();
    std::thread::Builder::new().name("jogo-remoto-pipe".into()).spawn(move||{
        let mut resto=[0u8;64];while matches!(std::io::stdin().lock().read(&mut resto),Ok(n) if n>0){}
        avisar.store(true,Ordering::Release);
    }).map_err(|e|e.to_string())?;
    // Quem joga só pelo controle não mexe no mouse: a tela apagava no meio do jogo.
    use windows::Win32::System::Power::{SetThreadExecutionState,ES_CONTINUOUS,ES_DISPLAY_REQUIRED,ES_SYSTEM_REQUIRED};
    unsafe{SetThreadExecutionState(ES_CONTINUOUS|ES_DISPLAY_REQUIRED|ES_SYSTEM_REQUIRED);}
    tokio::runtime::Builder::new_current_thread().enable_all().build().map_err(|e|e.to_string())?.block_on(run(request,&fim))
}
/// Espera por uma etapa da conexão sem parar a janela. `None`: a pessoa desistiu.
async fn aguardar<T>(etapa:impl std::future::Future<Output=T>,view:&View,client:&mut Client,pads:&mut Pads,fim:&AtomicBool)->Option<T>{
    tokio::pin!(etapa);let mut tick=tokio::time::interval(Duration::from_millis(8));
    loop{tokio::select!{
        pronto=&mut etapa=>return Some(pronto),
        _=tick.tick()=>if !view.poll(client)||fim.load(Ordering::Acquire)||pads.desistiu(view.focused()){return None;}
    }}
}
async fn run(request:Request,fim:&AtomicBool)->Result<()> {
    let mut client=Client::new(&Decoding {kind:FrameKind::Handle,..Default::default()},Port::Any)
        .map_err(|e|format!("Nenhum decoder de vídeo compatível abriu: {e:?}"))?;
    let view=View::open(request.tela)?;let mut pads=Pads::new();
    view.text(&format!("Conectando ao Parsec…\n\n{COMO_SAIR}"));
    let Some(servers)=aguardar(protocol::servers(),&view,&mut client,&mut pads,fim).await else{return Ok(());};
    let attempt=format!("{:032x}",rand::random::<u128>());
    let config=Config {servers,video:lowlat_client::config::Video {hevc:request.hevc,..Default::default()},..Default::default()};
    let ours=client.new_attempt(&attempt,config,Transport::Bud).map_err(|e|format!("Não foi possível criar a conexão: {e:?}"))?;
    let params=Connect {server:WS.into(),session_id:request.session.clone(),role:Role::Client,build:"lowlat-client".into(),sdk_version:0,keepalive:lowlat_kessel::client::KEEPALIVE};
    let opening=tokio::time::timeout(Duration::from_secs(12),Signal::connect(&params));
    let Some(opened)=aguardar(opening,&view,&mut client,&mut pads,fim).await else{client.end_connection(&attempt);return Ok(());};
    let mut signal=match opened{
        Ok(Ok(signal))=>signal,
        Ok(Err(lowlat_kessel::Error::Upgrade(Some(401|403))))=>return Err("A sessão foi recusada pelo Parsec. Entre novamente na conta.".into()),
        _=>return Err("O Parsec não respondeu à conexão. Confira a internet e tente de novo.".into()),
    };
    let mut tick=tokio::time::interval(Duration::from_millis(4));tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
    let creds=Credentials {aes256:Some(ours.aes256.clone()),fingerprint:ours.fingerprint.clone(),ice_ufrag:ours.ufrag.clone(),ice_pwd:ours.pwd.clone()};
    signal.send("offer",&serde_json::json!({"to":request.peer,"attempt_id":attempt,"secret":"","data":{"ver_data":1,"versions":lowlat_kessel::message::Versions::default(),"mode":1,"creds":creds}}))
        .map_err(|_|"Não foi possível solicitar acesso ao PC.")?;
    view.text(&format!("Pedido enviado. Esperando alguém permitir no outro PC…\n\n{COMO_SAIR}"));
    let mut connected=false;let mut signaling=true;let mut answered=false;let started=Instant::now();
    let mut audio:Option<Audio>=None;let mut som_em=Instant::now();let mut relative=false;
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
                                    answered=true;view.text(&format!("Permitido. Procurando o caminho até o outro PC…\n\n{COMO_SAIR}"));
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
            if !view.poll(&mut client)||fim.load(Ordering::Acquire){return Ok(());}
            if !connected&&pads.desistiu(view.focused()){return Ok(());}
            view.relative(relative&&connected);
            while let Some(received)=client.poll_event(){
                match received.event {
                    // Com a sessão já ligada, o canal do Parsec cair não a encerra: só não há mais o que combinar.
                    Event::Candidate{addr,from_stun,lan}=>if signaling{if let Err(e)=protocol::candidate(&signal,&attempt,&request.peer,addr,lan,from_stun,false){if !connected{return Err(e);}signaling=false;}},
                    Event::Ready=>if signaling{if let Err(e)=protocol::candidate(&signal,&attempt,&request.peer,protocol::MARKER,false,false,true){if !connected{return Err(e);}signaling=false;}},
                    Event::Established{..}=>{
                        connected=true;pads.recomecar();view.text("Conectado. Esperando a imagem…\n\nPara sair: segure View + Menu por 1 segundo, ou Alt + F4");
                        client.send_user_data(9,b"");client.send_user_data(10,b"");
                        audio=som(&client);som_em=Instant::now();
                    }
                    Event::Ended{outcome}=>return Err(motivo(&outcome,connected,answered)),
                    // Só a primeira transmissão é a imagem que se vê: as outras (uma segunda tela)
                    // acabarem não encerra a sessão.
                    Event::StreamEnded{stream:0,status}=>return Err(motivo_do_codigo(status)),
                    Event::Cursor{png,hot_x,hot_y,hidden,suppressed,..}=>view.cursor(&png,(hot_x,hot_y),hidden||suppressed),
                    Event::Rumble{pad,low,high}=>pads.rumble(pad,low,high),
                    Event::Relative{relative:on,x,y}=>{
                        // O jogo soltou o mouse: o ponteiro volta a aparecer onde ele está lá.
                        if relative&&!on{view.relative(false);view.warp(x,y);}
                        relative=on;
                    }
                    _=>{}
                }
            }
            if !connected&&started.elapsed()>ESPERA_DO_PC{return Err(if answered{motivo(&Outcome::ConnectivityFailed,false,true)}else{"Ninguém permitiu o pedido no outro PC.".into()});}
            if connected{
                if !pads.poll(&mut client,view.focused()){return Ok(());}
                // Fone desligado, saída trocada: o som volta na saída que estiver valendo.
                if audio.as_ref().is_none_or(Audio::parou)&&som_em.elapsed()>Duration::from_secs(2){drop(audio.take());audio=som(&client);som_em=Instant::now();}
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

fn som(client:&Client)->Option<Audio>{
    match Audio::start(client.sound()?){Ok(out)=>Some(out),Err(e)=>{eprintln!("remote-audio: {e}");None}}
}
/// Por que a sessão acabou, para a pessoa. Vai para o client.log e de lá para a tela do Tungsten.
fn motivo(outcome:&Outcome,connected:bool,answered:bool)->String{
    match outcome{
        Outcome::Disconnected(status)=>motivo_do_codigo(*status),
        Outcome::ConnectivityFailed=>"O outro PC permitiu, mas os dois não se acharam pela rede. Confira o firewall e a conexão UDP dos dois lados.".into(),
        Outcome::PeerGone|Outcome::Undeliverable if connected=>"A conexão com o outro PC caiu.".into(),
        Outcome::PeerGone|Outcome::Undeliverable if answered=>"O outro PC parou de responder antes de conectar.".into(),
        Outcome::PeerGone|Outcome::Undeliverable=>"O outro PC não respondeu.".into(),
        Outcome::TransportFailed=>"A rede deste PC falhou durante a sessão.".into(),
        Outcome::DecoderFailed=>"A placa de vídeo deste PC não conseguiu abrir a imagem. Tente com o vídeo em H.264.".into(),
        outro=>format!("A sessão remota terminou ({outro:?})."),
    }
}
/// Os códigos com que o outro PC se despede (docs do lowlat, `control::status`).
fn motivo_do_codigo(status:i32)->String{
    match status{
        0|5=>"O outro PC encerrou a sessão.".into(),
        11=>"O outro PC já está com todos os lugares ocupados.".into(),
        -14003=>"O outro PC não tem uma tela ligada para transmitir.".into(),
        -15000|-15002|-15110=>format!("O outro PC não conseguiu gravar a tela em vídeo (código {status}). Tente com o vídeo em H.264."),
        status=>format!("O outro PC encerrou a sessão (código {status})."),
    }
}

const XINPUT_B:u16=0x2000;
/// View e Menu juntos: a saída pelo controle.
const SAIDA:u16=0x0030;
/// Quanto se espera para procurar controle numa entrada vazia do XInput: perguntar a cada
/// quadro por um que não existe custa caro (o Windows varre os aparelhos toda vez).
const PROCURAR:Duration=Duration::from_secs(2);
struct Pads {
    previous:[Option<PadState>;4],vazio:[Option<Instant>;4],chord:Option<Instant>,focused:bool,
    /// Se o B estava apertado na última leitura; `None` antes da primeira.
    b:Option<bool>,
    fila:Arc<entrada::EventQueue>,leitura:Option<entrada::InputShutdown>,
}
impl Drop for Pads{fn drop(&mut self){if let Some(l)=self.leitura.take(){l.signal();}}}
impl Pads {
    /* O CONTROLE DO PS5 NÃO É XINPUT. O jogo remoto só perguntava ao XInput, e com um
     * DualSense não havia controle nenhum do outro lado. Sem um controle de Xbox, vale a
     * leitura do próprio Tungsten (GameInput e HID), que já entende os dois. */
    fn new()->Self{
        let fila=entrada::EventQueue::new();
        let leitura=Some(entrada::spawn(fila.clone(),entrada::Stats::new()));
        Self{previous:[None;4],vazio:[None;4],chord:None,focused:false,b:None,fila,leitura}
    }
    fn recomecar(&mut self){self.previous=[None;4];self.chord=None;self.focused=false;}
    fn ler(&mut self)->[Option<PadState>;4]{
        use windows::Win32::UI::Input::XboxController::{XInputGetState,XINPUT_STATE};
        while self.fila.pop().is_some(){}
        let mut pads=[None;4];
        for pad in 0..4{
            if self.vazio[pad].is_some_and(|v|v.elapsed()<PROCURAR){continue;}
            let mut state=XINPUT_STATE::default();
            if unsafe{XInputGetState(pad as u32,&mut state)}==0{
                let g=state.Gamepad;self.vazio[pad]=None;
                pads[pad]=Some(PadState{buttons:g.wButtons.0,lx:g.sThumbLX,ly:g.sThumbLY,rx:g.sThumbRX,ry:g.sThumbRY,lt:g.bLeftTrigger,rt:g.bRightTrigger});
            }else{self.vazio[pad]=Some(Instant::now());}
        }
        if pads.iter().all(Option::is_none){pads[0]=de_bruto(&entrada::bruto());}
        pads
    }
    /// Antes de conectar: o B (apertado agora, e não o que já vinha apertado) ou a saída de
    /// sempre cancelam. Sem isto, só o teclado fechava a janela da espera.
    fn desistiu(&mut self,focused:bool)->bool{
        if !focused{self.b=None;self.chord=None;return false;}
        let pads=self.ler();let tem=|bits:u16|pads.iter().flatten().any(|p|p.buttons&bits==bits);
        let b=tem(XINPUT_B);let novo=b&&self.b==Some(false);self.b=Some(b);
        novo||self.segurou(tem(SAIDA))
    }
    fn segurou(&mut self,agora:bool)->bool{
        if !agora{self.chord=None;return false;}
        self.chord.get_or_insert_with(Instant::now).elapsed()>=Duration::from_secs(1)
    }
    fn poll(&mut self,client:&mut Client,focused:bool)->bool{
        if !focused{
            if self.focused{let _=client.send_input(Input::ReleaseAll);self.stop();self.previous=[None;4];}
            self.focused=false;self.chord=None;return true;
        }
        self.focused=true;let pads=self.ler();
        for (pad,next) in pads.into_iter().enumerate(){
            if next!=self.previous[pad]{
                let input=match next{Some(state)=>Input::PadState{pad:pad as u32,state},None=>Input::PadUnplug{pad:pad as u32}};
                if client.send_input(input).is_ok(){self.previous[pad]=next;}
            }
        }
        !self.segurou(pads.iter().flatten().any(|p|p.buttons&SAIDA==SAIDA))
    }
    fn rumble(&self,pad:u32,low:u8,high:u8){
        if pad>=4||!self.focused{return;}
        use windows::Win32::UI::Input::XboxController::{XInputSetState,XINPUT_VIBRATION};
        let vibration=XINPUT_VIBRATION{wLeftMotorSpeed:low as u16*257,wRightMotorSpeed:high as u16*257};
        unsafe{XInputSetState(pad,&vibration);}
    }
    fn stop(&self){for pad in 0..4{self.rumble(pad,0,0);}}
}
/// A leitura do próprio Tungsten como um controle de Xbox.
fn de_bruto(b:&entrada::Bruto)->Option<PadState>{
    if !b.ligado{return None;}
    let (buttons,[lx,ly,rx,ry],[lt,rt])=entrada::para_xinput(b);
    Some(PadState{buttons,lx,ly,rx,ry,lt,rt})
}
struct Audio { stop:Arc<AtomicBool>,parou:Arc<AtomicBool>,thread:Option<std::thread::JoinHandle<()>> }
/// O erro acabou com a saída de som? (Um tranco ou a troca de saída que o Windows já fez, não.)
fn perdeu_a_saida(e:&cpal::Error)->bool{
    matches!(e.kind(),cpal::ErrorKind::DeviceNotAvailable|cpal::ErrorKind::HostUnavailable|cpal::ErrorKind::StreamInvalidated|cpal::ErrorKind::BackendError)
}
/// Marca que o som parou, por qualquer saída da thread dele (ou pelo aviso do Windows).
struct Parou(Arc<AtomicBool>);
impl Drop for Parou{fn drop(&mut self){self.0.store(true,Ordering::Release);}}
impl Audio {
    fn parou(&self)->bool{self.parou.load(Ordering::Acquire)}
    fn start(listening:lowlat_client::seam::Listening)->Result<Self>{
        use cpal::traits::{DeviceTrait,HostTrait,StreamTrait};
        let device=cpal::default_host().default_output_device().ok_or("Nenhuma saída de som disponível.")?;
        let supported=device.default_output_config().map_err(|e|e.to_string())?;
        let format=supported.sample_format();let config:cpal::StreamConfig=supported.into();
        let stop=Arc::new(AtomicBool::new(false));let done=stop.clone();
        let parou=Arc::new(AtomicBool::new(false));let marca=Parou(parou.clone());
        let thread=std::thread::Builder::new().name("lowlat-som".into()).spawn(move||{
            let marca=marca;let caiu=marca.0.clone();
            use ringbuf::traits::{Split,Producer,Consumer,Observer};
            use cpal::Sample;
            let channels=config.channels as usize;let rate=config.sample_rate as usize;
            let (mut producer,mut consumer)=ringbuf::HeapRb::<f32>::new(rate*channels/10).split();
            macro_rules! output{($sample:ty)=>{device.build_output_stream(config.clone(),move|out:&mut[$sample],_|{
                for sample in out{*sample=<$sample>::from_sample(consumer.try_pop().unwrap_or(0.0));}
            },move|error|{eprintln!("remote-audio: {error}");if perdeu_a_saida(&error){caiu.store(true,Ordering::Release);}},None)}}
            let stream=match format{
                cpal::SampleFormat::F32=>output!(f32),cpal::SampleFormat::I16=>output!(i16),cpal::SampleFormat::U16=>output!(u16),
                cpal::SampleFormat::I32=>output!(i32),cpal::SampleFormat::F64=>output!(f64),_=>{eprintln!("remote-audio: formato de saída não suportado");return;}
            };
            let Ok(stream)=stream else{eprintln!("remote-audio: a saída não abriu");return;};
            if stream.play().is_err(){return;}
            let mut pcm=vec![0i16;lowlat_client::sound::FRAMES_MAX*2];let mut phase=0.0;
            while !done.load(Ordering::Acquire)&&!marca.0.load(Ordering::Acquire){
                match listening.acquire(Duration::from_millis(20),&mut pcm){
                    Ok(Some(packet))=>{
                        let frames=packet.frames;
                        if frames==0{continue;}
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
        Ok(Self{stop,parou,thread:Some(thread)})
    }
}
impl Drop for Audio{fn drop(&mut self){self.stop.store(true,Ordering::Release);if let Some(thread)=self.thread.take(){let _=thread.join();}}}

#[cfg(test)]
mod tests{
    use super::*;
    #[test]
    fn o_controle_do_ps5_chega_como_um_de_xbox(){
        use entrada::bit;
        assert_eq!(de_bruto(&entrada::Bruto::default()),None,"sem controle ligado, nenhum vai");
        let b=entrada::Bruto{botoes:bit::A|bit::MENU|bit::VIEW|bit::ESQUERDA|bit::R3,lx:1.,ly:-1.,rx:-0.5,ry:1.,lt:1.,rt:0.,ligado:true};
        let p=de_bruto(&b).unwrap();
        assert_eq!(p.buttons,0x1000|0x10|0x20|0x4|0x80);
        assert_eq!((p.lx,p.ly,p.ry),(32767,32767,-32767),"no XInput, para cima é positivo");
        assert_eq!((p.lt,p.rt),(255,0));assert_eq!(p.buttons&SAIDA,SAIDA);
    }
    #[test]
    fn o_fim_da_sessao_e_dito_em_portugues(){
        assert_eq!(motivo_do_codigo(5),"O outro PC encerrou a sessão.");
        assert!(motivo_do_codigo(11).contains("ocupados"));
        assert!(motivo(&Outcome::Disconnected(-14003),true,true).contains("tela ligada"));
        assert!(motivo(&Outcome::PeerGone,true,true).contains("caiu"));
        assert!(motivo(&Outcome::ConnectivityFailed,false,true).contains("firewall"));
    }
    #[test]
    fn o_pedido_e_uma_linha_e_o_resto_do_pipe_nao_entra(){
        let r=ler_pedido(&b"{\"session\":\"s\",\"peer\":\"pc\",\"hevc\":true,\"tela\":[2560,10]}\nresto"[..]).unwrap();
        assert_eq!((r.peer.as_str(),r.hevc,r.tela),("pc",true,(2560,10)));
        assert!(ler_pedido(&b""[..]).is_err());
        assert!(ler_pedido(&vec![b'x';20000][..]).is_err());
        assert!(ler_pedido(&b"{\"session\":\"s\",\"peer\":\"a b\",\"hevc\":true}\n"[..]).is_err());
    }
    #[test]
    fn request_is_bounded_by_schema_and_has_no_command_line_fields(){
        assert!(serde_json::from_str::<Request>(r#"{"session":"s","peer":"pc","hevc":false,"exe":"bad"}"#).is_err());
    }
}
