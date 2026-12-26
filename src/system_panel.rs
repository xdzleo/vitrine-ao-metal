//! System work is requested on a bounded worker queue, never during DX12 layout.
use std::{os::windows::process::CommandExt, sync::mpsc};
use windows::{
    core::PCWSTR,
    Win32::{Foundation::*, Storage::FileSystem::*, UI::WindowsAndMessaging::*},
};
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Page {
    #[default]
    Display,
    Network,
    Storage,
    Boot,
    Updates,
    Audio,
    Emulators,
    Remote,
}
impl Page {
    pub const ALL: [Page; 8] = [
        Self::Display,
        Self::Network,
        Self::Storage,
        Self::Boot,
        Self::Updates,
        Self::Audio,
        Self::Emulators,
        Self::Remote,
    ];
    pub fn label(self) -> &'static str {
        match self {
            Self::Display => "Tela",
            Self::Network => "Rede",
            Self::Storage => "Armazenamento",
            Self::Boot => "Inicialização",
            Self::Updates => "Atualizações",
            Self::Audio => "Áudio",
            Self::Emulators => "Clássicos",
            Self::Remote => "Jogo remoto",
        }
    }
}
#[derive(Clone, Debug)]
pub enum Action {
    Emulator(crate::emulators::Work),
    Audio(String),
    Update(crate::updater::Work),
    Boot(bool),
    Display(crate::display_mode::Mode),
    Network(crate::system_network::Network),
    Folder(String),
    /// Tirar este jogo do disco, depois da pergunta.
    Apagar(Box<crate::jogos_no_disco::Jogo>),
    /// Tratada pelo serviço do jogo remoto, não por esta fila.
    Remote(crate::remote_play::Action),
}
#[derive(Clone, Debug)]
pub struct Row {
    pub key: String,
    pub label: String,
    pub detail: String,
    pub action: Action,
    pub enabled: bool,
}
#[derive(Clone, Debug, Default)]
pub struct Snapshot {
    pub page: Page,
    pub rows: Vec<Row>,
    pub message: String,
    /// No armazenamento, os bytes livres e o total de cada unidade. As linhas delas vêm primeiro,
    /// na mesma ordem, e depois os jogos.
    pub discos: Vec<(u64, u64)>,
    /// Na inicialização, o que abre no login (ver `console_boot::ativo`).
    pub ativo: Option<bool>,
}
/// O tema Xbox põe opções suas depois das linhas do painel: elas começam neste número.
pub const EXTRA: usize = 1000;
pub const SOBRE_UNIDADES: &str = "Escolha uma unidade para os próximos downloads. Jogos existentes permanecem em suas pastas.";
#[derive(Default)]
pub struct State {
    pub update_confirmation: Option<crate::updater::Work>,
    pub update_token: bool,
    /// Login do RetroAchievements: 1 digitando o usuário, 2 a senha.
    pub ra_step: u8,
    pub ra_user: String,
    /// Login do Parsec em três passos; a senha some ao cancelar.
    pub remote_login: crate::remote_play::LoginForm,
    pub remote_peer: bool,
    pub confirmation: Option<bool>,
    /// O jogo a apagar, à espera da confirmação.
    pub apagar: Option<Box<crate::jogos_no_disco::Jogo>>,
    /// Reiniciar ou desligar, à espera da confirmação.
    pub energia: Option<crate::console_model::PowerAction>,
    /// A página que as Configurações do tema Xbox pediram: o laço abre e pede as linhas.
    pub abrir: Option<Page>,
    pub approve: bool,
    /// No armazenamento, a fatia da capa de cada jogo na placa (ver `jogos_no_disco::id_da_linha`).
    pub capas: std::collections::HashMap<u64, i32>,
    pub page: Page,
    pub selected: usize,
    pub snapshot: Snapshot,
    pub busy: bool,
    pub draft: String,
    pub typing: Option<crate::system_network::Network>,
    pub submit: bool,
}
impl State {
    /// Uma pergunta está por cima da página.
    pub fn pergunta(&self) -> bool { self.confirmation.is_some() || self.update_confirmation.is_some() || self.energia.is_some() || self.apagar.is_some() }
    /// O título, a explicação (até duas linhas) e o botão da pergunta aberta. A de energia é de cada tema.
    pub fn texto_da_pergunta(&self) -> (String, String, &'static str) {
        if let Some(j) = &self.apagar { return j.pergunta(); }
        let (titulo, nota) = if self.update_confirmation.is_some() {
            ("Reiniciar o painel e trocar a versão?", "Biblioteca e contas serão preservadas. A instalação original continua disponível.")
        } else {
            (if self.confirmation == Some(true) { "Usar esta conta como console?" } else { "Restaurar a interface anterior?" }, "A mudança vale no próximo login. Jogos e arquivos são preservados.")
        };
        (titulo.into(), nota.into(), "Confirmar")
    }
    /// Põe as linhas novas, com o foco na mesma opção de antes.
    pub fn trocar(&mut self, novo: Snapshot) {
        if self.selected < EXTRA {
            self.selected = if novo.page == Page::Remote {
                crate::remote_play::selecao(&self.snapshot.rows, &novo.rows, self.selected)
            } else {
                let chave = self.snapshot.rows.get(self.selected).map(|r| r.key.clone());
                // O jogo que acabou de sair: o foco fica no vizinho, e não volta ao topo da lista.
                let vizinho = if novo.page == Page::Storage { self.selected.min(novo.rows.len().saturating_sub(1)) } else { 0 };
                chave.and_then(|k| novo.rows.iter().position(|r| r.key == k)).unwrap_or(vizinho)
            };
        }
        (self.snapshot, self.busy) = (novo, false);
    }
}
pub enum Command {
    Emulator(crate::emulators::Work),
    Audio(String),
    Update(crate::updater::Work),
    UpdateToken(zeroize::Zeroizing<String>),
    Boot(bool),
    Read(Page),
    Apagar(Box<crate::jogos_no_disco::Jogo>),
    Connect(crate::system_network::Network, zeroize::Zeroizing<String>),
    Display(crate::display_mode::Mode),
    /// Um download terminou com uma ROM nesta pasta: o emulador dela é instalado e
    /// configurado, se ainda não há um, e os Clássicos são procurados de novo.
    ClassicoPronto(std::path::PathBuf),
    /// Na abertura: o jogo de console já baixado que ficou fora da lista entra nela.
    ClassicosPerdidos,
    /// Usuário e senha do RetroAchievements (a senha não fica guardada).
    RaLogin(String, zeroize::Zeroizing<String>),
}
pub enum Event {
    Classics(Vec<crate::installed::Game>,Snapshot),
    /// Uma remoção terminou, tendo dado certo ou não.
    Apagado(Box<crate::jogos_no_disco::Jogo>,crate::jogos_no_disco::Fim),
    EmulatorsBack,
    /// O que está sendo feito por um jogo recém-baixado, para a barra de estado.
    Emulador(String),
    Progress(Page, String),
    UpdateReady,
    Snapshot(Snapshot),
    Message(Page, String),
    DisplayFinished(bool, String),
}
pub struct Service {
    tx: mpsc::SyncSender<Command>,
    rx: mpsc::Receiver<Event>,
}
pub const WM_UPDATE: u32 = WM_APP + 34;
impl Service {
    pub fn start(hwnd: HWND, fixture: bool) -> Self {
        let (tx, commands) = mpsc::sync_channel(8);
        let (events, rx) = mpsc::channel();
        let hwnd = hwnd.0 as usize;
        std::thread::spawn(move || {
            let initialized = unsafe {
                windows::Win32::System::Com::CoInitializeEx(
                    None,
                    windows::Win32::System::Com::COINIT_MULTITHREADED,
                )
                .is_ok()
            };
            let mut updater = crate::updater::Client::default();
            let mut emulation=crate::emulators::Browser::default();
            let mut fixture_output = "fixture-tv".to_owned();
            for command in commands {
                let event = match command {
                    Command::Read(Page::Emulators)=>{
                        emulation=crate::emulators::Browser::default();
                        let mut primeiro=emulation.run(crate::emulators::Work::Home);
                        /* AS VERSÕES NOVAS VÊM DA REDE, DEPOIS DA TELA: a lista aparece já,
                         * com o que se sabia, e é refeita quando os canais oficiais respondem.
                         * Uma vez a cada seis horas; no resto, é só o arquivo guardado. */
                        if crate::emu_baixar::versoes_vencidas(){
                            if let Ok(out)=&primeiro{
                                let _=events.send(Event::Snapshot(out.snapshot.clone()));
                                unsafe{let _=PostMessageW(HWND(hwnd as *mut _),WM_UPDATE,windows::Win32::Foundation::WPARAM(0),windows::Win32::Foundation::LPARAM(0));}
                            }
                            crate::emu_baixar::conferir_versoes();
                            emulation=crate::emulators::Browser::default();
                            primeiro=emulation.run(crate::emulators::Work::Home);
                        }
                        match primeiro{Ok(out)=>Event::Snapshot(out.snapshot),Err(e)=>Event::Message(Page::Emulators,e)}
                    },
                    Command::Emulator(work)=>match emulation.run_with(work,&|message|{
                        let _=events.send(Event::Progress(Page::Emulators,message));
                        unsafe{let _=PostMessageW(HWND(hwnd as *mut _),WM_UPDATE,windows::Win32::Foundation::WPARAM(0),windows::Win32::Foundation::LPARAM(0));}
                    }){
                        Ok(out) if out.exit=>Event::EmulatorsBack,
                        Ok(out)=>if let Some(games)=out.games{Event::Classics(games,out.snapshot)}else{Event::Snapshot(out.snapshot)},
                        Err(error)=>Event::Message(Page::Emulators,error),
                    },
                    Command::RaLogin(user,password)=>{
                        let message=match crate::conquistas_extra::ra_login(&user,&password){
                            Ok(s)=>{
                                crate::emu_config::repassar_conta(&crate::emulators::Config::load());
                                format!("Conectado ao RetroAchievements como {}.",s.user)
                            }
                            Err(e)=>e,
                        };
                        match emulation.run(emulation.pagina_da_conta()){
                            Ok(mut out)=>{out.snapshot.message=message;Event::Snapshot(out.snapshot)}
                            Err(e)=>Event::Message(Page::Emulators,e),
                        }
                    },
                    /* EM OUTRA THREAD: baixar um emulador leva minutos, e as outras páginas
                     * do sistema esperam por esta fila. */
                    Command::ClassicoPronto(pasta)=>{
                        let events=events.clone();
                        let _=std::thread::Builder::new().name("vitrine-emulador".into()).spawn(move||{
                            let manda=|e:Event|{
                                let _=events.send(e);
                                unsafe{let _=PostMessageW(HWND(hwnd as *mut _),WM_UPDATE,windows::Win32::Foundation::WPARAM(0),windows::Win32::Foundation::LPARAM(0));}
                            };
                            let recado=crate::emulators::garantir(&pasta,&|m|manda(Event::Emulador(m))).unwrap_or_else(|e|e);
                            if let Ok(games)=crate::emulators::rescan(){manda(Event::Classics(games,Snapshot::default()));}
                            if !recado.is_empty(){crate::notificacoes::de_jogo("Clássicos",&recado);manda(Event::Emulador(recado));}
                        });
                        continue;
                    },
                    Command::ClassicosPerdidos=>{
                        let events=events.clone();
                        let _=std::thread::Builder::new().name("matrix-classicos".into()).spawn(move||{
                            crate::prioridade::abaixo_da_tela();
                            if !crate::emulators::faltando(){return;}
                            if let Ok(games)=crate::emulators::rescan(){
                                let _=events.send(Event::Classics(games,Snapshot::default()));
                                unsafe{let _=PostMessageW(HWND(hwnd as *mut _),WM_UPDATE,windows::Win32::Foundation::WPARAM(0),windows::Win32::Foundation::LPARAM(0));}
                            }
                        });
                        continue;
                    },
                    Command::Apagar(_) if fixture=>Event::Message(Page::Storage,"Teste: nada foi apagado".into()),
                    /* EM OUTRA THREAD, como os Clássicos: cem gigas ou o desinstalador de uma loja
                     * levam minutos, e as outras páginas esperam por esta fila. */
                    Command::Apagar(jogo)=>{
                        let avisar=avisar(&events,hwnd);
                        let _=std::thread::Builder::new().name("matrix-apagar".into()).spawn(move||{
                            // Uma medição que terminasse agora poria a linha de volta como estava.
                            LISTA_VEZ.fetch_add(1,std::sync::atomic::Ordering::AcqRel);
                            let fim=crate::jogos_no_disco::tirar(&jogo,&|m|avisar(Event::Message(Page::Storage,m)));
                            avisar(Event::Apagado(jogo,fim.clone()));
                            listar_jogos(avisar,Some(fim.recado));
                        });
                        continue;
                    },
                    Command::Read(Page::Storage) if !fixture=>{
                        let ja=ULTIMA.lock().unwrap_or_else(|e|e.into_inner()).clone();
                        listar_jogos(avisar(&events,hwnd),None);
                        let mut s=read(Page::Storage);
                        if let Some(v)=ja{s=com_jogos(s,&v);}else{s.message="Procurando os jogos…".into();}
                        Event::Snapshot(s)
                    },
                    Command::Audio(id) if fixture => {
                        fixture_output = id;
                        Event::Snapshot(audio_fixture(&fixture_output))
                    }
                    Command::Read(Page::Audio) if fixture => {
                        Event::Snapshot(audio_fixture(&fixture_output))
                    }
                    Command::Audio(id) => {
                        let result = crate::audio_outputs::select(&id);
                        let mut snapshot = read(Page::Audio);
                        snapshot.message = result.unwrap_or_else(|e| e);
                        Event::Snapshot(snapshot)
                    }
                    Command::Update(_) | Command::UpdateToken(_) if fixture => Event::Message(
                        Page::Updates,
                        "Teste: atualização simulada; instalação preservada".into(),
                    ),
                    Command::UpdateToken(token) => {
                        Event::Snapshot(updater.snapshot(Some(match updater.token(&token) {
                            Ok(()) => "Chave protegida pelo Windows nesta conta".into(),
                            Err(e) => e,
                        })))
                    }
                    Command::Read(Page::Updates) if !fixture => {
                        Event::Snapshot(updater.snapshot(None))
                    }
                    Command::Update(work) => {
                        let last = std::cell::RefCell::new(String::new());
                        let result = updater.run(work, |message| {
                            *last.borrow_mut() = message.clone();
                            let _ = events.send(Event::Progress(Page::Updates, message));
                            unsafe {
                                let _ = PostMessageW(
                                    HWND(hwnd as *mut _),
                                    WM_UPDATE,
                                    WPARAM(0),
                                    LPARAM(0),
                                );
                            }
                        });
                        match result {
                            Ok(true) => Event::UpdateReady,
                            Ok(false) => Event::Snapshot(updater.snapshot(Some(
                                if last.borrow().is_empty() {
                                    "Configuração atualizada".into()
                                } else {
                                    last.into_inner()
                                },
                            ))),
                            Err(e) => Event::Snapshot(updater.snapshot(Some(e))),
                        }
                    }
                    Command::Boot(_) if fixture => Event::Message(
                        Page::Boot,
                        "Teste: política de inicialização preservada".into(),
                    ),
                    Command::Boot(enable) => {
                        let result = if enable { crate::console_boot::enable() } else { crate::console_boot::restore() };
                        let mut snapshot = read(Page::Boot);
                        snapshot.message = result.unwrap_or_else(|e| e);
                        Event::Snapshot(snapshot)
                    }
                    Command::Read(page) => {
                        Event::Snapshot(if fixture { sample(page) } else { read(page) })
                    }
                    Command::Connect(_, _) if fixture => {
                        Event::Message(Page::Network, "Conexão simulada no teste".into())
                    }
                    Command::Connect(network, password) => Event::Message(
                        Page::Network,
                        crate::system_network::connect(&network, &password).unwrap_or_else(|e| e),
                    ),
                    Command::Display(_) if fixture => {
                        Event::DisplayFinished(false, "Teste: modo de tela preservado".into())
                    }
                    Command::Display(mode) => {
                        let previous = crate::display_mode::current();
                        // O supervisor é outro processo: a tela do console vai junto, senão a
                        // troca caía na principal do Windows (e a lista era da do console).
                        let tela = crate::display_mode::device_name();
                        let result = std::env::current_exe()
                            .and_then(|_p| {
                                std::process::Command::new(crate::update_store::helper())
                                    .args([
                                        "--display-preview",
                                        &mode.width.to_string(),
                                        &mode.height.to_string(),
                                        &mode.hz.to_string(),
                                    ])
                                    .args((!tela.is_empty()).then_some(tela))
                                    .creation_flags(0x08000000)
                                    .spawn()
                            })
                            .and_then(|mut child| {
                                let deadline =
                                    std::time::Instant::now() + std::time::Duration::from_secs(23);
                                loop {
                                    if let Some(status) = child.try_wait()? {
                                        break Ok(status);
                                    }
                                    if std::time::Instant::now() >= deadline {
                                        let _ = child.kill();
                                        break child.wait();
                                    }
                                    std::thread::sleep(std::time::Duration::from_millis(50));
                                }
                            });
                        let kept = matches!(result,Ok(s) if s.code()==Some(0));
                        if !kept {
                            crate::display_mode::recover();
                            if let Ok(previous) = previous {
                                let _ = crate::display_mode::apply(
                                    previous,
                                    windows::Win32::Graphics::Gdi::CDS_TYPE(0),
                                );
                            }
                        }
                        Event::DisplayFinished(
                            kept,
                            if kept {
                                "Modo de tela salvo".into()
                            } else {
                                "Modo anterior restaurado".into()
                            },
                        )
                    }
                };
                if events.send(event).is_err() {
                    break;
                }
                unsafe {
                    let _ = PostMessageW(HWND(hwnd as *mut _), WM_UPDATE, WPARAM(0), LPARAM(0));
                }
            }
            if initialized {
                unsafe {
                    windows::Win32::System::Com::CoUninitialize();
                }
            }
        });
        Self { tx, rx }
    }
    pub fn send(&self, c: Command) -> bool {
        self.tx.try_send(c).is_ok()
    }
    pub fn poll(&self) -> Option<Event> {
        self.rx.try_recv().ok()
    }
}
/// A última lista de jogos: a página volta com ela na hora, e a nova chega depois.
static ULTIMA: std::sync::Mutex<Option<Vec<crate::jogos_no_disco::Jogo>>> = std::sync::Mutex::new(None);
/// Só a última lista pedida é mostrada.
static LISTA_VEZ: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

fn avisar(events: &mpsc::Sender<Event>, hwnd: usize) -> impl Fn(Event) + Send + 'static {
    let events = events.clone();
    move |e| {
        let _ = events.send(e);
        unsafe { let _ = PostMessageW(HWND(hwnd as *mut _), WM_UPDATE, WPARAM(0), LPARAM(0)); }
    }
}

/// Os jogos depois das unidades.
fn com_jogos(mut s: Snapshot, v: &[crate::jogos_no_disco::Jogo]) -> Snapshot {
    s.rows.truncate(s.discos.len());
    s.rows.extend(v.iter().map(crate::jogos_no_disco::linha));
    s.message = format!("{} · Aperte A num jogo para apagar, ou numa unidade para baixar nela", crate::jogos_no_disco::resumo(v));
    s
}

/// Procura os jogos e os mede, longe da tela e da fila das outras páginas: a lista aparece
/// assim que é sabida, e os tamanhos que faltam chegam depois. `recado`: o que dizer no lugar do
/// texto de sempre (como terminou uma remoção).
fn listar_jogos(avisar: impl Fn(Event) + Send + 'static, recado: Option<String>) {
    use std::sync::atomic::Ordering::Acquire;
    let minha = LISTA_VEZ.fetch_add(1, std::sync::atomic::Ordering::AcqRel) + 1;
    let _ = std::thread::Builder::new().name("matrix-jogos-no-disco".into()).spawn(move || {
        crate::prioridade::abaixo_da_tela();
        let ainda = || LISTA_VEZ.load(Acquire) == minha;
        let mostrar = |v: &[crate::jogos_no_disco::Jogo]| {
            if !ainda() { return; }
            *ULTIMA.lock().unwrap_or_else(|e| e.into_inner()) = Some(v.to_vec());
            let mut s = com_jogos(read(Page::Storage), v);
            if let Some(r) = &recado { s.message = r.clone(); }
            avisar(Event::Snapshot(s));
        };
        let fontes = crate::jogos_no_disco::fontes();
        let mut v = crate::jogos_no_disco::montar(&fontes);
        crate::jogos_no_disco::lembrar_tamanhos(&mut v);
        crate::jogos_no_disco::ordenar(&mut v);
        mostrar(&v);
        if crate::jogos_no_disco::medir_todos(&mut v, &ainda) {
            crate::jogos_no_disco::ordenar(&mut v);
            mostrar(&v);
        }
        crate::jogos_no_disco::limpar_restos(&fontes.raizes);
    });
}

pub fn read(page: Page) -> Snapshot {
    let mut snapshot = Snapshot {
        page,
        ..Default::default()
    };
    match page {
        Page::Remote=>return crate::remote_play::initial_snapshot(),
        Page::Emulators=>return crate::emulators::Browser::default().run(crate::emulators::Work::Home).map(|v|v.snapshot).unwrap_or_default(),
        Page::Audio => {
            snapshot.message="Escolha onde ouvir os jogos e a mídia. Chamadas e microfone permanecem como estão.".into();
            match crate::audio_outputs::list() {
                Ok((outputs, can_switch)) => {
                    if outputs.is_empty() {
                        snapshot.message = "Nenhuma saída de áudio conectada".into();
                    } else if !can_switch {
                        snapshot.message =
                            "Troca de saída não disponível nesta versão do Windows".into();
                    }
                    snapshot.rows = outputs
                        .into_iter()
                        .map(|o| Row {
                            key: o.id.clone(),
                            label: o.name,
                            detail: if o.console && o.media {
                                "Em uso para jogos e mídia"
                            } else if o.console {
                                "Em uso para jogos"
                            } else if o.media {
                                "Em uso para mídia"
                            } else {
                                "Selecionar saída"
                            }
                            .into(),
                            action: Action::Audio(o.id),
                            enabled: can_switch,
                        })
                        .collect();
                }
                Err(e) => snapshot.message = e,
            }
        }
        Page::Updates => return crate::updater::Client::default().snapshot(None),
        Page::Boot => {
            snapshot.message = crate::console_boot::status();
            snapshot.ativo = crate::console_boot::ativo();
            snapshot.rows = vec![
                Row {
                    key: "enable-shell".into(),
                    label: "Usar o Matrix como interface desta conta".into(),
                    detail: "Substitui o desktop após login · confirmação obrigatória".into(),
                    action: Action::Boot(true),
                    enabled: true,
                },
                Row {
                    key: "restore-shell".into(),
                    label: "Restaurar interface anterior".into(),
                    detail: "Mantém jogos e arquivos; vale no próximo login".into(),
                    action: Action::Boot(false),
                    enabled: true,
                },
            ];
        }
        Page::Display => {
            let current = crate::display_mode::current().ok();
            snapshot.message = current.map_or_else(
                || "Tela principal indisponível".into(),
                |m| {
                    format!(
                        "Atual: {}. Mudanças exigem confirmação em 15 segundos.",
                        m.label()
                    )
                },
            );
            snapshot.rows = crate::display_mode::list()
                .into_iter()
                .map(|m| Row {
                    key: m.label(),
                    label: m.label(),
                    detail: if Some(m) == current {
                        "Em uso".into()
                    } else {
                        "Testar e escolher pelo controle".into()
                    },
                    action: Action::Display(m),
                    enabled: true,
                })
                .collect();
        }
        Page::Network => {
            use windows::Networking::Connectivity::*;
            snapshot.message = NetworkInformation::GetInternetConnectionProfile()
                .and_then(|p| p.GetNetworkConnectivityLevel())
                .map(|level| {
                    if level == NetworkConnectivityLevel::InternetAccess {
                        "Internet disponível"
                    } else {
                        "Rede local ou acesso limitado"
                    }
                    .to_owned()
                })
                .unwrap_or_else(|_| "Sem conexão ativa".into());
            match crate::system_network::list() {
                Ok(networks) => {
                    if networks.is_empty() {
                        snapshot
                            .message
                            .push_str(" · Nenhuma rede Wi-Fi disponível");
                    }
                    snapshot.rows = networks
                        .into_iter()
                        .map(|n| Row {
                            key: format!("{:?}:{:?}:{}", n.interface, n.ssid, n.profile),
                            label: n.name.clone(),
                            detail: format!(
                                "{} · sinal {}%{}",
                                if n.connected {
                                    "Conectado"
                                } else if n.profile.is_empty() {
                                    "Nova rede"
                                } else {
                                    "Perfil salvo"
                                },
                                n.signal,
                                if n.supported() {
                                    ""
                                } else {
                                    " · Requer configuração de autenticação"
                                }
                            ),
                            enabled: n.supported(),
                            action: Action::Network(n),
                        })
                        .collect();
                }
                Err(error) => {
                    snapshot.message.push_str(" · ");
                    snapshot.message.push_str(&error);
                }
            }
        }
        Page::Storage => unsafe {
            snapshot.message=SOBRE_UNIDADES.into();
            let mut drives = [0u16; 1024];
            let count = GetLogicalDriveStringsW(Some(&mut drives)) as usize;
            if count >= drives.len() {
                snapshot.message = "Lista de unidades indisponível".into();
                return snapshot;
            }
            for root in drives[..count].split(|&c| c == 0).filter(|s| !s.is_empty()) {
                let path = String::from_utf16_lossy(root);
                let wide: Vec<u16> = root.iter().copied().chain(Some(0)).collect();
                if ![2, 3].contains(&GetDriveTypeW(PCWSTR(wide.as_ptr()))) {
                    continue;
                }
                let (mut free, mut total) = (0, 0);
                if GetDiskFreeSpaceExW(
                    PCWSTR(wide.as_ptr()),
                    Some(&mut free),
                    Some(&mut total),
                    None,
                )
                .is_err()
                {
                    continue;
                }
                let mut name = [0u16; 256];
                let _ = GetVolumeInformationW(
                    PCWSTR(wide.as_ptr()),
                    Some(&mut name),
                    None,
                    None,
                    None,
                    None,
                );
                let label = String::from_utf16_lossy(
                    &name[..name.iter().position(|&c| c == 0).unwrap_or(name.len())],
                );
                snapshot.discos.push((free, total));
                snapshot.rows.push(Row {
                    key: path.clone(),
                    label: format!("{path}  {label}"),
                    detail: format!(
                        "{} livres de {} · Selecionar destino",
                        crate::queue::tamanho(free),
                        crate::queue::tamanho(total)
                    ),
                    action: Action::Folder(format!("{path}MatrixGames")),
                    enabled: free > 0,
                });
            }
        },
    }
    snapshot
}
pub fn draw(
    list: &mut crate::layout::QuadList,
    t: &crate::theme::Theme,
    atlas: &crate::text::Atlas,
    fonts: &crate::layout::Fonts,
    ui: &crate::layout::UiState,
    w: f32,
    h: f32,
) {
    use crate::theme::alpha;
    let s = |v: f32| v * (w / 1920.).min(h / 1080.);
    let body = atlas.font(fonts.chip);
    let small = atlas.font(fonts.micro);
    crate::settings_screen::draw_system(list, atlas, fonts, ui, w, h);
    if ui.system.pergunta() && ui.system.energia.is_none() {
        let (titulo, nota, sim) = ui.system.texto_da_pergunta();
        list.rect(0., 0., w, h, alpha(t.darker_background, 0.90), 0.);
        let left = w * 0.16;
        let top = h * 0.32;
        let width = w * 0.68;
        list.bordered(
            left,
            top,
            width,
            s(350.),
            crate::glass::CHAPA,
            crate::glass::CHAPA_ALTA,
            2.,
            s(22.),
        );
        list.text(
            body,
            left + s(40.),
            top + s(45.),
            &titulo,
            t.foreground,
        );
        for (k, linha) in nota.lines().enumerate() {
            list.text(small, left + s(40.), top + s(105. + 36. * k as f32), linha, t.muted_text);
        }
        crate::console_layout::button(
            list,
            body,
            left + s(40.),
            top + s(205.),
            width * 0.42,
            s(70.),
            "Cancelar",
            !ui.system.approve,
            true,
        );
        // Para o mouse: cada botão recebe o foco, e o clique é o A nele.
        list.alvo_foco(left + s(40.), top + s(205.), width * 0.42, s(70.), !ui.system.approve, |ui, i| ui.system.approve = i == 1, 0);
        list.alvo_foco(left + width * 0.52, top + s(205.), width * 0.42, s(70.), ui.system.approve, |ui, i| ui.system.approve = i == 1, 1);
        crate::console_layout::button(
            list,
            body,
            left + width * 0.52,
            top + s(205.),
            width * 0.42,
            s(70.),
            sim,
            ui.system.approve,
            true,
        );
    }
}

fn sample(page: Page) -> Snapshot {
    if page == Page::Updates {
        let mut s = crate::updater::Client::default()
            .snapshot(Some("Dados de teste; instalação preservada".into()));
        for row in &mut s.rows {
            row.enabled = true;
        }
        return s;
    }
    if page==Page::Emulators{return crate::emulators::Browser::default().run(crate::emulators::Work::Home).map(|v|v.snapshot).unwrap_or_default();}
    if page==Page::Remote{return crate::remote_play::fixture_snapshot();}
    if page==Page::Storage{
        const GB:u64=1<<30;
        let disco=|raiz:&str,nome:&str|Row{key:raiz.into(),label:format!("{raiz}  {nome}"),detail:"Unidade de teste · Selecionar destino".into(),action:Action::Folder(crate::session_store::directory().join("TestGames").to_string_lossy().into_owned()),enabled:true};
        return com_jogos(Snapshot{page,rows:vec![disco("C:\\","Sistema"),disco("Z:\\","Jogos")],discos:vec![(212*GB,931*GB),(1290*GB,3725*GB)],..Default::default()},&crate::jogos_no_disco::de_exemplo());
    }
    let action = match page {
        Page::Emulators=>Action::Emulator(crate::emulators::Work::Home),
        Page::Remote=>Action::Remote(crate::remote_play::Action::Refresh),
        Page::Audio => Action::Audio("fixture-tv".into()),
        Page::Updates => Action::Update(crate::updater::Work::Token),
        Page::Boot => Action::Boot(true),
        Page::Display => Action::Display(crate::display_mode::Mode {
            width: 3840,
            height: 2160,
            hz: 120,
        }),
        Page::Storage => Action::Folder(String::new()),
        Page::Network => Action::Network(crate::system_network::Network {
            interface: windows::core::GUID::zeroed(),
            ssid: b"Vitrine Fixture".to_vec(),
            name: "Rede de teste".into(),
            profile: String::new(),
            signal: 91,
            connected: false,
            auth: 7,
            cipher: 4,
            connectable: true,
        }),
    };
    Snapshot {
        page,
        message: "Dados de teste isolados; nenhuma configuração do Windows será alterada".into(),
        rows: vec![Row {
            key: "fixture".into(),
            label: page.label().into(),
            detail: "Opção de teste".into(),
            action,
            enabled: true,
        }],
        ..Default::default()
    }
}

fn audio_fixture(selected: &str) -> Snapshot {
    Snapshot {
        page: Page::Audio,
        message: "Saídas de teste; áudio real preservado".into(),
        rows: [
            ("fixture-tv", "TV · HDMI"),
            ("fixture-headset", "Headset sem fio"),
            ("fixture-speakers", "Alto-falantes"),
        ]
        .into_iter()
        .map(|(id, label)| Row {
            key: id.into(),
            label: label.into(),
            detail: if id == selected {
                "Em uso para jogos e mídia"
            } else {
                "Selecionar saída"
            }
            .into(),
            action: Action::Audio(id.into()),
            enabled: true,
        })
        .collect(),
        ..Default::default()
    }
}

/// Os discos fixos deste PC somados: bytes livres e o total.
pub fn discos_fixos() -> (u64, u64) {
    let mut drives = [0u16; 1024];
    let count = unsafe { GetLogicalDriveStringsW(Some(&mut drives)) } as usize;
    let mut soma = (0u64, 0u64);
    if count >= drives.len() { return soma; }
    for root in drives[..count].split(|&c| c == 0).filter(|s| !s.is_empty()) {
        let wide: Vec<u16> = root.iter().copied().chain(Some(0)).collect();
        let nome = PCWSTR(wide.as_ptr());
        let (mut livre, mut total) = (0u64, 0u64);
        // 3: disco fixo. O pendrive e a rede não contam.
        if unsafe { GetDriveTypeW(nome) == 3 && GetDiskFreeSpaceExW(nome, None, Some(&mut total), Some(&mut livre)).is_ok() } {
            soma = (soma.0 + livre, soma.1 + total);
        }
    }
    soma
}
