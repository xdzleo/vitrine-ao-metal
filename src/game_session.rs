//! A single serialized owner for the game session. No process enumeration in a frame.
use std::{path::{Path, PathBuf}, sync::mpsc, time::{Duration, Instant}};
use windows::{core::PWSTR, Win32::{Foundation::*, System::{Diagnostics::ToolHelp::*, Threading::*}, UI::WindowsAndMessaging::*}};

#[derive(Clone, Debug, Default)]
pub struct Game {
    pub target: String,
    pub name: String,
    pub steam_id: u32,
    pub xbox_id: Option<u64>,
    pub xbox_account: String,
    /// O jeito de abrir que a pessoa escolheu, no jogo da Steam que tem mais de um.
    pub inicio: Option<u32>,
}
pub enum Command { Launch(Game), Resume, ProcessExited, Shutdown, Close, Capture(crate::game_capture::Kind), Metrics,
    /// Quick resume: leva o jogo aberto para o SSD; fecha um dos guardados.
    Guardar, Descartar(String),
    /// Há uma janela desta abertura na tela esperando a pessoa (um launcher que
    /// a sessão não enxerga, por morar fora da pasta do jogo): o prazo recomeça.
    Hold }
#[derive(Debug)]
pub enum Event { /// Um jogo rodando que a Tungsten não abriu (ou perdeu de vista) virou a sessão.
    Adopted(Game), ResumeTarget(crate::bridge_model::Target,u64), Launcher(crate::bridge_model::Target), TimedOut(String), Preparing(String,u8), Notice(String), Capture(crate::bridge_model::Target,crate::game_capture::Kind), Metrics(Metrics), Started(Game), Recovered(Game),
    /// Este jogo da Steam tem mais de um jeito de abrir: a tela pergunta e manda o `Launch` de novo.
    Escolher(Game,Vec<crate::inicio_steam::Opcao>),
    /// O jogo está indo para o SSD; já foi, e a sessão ficou vazia; a lista dos guardados mudou.
    Guardando(String), Guardado(Game), Guardados,
    History(std::collections::BTreeMap<String,crate::session_store::Played>), Ended, Error(String) }
static FOCUS_EPOCH:std::sync::atomic::AtomicU64=std::sync::atomic::AtomicU64::new(1);
/// O que a tela diz quando o jogo morre logo ao abrir.
fn fechou_ao_abrir(nome: &str, code: u32) -> String {
    let nome = if nome.is_empty() { "O jogo" } else { nome };
    format!("{nome} fechou ao abrir (código 0x{code:08X}). Os arquivos podem estar incompletos, \
        ou o jogo não roda nesta versão do Windows.")
}

#[cfg(test)]
#[test]
fn a_mensagem_de_queda_diz_o_jogo_e_o_codigo() {
    let m = fechou_ao_abrir("DRAGON BALL FighterZ", 0x05B2_1F34);
    assert!(m.starts_with("DRAGON BALL FighterZ fechou ao abrir (código 0x05B21F34)"), "{m}");
    assert!(fechou_ao_abrir("", 1).starts_with("O jogo fechou"));
}

fn next_focus()->u64 {FOCUS_EPOCH.fetch_add(1,std::sync::atomic::Ordering::AcqRel)+1}
pub fn current_focus(ticket:u64)->bool {FOCUS_EPOCH.load(std::sync::atomic::Ordering::Acquire)==ticket}
pub struct Service { tx: mpsc::Sender<(u64,Command)>, rx: mpsc::Receiver<Event> }
impl Service {
    pub fn start() -> Self {
        let (tx, commands) = mpsc::channel();
        let (events, rx) = crate::wake::channel();
        let exit_tx=tx.clone();
        let _=std::thread::Builder::new().name("vitrine-sessao".into()).spawn(move || {
            use crate::session_store::{Store,now};
            let mut store=match Store::open(crate::session_store::directory()) {
                // Aviso, não erro: `Event::Error` é "a abertura do jogo falhou" e leva a pessoa
                // para a Home. Sem o histórico (preso por outra instância, por exemplo) os jogos
                // abrem do mesmo jeito; tirar a pessoa da ficha ou da biblioteca por isso era o defeito.
                Ok(store)=>Some(store),Err(e)=>{let _=events.send(Event::Notice(format!("Histórico indisponível: {e}")));None}
            };
            crate::retomar::carregar();
            let mut pecas=crate::retomar::Pecas::default();
            let mut podei=Instant::now();
            let mut active=store.as_ref().and_then(|s|s.active()).and_then(Session::restore);
            if let Some(store)=store.as_mut(){
                if let Some(s)=&active {
                    if let Err(e)=store.checkpoint(s.identities(),now()){let _=events.send(Event::Notice(e.to_string()));}
                    let _=events.send(Event::Recovered(s.game.clone()));
                } else if store.active().is_some(){let _=store.end();}
                let _=events.send(Event::History(store.history()));
            }
            let mut last_launcher:Option<crate::bridge_model::Target>=None;
            let mut waiting_second=None;
            let mut checkpoint=Instant::now();
            let mut meter=Meter::default();
            let mut guarda=crate::tela_cheia::Guarda::default();
            let mut marcados=std::collections::HashSet::<PathBuf>::new();
            let mut sem_foco = crate::jogo_sem_foco::Sessao::default();
            // A última olhada inteira nos processos e nas janelas, e a janela que ela achou.
            let mut olhada:Option<(Instant,crate::bridge_model::Target)>=None;
            let raizes = raizes_de_jogos();
            loop {
                let command = if active.is_some() {
                    let delay=active.as_ref().filter(|s|!s.started).map_or(Duration::from_millis(500),|s|s.deadline().saturating_sub(s.waiting.elapsed()).min(Duration::from_millis(500)))
                        // O componente entrando no jogo que abriu agora: chega antes da tela cheia dele.
                        
                        .min(Duration::from_millis(match active.as_ref().filter(|s|s.opened.elapsed().as_secs()<60) {
                            Some(s) if sem_foco.com_pressa()||!s.started&&pecas.com_pressa() => 120,
                            // Já entrou num, mas ele pode ser só quem chama o jogo de verdade.
                            Some(s) if !s.started && sem_foco.necessaria() => 200,
                            _ => 500,
                        }));
                    match commands.recv_timeout(delay) {
                        Ok(c) => Some(c), Err(mpsc::RecvTimeoutError::Timeout) => None,
                        Err(_) => break,
                    }
                } else {
                    match commands.recv_timeout(Duration::from_secs(2)) {
                        Ok(c) => Some(c),
                        Err(mpsc::RecvTimeoutError::Timeout) => {
                            if let Some(s) = adotar(&raizes) {
                                if let Some(store) = store.as_mut() {
                                    if let Err(e) = store.begin(s.saved(now())) { let _ = events.send(Event::Notice(e.to_string())); }
                                    let _ = events.send(Event::History(store.history()));
                                }
                                checkpoint = Instant::now();
                                let _ = events.send(Event::Adopted(s.game.clone()));
                                active = Some(s);
                            }
                            None
                        }
                        Err(_) => break,
                    }
                };
                let so_o_relogio=matches!(command,None|Some((_,Command::Metrics)));
                match command {
                    Some((_,Command::Shutdown))=>break,
                    Some((_,Command::ProcessExited))=>{
                        // O jogo morreu (fechou ou caiu): a tela volta para a
                        // dashboard ANTES da varredura de processos, que custa
                        // milissegundos com a tela sem dono.
                        if active.as_ref().is_some_and(|s|s.started&&s.game_processes_ended()) {
                            let _=events.send(Event::Ended);
                            if let Some(s)=active.take(){finish(&mut store,&s,&events);}
                        }
                    },
                    Some((_,Command::Metrics))=>{let _=events.send(Event::Metrics(meter.sample(active.as_ref())));},
                    Some((_,Command::Hold))=>{if let Some(s)=active.as_mut(){if !s.started{s.waiting=Instant::now();}}},
                    Some((_,Command::Capture(kind)))=>{
                        let target=active.as_ref().and_then(Session::window);
                        if let Some(target)=target{let _=events.send(Event::Capture(target,kind));}
                        else{let _=events.send(Event::Error("Nenhuma janela do jogo está disponível para captura.".into()));}
                    },
                    Some((_,Command::Guardar))=>{
                        if let Some(s)=active.as_mut(){
                            match s.guardavel(&pecas){
                                Some(quem)=>if guardar(s,quem,&mut store,&events)!=Ficou::Aberto{active=None;},
                                None=>{let _=events.send(Event::Error(format!("{} não pode ser guardado. {}",s.game.name,crate::retomar::sem_peca())));}
                            }
                        }
                    }
                    Some((_,Command::Descartar(alvo)))=>{crate::retomar::descartar(&alvo);let _=events.send(Event::Guardados);}
                    Some((_,Command::Close))=>{
                        crate::inicio_steam::desistir();
                        if let Some(s)=active.as_mut(){
                            match s.close(){Ok(())=>{finish(&mut store,s,&events);active=None;let _=events.send(Event::Ended);},Err(e)=>{let _=events.send(Event::Error(e));}}
                        }
                    }
                    Some((ticket,Command::Resume)) => { if current_focus(ticket) {if let Some(s) = &active { s.resume(ticket,&events); }} }
                    Some((_,Command::Launch(mut game))) => {
                        crate::inicio_steam::desistir();
                        if store.is_none(){let _=events.send(Event::Error("Não foi possível adquirir o histórico de sessões. Outro Matrix pode estar aberto; consulte o diagnóstico.".into()));continue;}
                        // Crack de hypervisor sem o Windows preparado: o carregador só mostraria um erro em inglês.
                        if let Some(aviso)=crate::crack_hv::bloqueio(&game.target){let _=events.send(Event::Error(aviso));continue;}
                        if active.as_ref().is_some_and(|s| s.game.target == game.target && s.alive()) {
                            active.as_ref().unwrap().resume(next_focus(),&events);
                            if active.as_ref().unwrap().started {let _ = events.send(Event::Started(game));}
                            continue;
                        }
                        /* A PERGUNTA VEM ANTES DE TUDO: enquanto a pessoa não responde, o jogo aberto
                         * continua aberto e a Steam não sabe de nada. O que volta do SSD já escolheu. */
                        if game.inicio.is_none() && !crate::retomar::guardado(&game.target) {
                            match crate::inicio_steam::resolver(&game.target,&game.name) {
                                crate::inicio_steam::Resolve::Perguntar(opcoes)=>{let _=events.send(Event::Escolher(game,opcoes));continue;}
                                crate::inicio_steam::Resolve::Com(n)=>game.inicio=Some(n),
                                crate::inicio_steam::Resolve::Direto=>{}
                            }
                        }
                        // QUICK RESUME: o jogo aberto vai para o SSD em vez de fechar.
                        if let Some((s,quem)) = active.as_mut().and_then(|s|s.guardavel(&pecas).map(|q|(s,q))) {
                            if guardar(s,quem,&mut store,&events)==Ficou::Aberto {continue;}
                            active=None;
                        }
                        if let Some(s) = active.as_mut() {
                            if let Err(error) = s.close() { let _ = events.send(Event::Error(error)); continue; }
                            finish(&mut store,s,&events);
                        }
                        if active.take().is_some() { let _ = events.send(Event::Ended); }
                        sem_foco = crate::jogo_sem_foco::Sessao::default();
                        waiting_second=None;last_launcher=None;
                        pecas = crate::retomar::Pecas::default();
                        let _=events.send(Event::Preparing(game.name.clone(),launch_deadline(&game).as_secs() as u8));
                        if crate::retomar::guardado(&game.target) {
                            let voltou=crate::retomar::voltar(&game.target).and_then(|g|Session::de_volta(&g.jogo,&game));
                            let _=events.send(Event::Guardados);
                            if let Some(s)=voltou {
                                if let Some(store)=store.as_mut(){
                                    if let Err(e)=store.begin(s.saved(now())){let _=events.send(Event::Notice(e.to_string()));}
                                    let _=events.send(Event::History(store.history()));
                                }
                                checkpoint=Instant::now();guarda=crate::tela_cheia::Guarda::default();
                                let _=events.send(Event::Started(game));
                                s.resume(next_focus(),&events);
                                active=Some(s);
                                continue;
                            }
                            let _=events.send(Event::Notice(format!("{} não voltou do quick resume e está abrindo do começo.",game.name)));
                        }
                        // A loja diz se o jogo é online: perguntado já, a resposta chega antes do jogo.
                        if crate::retomar::ligado(){let _=crate::jogo_online::parecer(game.steam_id,crate::jogo_online::de_loja(&game.target));}
                        /* REPACK COM GOLDBERG SEM LISTA DE CONQUISTAS: escrever a lista
                         * ANTES de abrir, porque o emulador só a lê ao iniciar. */
                        let exe=Path::new(&game.target);
                        if game.steam_id==0&&exe.extension().is_some_and(|e|e.eq_ignore_ascii_case("exe"))&&exe.is_file(){
                            if let Some(path)=crate::conquistas_extra::prepare_goldberg(exe){eprintln!("conquistas: lista do Goldberg escrita em {}",path.display());}
                        }
                        /* TELA CHEIA DE VERDADE: antes de abrir, o Windows para de
                         * aplicar a escala nos executáveis do jogo e a resolução
                         * salva vira a da tela (ver `tela_cheia`). */
                        if crate::tela_cheia::ligada() && !game.target.starts_with(crate::emulators::PREFIX) {
                            let alvo=exe.extension().is_some_and(|e|e.eq_ignore_ascii_case("exe")).then(||exe.to_path_buf());
                            let raiz=if pela_loja(&game){pasta_da_loja(game.steam_id,&game.target)}
                                else{alvo.as_deref().map(crate::tela_cheia::raiz_do_exe)};
                            if let Some(raiz)=raiz{
                                crate::tela_cheia::preparar(&raiz,alvo.as_deref(),crate::tela_cheia::nativa());
                            }
                        }
                        guarda=crate::tela_cheia::Guarda::default();
                        // O submenu do DLSS 5 muda o jogo aberto por uma DLL que só entra na abertura.
                        crate::dlss5::antes_de_abrir(&game.name,&game.target,game.steam_id);
                        /* OVERLAY DA STEAM DESLIGADO: conferido antes de abrir; se alguém
                         * o religou, a Steam é fechada e o `steam://` a abre já sem ele. */
                        if let Err(e)=crate::steam_overlay::antes_do_jogo(&game.target){let _=events.send(Event::Notice(e));}
                        match Session::launch(game) {
                            Ok(s) => { active = Some(s); }
                            Err(error) => { let _ = events.send(Event::Error(error)); }
                        }
                    }
                    None => {}
                }
                if let Some(s) = active.as_mut() {
                    /* COM O JOGO ASSENTADO, QUASE NADA. Olhar todos os processos e janelas do PC
                     * custa alguns milissegundos, e duas vezes por segundo era a maior conta da
                     * Tungsten durante o jogo. O fim dele chega por aviso do Windows
                     * (`process_exit`); entre uma olhada e outra só o componente é avisado de
                     * que continuamos aqui. */
                    if so_o_relogio && s.started && s.opened.elapsed()>=Duration::from_secs(30) {
                        if let Some((quando,janela))=&olhada {
                            if quando.elapsed()<Duration::from_secs(3) && unsafe{crate::bridge_win::check(janela)}.is_ok() {
                                if let Some(aviso)=sem_foco.bater(janela.hwnd){let _=events.send(Event::Notice(aviso));}
                                continue;
                            }
                        }
                    }
                    s.refresh();
                    let janela=s.window();
                    if let Some(alvo)=janela.clone().or_else(||s.antes_da_janela()){pecas.cuidar(&alvo,s.root.as_deref(),&s.game.target,s.game.steam_id);}
                    olhada=janela.filter(|_|s.started).map(|j|(Instant::now(),j));
                    if sem_foco.necessaria() {
                        if let Some(target) = s.window() {
                            let paths: Vec<_> = s.processes.iter().filter_map(|p| p.path().map(Path::to_path_buf)).collect();
                            if let Some(message) = sem_foco.atualizar(&target, s.root.as_deref(), &s.game.target, s.game.steam_id, &paths) {
                                let _ = events.send(Event::Notice(message));
                            }
                            let pids: Vec<u32> = s.processes.iter().map(|p| p.pid).collect();
                            crate::guarda_tv::alvo(target.hwnd, &pids);
                        } else if let Some(target) = s.antes_da_janela() {
                            // Antes da primeira janela: é quando se chega antes da tela cheia do jogo.
                            let paths: Vec<_> = s.processes.iter().filter_map(|p| p.path().map(Path::to_path_buf)).collect();
                            let _ = sem_foco.atualizar(&target, s.root.as_deref(), &s.game.target, s.game.steam_id, &paths);
                            crate::guarda_tv::alvo(0, &[]);
                        } else { sem_foco.suspender(); crate::guarda_tv::alvo(0, &[]); }
                    } else { crate::guarda_tv::alvo(0, &[]); }
                    for p in &mut s.processes {
                        if p.exit_watch.is_none() && p.alive() {p.exit_watch=crate::process_exit::Watch::new(p.handle,exit_tx.clone());}
                    }
                    /* LAUNCHER EM QUALQUER MOMENTO, não só antes do jogo: um jogo que
                     * abre um launcher, depois o jogo, depois outro launcher (ou volta
                     * a ele ao sair) tem cada um apresentado pelo controle, com LB+RB.
                     * Só enquanto nenhuma janela de jogo está à vista. */
                    if !s.started || !s.playing() {
                        if let Some(target)=s.launcher(){
                            /* O PRAZO PAUSA COM UM LAUNCHER À VISTA. Ele é de quanto
                             * esperar o jogo aparecer; um launcher aberto está
                             * esperando a pessoa (configurações, leia-me), não
                             * travado. Fechá-lo aos 90 s jogava fora o que ela
                             * estava fazendo. Some o launcher (Play), o prazo
                             * recomeça inteiro para o jogo abrir. */
                            if !s.started { s.waiting=Instant::now(); }
                            if last_launcher.as_ref().is_none_or(|last|!last.same_window(&target)||last.class!=target.class){last_launcher=Some(target.clone());let _=events.send(Event::Launcher(target));}
                        }else{last_launcher=None;}
                    } else { last_launcher=None; }
                    if !s.started {
                        let remaining=s.deadline().as_secs().saturating_sub(s.waiting.elapsed().as_secs()) as u8;
                        if waiting_second!=Some(remaining){waiting_second=Some(remaining);let _=events.send(Event::Preparing(s.game.name.clone(),remaining));}
                    }
                    /* JANELA COM BORDA VIRA TELA CHEIA, e o executável que de fato é
                     * o jogo (achado só agora, fora da pasta prevista) fica marcado
                     * para a próxima abertura. */
                    if s.started && crate::tela_cheia::ligada() {
                        if let Some(t)=s.window(){guarda.conferir(crate::bridge_win::hwnd(&t));}
                        for p in s.processes.iter().filter(|p|p.was_game) {
                            if let Some(exe)=p.path(){ if marcados.insert(exe.to_path_buf()){crate::tela_cheia::marcar_dpi(exe);} }
                        }
                    }
                    if s.playing() && !s.started {
                        s.started=true;s.counted=Instant::now();
                        if let Some(store)=store.as_mut(){
                            if let Err(e)=store.begin(s.saved(now())){let _=events.send(Event::Notice(e.to_string()));}
                            let _=events.send(Event::History(store.history()));
                        }
                        checkpoint=Instant::now();let _=events.send(Event::Started(s.game.clone()));
                        s.resume(next_focus(),&events);
                    }
                    /* A janela do jogo sumiu mas um launcher da sessão está aberto (o
                     * jogo voltou para ele, ou abriu outro): a sessão continua, e o
                     * launcher está na tela pelo controle. Fechado ele, a sessão acaba. */
                    if s.started && !s.playing() && last_launcher.is_none() && (s.game_processes_ended() || s.last_alive.elapsed() > Duration::from_secs(3)) {
                        // Restore the shell before journal I/O; disk latency must
                        // never delay recovery after a crashed game.
                        let _ = events.send(Event::Ended);
                        finish(&mut store,s,&events);active = None;
                    } else if !s.started && !s.processes.is_empty() && !s.alive() && s.last_alive.elapsed()>Duration::from_secs(3) {
                        // Closing a launcher before Play is cancellation, not a
                        // ten-minute wait and not a recorded gameplay session.
                        /* SÓ QUE UM JOGO QUE MORRE AO ABRIR NÃO É LANÇADOR FECHADO: com
                         * código de erro e em poucos segundos, a tela diz isso, em vez
                         * de "o launcher foi fechado" e de nada ter acontecido. */
                        let caiu = s.processes.first().and_then(Process::exit_code)
                            .filter(|&code| code != 0 && s.opened.elapsed() < Duration::from_secs(20));
                        let nome = s.game.name.clone();
                        active=None;
                        match caiu {
                            Some(code) => { let _=events.send(Event::Error(fechou_ao_abrir(&nome, code))); }
                            None => { let _=events.send(Event::Ended); }
                        }
                    } else if !s.started && s.waiting.elapsed()>=s.deadline() {
                        // Re-check immediately before closing only the processes
                        // owned by this attempt. Shared Steam/EA clients are not
                        // part of the game's tracked installation/process tree.
                        s.refresh();
                        if s.playing(){continue;}
                        let wait=s.deadline().as_secs();let result=match s.close_launcher(){Ok(false)=>continue,Ok(true)=>Ok(()),Err(e)=>Err(e)};active=None;
                        let message=match result{Ok(())=>format!("O jogo não iniciou em {wait} segundos. O launcher desta tentativa foi fechado. Você pode tentar novamente."),Err(e)=>format!("O jogo não iniciou em {wait} segundos. {e}")};
                        let _=events.send(Event::TimedOut(message));
                    } else if s.started&&checkpoint.elapsed()>=Duration::from_secs(15){
                        if let Some(store)=store.as_mut(){
                            if let Err(e)=store.elapsed(s.identities(),now(),s.counted.elapsed().as_secs()){let _=events.send(Event::Notice(e.to_string()));}
                            s.counted+=Duration::from_secs(s.counted.elapsed().as_secs());
                            let _=events.send(Event::History(store.history()));
                        }
                        checkpoint=Instant::now();
                    }
                }
                if active.is_none() { sem_foco = crate::jogo_sem_foco::Sessao::default(); pecas=crate::retomar::Pecas::default(); crate::guarda_tv::alvo(0, &[]); }
                if crate::retomar::quantos()!=0 && podei.elapsed()>=Duration::from_secs(2) {
                    podei=Instant::now();
                    let antes=crate::retomar::quantos();
                    crate::retomar::podar();
                    if crate::retomar::quantos()!=antes{let _=events.send(Event::Guardados);}
                }
            }
            crate::guarda_tv::alvo(0, &[]);
            drop(sem_foco);
            if let (Some(store),Some(s))=(store.as_mut(),active.as_ref()){
                if s.started{let _=store.elapsed(s.identities(),now(),s.counted.elapsed().as_secs());}
            }
            // Exiting the dashboard never terminates a game. Handles simply close.
        }).expect("a linha da sessão");
        Self { tx, rx }
    }
    pub fn send(&self, command: Command) {
        /* O JOGO PODE TOMAR A FRENTE. Aberto pela Steam (ou por um launcher), o
         * processo do jogo não é filho de quem está na frente e o Windows não o
         * deixa ganhar o foco: ele nasce atrás da Vitrine, e um jogo em tela
         * cheia exclusiva que nasce sem foco cai para janela. Quem está na frente
         * (a Vitrine, que manda abrir) libera o foco para o próximo que pedir. */
        if matches!(command,Command::Launch(_)){crate::foco_trava::liberar();unsafe{let _=AllowSetForegroundWindow(ASFW_ANY);}}
        let ticket=if matches!(command,Command::Resume){next_focus()}else{0};let _=self.tx.send((ticket,command));}
    pub fn poll(&self) -> Option<Event> { self.rx.try_recv().ok() }
}

fn finish(store:&mut Option<crate::session_store::Store>,s:&Session,events:&crate::wake::Sender<Event>){
    if let Some(store)=store.as_mut(){
        // Exclude the exit debounce; never count time after the observed game ended.
        let at=crate::session_store::now().saturating_sub(s.last_alive.elapsed().as_secs());
        let result=if s.started{store.elapsed(s.identities(),at,s.last_alive.saturating_duration_since(s.counted).as_secs()).and_then(|_|store.end())}else{store.end()};
        if let Err(e)=result{let _=events.send(Event::Notice(e.to_string()));}
        let _=events.send(Event::History(store.history()));
    }
    crate::retomar::esquecer(&s.game.target);
}
#[derive(PartialEq)]
enum Ficou { Aberto, Guardado, Fechado }
/// Leva o jogo da sessão para o SSD. O que ficar aberto segue como estava, e a pessoa sabe por quê.
fn guardar(s:&mut Session,(pid,nasceu):(u32,u64),store:&mut Option<crate::session_store::Store>,events:&crate::wake::Sender<Event>)->Ficou{
    use crate::retomar::Falha;
    let _=events.send(Event::Guardando(s.game.name.clone()));
    s.refresh();
    match crate::retomar::guardar(s.saved(crate::session_store::now()),pid,nasceu){
        Ok(())=>{finish(store,s,events);let _=events.send(Event::Guardado(s.game.clone()));Ficou::Guardado}
        Err(Falha::Fica(motivo))=>{
            // Da próxima vez é como sempre foi: abrir outro jogo fecha este.
            s.nao_guarda=true;
            let _=events.send(Event::Error(format!("Não consegui guardar {}: {motivo}. Ele continua aberto; se abrir outro jogo assim mesmo, ele fecha.",s.game.name)));
            Ficou::Aberto
        }
        Err(Falha::Fechou(motivo))=>{
            finish(store,s,events);let _=events.send(Event::Ended);
            let _=events.send(Event::Notice(format!("{} fechou ao ser guardado: {motivo}.",s.game.name)));
            Ficou::Fechado
        }
    }
}

impl Drop for Service { fn drop(&mut self) {let _=self.tx.send((0,Command::Shutdown));} }

struct Process { handle: HANDLE, pid: u32, exe:Option<PathBuf>, was_game:bool, exit_watch:Option<crate::process_exit::Watch> }
impl Drop for Process { fn drop(&mut self) { self.exit_watch.take(); unsafe { let _ = CloseHandle(self.handle); } } }
impl Process {
    fn open(pid: u32) -> Option<Self> {
        unsafe { OpenProcess(PROCESS_SYNCHRONIZE | PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok().map(|handle| Self::from_handle(handle,pid)) }
    }
    fn from_handle(handle:HANDLE,pid:u32)->Self {
        let mut buf=[0u16;32768];let mut len=buf.len() as u32;
        let exe=unsafe{QueryFullProcessImageNameW(handle,PROCESS_NAME_WIN32,PWSTR(buf.as_mut_ptr()),&mut len).ok()}
            .map(|_|PathBuf::from(String::from_utf16_lossy(&buf[..len as usize])));
        Self {handle,pid,exe,was_game:false,exit_watch:None}
    }
    fn alive(&self) -> bool { unsafe { WaitForSingleObject(self.handle, 0) == WAIT_TIMEOUT } }
    /// O código com que o processo saiu, se já saiu.
    fn exit_code(&self) -> Option<u32> {
        if self.alive() { return None; }
        let mut code = 0u32;
        unsafe { windows::Win32::System::Threading::GetExitCodeProcess(self.handle, &mut code).ok()?; }
        Some(code)
    }
    fn path(&self) -> Option<&Path> {self.exe.as_deref()}
    fn terminate(&self) -> Result<(), String> {
        if !self.alive() { return Ok(()); }
        // Duplicate the held handle, never reopen by PID (which could be reused).
        unsafe {
            let mut kill = HANDLE::default();
            DuplicateHandle(GetCurrentProcess(), self.handle, GetCurrentProcess(), &mut kill,
                PROCESS_TERMINATE.0 | PROCESS_SYNCHRONIZE.0, false, DUPLICATE_HANDLE_OPTIONS(0))
                .map_err(|e| format!("Nao consegui encerrar o jogo anterior: {e}"))?;
            let result = TerminateProcess(kill, 0).map_err(|e| format!("O jogo anterior recusou encerrar: {e}"));
            if result.is_ok() { WaitForSingleObject(kill, 5000); }
            let _ = CloseHandle(kill);
            result
        }
    }
}
/// Quanto esperar o jogo aparecer.
///
/// UM JOGO DA STEAM GANHA NOVENTA SEGUNDOS: entre o "Jogar" e a janela, a Steam
/// pode sincronizar a nuvem, preparar shaders, instalar pré-requisitos ou abrir
/// o anti-cheat, e nada disso é um launcher desta tentativa para fechar — o
/// cliente é compartilhado. Com quinze, a sessão desistia de jogos que ainda
/// abriam; o jogo chegava sem dono e a Vitrine o tratava como janela estranha.
/// O da Epic, da Ubisoft, da EA, da Rockstar… também: o cliente abre, entra na conta e confere a nuvem antes do jogo.
fn launch_deadline(game: &Game) -> Duration {
    Duration::from_secs(if pela_loja(game) { 90 } else { 15 })
}
/// Quem abre o jogo é o cliente da loja: o processo dele não é o do jogo, que é achado pela pasta.
fn pela_loja(game: &Game) -> bool {
    game.steam_id != 0 || crate::lojas_pc::pelo_cliente(&game.target)
}
fn pasta_da_loja(steam_id: u32, target: &str) -> Option<PathBuf> {
    if steam_id != 0 { crate::installed::steam_games().into_iter().find(|g| g.app_id == steam_id).map(|g| g.install_dir) } else { crate::lojas_pc::pasta(target) }
}
/// `waiting` é de onde o prazo de abertura conta: recomeça enquanto um launcher
/// visível espera a pessoa (Batman: Arkham, configurações antes do Play).
struct Session { game: Game, root: Option<PathBuf>, processes: Vec<Process>, last_alive: Instant, opened:Instant, waiting:Instant, started:bool, counted:Instant,
    /// O quick resume já não deu certo com este jogo nesta abertura.
    nao_guarda:bool }
impl Session {
    /// O processo que o quick resume pode levar: o da janela do jogo, com a peça dentro.
    fn guardavel(&self,pecas:&crate::retomar::Pecas)->Option<(u32,u64)>{
        if !crate::retomar::ligado()||self.nao_guarda||!self.started{return None;}
        self.window().map(|t|(t.pid,t.born)).filter(|&(p,n)|pecas.pronta(p,n))
    }
    /// A sessão de um jogo que voltou do SSD. A janela dele reaparece um instante depois.
    fn de_volta(salvo:&crate::session_store::Active,pedido:&Game)->Option<Self>{
        let ate=Instant::now()+Duration::from_secs(3);
        loop{
            if let Some(mut s)=Self::restore(salvo){s.game=pedido.clone();return Some(s);}
            if Instant::now()>=ate{return None;}
            std::thread::sleep(Duration::from_millis(20));
        }
    }
    fn deadline(&self) -> Duration { launch_deadline(&self.game) }
    fn launcher(&self)->Option<crate::bridge_model::Target>{
        struct Visit<'a>{processes:&'a[Process],found:Option<crate::bridge_model::Target>}
        unsafe extern "system" fn visit(hwnd:HWND,data:LPARAM)->BOOL{
            let v=&mut *(data.0 as *mut Visit);let mut pid=0;GetWindowThreadProcessId(hwnd,Some(&mut pid));
            if IsWindowVisible(hwnd).as_bool()&&windows::Win32::UI::Input::KeyboardAndMouse::IsWindowEnabled(hwnd).as_bool(){
                if let Some(p)=v.processes.iter().find(|p|p.pid==pid&&p.alive()&&!game_window(p,hwnd)){
                    if let Some(target)=crate::bridge_win::target(hwnd).filter(|t|!janela_auxiliar(&t.class)){
                        if process_times(p).is_some_and(|(born,_)|born==target.born){v.found=Some(target);return BOOL(0);}
                    }
                }
            }BOOL(1)
        }
        let mut v=Visit{processes:&self.processes,found:None};unsafe{let _=EnumWindows(Some(visit),LPARAM(&mut v as *mut _ as isize));}v.found
    }
    fn window(&self)->Option<crate::bridge_model::Target>{
        struct Visit<'a>{processes:&'a[Process],found:Option<crate::bridge_model::Target>,area:i64}
        unsafe extern "system" fn visit(hwnd:HWND,data:LPARAM)->BOOL{
            let v=&mut *(data.0 as *mut Visit);let mut pid=0;GetWindowThreadProcessId(hwnd,Some(&mut pid));
            if !IsWindowVisible(hwnd).as_bool()||GetWindowLongW(hwnd,GWL_EXSTYLE) as u32&WS_EX_TOOLWINDOW.0!=0{return BOOL(1);}
            if let Some(p)=v.processes.iter().find(|p|p.pid==pid&&p.alive()&&game_window(p,hwnd)){
                // Minimizada, ou em tela cheia exclusiva depois de perder o
                // foco (Lies of P, Unreal), a janela informa 0×0 e fica fora da
                // tela — e continua sendo A janela do jogo. Com área zero ela
                // era descartada e "Retomar" dizia que o jogo não tinha janela.
                let mut rect=RECT::default();let _=GetClientRect(hwnd,&mut rect);let area=((rect.right as i64)*(rect.bottom as i64)).max(1);
                if area>v.area {if let Some(target)=crate::bridge_win::target(hwnd){
                    if process_times(p).is_some_and(|(born,_)|born==target.born){v.area=area;v.found=Some(target);}
                }}
            }BOOL(1)
        }
        let mut v=Visit{processes:&self.processes,found:None,area:0};
        unsafe{let _=EnumWindows(Some(visit),LPARAM(&mut v as *mut _ as isize));}v.found
    }
    /// O jogo que acabou de abrir, ainda sem janela: o que o Tungsten abriu, o que esse chamou (o
    /// executável da raiz de um jogo em Unreal só chama o de verdade) ou, aberto pelo cliente da
    /// loja, o que nasceu na pasta dele.
    fn antes_da_janela(&self)->Option<crate::bridge_model::Target>{
        if self.started||self.opened.elapsed().as_secs()>=60{return None;}
        let da_pasta=match &self.root {
            Some(root)=>discover(root,false),
            None if Path::new(&self.game.target).extension().is_some_and(|e|e.eq_ignore_ascii_case("exe"))&&!self.game.target.starts_with(crate::emulators::PREFIX)=>Vec::new(),
            None=>return None,
        };
        let vivos:Vec<&Process>=self.processes.iter().chain(&da_pasta).filter(|p|p.alive()&&launcher_profile(p).is_none()).collect();
        let nomes:Vec<_>=vivos.iter().map(|p|p.path().map_or((String::new(),0),|e|(e.file_name().unwrap_or_default().to_string_lossy().to_lowercase(),std::fs::metadata(e).map_or(0,|m|m.len())))).collect();
        let p=vivos[o_do_jogo(&nomes)?];let exe=p.path()?;
        Some(crate::bridge_model::Target{hwnd:0,pid:p.pid,born:process_times(p)?.0,exe:exe.to_string_lossy().into_owned(),title:String::new(),class:String::new()})
    }
    fn identities(&self)->Vec<crate::session_store::Identity>{
        self.processes.iter().filter(|p|p.alive()).filter_map(|p|Some(crate::session_store::Identity{
            pid:p.pid,created:process_times(p)?.0,exe:p.path()?.to_owned(),
        })).collect()
    }
    fn saved(&self,checkpoint:u64)->crate::session_store::Active{
        crate::session_store::Active{target:self.game.target.clone(),name:self.game.name.clone(),steam_id:self.game.steam_id,
            xbox_id:self.game.xbox_id,processes:self.identities(),checkpoint}
    }
    fn restore(saved:&crate::session_store::Active)->Option<Self>{
        let processes:Vec<_>=saved.processes.iter().filter_map(|identity|{
            let p=Process::open(identity.pid)?;
            (p.alive()&&process_times(&p)?.0==identity.created&&p.path()?==identity.exe).then_some(p)
        }).collect();
        if !processes.iter().any(is_game_process){return None;}
        let root=pasta_da_loja(saved.steam_id,&saved.target);
        Some(Self{game:Game{target:saved.target.clone(),name:saved.name.clone(),steam_id:saved.steam_id,xbox_id:saved.xbox_id,..Default::default()},
            root,processes,last_alive:Instant::now(),opened:Instant::now(),waiting:Instant::now(),started:true,counted:Instant::now(),nao_guarda:false})
    }
    fn launch(game: Game) -> Result<Self, String> {
        let root = if pela_loja(&game) {
            Some(pasta_da_loja(game.steam_id, &game.target)
                .ok_or(if game.steam_id != 0 { "A instalacao desse jogo nao foi encontrada na Steam" } else { "A instalação desse jogo não foi encontrada na loja dele" })?)
        } else {
            None // Local targets are tracked by returned handle, never by a broad folder.
        };
        let handle = if let (Some(n),Some(id))=(game.inicio,crate::inicio_steam::appid(&game.target)){crate::foco_trava::liberar();crate::inicio_steam::abrir(id,n);HANDLE::default()}else if game.target.starts_with(crate::emulators::PREFIX){crate::emulators::start(&game.target)?}else{crate::launch::start_tracked(&game.target).ok_or("Nao consegui abrir esse jogo")?};
        let mut session = Self { game, root, processes: Vec::new(), last_alive: Instant::now(),opened:Instant::now(),waiting:Instant::now(),started:false,counted:Instant::now(),nao_guarda:false };
        // Steam's returned process is the client or a temporary launcher, never the game.
        if !handle.is_invalid() {
            if !pela_loja(&session.game) {
                session.processes.push(Process::from_handle(handle,unsafe{GetProcessId(handle)}));
            } else { unsafe { let _ = CloseHandle(handle); } }
        }
        // The actor keeps accepting Resume/Launch while a login or launcher is open.
        Ok(session)
    }
    fn alive(&self) -> bool { self.processes.iter().any(Process::alive) }
    fn playing(&self)->bool {
        self.processes.iter().any(is_game_process)
    }

    fn refresh(&mut self) {
        // Keep dead parent handles until the session ends, so child ownership
        // can be checked against the parent's lifetime instead of a bare PID.
        for child in discover_children(&self.processes) {
            if !self.processes.iter().any(|p|p.pid==child.pid) { self.processes.push(child); }
        }
        if !self.playing() { if let Some(root) = self.root.as_ref() {
            for p in discover(root,true) {
                if !self.processes.iter().any(|existing| existing.pid == p.pid) { self.processes.push(p); }
            }
        }
        }
        for p in &mut self.processes { if is_game_process(p) { p.was_game=true; } }
        if self.playing() || (!self.started && self.alive()) { self.last_alive = Instant::now(); }
    }
    fn resume(&self,ticket:u64,events:&crate::wake::Sender<Event>) {
        // Resolve identity on the actor; activation belongs to the UI thread,
        // which still owns foreground permission. Never minimize speculatively.
        if let Some(target)=self.window().or_else(||self.launcher()) {
            let _=events.send(Event::ResumeTarget(target,ticket));
        } else { let _=events.send(Event::Error("A janela do jogo não está disponível para retomar.".into())); }
    }
    fn game_processes_ended(&self)->bool {
        self.processes.iter().any(|p|p.was_game) && !self.processes.iter().any(|p|p.was_game&&p.alive())
    }
    fn close_launcher(&mut self)->Result<bool,String>{
        self.refresh();
        if self.playing(){return Ok(false);}
        // Close only a launcher window. A game may appear between the deadline
        // and WM_CLOSE handling, even in the same PID; preserve that handoff.
        if let Some(target)=self.launcher(){unsafe{
            let hwnd=crate::bridge_win::hwnd(&target);
            if crate::bridge_win::check(&target).is_ok(){let _=PostMessageW(hwnd,WM_CLOSE,WPARAM(0),LPARAM(0));}
        }}
        let deadline=Instant::now()+Duration::from_secs(4);
        while self.alive()&&Instant::now()<deadline{
            self.refresh();if self.playing(){return Ok(false);}
            std::thread::sleep(Duration::from_millis(50));
        }
        for process in &self.processes{
            if self.playing(){return Ok(false);}
            process.terminate()?;
        }
        self.refresh();
        if self.playing(){return Ok(false);}
        if self.alive(){return Err("O launcher não respondeu ao fechamento. Tente novamente.".into());}
        Ok(true)
    }
    fn close(&mut self) -> Result<(), String> {
        self.refresh();
        if let Some(root) = self.root.as_ref() {
            for p in discover(root,true) { if !self.processes.iter().any(|known|known.pid == p.pid) { self.processes.push(p); } }
        }
        visit_windows(&self.processes, false,0);
        let deadline = Instant::now() + Duration::from_secs(4);
        while self.alive() && Instant::now() < deadline { std::thread::sleep(Duration::from_millis(50)); }
        for process in &self.processes { process.terminate()?; }
        self.refresh();
        if self.alive() { return Err("O jogo anterior ainda esta aberto; a troca foi cancelada".into()); }
        Ok(())
    }
}
/* JOGO RODANDO QUE A TUNGSTEN NÃO ABRIU (ou que ela perdeu de vista): sem sessão,
 * a cada 2 s ela procura uma janela de jogo — um processo com Direct3D, Vulkan ou
 * OpenGL carregado, com a janela cobrindo o monitor ou morando numa pasta de jogos —
 * e o adota. Daí em diante é uma sessão como as outras: "Retomar" e o tempo jogado. */

/// Programas que desenham com a placa e ocupam a tela, mas não são jogo.
const NAO_E_JOGO: &[&str] = &[
    "chrome.exe", "msedge.exe", "msedgewebview2.exe", "firefox.exe", "opera.exe", "opera_gx.exe", "brave.exe", "vivaldi.exe",
    "discord.exe", "steam.exe", "steamwebhelper.exe", "epicgameslauncher.exe", "eadesktop.exe", "galaxyclient.exe",
    "obs64.exe", "obs32.exe", "vlc.exe", "mpv.exe", "mpc-hc64.exe", "mpc-be64.exe", "potplayermini64.exe", "spotify.exe",
    "explorer.exe", "applicationframehost.exe", "textinputhost.exe", "searchhost.exe", "startmenuexperiencehost.exe",
    "shellexperiencehost.exe", "lockapp.exe", "dwm.exe", "code.exe", "ms-teams.exe", "whatsapp.exe", "windowsterminal.exe",
    "powershell.exe", "pwsh.exe", "cmd.exe", "conhost.exe", "taskmgr.exe", "parsecd.exe", "moonlight.exe",
    // Do Xbox no Windows: ficavam horas como "jogo aberto", e o de verdade não era visto.
    "gamingservicesui.exe", "xboxgamebarwidgets.exe", "xboxpcapp.exe", "xboxapp.exe", "gamebar.exe", "gamebarftserver.exe",
];
const APIS_3D: &[&str] = &["d3d9.dll", "d3d10.dll", "d3d10_1.dll", "d3d11.dll", "d3d12.dll", "vulkan-1.dll", "opengl32.dll"];

/// As pastas onde moram jogos (lidas uma vez por sessão do serviço).
fn raizes_de_jogos() -> Vec<PathBuf> {
    let mut r = crate::download::pastas_nos_discos();
    if let Some(l) = std::env::var_os("LOCALAPPDATA") { r.push(PathBuf::from(l).join("Vitrine").join("Jogos")); }
    if let Some(root) = crate::installed::steam_root() {
        r.extend(crate::installed::steam_libraries(&root).into_iter().map(|l| l.join("common")));
    }
    r.extend(crate::lojas_pc::jogos().into_iter().map(|g| g.install_dir));
    for letra in ['C', 'D', 'E', 'F'] { r.push(PathBuf::from(format!("{letra}:\\XboxGames"))); }
    r
}

/// O executável carregou uma API 3D.
fn usa_3d(pid: u32) -> bool {
    unsafe {
        let Ok(foto) = CreateToolhelp32Snapshot(TH32CS_SNAPMODULE | TH32CS_SNAPMODULE32, pid) else { return false };
        let mut m = MODULEENTRY32W { dwSize: std::mem::size_of::<MODULEENTRY32W>() as u32, ..Default::default() };
        let mut achou = false;
        let mut ok = Module32FirstW(foto, &mut m).is_ok();
        while ok && !achou {
            let fim = m.szModule.iter().position(|&c| c == 0).unwrap_or(m.szModule.len());
            let nome = String::from_utf16_lossy(&m.szModule[..fim]).to_ascii_lowercase();
            achou = APIS_3D.contains(&nome.as_str());
            ok = Module32NextW(foto, &mut m).is_ok();
        }
        let _ = CloseHandle(foto);
        achou
    }
}

/// A janela cobre o monitor dela inteiro (tela cheia ou janela sem borda).
fn cobre_o_monitor(hwnd: HWND) -> bool {
    use windows::Win32::Graphics::Gdi::*;
    unsafe {
        let mut r = RECT::default();
        if GetWindowRect(hwnd, &mut r).is_err() { return false; }
        let monitor = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
        let mut info = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
        if !GetMonitorInfoW(monitor, &mut info).as_bool() { return false; }
        let m = info.rcMonitor;
        r.left <= m.left + 2 && r.top <= m.top + 2 && r.right >= m.right - 2 && r.bottom >= m.bottom - 2
    }
}

/// O que se sabe de uma janela candidata, para decidir sem Win32 (testável).
struct Candidata { exe: PathBuf, tela_cheia: bool, numa_pasta_de_jogos: bool, tres_d: bool }
fn e_jogo(c: &Candidata, eu: &Path) -> bool {
    let nome = c.exe.file_name().map(|n| n.to_string_lossy().to_ascii_lowercase()).unwrap_or_default();
    let minusculo = c.exe.to_string_lossy().to_ascii_lowercase();
    let windows = std::env::var("SystemRoot").unwrap_or_else(|_| "C:\\Windows".into()).to_ascii_lowercase();
    if NAO_E_JOGO.contains(&nome.as_str()) || nome.starts_with("vitrine") || nome.ends_with("launcher.exe") || minusculo.starts_with(&windows) {
        return false;
    }
    if eu.parent().is_some_and(|d| minusculo.starts_with(&d.to_string_lossy().to_ascii_lowercase())) { return false; }
    c.tres_d && (c.tela_cheia || c.numa_pasta_de_jogos)
}

fn adotar(raizes: &[PathBuf]) -> Option<Session> {
    struct Visita { janelas: Vec<(HWND, u32)> }
    unsafe extern "system" fn visitar(hwnd: HWND, data: LPARAM) -> BOOL {
        let v = &mut *(data.0 as *mut Visita);
        if IsWindowVisible(hwnd).as_bool() && GetWindowLongW(hwnd, GWL_EXSTYLE) as u32 & WS_EX_TOOLWINDOW.0 == 0
            && !IsIconic(hwnd).as_bool() {
            let mut pid = 0; GetWindowThreadProcessId(hwnd, Some(&mut pid));
            if pid != 0 && pid != GetCurrentProcessId() && !crate::retomar::e_guardado(pid) { v.janelas.push((hwnd, pid)); }
        }
        BOOL(1)
    }
    let mut v = Visita { janelas: Vec::new() };
    unsafe { let _ = EnumWindows(Some(visitar), LPARAM(&mut v as *mut _ as isize)); }
    let eu = std::env::current_exe().unwrap_or_default();
    let mut vistos = std::collections::HashSet::new();
    for (hwnd, pid) in v.janelas {
        if !vistos.insert(pid) { continue; }
        let Some(p) = Process::open(pid) else { continue };
        let Some(exe) = p.path().map(Path::to_path_buf) else { continue };
        if !unsafe { game_window(&p, hwnd) } { continue; }
        let tela_cheia = cobre_o_monitor(hwnd);
        let numa_pasta_de_jogos = raizes.iter().any(|r| owned_path(r, &exe));
        // Só lê os módulos de quem já passou do resto (é a parte cara).
        let mut c = Candidata { exe: exe.clone(), tela_cheia, numa_pasta_de_jogos, tres_d: true };
        if !e_jogo(&c, &eu) { continue; }
        c.tres_d = usa_3d(pid);
        if !e_jogo(&c, &eu) { continue; }
        // Jogo da Steam ou da Epic: pela pasta de instalação, para o tempo e as conquistas irem ao jogo certo.
        let steam = crate::installed::steam_games().into_iter().chain(crate::lojas_pc::jogos()).find(|g| owned_path(&g.install_dir, &exe));
        let mut titulo = [0u16; 256];
        let n = unsafe { GetWindowTextW(hwnd, &mut titulo) }.max(0) as usize;
        let titulo = String::from_utf16_lossy(&titulo[..n]).trim().to_string();
        let nome = if !titulo.is_empty() { titulo } else { exe.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default() };
        let root = steam.as_ref().map(|g| g.install_dir.clone());
        let game = match steam {
            Some(g) => Game { target: g.target.clone(), name: g.name.clone(), steam_id: g.app_id, ..Default::default() },
            None => Game { target: exe.to_string_lossy().into_owned(), name: nome, ..Default::default() },
        };
        let mut p = p; p.was_game = true;
        eprintln!("sessão: jogo adotado {} ({})", game.name, exe.display());
        return Some(Session { game, root, processes: vec![p], last_alive: Instant::now(), opened: Instant::now(),
            waiting: Instant::now(), started: true, counted: Instant::now(), nao_guarda: false });
    }
    None
}

#[cfg(test)]
mod adocao {
    use super::*;
    fn c(exe: &str, tela_cheia: bool, pasta: bool, tres_d: bool) -> Candidata {
        Candidata { exe: PathBuf::from(exe), tela_cheia, numa_pasta_de_jogos: pasta, tres_d }
    }
    /// Com um jogo de verdade aberto: mostra o que seria adotado.
    #[test]
    #[ignore]
    fn adota_o_que_esta_rodando() {
        let s = adotar(&raizes_de_jogos()).expect("nenhum jogo adotado");
        println!("ADOTADO: nome='{}' alvo='{}' steam={}", s.game.name, s.game.target, s.game.steam_id);
    }

    #[test]
    fn so_jogo_3d_em_tela_cheia_ou_na_pasta_de_jogos() {
        let eu = Path::new(r"C:\Program Files\Vitrine\vitrine.exe");
        assert!(e_jogo(&c(r"C:\Vitrine\Phantom Blade Zero [06d508e5]\x\platform\steam\PBZ.exe", false, true, true), eu));
        assert!(e_jogo(&c(r"D:\Jogos\Qualquer\game.exe", true, false, true), eu), "tela cheia 3D fora das pastas conhecidas");
        assert!(!e_jogo(&c(r"D:\Jogos\Qualquer\game.exe", false, false, true), eu), "janela comum fora das pastas");
        assert!(!e_jogo(&c(r"C:\Vitrine\Jogo\launcher.exe", true, true, false), eu), "sem API 3D");
        assert!(!e_jogo(&c(r"C:\Program Files\Google\Chrome\Application\chrome.exe", true, false, true), eu), "navegador em tela cheia");
        assert!(!e_jogo(&c(r"C:\Program Files\Vitrine\vitrine_toast.exe", true, false, true), eu), "o próprio Matrix");
        assert!(!e_jogo(&c(r"C:\Windows\System32\dwm.exe", true, false, true), eu));
        assert!(!e_jogo(&c(r"C:\Program Files\WindowsApps\Microsoft.GamingServices_39\GamingServicesUI\gamingservicesui.exe", true, false, true), eu));
        assert!(!e_jogo(&c(r"C:\Jogos\X\vodka-launcher.exe", true, true, true), eu), "o launcher em tela cheia não é o jogo");
    }
}

fn owned_path(root: &Path, exe: &Path) -> bool {
    // Component-aware comparison excludes C:\Games\Foo2 from C:\Games\Foo.
    let root = PathBuf::from(root.to_string_lossy().to_lowercase());
    let exe = PathBuf::from(exe.to_string_lossy().to_lowercase());
    if root.parent().is_none() || !exe.starts_with(&root) { return false; }
    let name = exe.file_name().unwrap_or_default().to_string_lossy();
    !["steam.exe", "steamwebhelper.exe", "vitrine.exe", "explorer.exe", "unins000.exe", "setup.exe", "crashreporter.exe"]
        .contains(&name.as_ref())
}
fn process_times(process: &Process) -> Option<(u64,u64)> {
    unsafe {
        let (mut c,mut e,mut k,mut u) = (FILETIME::default(),FILETIME::default(),FILETIME::default(),FILETIME::default());
        GetProcessTimes(process.handle,&mut c,&mut e,&mut k,&mut u).ok()?;
        let ticks=|t:FILETIME|(t.dwHighDateTime as u64)<<32|t.dwLowDateTime as u64;
        Some((ticks(c),ticks(e)))
    }
}
fn discover_children(parents: &[Process]) -> Vec<Process> {
    let mut found=Vec::new(); if parents.is_empty() { return found; }
    unsafe {
        let Ok(snapshot)=CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS,0) else { return found; };
        let mut e=PROCESSENTRY32W { dwSize:std::mem::size_of::<PROCESSENTRY32W>() as u32,..Default::default() };
        let mut more=Process32FirstW(snapshot,&mut e).is_ok();
        while more {
            if !parents.iter().any(|p|p.pid==e.th32ProcessID) {
                if let Some(parent)=parents.iter().find(|p|p.pid==e.th32ParentProcessID) {
                    if let Some(child)=Process::open(e.th32ProcessID) {
                        if let (Some((start,end)),Some((birth,_)),Some(parent_path),Some(child_path))=(process_times(parent),process_times(&child),parent.path(),child.path()) {
                            if birth>=start && (end==0 || birth<=end) && parent_path.parent().is_some_and(|root|owned_path(root,&child_path)) {
                                found.push(child);
                            }
                        }
                    }
                }
            }
            more=Process32NextW(snapshot,&mut e).is_ok();
        }
        let _=CloseHandle(snapshot);
    }
    found
}
/// Qual dos executáveis abertos é o jogo, antes de haver janela para dizer: o maior, fora os que
/// só acompanham (nome em minúsculas, tamanho).
fn o_do_jogo(abertos:&[(String,u64)])->Option<usize>{
    const FORA:[&str;13]=["launcher","crash","errorreport","unins","setup","install","redist","updater","helper","cefsub","webview","subprocess","config"];
    (0..abertos.len()).filter(|&i|abertos[i].1>0&&!FORA.iter().any(|f|abertos[i].0.contains(f))).max_by_key(|&i|abertos[i].1)
}
/// `com_janela`: só os que já têm uma à vista.
fn discover(root: &Path, com_janela: bool) -> Vec<Process> {
    let mut result = Vec::new();
    // Only window-owning processes can be the game. This also excludes crash
    // handlers that remain alive after the game exits.
    unsafe extern "system" fn window_pid(hwnd: HWND, data: LPARAM) -> BOOL {
        if IsWindowVisible(hwnd).as_bool() && GetWindowLongW(hwnd,GWL_EXSTYLE) as u32 & WS_EX_TOOLWINDOW.0 == 0 {
            let pids = &mut *(data.0 as *mut std::collections::HashSet<u32>);
            let mut pid = 0; GetWindowThreadProcessId(hwnd,Some(&mut pid)); pids.insert(pid);
        }
        BOOL(1)
    }
    let mut windows = std::collections::HashSet::<u32>::new();
    if com_janela { unsafe { let _ = EnumWindows(Some(window_pid),LPARAM(&mut windows as *mut _ as isize)); } }
    unsafe {
        let Ok(snapshot) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else { return result; };
        let mut entry = PROCESSENTRY32W { dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
        let mut next = Process32FirstW(snapshot, &mut entry).is_ok();
        while next {
            if entry.th32ProcessID != GetCurrentProcessId() && (!com_janela || windows.contains(&entry.th32ProcessID)) {
                if let Some(p) = Process::open(entry.th32ProcessID) {
                    if p.path().is_some_and(|path| owned_path(root, &path)) { result.push(p); }
                }
            }
            next = Process32NextW(snapshot, &mut entry).is_ok();
        }
        let _ = CloseHandle(snapshot);
    }
    result
}
fn launcher_profile(p:&Process)->Option<&'static crate::bridge_model::Profile> {
    p.path().and_then(|path|crate::bridge_model::classify(crate::bridge_model::installed_profiles(),&path.to_string_lossy()))
}
/// A JANELA DE APOIO DO DIRECT3D 9. Em tela cheia exclusiva o Windows cria no processo do jogo
/// uma `D3DProxyWindow`, visível e do tamanho da tela: tomada pela janela do jogo, trazê-la
/// para a frente tirava o jogo da tela cheia, e ele se minimizava.
pub fn janela_auxiliar(classe:&str)->bool{classe=="D3DProxyWindow"}
unsafe fn game_window(p:&Process,hwnd:HWND)->bool {
    let mut class=[0u16;256];let n=GetClassNameW(hwnd,&mut class).max(0) as usize;
    if n==0{return false;}
    let class=String::from_utf16_lossy(&class[..n]);
    if janela_auxiliar(&class){return false;}
    // Mesma classe para launcher e jogo (Shadow of the Tomb Raider): o título decide.
    let mut title=[0u16;256];let t=GetWindowTextW(hwnd,&mut title).max(0) as usize;
    let title=String::from_utf16_lossy(&title[..t]);
    let profile=launcher_profile(p);
    // Com perfil, o perfil decide. Sem perfil, a forma da janela decide: um
    // launcher de qualquer jogo (WinForms, MFC, diálogo…) não é a tela do jogo.
    class!="#32770" && profile.is_none_or(|profile|!profile.matches_class(&class)||profile.is_game_title(&title))
        && (profile.is_some() || !p.path().is_some_and(|exe|crate::launcher_detect::looks_like_launcher(hwnd,&exe.to_string_lossy())))
}
fn is_game_process(p:&Process)->bool {
    if !p.alive()||p.path().is_none(){return false;}
    if launcher_profile(p).is_some_and(|profile|profile.window_classes.is_empty()){return false;}
    // SOTTR changes from an owner-drawn launcher to the game in the same PID.
    // Classify its visible windows; neither executable name nor process birth
    // can identify this transition. This runs in the session worker, not DX12.
    struct Visit<'a>{process:&'a Process,found:bool}
    unsafe extern "system" fn visit(hwnd:HWND,data:LPARAM)->BOOL {
        let v=&mut *(data.0 as *mut Visit);let mut pid=0;GetWindowThreadProcessId(hwnd,Some(&mut pid));
        if pid==v.process.pid&&IsWindowVisible(hwnd).as_bool()&&GetWindowLongW(hwnd,GWL_EXSTYLE) as u32&WS_EX_TOOLWINDOW.0==0&&game_window(v.process,hwnd){v.found=true;return BOOL(0);}
        BOOL(1)
    }
    let mut v=Visit{process:p,found:false};unsafe{let _=EnumWindows(Some(visit),LPARAM(&mut v as *mut _ as isize));}v.found
}
fn visit_windows(processes: &[Process], resume: bool,ticket:u64) {
    struct Visit<'a> { processes: &'a [Process], resume: bool, game_only:bool,ticket:u64 }
    unsafe extern "system" fn visit(hwnd: HWND, data: LPARAM) -> BOOL {
        let data = &*(data.0 as *const Visit);
        let mut pid = 0; GetWindowThreadProcessId(hwnd, Some(&mut pid));
        if data.processes.iter().any(|p| p.pid == pid && p.alive() && (!data.game_only||game_window(p,hwnd))) && IsWindowVisible(hwnd).as_bool() {
            if data.resume { foreground_at(hwnd,data.ticket); return BOOL(0); }
            let _ = PostMessageW(hwnd, WM_CLOSE, WPARAM(0), LPARAM(0));
        }
        BOOL(1)
    }
    let visit_data = Visit { processes, resume, ticket,game_only:resume&&processes.iter().any(is_game_process) };
    unsafe { let _ = EnumWindows(Some(visit), LPARAM(&visit_data as *const _ as isize)); }
}
pub unsafe fn foreground(hwnd: HWND) {foreground_at(hwnd,next_focus());}
pub unsafe fn foreground_at(hwnd:HWND,ticket:u64) {
    if !current_focus(ticket){return;}
    let local=GetWindowThreadProcessId(hwnd,None)==GetCurrentThreadId();
    // Tela cheia exclusiva sem foco: não é "minimizada" para o Windows, mas o
    // retângulo vira um ponto fora da tela (32767,0,32767,0). Restaurar também.
    let mut rect=RECT::default();let _=GetWindowRect(hwnd,&mut rect);
    let collapsed=rect.right<=rect.left||rect.bottom<=rect.top;
    if IsIconic(hwnd).as_bool()||!IsWindowVisible(hwnd).as_bool()||collapsed{
        if local {let _=ShowWindow(hwnd,SW_RESTORE);}
        else {let _=ShowWindowAsync(hwnd,SW_RESTORE);}
    }
    if !current_focus(ticket){return;}
    let _=SetForegroundWindow(hwnd);
}

#[cfg(test)]
mod tests {
    use super::*;
    /// A TROCA DE VERDADE, pela sessão inteira: abre um jogo de mentira, abre outro (o primeiro vai
    /// para o SSD), volta para o primeiro (o segundo vai) e fecha um guardado. Usa a placa integrada:
    /// `JOGUINHO=<joguinho.exe> RETOMAR=<pasta das peças> cargo test o_quick_resume_troca -- --ignored`.
    #[test]
    #[ignore]
    fn o_quick_resume_troca_de_jogo_e_volta() {
        let casa = std::env::temp_dir().join(format!("matrix-quick-resume-{}", std::process::id()));
        let (jogos, pecas) = (casa.join("jogos"), std::env::current_exe().unwrap().parent().unwrap().join("media/retomar"));
        std::fs::create_dir_all(&jogos).unwrap();
        std::fs::create_dir_all(&pecas).unwrap();
        for f in ["matrix_retomar.dll", "matrix_retomar_host.exe"] { std::fs::copy(Path::new(&std::env::var("RETOMAR").unwrap()).join(f), pecas.join(f)).unwrap(); }
        // O histórico e os guardados de mentira ficam longe dos da pessoa.
        for (k, v) in [("LOCALAPPDATA", casa.as_os_str()), ("JOGUINHO_DIARIO", jogos.as_os_str()), ("MATRIX_RETOMAR_TESTE", "1".as_ref())] { unsafe { std::env::set_var(k, v); } }
        crate::tela_cheia::ligar(false);
        let jogo = |nome: &str| {
            let pasta = jogos.join(nome);
            std::fs::create_dir_all(&pasta).unwrap();
            let exe = pasta.join(format!("{nome}.exe"));
            std::fs::copy(std::env::var("JOGUINHO").unwrap(), &exe).unwrap();
            Game { name: nome.into(), target: exe.to_string_lossy().into_owned(), ..Default::default() }
        };
        let (a, b) = (jogo("alfa"), jogo("beta"));
        let s = Service::start();
        let ate = |oque: &str, quer: &dyn Fn(&Event) -> bool| {
            let t = Instant::now();
            while t.elapsed() < Duration::from_secs(60) {
                match s.poll() {
                    Some(e) => {
                        if !matches!(e, Event::History(_) | Event::Preparing(..) | Event::Metrics(_)) { eprintln!("  {:.1} s {e:?}", t.elapsed().as_secs_f32()); }
                        assert!(!matches!(e, Event::Error(_) | Event::TimedOut(_)), "{oque}: {e:?}");
                        if quer(&e) { return; }
                    }
                    None => std::thread::sleep(Duration::from_millis(10)),
                }
            }
            panic!("{oque}: não veio");
        };
        // As contas do jogo, feitas por ele a cada poucos quadros: a RAM e a memória da placa inteiras.
        let certo = |g: &Game| {
            let ver = || std::fs::read_to_string(jogos.join(&g.name).with_extension("txt")).unwrap();
            let (t, antes) = (Instant::now(), ver().lines().count());
            while ver().lines().count() < antes + 2 { assert!(t.elapsed() < Duration::from_secs(40), "{} parado:\n{}", g.name, ver()); std::thread::sleep(Duration::from_millis(50)); }
            assert!(!ver().contains("RUIM") && !ver().contains("QUEDA"), "{}", ver());
        };
        let abriu = |g: &Game| { let n = g.name.clone(); move |e: &Event| matches!(e, Event::Started(j) if j.name == n) };
        let foi = |g: &Game| { let n = g.name.clone(); move |e: &Event| matches!(e, Event::Guardado(j) if j.name == n) };
        s.send(Command::Launch(a.clone()));
        ate("abrir alfa", &abriu(&a));
        std::thread::sleep(Duration::from_secs(8));
        certo(&a);
        s.send(Command::Launch(b.clone()));
        ate("guardar alfa", &foi(&a));
        assert!(crate::retomar::guardado(&a.target));
        ate("abrir beta", &abriu(&b));
        std::thread::sleep(Duration::from_secs(8));
        certo(&b);
        for _ in 0..2 {
            for (vai, volta) in [(&b, &a), (&a, &b)] {
                s.send(Command::Launch(volta.clone()));
                ate("guardar o da frente", &foi(vai));
                ate("voltar", &abriu(volta));
                assert!(crate::retomar::guardado(&vai.target) && !crate::retomar::guardado(&volta.target));
                certo(volta);
            }
        }
        // Pelo menu: guarda o que está aberto, e a sessão fica vazia.
        s.send(Command::Guardar);
        ate("guardar pelo menu", &foi(&b));
        assert_eq!(crate::retomar::quantos(), 2);
        s.send(Command::Descartar(b.target.clone()));
        ate("fechar o guardado", &|e| matches!(e, Event::Guardados));
        assert_eq!(crate::retomar::lista().iter().map(|g| g.jogo.name.as_str()).collect::<Vec<_>>(), ["alfa"]);
        // Um guardado que o Windows encerrou sai da lista sozinho.
        crate::retomar::lista()[0].jogo.processes.iter().for_each(|p| { let _ = std::process::Command::new("taskkill").args(["/F", "/PID", &p.pid.to_string()]).output(); });
        ate("perceber o fim dele", &|e| matches!(e, Event::Guardados));
        assert_eq!(crate::retomar::quantos(), 0);
        drop(s);
        std::thread::sleep(Duration::from_millis(500));
        let _ = std::fs::remove_dir_all(casa);
    }

    #[test]
    fn antes_da_janela_o_jogo_e_o_maior_que_nao_e_auxiliar() {
        let l=|v:&[(&str,u64)]|o_do_jogo(&v.iter().map(|(n,t)|(n.to_string(),*t)).collect::<Vec<_>>());
        // Unreal: o da raiz chama o de verdade.
        assert_eq!(l(&[("jogo.exe",300_000)]),Some(0));
        assert_eq!(l(&[("jogo.exe",300_000),("jogo-win64-shipping.exe",90_000_000),("crashreportclient.exe",120_000_000)]),Some(1));
        // Unity: o jogo é pequeno perto do launcher.
        assert_eq!(l(&[("launcher.exe",150_000_000),("jogo.exe",650_000),("unitycrashhandler64.exe",1_100_000)]),Some(1));
        assert_eq!(l(&[("gamelauncher.exe",9),("ilegivel.exe",0)]),None);
        assert_eq!(l(&[]),None);
    }
    #[test]
    fn a_janela_de_apoio_do_direct3d9_nao_e_o_jogo() {
        assert!(janela_auxiliar("D3DProxyWindow"));
        assert!(!janela_auxiliar("UnrealWindow") && !janela_auxiliar("LaunchUnrealUWindowsClient"));
    }
    /// Com o Batman: Arkham Asylum GOTY instalado pela Steam: o BmLauncher
    /// aberto é launcher (a sessão não começa) e a janela dele é encontrada.
    /// `cargo test -- --ignored launcher_do_batman`.
    #[test]
    #[ignore]
    fn launcher_do_batman_nao_conta_como_jogo() {
        let dir = PathBuf::from(r"C:\Program Files (x86)\Steam\steamapps\common\Batman Arkham Asylum GOTY\Binaries");
        let mut child = std::process::Command::new(dir.join("BmLauncher.exe")).current_dir(&dir).spawn().expect("BmLauncher");
        let process = Process::open(child.id()).expect("abrir o processo");
        let session = Session { game: Game { name: "Batman".into(), steam_id: 35140, ..Default::default() }, root: Some(dir.parent().unwrap().to_path_buf()),
            processes: vec![process], last_alive: Instant::now(), opened: Instant::now(), waiting: Instant::now(), started: false, counted: Instant::now(), nao_guarda: false };
        let deadline = Instant::now() + Duration::from_secs(15);
        let mut found = None;
        while found.is_none() && Instant::now() < deadline { found = session.launcher(); std::thread::sleep(Duration::from_millis(200)); }
        let playing = session.playing();
        let window = session.window();
        // Sem perfil nenhum: só a forma da janela tem de bastar.
        let generic = found.as_ref().map(|t| unsafe { crate::launcher_detect::looks_like_launcher(crate::bridge_win::hwnd(t), &t.exe) });
        let _ = child.kill();
        assert_eq!(generic, Some(true), "o detector genérico tem de reconhecer o launcher sem o perfil");
        let target = found.expect("a janela do launcher não foi encontrada");
        eprintln!("launcher: {:?} classe={}", target.title, target.class);
        assert!(!playing, "o BmLauncher não pode contar como o jogo");
        assert!(window.is_none(), "nenhuma janela do launcher é janela de jogo");
    }
    #[test]
    fn process_exit_wakes_actor_without_polling_or_touching_foreground(){
        use std::os::windows::process::CommandExt;
        let mut timings=Vec::new();
        for _ in 0..8 {
            let mut child=std::process::Command::new("C:\\Windows\\System32\\ping.exe")
                .args(["-n","60","127.0.0.1"]).creation_flags(0x08000000)
                .stdout(std::process::Stdio::null()).spawn().unwrap();
            let process=Process::open(child.id()).unwrap();
            let (tx,rx)=mpsc::channel();
            let watch=crate::process_exit::Watch::new(process.handle,tx).unwrap();
            let at=Instant::now();child.kill().unwrap();
            assert!(matches!(rx.recv_timeout(Duration::from_secs(2)).unwrap().1,Command::ProcessExited));
            timings.push(at.elapsed().as_secs_f64()*1000.);child.wait().unwrap();drop(watch);
            assert!(rx.try_recv().is_err());
        }
        timings.sort_by(f64::total_cmp);
        eprintln!("process_exit_notification_ms median={:.3} max={:.3}",timings[4],timings[7]);
    }
    #[test]
    fn game_directory_is_component_aware_and_excludes_launchers() {
        let root = Path::new("C:\\Games\\Foo");
        assert!(owned_path(root, Path::new("c:\\games\\foo\\bin\\game.exe")));
        assert!(!owned_path(root, Path::new("C:\\Games\\Foo2\\game.exe")));
        assert!(!owned_path(root, Path::new("C:\\Games\\Foo\\steam.exe")));
        assert!(!owned_path(Path::new("C:\\"), Path::new("C:\\game.exe")));
    }
    #[test]
    fn closing_one_tracked_process_does_not_kill_another() {
        use std::os::windows::process::CommandExt;
        let spawn = || std::process::Command::new("C:\\Windows\\System32\\ping.exe")
            .args(["-n","60","127.0.0.1"]).creation_flags(0x08000000)
            .stdout(std::process::Stdio::null()).spawn().unwrap();
        let mut first = spawn(); let mut second = spawn();
        let process = Process::open(first.id()).unwrap();
        let result = process.terminate();
        let unrelated_alive = second.try_wait().unwrap().is_none();
        let _ = first.kill(); let _ = first.wait(); let _ = second.kill(); let _ = second.wait();
        assert!(result.is_ok(), "{result:?}");
        assert!(!process.alive()); assert!(unrelated_alive);
        assert!(process.terminate().is_ok());
    }

}

#[derive(Clone,Debug,Default)]pub struct Metrics{pub cpu:String,pub memory:String,pub processes:String,
    /// Os processos do jogo, para o EasyFPS achar o FPS certo.
    pub pids:Vec<u32>}
#[derive(Default)]struct Meter{last:Option<Instant>,times:std::collections::HashMap<(u32,u64),u64>}
impl Meter{
    fn sample(&mut self,session:Option<&Session>)->Metrics{
        use windows::Win32::System::ProcessStatus::*;
        let mut ticks=0u64;let mut bytes=0usize;let mut count=0;
        let now=Instant::now();let elapsed=self.last.replace(now).map(|t|now.duration_since(t).as_secs_f64());
        let mut current=std::collections::HashMap::new();let mut pids=Vec::new();
        if let Some(session)=session{for p in &session.processes{if !is_game_process(p){continue;}
            let (mut c,mut e,mut k,mut u)=(FILETIME::default(),FILETIME::default(),FILETIME::default(),FILETIME::default());
            unsafe{if GetProcessTimes(p.handle,&mut c,&mut e,&mut k,&mut u).is_err(){continue;}}
            let value=|v:FILETIME|((v.dwHighDateTime as u64)<<32)|v.dwLowDateTime as u64;
            let key=(p.pid,value(c));let total=value(k).saturating_add(value(u));
            if let Some(old)=self.times.get(&key){ticks=ticks.saturating_add(total.saturating_sub(*old));}
            current.insert(key,total);count+=1;pids.push(p.pid);
            let mut memory=PROCESS_MEMORY_COUNTERS{cb:std::mem::size_of::<PROCESS_MEMORY_COUNTERS>() as u32,..Default::default()};
            unsafe{if K32GetProcessMemoryInfo(p.handle,&mut memory,std::mem::size_of::<PROCESS_MEMORY_COUNTERS>() as u32).as_bool(){bytes=bytes.saturating_add(memory.WorkingSetSize);}}
        }}
        self.times=current;
        let cores=std::thread::available_parallelism().map_or(1,|v|v.get()) as f64;
        Metrics{cpu:elapsed.filter(|e|*e>0.).map(|e|format!("{:.1}%",(ticks as f64/10_000_000./e/cores*100.).clamp(0.,100.))).unwrap_or("Medindo…".into()),
            memory:format!("{:.0} MB",bytes as f64/1048576.),processes:if count==1{"1 processo do jogo".into()}else{format!("{count} processos do jogo")},pids}
    }
}
