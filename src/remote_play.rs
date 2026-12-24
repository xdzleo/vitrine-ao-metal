//! Jogo remoto pelo lowlat. Rede, captura e sessão vivem fora do laço DX12.
//! O host só começa por uma ação explícita; a sessão cliente é outro processo
//! deste mesmo executável, com a credencial entregue por pipe, nunca por argv.
mod account;
mod client;
mod deps;
mod host;
mod protocol;
mod view;

use crate::system_panel::{Action as PanelAction, Page, Row, Snapshot};
use serde::{Deserialize, Serialize};
use std::{path::PathBuf, process::{Child, ChildStdin, Stdio}, sync::{atomic::{AtomicBool, AtomicU32, Ordering}, mpsc}, thread::JoinHandle, time::{Duration, Instant}};
use tokio::sync::mpsc as channel;
use zeroize::{Zeroize, Zeroizing};

const WS: &str = "wss://kessel-ws.parsec.app";
/// Este PC está transmitindo (ver `prioridade::modo`).
static TRANSMITINDO: AtomicBool = AtomicBool::new(false);
/// O processo da sessão aberta num outro PC; 0 sem nenhuma.
static CLIENTE: AtomicU32 = AtomicU32::new(0);
pub fn transmitindo() -> bool { TRANSMITINDO.load(Ordering::Relaxed) }
/// Transmitindo ou conectado a outro PC: reabrir o Tungsten derrubaria a sessão.
pub fn em_uso() -> bool { transmitindo() || CLIENTE.load(Ordering::Relaxed) != 0 }
/// A janela da sessão remota está na frente? O controle é dela, esteja em que tela estiver.
pub fn janela_na_frente() -> bool {
    let pid = CLIENTE.load(Ordering::Relaxed);
    if pid == 0 { return false; }
    let mut dono = 0u32;
    unsafe {
        use windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId};
        GetWindowThreadProcessId(GetForegroundWindow(), Some(&mut dono));
    }
    dono == pid
}

type Result<T> = std::result::Result<T, String>;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
struct Config {
    name: String,
    device_id: String,
    bitrate: u32,
    fps: u32,
    hevc: bool,
    audio: bool,
    keyboard: bool,
    mouse: bool,
    gamepad: bool,
    /// A identidade do monitor (`monitors::Monitor::id`), e não o `\\.\DISPLAY1`: esse número
    /// muda quando o PC reinicia ou uma tela é ligada, e a transmissão ia para outra tela.
    output: Option<String>,
    port: u16,
    guests: usize,
}
impl Default for Config {
    fn default() -> Self {
        Self {
            name: format!("Matrix · {}", std::env::var("COMPUTERNAME").unwrap_or_else(|_| "PC".into())),
            device_id: String::new(), bitrate: 20, fps: 60, hevc: false,
            audio: true, keyboard: true, mouse: true, gamepad: true,
            output: None, port: 9000, guests: 4,
        }
    }
}
impl Config {
    fn validate(&mut self) {
        self.bitrate = self.bitrate.clamp(5, 100);
        self.fps = if [0, 30, 60, 90, 120, 144].contains(&self.fps) { self.fps } else { 60 };
        self.port = self.port.clamp(1024, 65531);
        self.guests = self.guests.clamp(1, 4);
        self.name = self.name.chars().filter(|c| !c.is_control()).take(64).collect();
        // O nome que o app dava antes de se chamar Matrix; o que a pessoa escreveu fica.
        if let Some(pc) = self.name.strip_prefix("Tungsten · ") { self.name = format!("Matrix · {pc}"); }
        if self.name.trim().is_empty() { self.name = "Matrix".into(); }
        if self.device_id.len() != 32 || !self.device_id.bytes().all(|c| c.is_ascii_hexdigit()) {
            use rand::RngCore;
            let mut bytes = [0u8; 16]; rand::thread_rng().fill_bytes(&mut bytes);
            self.device_id = bytes.iter().map(|b| format!("{b:02x}")).collect();
        }
    }
}

/// A tela escolhida, guardada por versões antigas como `\\.\DISPLAY1`, na identidade dela.
fn tela_guardada(id: &str, telas: &[crate::monitors::Monitor]) -> String {
    telas.iter().find(|m| m.gdi.eq_ignore_ascii_case(id)).map_or_else(|| id.to_owned(), |m| m.id.clone())
}
/// O nome que o lowlat usa agora para a tela escolhida; `None` é a principal.
fn tela_para_transmitir(id: Option<&str>, telas: &[crate::monitors::Monitor]) -> Result<Option<String>> {
    let Some(id) = id else { return Ok(None) };
    crate::monitors::escolhida(telas, id).map(|i| &telas[i]).filter(|m| !m.ausente).map(|m| Some(m.gdi.clone()))
        .ok_or_else(|| "A tela escolhida foi desconectada. Selecione outra tela.".into())
}
/// A tela depois da escolhida; depois da última, a principal (`None`).
fn proxima_tela(id: Option<&str>, telas: &[crate::monitors::Monitor]) -> Option<String> {
    match id.and_then(|id| crate::monitors::escolhida(telas, id)) {
        Some(at) => telas.get(at + 1).map(|m| m.id.clone()),
        None => telas.first().map(|m| m.id.clone()),
    }
}

/// Onde a seleção fica quando a lista muda sozinha.
/* NUNCA EM CIMA DE "PERMITIR". A linha escolhida some (o pedido expirou, o convidado saiu) e
 * a seleção ia para a primeira da lista, que é onde o próximo pedido aparece: o A que a pessoa
 * já ia apertando deixava um desconhecido entrar no PC. */
pub fn selecao(antes: &[Row], depois: &[Row], sel: usize) -> usize {
    let mesma = |chave: &str| depois.iter().position(|r| r.key == chave);
    if let Some(i) = antes.get(sel).and_then(|r| mesma(&r.key)) { return i; }
    // A vizinha que continua na lista, a de baixo primeiro; o pedido de acesso não serve.
    let ficou = antes.iter().skip(sel + 1).chain(antes.iter().take(sel).rev()).filter(|r| !r.key.starts_with("approve:")).find_map(|r| mesma(&r.key));
    ficou.or_else(|| depois.iter().position(|r| !r.key.starts_with("approve:"))).unwrap_or(0)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Action {
    Login, Logout, Start, Stop, Refresh, Computers, Connect(String), ConnectId, Disconnect,
    Bitrate, Fps, Codec, Audio, Keyboard, Mouse, Gamepad, Output,
    Approve(String), Reject(String), Kick(u32),
    /// Tratadas pela tela: área de transferência.
    CopyId(String), PasteId,
    InstallGamepad,
    /// Um recado da tela (o ID foi copiado) na linha de mensagem.
    Aviso(String),
}
/// O que a pessoa precisa saber mesmo com a página do jogo remoto fechada.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Aviso {
    /// Alguém pede para entrar: tem hora para responder.
    Pedido(String),
    Texto { titulo: String, texto: String },
    /// A janela da sessão remota fechou: a dashboard volta para a frente.
    SessaoAcabou,
}
pub struct Login {
    email: String,
    password: Zeroizing<String>,
    tfa: Zeroizing<String>,
}
#[derive(Default)]
pub struct LoginForm {
    pub step: u8,
    email: String,
    password: Zeroizing<String>,
}
impl LoginForm {
    pub fn begin(&mut self) { self.cancel(); self.step = 1; }
    pub fn cancel(&mut self) { self.step = 0; self.email.clear(); self.password.zeroize(); }
    pub fn submit(&mut self, value: String) -> Option<Login> {
        match self.step {
            1 => { self.email = value.trim().to_owned(); self.step = 2; None }
            2 => { self.password = Zeroizing::new(value); self.step = 3; None }
            3 => {
                self.step = 0;
                Some(Login { email: std::mem::take(&mut self.email), password: std::mem::take(&mut self.password), tfa: Zeroizing::new(value) })
            }
            _ => None,
        }
    }
    pub fn title(&self) -> &'static str {
        match self.step { 1 => "E-mail da conta Parsec", 2 => "Senha da conta Parsec", _ => "Código de autenticação do Parsec" }
    }
    pub fn hint(&self) -> &'static str {
        match self.step { 1 => "Seu e-mail...", 2 => "Sua senha não será guardada...", _ => "Código de dois fatores; sem 2FA, confirme vazio..." }
    }
}

enum Command { Action(Action), Login(Login), Close }
pub struct Service {
    tx: channel::Sender<Command>,
    rx: mpsc::Receiver<Snapshot>,
    avisos: mpsc::Receiver<Aviso>,
    worker: Option<JoinHandle<()>>,
}
impl Service {
    /// `janela`: a do Tungsten, para a sessão abrir na mesma tela.
    pub fn start(fixture: bool, janela: isize) -> Self {
        let (tx, commands) = channel::channel(16);
        let (events, rx) = mpsc::channel();
        let (avisar, avisos) = mpsc::channel();
        let worker = std::thread::Builder::new().name("jogo-remoto".into()).spawn(move || {
            match tokio::runtime::Builder::new_current_thread().enable_all().build() {
                Ok(runtime) => {
                    runtime.block_on(Manager::new(fixture, janela, avisar).run(commands, events));
                    // Uma tarefa que não termina (o instalador do driver esperando a pessoa) não
                    // segura o fechamento do Tungsten.
                    runtime.shutdown_background();
                }
                Err(e) => { let _ = events.send(offline(format!("Não foi possível iniciar o jogo remoto: {e}"))); crate::wake::notify(); }
            }
        }).ok();
        Self { tx, rx, avisos, worker }
    }
    pub fn send(&self, action: Action) -> bool { self.tx.try_send(Command::Action(action)).is_ok() }
    pub fn login(&self, login: Login) -> bool { self.tx.try_send(Command::Login(login)).is_ok() }
    pub fn poll(&self) -> Option<Snapshot> { self.rx.try_recv().ok() }
    pub fn aviso(&self) -> Option<Aviso> { self.avisos.try_recv().ok() }
}
impl Drop for Service {
    fn drop(&mut self) {
        // Close is queued even if the bounded action queue is full.
        let _ = self.tx.blocking_send(Command::Close);
        if let Some(worker) = self.worker.take() { let _ = worker.join(); }
    }
}

fn directory() -> PathBuf { crate::session_store::directory().join("remote-play") }
fn row(key: impl Into<String>, label: impl Into<String>, detail: impl Into<String>, action: Action, enabled: bool) -> Row {
    Row { key: key.into(), label: label.into(), detail: detail.into(), action: PanelAction::Remote(action), enabled }
}
fn offline(message: String) -> Snapshot {
    Snapshot { page: Page::Remote, message, rows: vec![row("login", "Entrar no Parsec", "Use sua conta para transmitir este PC e acessar outros computadores.", Action::Login, true)], ..Default::default() }
}
pub fn initial_snapshot() -> Snapshot { offline("Jogue neste PC ou conecte a outro computador com o lowlat.".into()) }
pub fn fixture_snapshot() -> Snapshot {
    let mut m = Manager::new(true, 0, mpsc::channel().0);
    m.status = "Teste isolado: transmissão, rede e entrada física desligadas.".into();
    m.snapshot()
}

#[derive(Clone, Debug)]
struct Guest {
    number: u32,
    name: String,
    latency: f32,
    /// A sessão está de pé (senão, ainda procura o caminho).
    connected: bool,
}
#[derive(Clone, Debug)]
struct Pending { id: String, name: String }
enum HostEvent { Connecting, Online, Retrying, People(Vec<Guest>, Vec<Pending>), Stopped(Result<()>), Installed(Result<bool>),
    Entrou(Result<account::Account>), Saiu(Result<()>), Lista(Result<Vec<account::Computer>>) }
/// O que está sendo pedido ao Parsec agora, fora do laço: a resposta pode levar vinte segundos,
/// e "Permitir", "Parar" e fechar o Tungsten não esperam por ela.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Pedindo { Conta, Lista }

/// A sessão aberta num outro PC. Enquanto `vida` existir, ela continua (ver `client::main`).
struct Sessao { child: Child, vida: Option<ChildStdin> }
impl Sessao {
    /// Pede para ela se despedir (sem isto o outro PC guardava o lugar, e as teclas apertadas,
    /// por uns dois minutos) e só mata a que não terminar.
    async fn encerrar(mut self) {
        self.vida.take();
        let limite = Instant::now() + Duration::from_secs(3);
        while Instant::now() < limite {
            if !matches!(self.child.try_wait(), Ok(None)) { return; }
            tokio::time::sleep(Duration::from_millis(40)).await;
        }
        let _ = self.child.kill(); let _ = self.child.wait();
    }
}
/// O motivo que a sessão deixou escrito ao terminar.
fn motivo_no_registro(log: &str) -> Option<String> {
    log.lines().rev().find_map(|l| l.trim().strip_prefix("jogo remoto: ")).map(|m| m.trim().to_owned()).filter(|m| !m.is_empty())
}
/// As duas telas são a mesma? Publicar só o que mudou deixa a dashboard em repouso.
fn igual(a: &Snapshot, b: &Snapshot) -> bool {
    a.message == b.message && a.rows.len() == b.rows.len()
        && a.rows.iter().zip(&b.rows).all(|(a, b)| a.key == b.key && a.label == b.label && a.detail == b.detail && a.enabled == b.enabled)
}

struct Manager {
    fixture: bool,
    config: Config,
    account: Option<account::Account>,
    status: String,
    host: Option<host::Handle>,
    stopping: bool,
    guests: Vec<Guest>,
    pending: Vec<Pending>,
    computers: Vec<account::Computer>,
    client: Option<Sessao>,
    installing: bool,
    vigem: bool,
    pedindo: Option<Pedindo>,
    janela: isize,
    avisos: mpsc::Sender<Aviso>,
    publicado: Option<Snapshot>,
    /// O nome da tela escolhida, lido quando ela muda (a lista de monitores não é de graça).
    tela: String,
}
impl Manager {
    fn new(fixture: bool, janela: isize, avisos: mpsc::Sender<Aviso>) -> Self {
        let mut config = if fixture { Config::default() } else {
            crate::update_store::read_bounded(&directory().join("config.json"), 16384)
                .ok().and_then(|s| serde_json::from_slice(&s).ok()).unwrap_or_default()
        };
        config.validate();
        let telas = if fixture { Vec::new() } else { crate::monitors::list() };
        config.output = config.output.take().map(|id| tela_guardada(&id, &telas));
        let tela = nome_da_tela(config.output.as_deref(), &telas);
        let saved = if fixture { Ok(None) } else { account::load() };
        let status = match &saved {
            Err(_) => "A sessão salva não abriu. Entre novamente na sua conta Parsec.".into(),
            Ok(Some(_)) => "Transmissão desligada. Escolha iniciar ou conectar a outro PC.".into(),
            Ok(None) => "Entre na sua conta Parsec para transmitir e conectar a outros PCs.".into(),
        };
        Self { fixture, config, account: saved.ok().flatten(), status, host: None, stopping: false,
            guests: Vec::new(), pending: Vec::new(), computers: Vec::new(), client: None,
            installing: false, vigem: !fixture && deps::vigem_installed(),
            pedindo: None, janela, avisos, publicado: None, tela }
    }
    fn conectados(&self) -> usize { self.guests.iter().filter(|g| g.connected).count() }
    fn disponivel(&self) -> String { format!("{} disponível no Parsec. {} convidado(s) conectado(s).", self.config.name, self.conectados()) }
    fn avisar(&self, aviso: Aviso) { let _ = self.avisos.send(aviso); }
    fn snapshot(&self) -> Snapshot {
        let active = self.host.is_some();
        let signed = self.account.is_some();
        let editable = !active && self.client.is_none();
        let conta = self.pedindo == Some(Pedindo::Conta);
        let livre = self.pedindo.is_none();
        let mut rows = vec![
            row("login", self.account.as_ref().map_or("Entrar no Parsec".into(), |a| format!("Conta: {}", a.name)), "E-mail, senha e código de dois fatores. Só a sessão fica guardada, protegida pelo Windows.", Action::Login, editable && livre),
            row("host", if active { "Parar transmissão" } else { "Transmitir este PC" },
                format!("{} · UDP {} a {} · até {} convidados", self.config.name, self.config.port, self.config.port + 3, self.config.guests),
                if active { Action::Stop } else { Action::Start }, signed && !conta && !self.stopping && self.client.is_none()),
            row("connect-copied", "Conectar ao ID copiado", "Copie o ID que o seu amigo mandou e escolha esta opção.", Action::PasteId, signed && !conta && self.client.is_none() && !active),
            row("computers", "Computadores da conta", "Atualiza a lista de PCs disponíveis no Parsec.", Action::Computers, signed && livre && self.client.is_none()),
            row("connect", "Conectar pelo ID do computador", "Digite o peer ID do outro PC. A sessão abre em uma janela nativa do Matrix.", Action::ConnectId, signed && !conta && self.client.is_none() && !active),
        ];
        if let Some(peer) = self.account.as_ref().and_then(|a| a.peer.clone()) {
            rows.insert(2, row("my-id", format!("ID deste PC: {peer}"), "Copia o ID. Mande para quem vai se conectar; você aprova cada pedido aqui.", Action::CopyId(peer), true));
        }
        if self.client.is_some() { rows.insert(0, row("disconnect", "Desconectar do outro PC", "Fecha somente a sessão remota aberta pelo Matrix.", Action::Disconnect, true)); }
        for pending in self.pending.iter().take(4) {
            rows.insert(0, row(format!("reject:{}", pending.id), format!("Recusar {}", pending.name), "A pessoa não terá acesso a este PC.", Action::Reject(pending.id.clone()), true));
            rows.insert(0, row(format!("approve:{}", pending.id), format!("Permitir {}", pending.name), "Compartilha tela, som e as entradas habilitadas abaixo durante esta sessão.", Action::Approve(pending.id.clone()), true));
        }
        for guest in &self.guests {
            rows.push(row(format!("guest:{}", guest.number), format!("Desconectar {}", guest.name), if guest.connected { format!("Conectado · ida e volta {:.1} ms", guest.latency) } else { "Conectando…".into() }, Action::Kick(guest.number), true));
        }
        for pc in &self.computers {
            rows.push(row(format!("pc:{}", pc.peer), format!("Conectar a {}", pc.name), format!("ID {}", pc.peer), Action::Connect(pc.peer.clone()), !conta && !active && self.client.is_none()));
        }
        let on = |v| if v { "Ligado" } else { "Desligado" };
        rows.extend([
            row("bitrate", format!("Qualidade: {} Mb/s", self.config.bitrate), "A confirma a próxima taxa: 10, 20, 30, 50, 100 Mb/s. Pare a transmissão para alterar.", Action::Bitrate, editable),
            row("fps", if self.config.fps == 0 { "Quadros: acompanhar a tela".into() } else { format!("Quadros: {} FPS", self.config.fps) }, "30, 60, 90, 120, 144 FPS ou acompanhar a tela.", Action::Fps, editable),
            row("codec", format!("Vídeo: {}", if self.config.hevc { "HEVC" } else { "H.264" }), "H.264 prioriza compatibilidade; HEVC exige suporte no outro PC.", Action::Codec, editable),
            row("audio", format!("Som do PC: {}", on(self.config.audio)), "Transmite o áudio da saída padrão sem silenciar o som local.", Action::Audio, editable),
            row("keyboard", format!("Teclado remoto: {}", on(self.config.keyboard)), "Permite as teclas que a conta do convidado está autorizada a enviar.", Action::Keyboard, editable),
            row("mouse", format!("Mouse remoto: {}", on(self.config.mouse)), "Permite o mouse que a conta do convidado está autorizada a enviar.", Action::Mouse, editable),
            row("gamepad", format!("Controle remoto: {}", on(self.config.gamepad)), if self.vigem { "Controles dos convidados aparecem como controles de Xbox neste PC." } else { "Sem o ViGEmBus, controles dos convidados são recusados. Instale abaixo." }, Action::Gamepad, editable),
            row("vigem", if self.installing { "Instalando ViGEmBus…".into() } else if self.vigem { "ViGEmBus instalado".to_owned() } else { "Instalar ViGEmBus (controles)".into() },
                "Driver oficial da Nefarius, v1.22.0, conferido por SHA-256. O Windows pede permissão de administrador.", Action::InstallGamepad, !self.vigem && !self.installing),
            row("output", format!("Tela: {}", self.tela), "A percorre as telas conectadas. Compartilha apenas a tela escolhida.", Action::Output, editable),
        ]);
        if signed { rows.push(row("logout", "Sair da conta Parsec", "Revoga a sessão e apaga a credencial local. Pare as conexões antes.", Action::Logout, editable && livre)); }
        Snapshot { page: Page::Remote, rows, message: self.status.clone(), ..Default::default() }
    }
    fn publish(&mut self, events: &mpsc::Sender<Snapshot>) {
        let agora = self.snapshot();
        if self.publicado.as_ref().is_some_and(|p| igual(p, &agora)) { return; }
        let _ = events.send(agora.clone()); self.publicado = Some(agora);
        crate::wake::notify();
    }
    /// Diz ao resto do Tungsten que há transmissão ou sessão (`transmitindo`, `em_uso`).
    fn marcar(&self) {
        TRANSMITINDO.store(self.host.is_some(), Ordering::Relaxed);
        CLIENTE.store(self.client.as_ref().map_or(0, |c| c.child.id()), Ordering::Relaxed);
    }
    fn save_config(&self) -> Result<()> {
        if self.fixture { return Ok(()); }
        std::fs::create_dir_all(directory()).map_err(|e| e.to_string())?;
        crate::update_store::atomic(&directory().join("config.json"), &serde_json::to_vec_pretty(&self.config).map_err(|e| e.to_string())?)
    }
    async fn run(mut self, mut commands: channel::Receiver<Command>, events: mpsc::Sender<Snapshot>) {
        let (host_tx, mut host_events) = channel::unbounded_channel();
        self.publish(&events);
        loop {
            tokio::select! {
                command = commands.recv() => match command {
                    Some(Command::Action(action)) => {
                        if let Err(error) = self.action(action, &host_tx).await { self.status = error; }
                    }
                    Some(Command::Login(login)) => {
                        if self.host.is_some() || self.client.is_some() { self.status = "Pare as conexões antes de trocar de conta.".into(); }
                        else if self.fixture { self.status = "Teste: login não enviado.".into(); }
                        else if self.pedindo.is_some() { self.status = "O Parsec ainda está respondendo ao pedido anterior.".into(); }
                        else {
                            self.pedindo = Some(Pedindo::Conta); self.status = "Entrando no Parsec…".into();
                            let tx = host_tx.clone();
                            tokio::spawn(async move { let _ = tx.send(HostEvent::Entrou(account::login(login).await)); });
                        }
                    }
                    Some(Command::Close) | None => break,
                },
                Some(event) = host_events.recv() => self.evento(event),
                _ = tokio::time::sleep(Duration::from_millis(500)), if self.client.is_some() => {
                    if let Some(Ok(Some(code))) = self.client.as_mut().map(|c| c.child.try_wait()) {
                        self.client.take();
                        let motivo = std::fs::read(directory().join("client.log")).ok().and_then(|b| motivo_no_registro(&String::from_utf8_lossy(&b)));
                        self.status = if code.success() { "Sessão remota encerrada.".into() } else { motivo.unwrap_or_else(|| format!("A sessão remota fechou por uma falha ({code}).")) };
                        self.avisar(Aviso::SessaoAcabou);
                    }
                }
            }
            self.marcar();
            self.publish(&events);
        }
        if let Some(host) = self.host.take() { host.close().await; }
        if let Some(sessao) = self.client.take() { sessao.encerrar().await; }
        self.marcar();
    }
    /// O que chegou das tarefas: a transmissão, o instalador e as respostas do Parsec.
    fn evento(&mut self, event: HostEvent) {
        match event {
            HostEvent::Connecting => self.status = "Conectando o host ao Parsec…".into(),
            HostEvent::Online => self.status = self.disponivel(),
            HostEvent::Retrying => self.status = "Sinalização indisponível; tentando novamente. Sessões já conectadas continuam.".into(),
            HostEvent::People(guests, pending) => {
                let antes = self.conectados();
                for novo in pending.iter().filter(|p| !self.pending.iter().any(|v| v.id == p.id)) { self.avisar(Aviso::Pedido(novo.name.clone())); }
                for g in guests.iter().filter(|g| g.connected && !self.guests.iter().any(|v| v.number == g.number && v.name == g.name && v.connected)) {
                    self.avisar(Aviso::Texto { titulo: format!("{} entrou neste PC", g.name), texto: "Está vendo a tela pelo jogo remoto.".into() });
                }
                self.guests = guests; self.pending = pending;
                // A linha de status dizia "0 convidado(s)" para sempre: só era escrita ao ficar disponível.
                if self.conectados() != antes && self.host.is_some() && !self.stopping { self.status = self.disponivel(); }
            }
            HostEvent::Installed(result) => {
                self.installing = false; self.vigem = deps::vigem_installed();
                self.status = match result {
                    Ok(true) => "ViGEmBus instalado. Reinicie o Windows para concluir.".into(),
                    Ok(false) => "ViGEmBus pronto: controles dos convidados funcionam neste PC.".into(),
                    Err(error) => error,
                };
            }
            HostEvent::Stopped(result) => {
                self.host.take(); self.stopping = false; self.guests.clear(); self.pending.clear();
                if let Err(erro) = &result { self.avisar(Aviso::Texto { titulo: "A transmissão parou".into(), texto: erro.clone() }); }
                self.status = result.err().unwrap_or_else(|| "Transmissão encerrada.".into());
            }
            HostEvent::Entrou(result) => {
                self.pedindo = None;
                match result {
                    // Os computadores da lista eram da conta de antes.
                    Ok(account) => { self.account = Some(account); self.computers.clear(); self.status = "Conta conectada. A transmissão continua desligada.".into(); }
                    Err(error) => self.status = error,
                }
            }
            HostEvent::Saiu(result) => {
                self.pedindo = None;
                match result {
                    Ok(()) => { self.account.take(); self.computers.clear(); self.status = "Conta desconectada.".into(); }
                    Err(error) => self.status = error,
                }
            }
            HostEvent::Lista(result) => {
                self.pedindo = None;
                match result {
                    Ok(mut computers) => {
                        // Este PC também está na lista da conta: conectar a si mesmo não existe.
                        let meu = self.account.as_ref().and_then(|a| a.peer.clone());
                        computers.retain(|pc| Some(&pc.peer) != meu.as_ref());
                        self.computers = computers;
                        self.status = format!("{} computador(es) disponível(is).", self.computers.len());
                    }
                    Err(error) => self.status = error,
                }
            }
        }
    }
    async fn action(&mut self, action: Action, host_events: &channel::UnboundedSender<HostEvent>) -> Result<()> {
        if self.fixture { self.status = "Teste isolado: nenhuma conexão ou configuração foi alterada.".into(); return Ok(()); }
        match action {
            Action::Refresh => {}
            Action::Aviso(texto) => self.status = texto,
            Action::Start => {
                if self.host.is_some() || self.client.is_some() { return Err("Já existe uma conexão ativa.".into()); }
                if self.pedindo == Some(Pedindo::Conta) { return Err("Espere a troca de conta terminar.".into()); }
                let account = self.account.as_ref().ok_or("Entre na sua conta Parsec primeiro.")?;
                self.save_config()?;
                let mut config = self.config.clone();
                config.output = tela_para_transmitir(config.output.as_deref(), &crate::monitors::list())?;
                self.host = Some(host::Handle::start(config, account.token.clone(), host_events.clone()));
                self.status = "Iniciando a transmissão…".into();
            }
            Action::Stop => {
                if let Some(host) = &self.host { host.send(host::Command::Stop)?; self.stopping = true; self.status = "Encerrando a transmissão…".into(); }
            }
            Action::Approve(id) => if let Some(host) = &self.host { host.send(host::Command::Approve(id))?; },
            Action::Reject(id) => if let Some(host) = &self.host { host.send(host::Command::Reject(id))?; },
            Action::Kick(number) => if let Some(host) = &self.host { host.send(host::Command::Kick(number))?; },
            Action::Computers => {
                let account = self.account.as_ref().ok_or("Entre na sua conta Parsec primeiro.")?;
                if self.pedindo.is_some() { return Err("O Parsec ainda está respondendo ao pedido anterior.".into()); }
                let (token, tx) = (account.token.clone(), host_events.clone());
                self.pedindo = Some(Pedindo::Lista); self.status = "Buscando os computadores da conta…".into();
                tokio::spawn(async move { let _ = tx.send(HostEvent::Lista(account::computers(&token).await)); });
            }
            Action::Connect(peer) => self.connect(&peer)?,
            Action::Disconnect => if let Some(sessao) = self.client.take() {
                sessao.encerrar().await; self.status = "Sessão remota encerrada.".into(); self.avisar(Aviso::SessaoAcabou);
            },
            Action::Logout => {
                if self.host.is_some() || self.client.is_some() { return Err("Pare as conexões antes de sair da conta.".into()); }
                if self.pedindo.is_some() { return Err("O Parsec ainda está respondendo ao pedido anterior.".into()); }
                let Some(account) = &self.account else { return Ok(()) };
                let (token, tx) = (account.token.clone(), host_events.clone());
                self.pedindo = Some(Pedindo::Conta); self.status = "Saindo da conta…".into();
                tokio::spawn(async move { let _ = tx.send(HostEvent::Saiu(account::logout(&token).await)); });
            }
            Action::InstallGamepad => {
                if self.installing || self.vigem { return Ok(()); }
                self.installing = true; self.status = "Baixando o ViGEmBus…".into();
                let events = host_events.clone();
                tokio::spawn(async move { let _ = events.send(HostEvent::Installed(deps::install_vigem().await)); });
            }
            Action::Login | Action::ConnectId | Action::CopyId(_) | Action::PasteId => {}
            action => {
                if self.host.is_some() || self.client.is_some() { return Err("Pare as conexões antes de alterar a configuração.".into()); }
                let previous = self.config.clone();
                match action {
                    Action::Bitrate => self.config.bitrate = next(&[10,20,30,50,100], self.config.bitrate),
                    Action::Fps => self.config.fps = next(&[30,60,90,120,144,0], self.config.fps),
                    Action::Codec => self.config.hevc = !self.config.hevc,
                    Action::Audio => self.config.audio = !self.config.audio,
                    Action::Keyboard => self.config.keyboard = !self.config.keyboard,
                    Action::Mouse => self.config.mouse = !self.config.mouse,
                    Action::Gamepad => self.config.gamepad = !self.config.gamepad,
                    Action::Output => {
                        let telas = crate::monitors::list();
                        self.config.output = proxima_tela(self.config.output.as_deref(), &telas);
                        self.tela = nome_da_tela(self.config.output.as_deref(), &telas);
                    }
                    _ => return Ok(()),
                }
                if let Err(error) = self.save_config() { self.tela = nome_da_tela(previous.output.as_deref(), &crate::monitors::list()); self.config = previous; return Err(error); }
                self.status = "Configuração salva para a próxima conexão.".into();
            }
        }
        Ok(())
    }
    fn connect(&mut self, peer: &str) -> Result<()> {
        use std::{io::Write, os::windows::process::CommandExt};
        if self.host.is_some() || self.client.is_some() { return Err("Pare a conexão atual antes de abrir outra.".into()); }
        let peer = peer.trim();
        if !valid_peer(peer) { return Err("ID de computador inválido.".into()); }
        let account = self.account.as_ref().ok_or("Entre na sua conta Parsec primeiro.")?;
        if self.pedindo == Some(Pedindo::Conta) { return Err("Espere a troca de conta terminar.".into()); }
        if account.peer.as_deref() == Some(peer) { return Err("Este é o ID deste PC. Peça o ID do outro computador.".into()); }
        let tela = centro_da_janela(self.janela);
        std::fs::create_dir_all(directory()).map_err(|e| e.to_string())?;
        let log = std::fs::File::create(directory().join("client.log")).map_err(|e| e.to_string())?;
        let mut request = Zeroizing::new(serde_json::to_string(&client::Request { session: account.token.to_string(), peer: peer.into(), hevc: self.config.hevc, tela }).map_err(|e| e.to_string())?);
        request.push('\n');
        // A dashboard tranca a frente (`foco_trava`): sem isto a sessão abria atrás dela.
        crate::foco_trava::liberar();
        let mut child = std::process::Command::new(std::env::current_exe().map_err(|e| e.to_string())?)
            .arg("--remote-client").stdin(Stdio::piped()).stdout(Stdio::null()).stderr(log).creation_flags(0x08000000)
            .spawn().map_err(|e| format!("Não foi possível abrir a sessão: {e}"))?;
        unsafe { let _ = windows::Win32::UI::WindowsAndMessaging::AllowSetForegroundWindow(child.id()); }
        let sent = child.stdin.take().ok_or("Pipe do cliente indisponível".to_owned()).and_then(|mut input| input.write_all(request.as_bytes()).and_then(|()| input.flush()).map(|()| input).map_err(|e| e.to_string()));
        let vida = match sent { Ok(vida) => Some(vida), Err(error) => { let _ = child.kill(); let _ = child.wait(); return Err(error); } };
        self.client = Some(Sessao { child, vida });
        self.status = format!("Sessão com {peer} aberta. Para sair, segure View + Menu por 1 segundo ou use Alt+F4; Ctrl+Shift+F alterna a tela cheia.");
        Ok(())
    }
}
/// O nome da tela que será transmitida, para a linha dela.
fn nome_da_tela(id: Option<&str>, telas: &[crate::monitors::Monitor]) -> String {
    match id {
        None => "principal".into(),
        Some(id) => crate::monitors::escolhida(telas, id).map_or_else(|| "desconectada".into(), |i| telas[i].name.clone()),
    }
}
/// Um ponto da tela em que a janela está; (0, 0), que é a principal, sem ela.
fn centro_da_janela(janela: isize) -> (i32, i32) {
    let mut r = windows::Win32::Foundation::RECT::default();
    let lida = janela != 0 && unsafe { windows::Win32::UI::WindowsAndMessaging::GetWindowRect(windows::Win32::Foundation::HWND(janela as *mut _), &mut r) }.is_ok();
    if lida { ((r.left + r.right) / 2, (r.top + r.bottom) / 2) } else { (0, 0) }
}
fn next(values: &[u32], current: u32) -> u32 { values[(values.iter().position(|v| *v == current).unwrap_or(0) + 1) % values.len()] }
fn valid_peer(peer: &str) -> bool { !peer.is_empty() && peer.len() <= 128 && peer.bytes().all(|b| b.is_ascii_alphanumeric() || b"-_:".contains(&b)) }

/// Chamado antes de inicializar o painel; não abre uma segunda Vitrine.
pub fn client_main() -> Result<()> { client::main() }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn config_is_bounded_and_identity_survives_normalization() {
        let mut c = Config { bitrate: 0, fps: u32::MAX, port: u16::MAX, guests: usize::MAX, ..Default::default() };
        c.validate(); let id = c.device_id.clone(); c.validate();
        assert_eq!((c.bitrate,c.fps,c.port,c.guests), (5,60,65531,4)); assert_eq!(id,c.device_id);
    }
    fn gerente() -> (Manager, mpsc::Receiver<Aviso>) { let (tx, rx) = mpsc::channel(); (Manager::new(true, 0, tx), rx) }
    fn linhas(chaves: &[&str]) -> Vec<Row> { chaves.iter().map(|k| row(*k, *k, "", Action::Refresh, true)).collect() }
    fn tela(id: &str, gdi: &str) -> crate::monitors::Monitor {
        crate::monitors::Monitor { id: id.into(), name: format!("Tela {id}"), gdi: gdi.into(), rect: Default::default(), hz: 60, primary: false, ausente: false, iguais: Vec::new() }
    }
    #[test]
    fn a_selecao_nunca_cai_em_permitir() {
        let antes = linhas(&["approve:1","reject:1","login","host"]);
        // O pedido expirou com a seleção em "Recusar", e outro chegou no lugar.
        let depois = linhas(&["approve:2","reject:2","login","host"]);
        assert_eq!(selecao(&antes, &depois, 1), 2, "a vizinha que ficou, e não o pedido novo");
        assert_eq!(selecao(&antes, &depois, 0), 2);
        assert_eq!(selecao(&antes, &depois, 3), 3, "a mesma linha, onde ela estiver");
        assert_eq!(selecao(&linhas(&["a"]), &linhas(&["approve:2","reject:2"]), 0), 1);
        assert_eq!(selecao(&[], &linhas(&["login","host"]), 0), 0);
        assert_eq!(selecao(&antes, &[], 2), 0);
    }
    #[test]
    fn a_tela_escolhida_e_a_mesma_depois_de_reiniciar() {
        let hoje = [tela("TV", r"\\.\DISPLAY1"), tela("MESA", r"\\.\DISPLAY2")];
        assert_eq!(tela_guardada(r"\\.\DISPLAY2", &hoje), "MESA", "a escolha das versões antigas vira a identidade");
        assert_eq!(tela_guardada("MESA", &hoje), "MESA");
        // O Windows trocou os números.
        let amanha = [tela("MESA", r"\\.\DISPLAY1"), tela("TV", r"\\.\DISPLAY2")];
        assert_eq!(tela_para_transmitir(Some("MESA"), &amanha).unwrap().as_deref(), Some(r"\\.\DISPLAY1"));
        assert_eq!(tela_para_transmitir(None, &amanha).unwrap(), None);
        assert!(tela_para_transmitir(Some("SUMIU"), &amanha).is_err());
        assert_eq!(proxima_tela(None, &hoje).as_deref(), Some("TV"));
        assert_eq!(proxima_tela(Some("TV"), &hoje).as_deref(), Some("MESA"));
        assert_eq!(proxima_tela(Some("MESA"), &hoje), None, "depois da última, a principal");
        assert_eq!((nome_da_tela(None, &hoje), nome_da_tela(Some("SUMIU"), &hoje)), ("principal".into(), "desconectada".into()));
    }
    #[test]
    fn o_pedido_de_acesso_avisa_uma_vez_e_quem_ainda_conecta_nao_conta() {
        let (mut m, avisos) = gerente();
        let pessoas = |connected| vec![Guest { number: 1, name: "Bia".into(), latency: 0., connected }];
        let pedido = || vec![Pending { id: "x".into(), name: "Ana".into() }];
        m.evento(HostEvent::People(pessoas(false), pedido()));
        m.evento(HostEvent::People(pessoas(false), pedido()));
        assert_eq!(avisos.try_iter().collect::<Vec<_>>(), [Aviso::Pedido("Ana".into())]);
        assert_eq!(m.conectados(), 0);
        assert!(m.snapshot().rows.iter().any(|r| r.key == "guest:1" && r.detail == "Conectando…"));
        m.evento(HostEvent::People(pessoas(true), Vec::new()));
        assert_eq!(m.conectados(), 1);
        assert!(matches!(&avisos.try_iter().collect::<Vec<_>>()[..], [Aviso::Texto { titulo, .. }] if titulo.contains("Bia")));
        m.evento(HostEvent::Stopped(Err("caiu".into())));
        assert_eq!(m.status, "caiu"); assert_eq!(avisos.try_iter().count(), 1);
    }
    #[test]
    fn trocar_de_conta_esquece_os_computadores_da_outra() {
        let (mut m, _avisos) = gerente();
        let pc = |p: &str| account::Computer { peer: p.into(), name: p.into() };
        m.account = Some(account::Account { token: Zeroizing::new("t".into()), name: "a".into(), peer: Some("eu".into()) });
        m.pedindo = Some(Pedindo::Lista);
        m.evento(HostEvent::Lista(Ok(vec![pc("eu"), pc("sala")])));
        assert_eq!(m.computers.iter().map(|c| c.peer.as_str()).collect::<Vec<_>>(), ["sala"], "este PC não entra na própria lista");
        assert!(m.connect("eu").unwrap_err().contains("deste PC"));
        m.pedindo = Some(Pedindo::Conta);
        assert!(m.snapshot().rows.iter().filter(|r| ["login","host","logout","pc:sala"].contains(&r.key.as_str())).all(|r| !r.enabled));
        m.evento(HostEvent::Entrou(Ok(account::Account { token: Zeroizing::new("t2".into()), name: "b".into(), peer: None })));
        assert!(m.computers.is_empty() && m.pedindo.is_none());
    }
    #[test]
    fn a_tela_so_e_publicada_quando_muda() {
        let (mut m, _avisos) = gerente();
        let (tx, rx) = mpsc::channel();
        m.publish(&tx); m.publish(&tx);
        assert_eq!(rx.try_iter().count(), 1);
        m.status = "outra".into(); m.publish(&tx);
        assert_eq!(rx.try_iter().count(), 1);
    }
    #[test]
    fn o_motivo_da_sessao_vem_do_registro() {
        assert_eq!(motivo_no_registro("remote-audio: x\r\njogo remoto: O outro PC recusou.\r\n").as_deref(), Some("O outro PC recusou."));
        assert_eq!(motivo_no_registro("nada\n"), None);
    }
    /// Uma sessão que lê o pipe até o fim termina sozinha; a que não liga é morta no prazo.
    #[test]
    fn a_sessao_termina_quando_o_pipe_fecha() {
        let abrir = |programa: &str, args: &[&str]| {
            use std::os::windows::process::CommandExt;
            let mut child = std::process::Command::new(programa).args(args).stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::null()).creation_flags(0x08000000).spawn().unwrap();
            let vida = child.stdin.take(); Sessao { child, vida }
        };
        tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap().block_on(async {
            let t = Instant::now();
            abrir("findstr", &["x"]).encerrar().await;
            assert!(t.elapsed() < Duration::from_millis(2500), "saiu sozinha, sem esperar o prazo");
            let t = Instant::now();
            abrir("ping", &["-n", "30", "127.0.0.1"]).encerrar().await;
            assert!(t.elapsed() < Duration::from_secs(8));
        });
    }
    #[test]
    fn login_cancel_drops_password_and_second_factor_is_optional() {
        let mut form = LoginForm::default(); form.begin(); form.submit("a@example.com".into()); form.submit("secret".into());
        form.cancel(); assert!(form.password.is_empty()); assert_eq!(form.step,0);
        form.begin(); form.submit("a@example.com".into()); form.submit("secret".into());
        let login = form.submit(String::new()).unwrap(); assert!(login.tfa.is_empty()); assert_eq!(form.step,0); assert!(form.password.is_empty());
    }
    #[test]
    fn fixture_does_not_advertise_a_live_host_and_peers_are_not_commands() {
        let snapshot = fixture_snapshot();
        assert!(!snapshot.rows.iter().any(|r| r.enabled && matches!(r.action, PanelAction::Remote(Action::Stop))));
        assert!(valid_peer("host-a_123")); assert!(!valid_peer("https://host/?token=bad")); assert!(!valid_peer("host\n--flag"));
    }
}
