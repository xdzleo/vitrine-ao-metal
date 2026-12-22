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
use std::{path::PathBuf, process::{Child, Stdio}, sync::mpsc, thread::JoinHandle};
use tokio::sync::mpsc as channel;
use zeroize::{Zeroize, Zeroizing};

const WS: &str = "wss://kessel-ws.parsec.app";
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
    output: Option<String>,
    port: u16,
    guests: usize,
}
impl Default for Config {
    fn default() -> Self {
        Self {
            name: format!("Tungsten · {}", std::env::var("COMPUTERNAME").unwrap_or_else(|_| "PC".into())),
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
        if self.name.trim().is_empty() { self.name = "Vitrine".into(); }
        if self.device_id.len() != 32 || !self.device_id.bytes().all(|c| c.is_ascii_hexdigit()) {
            use rand::RngCore;
            let mut bytes = [0u8; 16]; rand::thread_rng().fill_bytes(&mut bytes);
            self.device_id = bytes.iter().map(|b| format!("{b:02x}")).collect();
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Action {
    Login, Logout, Start, Stop, Refresh, Computers, Connect(String), ConnectId, Disconnect,
    Bitrate, Fps, Codec, Audio, Keyboard, Mouse, Gamepad, Output,
    Approve(String), Reject(String), Kick(u32),
    /// Tratadas pela tela: área de transferência.
    CopyId(String), PasteId,
    InstallGamepad,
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
    worker: Option<JoinHandle<()>>,
}
impl Service {
    pub fn start(fixture: bool) -> Self {
        let (tx, commands) = channel::channel(16);
        let (events, rx) = mpsc::channel();
        let worker = std::thread::Builder::new().name("jogo-remoto".into()).spawn(move || {
            match tokio::runtime::Builder::new_current_thread().enable_all().build() {
                Ok(runtime) => runtime.block_on(Manager::new(fixture).run(commands, events)),
                Err(e) => { let _ = events.send(offline(format!("Não foi possível iniciar o jogo remoto: {e}"))); crate::wake::notify(); }
            }
        }).ok();
        Self { tx, rx, worker }
    }
    pub fn send(&self, action: Action) -> bool { self.tx.try_send(Command::Action(action)).is_ok() }
    pub fn login(&self, login: Login) -> bool { self.tx.try_send(Command::Login(login)).is_ok() }
    pub fn poll(&self) -> Option<Snapshot> { self.rx.try_recv().ok() }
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
    let mut m = Manager::new(true);
    m.status = "Teste isolado: transmissão, rede e entrada física desligadas.".into();
    m.snapshot()
}

#[derive(Clone, Debug)]
struct Guest { number: u32, name: String, latency: f32 }
#[derive(Clone, Debug)]
struct Pending { id: String, name: String }
enum HostEvent { Connecting, Online, Retrying, People(Vec<Guest>, Vec<Pending>), Stopped(Result<()>), Installed(Result<bool>) }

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
    client: Option<Child>,
    installing: bool,
    vigem: bool,
}
impl Manager {
    fn new(fixture: bool) -> Self {
        let mut config = if fixture { Config::default() } else {
            crate::update_store::read_bounded(&directory().join("config.json"), 16384)
                .ok().and_then(|s| serde_json::from_slice(&s).ok()).unwrap_or_default()
        };
        config.validate();
        let saved = if fixture { Ok(None) } else { account::load() };
        let status = match &saved {
            Err(_) => "A sessão salva não abriu. Entre novamente na sua conta Parsec.".into(),
            Ok(Some(_)) => "Transmissão desligada. Escolha iniciar ou conectar a outro PC.".into(),
            Ok(None) => "Entre na sua conta Parsec para transmitir e conectar a outros PCs.".into(),
        };
        Self { fixture, config, account: saved.ok().flatten(), status, host: None, stopping: false,
            guests: Vec::new(), pending: Vec::new(), computers: Vec::new(), client: None,
            installing: false, vigem: !fixture && deps::vigem_installed() }
    }
    fn snapshot(&self) -> Snapshot {
        let active = self.host.is_some();
        let signed = self.account.is_some();
        let editable = !active && self.client.is_none();
        let mut rows = vec![
            row("login", self.account.as_ref().map_or("Entrar no Parsec".into(), |a| format!("Conta: {}", a.name)), "E-mail, senha e código de dois fatores. Só a sessão fica guardada, protegida pelo Windows.", Action::Login, editable),
            row("host", if active { "Parar transmissão" } else { "Transmitir este PC" },
                format!("{} · UDP {} a {} · até {} convidados", self.config.name, self.config.port, self.config.port + 3, self.config.guests),
                if active { Action::Stop } else { Action::Start }, signed && !self.stopping && self.client.is_none()),
            row("connect-copied", "Conectar ao ID copiado", "Copie o ID que o seu amigo mandou e escolha esta opção.", Action::PasteId, signed && self.client.is_none() && !active),
            row("computers", "Computadores da conta", "Atualiza a lista de PCs disponíveis no Parsec.", Action::Computers, signed && self.client.is_none()),
            row("connect", "Conectar pelo ID do computador", "Digite o peer ID do outro PC. A sessão abre em uma janela nativa do Tungsten.", Action::ConnectId, signed && self.client.is_none() && !active),
        ];
        if let Some(peer) = self.account.as_ref().and_then(|a| a.peer.clone()) {
            rows.insert(2, row("my-id", format!("ID deste PC: {peer}"), "Copia o ID. Mande para quem vai se conectar; você aprova cada pedido aqui.", Action::CopyId(peer), true));
        }
        if self.client.is_some() { rows.insert(0, row("disconnect", "Desconectar do outro PC", "Fecha somente a sessão remota aberta pelo Tungsten.", Action::Disconnect, true)); }
        for pending in self.pending.iter().take(4) {
            rows.insert(0, row(format!("reject:{}", pending.id), format!("Recusar {}", pending.name), "A pessoa não terá acesso a este PC.", Action::Reject(pending.id.clone()), true));
            rows.insert(0, row(format!("approve:{}", pending.id), format!("Permitir {}", pending.name), "Compartilha tela, som e as entradas habilitadas abaixo durante esta sessão.", Action::Approve(pending.id.clone()), true));
        }
        for guest in &self.guests {
            rows.push(row(format!("guest:{}", guest.number), format!("Desconectar {}", guest.name), format!("Conectado · ida e volta {:.1} ms", guest.latency), Action::Kick(guest.number), true));
        }
        for pc in &self.computers {
            rows.push(row(format!("pc:{}", pc.peer), format!("Conectar a {}", pc.name), format!("ID {}", pc.peer), Action::Connect(pc.peer.clone()), !active && self.client.is_none()));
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
            row("output", format!("Tela: {}", self.config.output.as_deref().unwrap_or("principal")), "A percorre as telas conectadas. Compartilha apenas a tela escolhida.", Action::Output, editable),
        ]);
        if signed { rows.push(row("logout", "Sair da conta Parsec", "Revoga a sessão e apaga a credencial local. Pare as conexões antes.", Action::Logout, editable)); }
        Snapshot { page: Page::Remote, rows, message: self.status.clone(), ..Default::default() }
    }
    fn publish(&self, events: &mpsc::Sender<Snapshot>) { let _ = events.send(self.snapshot()); crate::wake::notify(); }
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
                        else {
                            self.status = "Entrando no Parsec…".into(); self.publish(&events);
                            match account::login(login).await {
                                Ok(account) => { self.account = Some(account); self.status = "Conta conectada. A transmissão continua desligada.".into(); }
                                Err(error) => self.status = error,
                            }
                        }
                    }
                    Some(Command::Close) | None => break,
                },
                Some(event) = host_events.recv() => match event {
                    HostEvent::Connecting => self.status = "Conectando o host ao Parsec…".into(),
                    HostEvent::Online => self.status = format!("{} disponível no Parsec. {} convidado(s) conectado(s).", self.config.name, self.guests.len()),
                    HostEvent::Retrying => self.status = "Sinalização indisponível; tentando novamente. Sessões já conectadas continuam.".into(),
                    HostEvent::People(guests, pending) => {
                        // A linha de status dizia "0 convidado(s)" para sempre: só era escrita ao ficar disponível.
                        let antes = self.guests.len();
                        self.guests = guests; self.pending = pending;
                        if self.guests.len() != antes && self.host.is_some() && !self.stopping {
                            self.status = format!("{} disponível no Parsec. {} convidado(s) conectado(s).", self.config.name, self.guests.len());
                        }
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
                        self.status = result.err().unwrap_or_else(|| "Transmissão encerrada.".into());
                    }
                },
                _ = tokio::time::sleep(std::time::Duration::from_millis(500)), if self.client.is_some() => {
                    if let Some(child) = self.client.as_mut() {
                        if let Ok(Some(code)) = child.try_wait() {
                            self.client.take();
                            self.status = if code.success() { "Sessão remota encerrada.".into() } else { format!("A conexão remota terminou ({code}). Consulte remote-play/client.log.") };
                        }
                    }
                }
            }
            self.publish(&events);
        }
        if let Some(host) = self.host.take() { host.close().await; }
        self.disconnect();
    }
    async fn action(&mut self, action: Action, host_events: &channel::UnboundedSender<HostEvent>) -> Result<()> {
        if self.fixture { self.status = "Teste isolado: nenhuma conexão ou configuração foi alterada.".into(); return Ok(()); }
        match action {
            Action::Refresh => {}
            Action::Start => {
                if self.host.is_some() || self.client.is_some() { return Err("Já existe uma conexão ativa.".into()); }
                let account = self.account.as_ref().ok_or("Entre na sua conta Parsec primeiro.")?;
                self.save_config()?;
                self.host = Some(host::Handle::start(self.config.clone(), account.token.clone(), host_events.clone()));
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
                self.computers = account::computers(&account.token).await?;
                self.status = format!("{} computador(es) disponível(is).", self.computers.len());
            }
            Action::Connect(peer) => self.connect(&peer)?,
            Action::Disconnect => { self.disconnect(); self.status = "Sessão remota encerrada.".into(); }
            Action::Logout => {
                if self.host.is_some() || self.client.is_some() { return Err("Pare as conexões antes de sair da conta.".into()); }
                if let Some(account) = &self.account { account::logout(&account.token).await?; }
                self.account.take(); self.computers.clear(); self.status = "Conta desconectada.".into();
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
                        let outputs = lowlat_host::display::Display::outputs();
                        self.config.output = match self.config.output.as_ref().and_then(|id| outputs.iter().position(|o| &o.id == id)) {
                            Some(at) => outputs.get(at + 1).map(|o| o.id.clone()),
                            None => outputs.first().map(|o| o.id.clone()),
                        };
                    }
                    _ => return Ok(()),
                }
                if let Err(error) = self.save_config() { self.config = previous; return Err(error); }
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
        std::fs::create_dir_all(directory()).map_err(|e| e.to_string())?;
        let log = std::fs::File::create(directory().join("client.log")).map_err(|e| e.to_string())?;
        let request = Zeroizing::new(serde_json::to_string(&client::Request { session: account.token.to_string(), peer: peer.into(), hevc: self.config.hevc }).map_err(|e| e.to_string())?);
        let mut child = std::process::Command::new(std::env::current_exe().map_err(|e| e.to_string())?)
            .arg("--remote-client").stdin(Stdio::piped()).stdout(Stdio::null()).stderr(log).creation_flags(0x08000000)
            .spawn().map_err(|e| format!("Não foi possível abrir a sessão: {e}"))?;
        let sent = child.stdin.take().ok_or("Pipe do cliente indisponível".to_owned()).and_then(|mut input| input.write_all(request.as_bytes()).map_err(|e| e.to_string()));
        if let Err(error) = sent { let _ = child.kill(); let _ = child.wait(); return Err(error); }
        self.client = Some(child); self.status = format!("Sessão com {peer} aberta. Alt+F4 desconecta; Ctrl+Shift+F alterna tela cheia.");
        Ok(())
    }
    fn disconnect(&mut self) {
        if let Some(mut child) = self.client.take() { let _ = child.kill(); let _ = child.wait(); }
    }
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
