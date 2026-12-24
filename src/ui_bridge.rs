//! Controller assistant. Window events are hints; every operation rechecks identity.
use crate::{
    bridge_model::*,
    bridge_win,
    input::{Direction, Kind},
};
use std::{
    io::{BufRead, Write},
    os::windows::process::CommandExt,
    process::{Child, Stdio},
    sync::{
        atomic::{AtomicU32, AtomicU64, Ordering},
        mpsc::{self, Receiver, SyncSender},
        Arc, OnceLock,
    },
    time::{Duration, Instant},
};
use windows::Win32::{
    Foundation::*,
    UI::{Accessibility::*, Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Mode {
    #[default]
    Actions,
    Keyboard,
    Mouse,
}
pub enum Command {
    Watch {
        name: String,
        target: String,
        steam_id: u32,
    },
    End,
    Launcher(Target),
    /// Any window that came up over the console screen (an error box, Steam's
    /// "Launching..." dialog): shown centered and driven by the controller, so
    /// nothing on that screen can trap someone holding only a controller. A
    /// window just closed with LB+RB stays suppressed and is not reopened.
    Present(Target),
    /// The person asked to see the launcher that is being kept behind the artwork.
    Reveal,
    /// The presented window is no longer on screen (hidden, minimized, gone):
    /// same as its destruction. It is not suppressed; it may come back.
    Lost(Target),
    Manual,
    Inspect,
    Act {
        target: Target,
        generation: u64,
        id: usize,
        text: Option<String>,
    },
    Mode(Mode),
    Input(Kind),
    BeginText,
    TypeText {
        target: Target,
        text: String,
    },
    Dismiss,
    Forget,
    Auto(bool),
    Shutdown,
    #[allow(dead_code)]
    TestTarget(Target),
}
pub enum Event {
    /// The launcher to keep behind the artwork of the game that is opening, or none.
    Behind(Option<Target>),
    Snapshot(Snapshot, bool),
    Fallback(Mode, Target),
    TextRequested(Target),
    Closed,
    RecoveredError(String),
    Message(String),
}

#[derive(Clone, Default)]
pub struct View {
    pub snapshot: Snapshot,
    pub selected: usize,
    pub crash: bool,
    pub message: String,
    pub draft: String,
    pub editing: Option<(Target, u64, usize, bool)>,
    pub submit: bool,
    pub stage: Option<crate::launcher_overlay::View>,
    pub launch_remaining: Option<u8>,
    pub launch_name: String,
}

static OBSERVER: OnceLock<SyncSender<u64>> = OnceLock::new();
static TEXT_FOCUS: AtomicU64 = AtomicU64::new(0);
unsafe extern "system" fn changed(
    _: HWINEVENTHOOK,
    event: u32,
    window: HWND,
    object: i32,
    _: i32,
    _: u32,
    _: u32,
) {
    if event == EVENT_OBJECT_DESTROY && object == 0 {
        let _ = TEXT_FOCUS.compare_exchange(
            window.0 as usize as u64,
            0,
            Ordering::AcqRel,
            Ordering::Relaxed,
        );
    }
    if window.0.is_null() || (event != EVENT_SYSTEM_FOREGROUND && object != 0) {
        return;
    }
    // Coalescing channel: never block a WinEvent callback on a slow provider.
    if let Some(tx) = OBSERVER.get() {
        let _ = tx.try_send(window.0 as usize as u64);
    }
}
pub struct Service {
    tx: SyncSender<(u64, Command)>,
    rx: Receiver<(u64, Event)>,
    mode: Arc<AtomicU32>,
    observer: Arc<AtomicU32>,
    epoch: Arc<AtomicU64>,
}
impl Service {
    pub fn start(auto: bool) -> Self {
        let (tx, commands) = mpsc::sync_channel(32);
        let (out, rx) = crate::wake::channel();
        let (windows, observed) = mpsc::sync_channel(16);
        let _ = OBSERVER.set(windows);
        let observer = Arc::new(AtomicU32::new(0));
        let id = observer.clone();
        std::thread::spawn(move || unsafe {
            use windows::Win32::System::Threading::GetCurrentThreadId;
            let mut message = MSG::default();
            let _ = PeekMessageW(&mut message, None, 0, 0, PM_NOREMOVE);
            id.store(GetCurrentThreadId(), Ordering::Release);
            let hooks = [
                SetWinEventHook(
                    EVENT_SYSTEM_FOREGROUND,
                    EVENT_SYSTEM_FOREGROUND,
                    None,
                    Some(changed),
                    0,
                    0,
                    WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS,
                ),
                SetWinEventHook(
                    EVENT_OBJECT_DESTROY,
                    EVENT_OBJECT_HIDE,
                    None,
                    Some(changed),
                    0,
                    0,
                    WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS,
                ),
            ];
            while GetMessageW(&mut message, None, 0, 0).0 > 0 {
                let _ = TranslateMessage(&message);
                DispatchMessageW(&message);
            }
            for h in hooks {
                if !h.is_invalid() {
                    let _ = UnhookWinEvent(h);
                }
            }
        });
        let mode = Arc::new(AtomicU32::new(0));
        let state = mode.clone();
        let epoch = Arc::new(AtomicU64::new(1));
        let observer_epoch = epoch.clone();
        let worker_epoch = epoch.clone();
        // An event forwarder sleeps in recv; no UIA work on the observer thread.
        let signal = tx.clone();
        std::thread::spawn(move || {
            while let Ok(window) = observed.recv() {
                let mut newest = window;
                while let Ok(w) = observed.try_recv() {
                    newest = w;
                }
                if signal
                    .send((
                        observer_epoch.load(Ordering::Acquire),
                        Command::TestTarget(Target {
                            hwnd: newest,
                            ..Default::default()
                        }),
                    ))
                    .is_err()
                {
                    break;
                }
            }
        });
        std::thread::spawn(move || unsafe {
            Worker::new(out, state, auto, worker_epoch).run(commands)
        });
        Self {
            tx,
            rx,
            mode,
            observer,
            epoch,
        }
    }
    pub fn send(&self, c: Command) {
        let epoch = if matches!(
            c,
            Command::Dismiss
                | Command::Forget
                | Command::Watch { .. }
                | Command::Manual
                | Command::Auto(_)
                | Command::Shutdown
        ) {
            self.mode.store(0, Ordering::Release);
            self.epoch.fetch_add(1, Ordering::AcqRel) + 1
        } else {
            self.epoch.load(Ordering::Acquire)
        };
        let _ = self.tx.try_send((epoch, c));
    }
    pub fn poll(&self) -> Option<Event> {
        while let Ok((epoch, event)) = self.rx.try_recv() {
            if epoch == self.epoch.load(Ordering::Acquire) {
                return Some(event);
            }
        }
        None
    }
    pub fn fallback(&self) -> bool {
        self.mode.load(Ordering::Acquire) != 0
    }
}
impl Drop for Service {
    fn drop(&mut self) {
        let _ = self.tx.send((
            self.epoch.fetch_add(1, Ordering::AcqRel) + 1,
            Command::Shutdown,
        ));
        unsafe {
            let id = self.observer.load(Ordering::Acquire);
            if id != 0 {
                let _ = PostThreadMessageW(id, WM_QUIT, WPARAM(0), LPARAM(0));
            }
        }
    }
}

struct Helper {
    child: Child,
    tx: SyncSender<Request>,
    rx: Receiver<std::result::Result<Snapshot, String>>,
}
impl Helper {
    fn start() -> std::result::Result<Self, String> {
        let path = std::env::current_exe()
            .map_err(|_| "Pasta do aplicativo indisponível.")?
            .with_file_name("ui_bridge.exe");
        let mut child = std::process::Command::new(path)
            .creation_flags(0x08000000)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|_| "Reinstale o Tungsten: auxiliar de acessibilidade ausente.")?;
        let mut input = child.stdin.take().unwrap();
        let mut output = std::io::BufReader::new(child.stdout.take().unwrap());
        let (tx, commands) = mpsc::sync_channel(1);
        let (results, rx) = mpsc::sync_channel(1);
        std::thread::spawn(move || {
            while let Ok(request) = commands.recv() {
                let exchange = (|| -> std::result::Result<Snapshot, String> {
                    serde_json::to_writer(&mut input, &request)
                        .map_err(|_| "Auxiliar indisponível.")?;
                    input
                        .write_all(b"\n")
                        .and_then(|_| input.flush())
                        .map_err(|_| "Auxiliar indisponível.")?;
                    let mut bytes = Vec::new();
                    use std::io::Read;
                    (&mut output)
                        .take(MAX_MESSAGE as u64 + 1)
                        .read_until(b'\n', &mut bytes)
                        .map_err(|_| "Auxiliar indisponível.")?;
                    if bytes.len() > MAX_MESSAGE {
                        return Err("Resposta de acessibilidade grande demais.".into());
                    }
                    serde_json::from_slice(&bytes)
                        .map_err(|_| "Resposta de acessibilidade inválida.".into())
                })();
                if results.send(exchange).is_err() {
                    break;
                }
            }
        });
        Ok(Self { child, tx, rx })
    }
}
impl Drop for Helper {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// The launcher of the game that is opening, kept out of sight (see `sem_launcher`).
struct Skipping {
    /// Its window now. Launchers replace theirs (splash, then the real one).
    window: Option<Target>,
    press: bool,
    pressed: bool,
    /// From here on it is shown.
    until: Instant,
    next: Instant,
}

struct Scope {
    root: String,
    until: Option<Instant>,
}
struct Worker {
    out: crate::wake::Sender<(u64, Event)>,
    epoch: Arc<AtomicU64>,
    ticket: u64,
    mode: Arc<AtomicU32>,
    kind: Mode,
    auto: bool,
    profiles: Vec<Profile>,
    last: Option<Target>,
    active: Option<Target>,
    scope: Option<Scope>,
    helper: Option<Helper>,
    axis: (f32, f32),
    /// The last navigation in mouse mode came from the D-pad (arrow keys):
    /// A then means Enter and B means Esc, instead of clicks.
    keys_nav: bool,
    fraction: (f32, f32),
    last_motion: Instant,
    suppressed: u64,
    text_focus: u64,
    text_mode: Mode,
    pending: Option<(Instant, bool, u64)>,
    parent: Option<Target>,
    errors: Vec<(Target,Instant)>,
    skipping: Option<Skipping>,
    /// This launch already gave up hiding: its launchers are shown.
    shown: bool,
}
impl Worker {
    unsafe fn new(
        out: crate::wake::Sender<(u64, Event)>,
        mode: Arc<AtomicU32>,
        auto: bool,
        epoch: Arc<AtomicU64>,
    ) -> Self {
        let profiles=installed_profiles().to_vec();
        Self {
            out,
            epoch,
            ticket: 1,
            mode,
            kind: Mode::Actions,
            auto,
            profiles,
            last: crate::bridge_win::target(GetForegroundWindow()),
            active: None,
            scope: None,
            helper: None,
            axis: (0., 0.),
            keys_nav: false,
            fraction: (0., 0.),
            last_motion: Instant::now(),
            suppressed: 0,
            text_focus: 0,
            text_mode: Mode::Keyboard,
            pending: None,
            parent: None,
            errors:Vec::new(),
            skipping: None,
            shown: false,
        }
    }
    /// How this launcher may be skipped while its game opens.
    unsafe fn skip_kind(&self, t: &Target) -> Skip {
        if !self.auto || self.shown || !crate::sem_launcher::ligado() || self.scope.as_ref().is_none_or(|s| s.until.is_some()) { return Skip::Never; }
        if t.class == "#32770" { return Skip::Never; }
        match classify_window(&self.profiles, t) {
            Some(p) if p.crash => Skip::Never,
            Some(p) => p.skip,
            None if self.owned(&t.exe) && crate::launcher_detect::looks_like_launcher(bridge_win::hwnd(t), &t.exe) => Skip::Press,
            None => Skip::Never,
        }
    }
    /// Keeps `t` behind the artwork instead of presenting it. False: present it.
    unsafe fn skip(&mut self, t: &Target) -> bool {
        // Something is already presented to the person: do not compete with it.
        if self.active.is_some() { return false; }
        let kind = self.skip_kind(t);
        if kind == Skip::Never || bridge_win::check(t).is_err() { return false; }
        let now = Instant::now();
        let press = kind == Skip::Press;
        let limit = if press { crate::sem_launcher::DO_JOGO } else { crate::sem_launcher::DO_CLIENTE };
        let s = self.skipping.get_or_insert(Skipping { window: None, press, pressed: false, until: now + limit, next: now });
        if s.window.as_ref().is_some_and(|w| w.same_window(t)) { return true; }
        // A store client that opens the game's own launcher: its button may be pressed.
        if press && !s.press { s.press = true; s.until = s.until.max(now + limit); }
        else if !press { s.press = false; }
        s.window = Some(t.clone());
        s.next = now + Duration::from_millis(600);
        self.emit(Event::Behind(Some(t.clone())));
        true
    }
    fn stop_skipping(&mut self) {
        if self.skipping.take().is_some() {
            self.helper = None;
            self.pending = None;
            self.emit(Event::Behind(None));
        }
    }
    /// The person is needed (or asked): the launcher is presented like any other.
    unsafe fn reveal(&mut self) {
        self.shown = true;
        let window = self.skipping.as_mut().and_then(|s| s.window.take());
        self.stop_skipping();
        if let Some(t) = window.filter(|t| bridge_win::check(t).is_ok() && IsWindowVisible(bridge_win::hwnd(t)).as_bool()) { self.open(t); }
    }
    unsafe fn skip_step(&mut self) {
        let now = Instant::now();
        let Some(s) = self.skipping.as_mut() else { return };
        if s.window.as_ref().is_some_and(|w| bridge_win::check(w).is_err() || !IsWindowVisible(bridge_win::hwnd(w)).as_bool()) {
            // Gone: Play worked, or another window of it is coming.
            s.window = None;
        }
        if now >= s.until && s.window.is_some() { self.reveal(); return; }
        if now < s.next { return; }
        s.next = now + Duration::from_millis(1200);
        let Some(target) = s.window.clone() else { return };
        if self.pending.is_none() { self.request(Request::Inspect { target }); }
    }
    /// The hidden launcher answered with its controls.
    unsafe fn skip_read(&mut self, read: Snapshot, action: bool) {
        let Some(s) = self.skipping.as_ref() else { return };
        if action || !read.error.is_empty() || s.window.as_ref().is_none_or(|w| !w.same_window(&read.target)) { return; }
        let names = classify_window(&self.profiles, &read.target).map(|p| p.preferred_names.clone()).unwrap_or_default();
        match crate::sem_launcher::decidir(&read.rows, &names, s.press, s.pressed) {
            crate::sem_launcher::Passo::Esperar => {}
            crate::sem_launcher::Passo::Mostrar => self.reveal(),
            crate::sem_launcher::Passo::Apertar(id) => {
                if let Some(s) = self.skipping.as_mut() {
                    s.pressed = true;
                    s.until = Instant::now() + crate::sem_launcher::DEPOIS_DE_APERTAR;
                }
                self.request(Request::Act { target: read.target, generation: read.generation, id, text: None });
            }
        }
    }
    fn emit(&self, e: Event) {
        let _ = self.out.send((self.ticket, e));
    }
    fn reset(&mut self) {
        self.kind = Mode::Actions;
        self.mode.store(0, Ordering::Release);
        self.axis = (0., 0.);
        self.fraction = (0., 0.);
    }
    fn close(&mut self) {
        self.reset();
        self.active = None;
        self.helper = None;
        self.pending = None;
        self.stop_skipping();
        self.emit(Event::Closed);
    }
    fn crash(&self) -> bool {
        self.active.as_ref().is_some_and(|t| {
            self.owned(&t.exe)
                && (classify_window(&self.profiles, &t).is_some_and(|p| p.crash)
                    || (t.class == "#32770"
                        && [
                            "fatal error",
                            "has stopped working",
                            "parou de funcionar",
                            "application error",
                        ]
                        .iter()
                        .any(|v| t.title.to_ascii_lowercase().contains(v))))
        })
    }
    fn owned(&self, exe: &str) -> bool {
        self.scope
            .as_ref()
            .is_some_and(|s| !s.root.is_empty() && exe.to_ascii_lowercase().starts_with(&s.root))
    }
    fn request(&mut self, r: Request) {
        if self.pending.is_some() {
            self.emit(Event::Message("Aguardando o aplicativo…".into()));
            return;
        }
        if self.helper.is_none() {
            match Helper::start() {
                Ok(h) => self.helper = Some(h),
                Err(e) => {
                    self.emit(Event::Message(e));
                    return;
                }
            }
        }
        let action = matches!(r, Request::Act { .. });
        if self.helper.as_ref().unwrap().tx.try_send(r).is_ok() {
            self.pending = Some((Instant::now(), action, self.ticket));
        } else {
            self.helper = None;
            self.emit(Event::Message(
                "Auxiliar indisponível. Atualize as ações.".into(),
            ));
        }
    }
    unsafe fn poll_reply(&mut self) {
        let Some((started, action, ticket)) = self.pending else {
            return;
        };
        if ticket != self.epoch.load(Ordering::Acquire) {
            self.helper = None;
            self.pending = None;
            return;
        }
        let reply = self.helper.as_ref().and_then(|h| h.rx.try_recv().ok());
        if reply.is_none() && started.elapsed() < Duration::from_millis(2500) {
            return;
        }
        self.pending = None;
        if self.skipping.is_some() {
            // Out of sight: no message, and a launcher that does not answer is
            // asked again later by a new helper.
            match reply { Some(Ok(s)) => self.skip_read(s, action), _ => self.helper = None }
            return;
        }
        let reply=reply.unwrap_or_else(||Err("O aplicativo demorou para responder. Atualize ou use teclado/mouse. A ação não será repetida automaticamente.".into()));
        match reply {
            Ok(mut s) => {
                let front = bridge_win::target(GetForegroundWindow());
                if front
                    .as_ref()
                    .is_some_and(|f| f.pid != std::process::id() && f.pid != s.target.pid)
                {
                    self.close();
                    return;
                }
                if let Some(profile) = classify_window(&self.profiles, &s.target) {
                    s.rows.sort_by_key(|r| {
                        !profile
                            .preferred_names
                            .iter()
                            .any(|n| n.eq_ignore_ascii_case(&r.name))
                    });
                }
                let ok = s.error.is_empty();
                // Only an identified owner-drawn launcher gets this automatic
                // fallback. An unknown game's rendering window is never enough.
                if !action && ok && s.rows.is_empty() && classify_window(&self.profiles,&s.target).is_some_and(|p|p.controller_mouse(&s.target.class)) {
                    self.reset();self.helper=None;self.kind=Mode::Mouse;
                    self.mode.store(2,Ordering::Release);
                    crate::game_session::foreground(bridge_win::hwnd(&s.target));
                    self.emit(Event::Fallback(Mode::Mouse,s.target.clone()));
                    return;
                }
                self.emit(Event::Snapshot(s, self.crash()));
                if action && ok {
                    self.inspect();
                }
            }
            Err(e) => {
                self.helper = None;
                self.emit(Event::Message(e));
            }
        }
    }
    unsafe fn inspect(&mut self) {
        if let Some(t) = self.active.clone() {
            self.request(Request::Inspect { target: t });
        }
    }
    unsafe fn open(&mut self, t: Target) {
        // Something of this launch needs the person: from here on nothing is
        // hidden, and no button is pressed for them again.
        if self.skipping.is_some() { self.shown = true; self.stop_skipping(); }
        if let Err(e) = crate::bridge_win::check(&t) {
            self.emit(Event::Message(e));
            return;
        }
        self.reset();
        self.helper = None;
        self.pending = None;
        self.parent = GetWindow(bridge_win::hwnd(&t), GW_OWNER)
            .ok()
            .and_then(|h| bridge_win::target(h))
            .filter(|p| p.pid == t.pid && p.born == t.born);
        self.active = Some(t.clone());
        if self.crash() && !self.errors.iter().any(|(old,_)|old.same_window(&t)) {
            self.errors.push((t.clone(),Instant::now()+Duration::from_secs(15)));
        }
        // During a console launch the original window is the interface. Native
        // mouse input handles both custom artwork and ordinary Win32 dialogs.
        if self.auto && self.scope.is_some() && !self.crash() {
            self.kind=Mode::Mouse;self.mode.store(2,Ordering::Release);
            self.emit(Event::Fallback(Mode::Mouse,t));return;
        }
        // Immediately show a responsive loading screen; never wait for a provider on the UI thread.
        self.emit(Event::Snapshot(
            Snapshot {
                target: t,
                error: "Lendo as ações do aplicativo…".into(),
                ..Default::default()
            },
            self.crash(),
        ));
        self.inspect();
    }
    /// A window that came up over the console screen: the original window,
    /// centered on the dashboard, in mouse mode (stick = cursor, A = click),
    /// the same presentation a console launch uses. An error box or a Steam
    /// dialog is shown as itself, not as a list of controls.
    unsafe fn present(&mut self, t: Target) {
        if self.skipping.is_some() { self.shown = true; self.stop_skipping(); }
        if let Err(e) = crate::bridge_win::check(&t) {
            self.emit(Event::Message(e));
            return;
        }
        self.reset();
        self.helper = None;
        self.pending = None;
        self.parent = GetWindow(bridge_win::hwnd(&t), GW_OWNER)
            .ok()
            .and_then(|h| bridge_win::target(h))
            .filter(|p| p.pid == t.pid && p.born == t.born);
        self.active = Some(t.clone());
        self.kind = Mode::Mouse;
        self.mode.store(2, Ordering::Release);
        self.emit(Event::Fallback(Mode::Mouse, t));
    }
    unsafe fn observe(&mut self, h: u64) {
        if self.active.as_ref().is_some_and(|a| a.hwnd == h)
            && !IsWindow(HWND(h as usize as *mut _)).as_bool()
        {
            if let Some(parent) = self.parent.take() {
                self.open(parent)
            } else {
                self.close();
            }
            return;
        }
        let foreground = GetForegroundWindow();
        if foreground.0 as usize as u64 != h {
            return;
        }
        let Some(t) = crate::bridge_win::target(foreground) else {
            return;
        };
        if t.pid == std::process::id()
            || t.title.is_empty()
            || matches!(t.class.as_str(), "Progman" | "WorkerW" | "Shell_TrayWnd")
        {
            return;
        }
        self.last = Some(t.clone());
        if self.active.is_some() && self.parent.as_ref().is_some_and(|p| p.same_window(&t)) {
            self.open(t);
            return;
        }
        if self.active.as_ref().is_some_and(|a| a.same_window(&t)) {
            return;
        }
        // Losing foreground always stops synthetic input, even for an unrelated app.
        if self.kind != Mode::Actions {
            self.reset();
        }
        // Two screens: someone using the other screen does not undo what is
        // presented on the console screen. Only a window on the SAME screen as
        // the presented one counts as switching away from it.
        if let Some(active) = self.active.as_ref() {
            use windows::Win32::Graphics::Gdi::{MonitorFromWindow, MONITOR_DEFAULTTONEAREST};
            let here = MonitorFromWindow(bridge_win::hwnd(active), MONITOR_DEFAULTTONEAREST);
            if MonitorFromWindow(foreground, MONITOR_DEFAULTTONEAREST) != here {
                return;
            }
        }
        let in_scope = self
            .scope
            .as_ref()
            .is_some_and(|s| s.until.is_none_or(|end| Instant::now() < end));
        let profile = classify_window(&self.profiles, &t);
        let dialog = (self.owned(&t.exe) && t.class == "#32770")
            || self.active.as_ref().is_some_and(|a| {
                a.pid == t.pid
                    && a.born == t.born
                    && (t.class == "#32770"
                        || GetWindow(bridge_win::hwnd(&t), GW_OWNER)
                            .is_ok_and(|w| w == bridge_win::hwnd(a))
                        || GetWindow(bridge_win::hwnd(a), GW_OWNER)
                            .is_ok_and(|w| w == bridge_win::hwnd(&t)))
            });
        // Um launcher do jogo sem perfil conta como conhecido (ver `launcher_detect`).
        let launcher = self.owned(&t.exe) && profile.is_none() && crate::launcher_detect::looks_like_launcher(bridge_win::hwnd(&t), &t.exe);
        let known = profile.is_some_and(|p| !p.crash || self.owned(&t.exe)) || launcher;
        if t.hwnd != self.suppressed
            && ((self.auto && in_scope && (known || dialog)) || (dialog && self.active.is_some()))
        {
            if self.skip(&t) { return; }
            self.open(t);
            return;
        }
        let game = self.owned(&t.exe) && profile.is_none() && t.class != "#32770" && !launcher;
        if game || self.active.is_some() {
            self.close();
        }
    }
    unsafe fn run(mut self, commands: Receiver<(u64, Command)>) {
        loop {
            let moving = self.kind == Mode::Mouse && crate::mouse_controle::curva(self.axis.0, self.axis.1, 0.12) != (0., 0.);
            let deadline=self.errors.iter().map(|(_,at)|*at).chain(self.skipping.iter().map(|s|s.next)).min();
            let c = if moving || self.pending.is_some() || deadline.is_some() {
                let delay=if moving||self.pending.is_some(){Duration::from_millis(if moving{8}else{10})}else{Duration::MAX};
                let delay=deadline.map_or(delay,|at|delay.min(at.saturating_duration_since(Instant::now())));
                match commands.recv_timeout(delay) {
                    Ok(c) => Some(c),
                    Err(mpsc::RecvTimeoutError::Timeout) => None,
                    Err(_) => break,
                }
            } else {
                match commands.recv() {
                    Ok(c) => Some(c),
                    Err(_) => break,
                }
            };
            if let Some((epoch, c)) = c {
                if epoch != self.epoch.load(Ordering::Acquire) {
                    continue;
                }
                self.ticket = epoch;
                match c {
                    Command::Shutdown => break,
                    Command::Auto(on) => {
                        self.auto = on;
                        if !on {
                            self.close();
                        }
                    }
                    Command::Watch {
                        name: _,
                        target,
                        steam_id,
                    } => {
                        let root = if target.starts_with(crate::emulators::PREFIX) {
                            crate::emulators::configured_executable(&target).and_then(|p|p.parent().map(|p|p.to_string_lossy().into_owned())).unwrap_or_default()
                        } else if steam_id != 0 {
                            crate::installed::steam_games()
                                .into_iter()
                                .find(|g| g.app_id == steam_id)
                                .map(|g| g.install_dir.to_string_lossy().to_string())
                                .unwrap_or_default()
                        } else if let Some(folder) = crate::lojas_pc::pasta(&target) {
                            folder.to_string_lossy().into_owned()
                        } else {
                            std::path::Path::new(&target)
                                .parent()
                                .map(|p| p.to_string_lossy().to_string())
                                .unwrap_or_default()
                        };
                        self.close();
                        self.suppressed = 0;
                        self.shown = false;
                        self.scope = Some(Scope {
                            root: if root.is_empty() {
                                root
                            } else {
                                format!(
                                    "{}\\",
                                    root.trim_end_matches(['\\', '/']).to_ascii_lowercase()
                                )
                            },
                            until: None,
                        });
                    }
                    Command::Launcher(target)=>{
                        // The session worker verified process ownership. This
                        // also handles a launcher opening behind the dashboard
                        // before the WinEvent observer saw its foreground event.
                        if self.auto && self.scope.is_some() && self.active.as_ref().is_none_or(|a|!a.same_window(&target)) && !self.skip(&target){self.open(target);}
                    }
                    Command::End => {
                        if let Some(s) = self.scope.as_mut() {
                            s.until = Some(Instant::now() + Duration::from_secs(15));
                        }
                        if !self.crash() {
                            self.close();
                        }
                    }
                    Command::Manual => {
                        self.suppressed = 0;
                        if let Some(t) = self.last.clone() {
                            self.open(t)
                        } else {
                            self.emit(Event::Message(
                                "Nenhum aplicativo externo disponível.".into(),
                            ));
                        }
                    }
                    Command::Reveal => self.reveal(),
                    Command::Present(t) => {
                        if self.scope.is_some() && self.skip(&t) { continue; }
                        if t.hwnd != self.suppressed && self.active.as_ref().is_none_or(|a| !a.same_window(&t)) {
                            self.present(t);
                        }
                    }
                    Command::Lost(t) => {
                        if self.active.as_ref().is_some_and(|a| a.same_window(&t)) {
                            match self.parent.take().filter(|p| bridge_win::check(p).is_ok() && IsWindowVisible(bridge_win::hwnd(p)).as_bool()) {
                                Some(parent) => self.open(parent),
                                None => self.close(),
                            }
                        }
                    }
                    Command::TestTarget(t) => {
                        if t.pid == 0 {
                            self.observe(t.hwnd)
                        } else {
                            self.open(t)
                        }
                    }
                    Command::Inspect => {
                        self.reset();
                        self.inspect();
                    }
                    Command::Forget => {self.scope=None;self.suppressed=0;self.close();}
                    Command::Dismiss => {
                        self.suppressed = self.active.as_ref().map_or(0, |t| t.hwnd);
                        self.close();
                    }
                    Command::Act {
                        target: t,
                        generation,
                        id,
                        text,
                    } => {
                        if self.active.as_ref().is_some_and(|a| a.same_window(&t)) {
                            self.request(Request::Act {
                                target: t,
                                generation,
                                id,
                                text,
                            });
                        }
                    }
                    Command::Mode(mode) => {
                        if let Some(t) = self.active.clone() {
                            if let Err(e) = bridge_win::check(&t) {
                                self.emit(Event::Message(e));
                                continue;
                            }
                            self.reset();
                            self.helper = None;
                            self.pending = None;
                            self.kind = mode;
                            if mode == Mode::Actions {
                                self.inspect();
                            } else {
                                self.mode.store(
                                    if mode == Mode::Mouse { 2 } else { 1 },
                                    Ordering::Release,
                                );
                                crate::game_session::foreground(bridge_win::hwnd(&t));
                                self.emit(Event::Fallback(mode,t.clone()));
                            }
                        }
                    }
                    Command::Input(kind) => self.input(kind),
                    Command::BeginText => {
                        if self.guarded() {
                            self.text_focus = focused_child();
                            TEXT_FOCUS.store(self.text_focus, Ordering::Release);
                            self.text_mode = self.kind;
                            self.reset();
                            if self.text_focus != 0 {
                                if let Some(t) = self.active.clone() {
                                    self.emit(Event::TextRequested(t));
                                }
                            }
                        }
                    }
                    Command::TypeText { target, text } => {
                        if self.active.as_ref().is_some_and(|a| a.same_window(&target))
                            && text.len() <= MAX_TEXT
                        {
                            if bridge_win::check(&target).is_ok() {
                                let focus = HWND(self.text_focus as usize as *mut _);
                                let valid = self.text_focus != 0
                                    && TEXT_FOCUS.load(Ordering::Acquire) == self.text_focus
                                    && IsWindow(focus).as_bool()
                                    && GetAncestor(focus, GA_ROOT) == bridge_win::hwnd(&target);
                                crate::game_session::foreground(bridge_win::hwnd(&target));
                                // Cross-thread activation is asynchronous. Drain its notification
                                // on this worker, bounded even if the launcher stops responding.
                                let activated = SendMessageTimeoutW(
                                    bridge_win::hwnd(&target),
                                    WM_NULL,
                                    WPARAM(0),
                                    LPARAM(0),
                                    SMTO_ABORTIFHUNG,
                                    250,
                                    None,
                                )
                                .0 != 0;
                                if valid
                                    && activated
                                    && self.guarded()
                                    && focused_child() == self.text_focus
                                {
                                    let input: Vec<INPUT> = text
                                        .encode_utf16()
                                        .filter(|&v| v >= 32)
                                        .flat_map(|v| {
                                            [unicode_input(v, false), unicode_input(v, true)]
                                        })
                                        .collect();
                                    if send(&input) {
                                        self.kind = self.text_mode;
                                        self.mode.store(
                                            if self.kind == Mode::Mouse { 2 } else { 1 },
                                            Ordering::Release,
                                        );
                                        if let Some(target)=self.active.clone(){self.emit(Event::Fallback(self.kind,target));}
                                    } else {
                                        self.emit(Event::Message(
                                            "O aplicativo não aceitou o texto.".into(),
                                        ));
                                    }
                                } else {
                                    self.emit(Event::Message("O campo em foco mudou. Selecione-o novamente antes de digitar.".into()));
                                }
                            }
                        }
                        self.text_focus = 0;
                        TEXT_FOCUS.store(0, Ordering::Release);
                    }
                }
            }
            let now=Instant::now();
            let active_error=self.active.clone();
            let mut expired=false;
            self.errors.retain(|(target,at)|{
                if now<*at {return true;}
                if bridge_win::check(target).is_ok(){
                    let _=PostMessageW(bridge_win::hwnd(target),WM_CLOSE,WPARAM(0),LPARAM(0));
                    expired |= active_error.as_ref().is_some_and(|active|active.same_window(target));
                }
                false
            });
            if expired {self.close();self.emit(Event::RecoveredError("O aviso de falha excedeu 15 segundos. Voltando ao console.".into()));}
            self.poll_reply();
            self.skip_step();
            // O mouse do controle (`mouse_controle`) é quem age na janela apresentada em modo mouse.
            let apresentada = if self.kind == Mode::Mouse { self.active.as_ref().map_or(0, |t| bridge_win::hwnd(t).0 as usize) } else { 0 };
            crate::mouse_controle::ASSISTENTE_MOUSE.store(apresentada, Ordering::Release);
            if moving {
                self.motion();
            }
        }
    }
    unsafe fn guarded(&self) -> bool {
        self.active.as_ref().is_some_and(|t| {
            GetAncestor(GetForegroundWindow(), GA_ROOT) == bridge_win::hwnd(t)
                && bridge_win::check(t).is_ok()
        })
    }
    unsafe fn input(&mut self, k: Kind) {
        if self.kind == Mode::Actions {
            return;
        }
        if !self.guarded() {
            self.reset();
            return;
        }
        /* D-PAD IN MOUSE MODE: arrow keys. Launchers drawn by the game (Shadow
         * of the Tomb Raider) answer to arrows + Enter, and a controller has a
         * D-pad. The stick also produces `Move`, so a `Move` only counts as an
         * arrow while the stick is centered (then it came from the D-pad). */
        if self.kind == Mode::Mouse {
            if let Kind::Move(direction) = k {
                if crate::mouse_controle::curva(self.axis.0, self.axis.1, 0.12) != (0., 0.) || !self.guarded() {
                    return;
                }
                let arrow = match direction {
                    Direction::Up => VK_UP,
                    Direction::Down => VK_DOWN,
                    Direction::Left => VK_LEFT,
                    Direction::Right => VK_RIGHT,
                };
                self.keys_nav = true;
                if !key(arrow, false) {
                    self.reset();
                }
                return;
            }
            // After D-pad navigation, A confirms (Enter) and B goes back (Esc).
            if self.keys_nav && matches!(k, Kind::Accept | Kind::Back) && self.guarded() {
                if !key(if k == Kind::Accept { VK_RETURN } else { VK_ESCAPE }, false) {
                    self.reset();
                }
                return;
            }
        }
        // O analógico direito apertado só tem uso no teclado da própria Tungsten.
        if k == Kind::R3 { return; }
        if self.kind == Mode::Mouse
            && matches!(
                k,
                Kind::Accept
                    | Kind::Back
                    | Kind::FilterPrev
                    | Kind::FilterNext
                    | Kind::TabPrev
                    | Kind::TabNext
            )
            && !self.pointer_inside()
        {
            self.emit(Event::Message(
                "Mova o cursor para dentro do aplicativo antes de clicar.".into(),
            ));
            return;
        }
        let result = match k {
            Kind::Axis { x, y } => {
                /* O ANALÓGICO CRU, e o relógio do movimento NÃO recomeça aqui. Antes cada
                 * leitura do analógico (centenas por segundo) zerava o relógio, o passo
                 * seguinte media quase zero de tempo e o cursor quase não andava: a
                 * velocidade dependia de quanto o analógico tremia. */
                let parado = crate::mouse_controle::curva(self.axis.0, self.axis.1, 0.12) == (0., 0.);
                self.axis = (x, y);
                let anda = crate::mouse_controle::curva(x, y, 0.12) != (0., 0.);
                // Mexer o analógico volta para o cursor: A clica de novo.
                if anda { self.keys_nav = false; }
                if parado && anda { self.last_motion = Instant::now(); }
                return;
            }
            Kind::Accept | Kind::FilterNext if self.kind == Mode::Mouse => {
                mouse(MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP)
            }
            Kind::Back if self.kind == Mode::Mouse => {
                mouse(MOUSEEVENTF_RIGHTDOWN, MOUSEEVENTF_RIGHTUP)
            }
            Kind::Alternate if self.kind == Mode::Mouse => key(VK_ESCAPE, false),
            Kind::FilterPrev if self.kind == Mode::Mouse => {
                send(&[mouse_input(0, 0, MOUSEEVENTF_WHEEL, 120)])
            }
            Kind::TabPrev if self.kind == Mode::Mouse => {
                send(&[mouse_input(0, 0, MOUSEEVENTF_WHEEL, 120)])
            }
            Kind::TabNext if self.kind == Mode::Mouse => {
                send(&[mouse_input(0, 0, MOUSEEVENTF_WHEEL, (-120i32) as u32)])
            }
            Kind::Move(Direction::Up | Direction::Left) if self.kind == Mode::Keyboard => {
                key(VK_TAB, true)
            }
            Kind::Move(Direction::Down | Direction::Right) if self.kind == Mode::Keyboard => {
                key(VK_TAB, false)
            }
            Kind::Accept => key(VK_RETURN, false),
            Kind::Back => key(VK_ESCAPE, false),
            Kind::Alternate => key(VK_SPACE, false),
            _ => return,
        };
        if !result {
            self.reset();
            self.emit(Event::Message(
                "O Windows não aceitou a entrada neste aplicativo.".into(),
            ));
        }
    }
    unsafe fn motion(&mut self) {
        // O mouse do controle já está movendo o cursor: dois movendo brigariam.
        if crate::mouse_controle::NO_ASSISTENTE.load(Ordering::Acquire) {
            self.axis = (0., 0.);
            return;
        }
        if !self.guarded() {
            self.reset();
            return;
        }
        let dt = self.last_motion.elapsed().as_secs_f32().min(0.025);
        self.last_motion = Instant::now();
        // A mesma conta do mouse do modo livre: zona morta redonda, curva, e a velocidade
        // da altura da tela (a de antes, fixa, levava 3,5 s para atravessar uma TV 4K).
        let (vx, vy) = crate::mouse_controle::curva(self.axis.0, self.axis.1, 0.12);
        let altura = self.active.as_ref().and_then(|t| crate::monitors::rect_of(crate::monitors::of_window(bridge_win::hwnd(t)))).map_or(1080, |r| r.bottom - r.top) as f32;
        let v = crate::mouse_controle::velocidade(altura) * dt;
        self.fraction.0 += vx * v;
        self.fraction.1 += vy * v;
        let (x, y) = (self.fraction.0 as i32, self.fraction.1 as i32);
        self.fraction.0 -= x as f32;
        self.fraction.1 -= y as f32;
        if x != 0 || y != 0 {
            let mut pos = POINT::default();
            let mut rect = RECT::default();
            if let Some(t) = self.active.as_ref() {
                if GetCursorPos(&mut pos).is_ok()
                    && GetWindowRect(bridge_win::hwnd(t), &mut rect).is_ok()
                    && rect.right > rect.left
                    && rect.bottom > rect.top
                {
                    let nx = (pos.x + x).clamp(rect.left, rect.right - 1);
                    let ny = (pos.y + y).clamp(rect.top, rect.bottom - 1);
                    crate::mouse_controle::mover_para(nx, ny);
                }
            }
        }
    }
    unsafe fn pointer_inside(&self) -> bool {
        let mut pos = POINT::default();
        GetCursorPos(&mut pos).is_ok()
            && self
                .active
                .as_ref()
                .is_some_and(|t| GetAncestor(WindowFromPoint(pos), GA_ROOT) == bridge_win::hwnd(t))
    }
}
#[cfg(test)]
fn deadzone(x: f32) -> f32 {
    if !x.is_finite() || x.abs() < 0.18 {
        0.
    } else {
        x.signum() * ((x.abs().min(1.) - 0.18) / 0.82).powi(2)
    }
}
unsafe fn send(inputs: &[INPUT]) -> bool {
    SendInput(inputs, std::mem::size_of::<INPUT>() as i32) == inputs.len() as u32
}
fn keyboard_input(v: VIRTUAL_KEY, up: bool) -> INPUT {
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: v,
                // As setas são teclas "estendidas": sem a marca, viram as do teclado numérico.
                dwFlags: if matches!(v, VK_UP | VK_DOWN | VK_LEFT | VK_RIGHT) { KEYEVENTF_EXTENDEDKEY } else { KEYBD_EVENT_FLAGS(0) }
                    | if up { KEYEVENTF_KEYUP } else { KEYBD_EVENT_FLAGS(0) },
                ..Default::default()
            },
        },
    }
}
fn unicode_input(v: u16, up: bool) -> INPUT {
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wScan: v,
                dwFlags: KEYEVENTF_UNICODE
                    | if up {
                        KEYEVENTF_KEYUP
                    } else {
                        KEYBD_EVENT_FLAGS(0)
                    },
                ..Default::default()
            },
        },
    }
}
unsafe fn focused_child() -> u64 {
    let thread = GetWindowThreadProcessId(GetForegroundWindow(), None);
    let mut info = GUITHREADINFO {
        cbSize: std::mem::size_of::<GUITHREADINFO>() as u32,
        ..Default::default()
    };
    if GetGUIThreadInfo(thread, &mut info).is_ok() {
        info.hwndFocus.0 as usize as u64
    } else {
        0
    }
}
unsafe fn key(v: VIRTUAL_KEY, shift: bool) -> bool {
    if shift {
        send(&[
            keyboard_input(VK_SHIFT, false),
            keyboard_input(v, false),
            keyboard_input(v, true),
            keyboard_input(VK_SHIFT, true),
        ])
    } else {
        send(&[keyboard_input(v, false), keyboard_input(v, true)])
    }
}
fn mouse_input(x: i32, y: i32, flags: MOUSE_EVENT_FLAGS, data: u32) -> INPUT {
    INPUT {
        r#type: INPUT_MOUSE,
        Anonymous: INPUT_0 {
            mi: MOUSEINPUT {
                dx: x,
                dy: y,
                dwFlags: flags,
                mouseData: data,
                ..Default::default()
            },
        },
    }
}
unsafe fn mouse(down: MOUSE_EVENT_FLAGS, up: MOUSE_EVENT_FLAGS) -> bool {
    let [down, up] = [down, up].map(crate::mouse_controle::botao_do_windows);
    send(&[mouse_input(0, 0, down, 0), mouse_input(0, 0, up, 0)])
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn virtual_mouse_is_still_in_deadzone() {
        assert_eq!(deadzone(0.17), 0.);
        assert_eq!(deadzone(f32::NAN), 0.);
        assert_eq!(deadzone(1.), 1.);
        assert_eq!(deadzone(-1.), -1.);
    }
}

#[cfg(test)]
mod launcher_escondido {
    use super::*;
    /// Um launcher de mentira (WinForms, com um "Jogar") numa pasta de jogo de mentira: ele é
    /// reconhecido, não é apresentado, o botão é apertado uma vez e ele some. E o que pede senha é
    /// mostrado sem apertar nada.
    ///
    /// Só roda numa área de trabalho separada (ver `E:/vtmp/desktop.py`): abre janelas de verdade.
    /// Precisa do `ui_bridge.exe` ao lado do executável do teste.
    #[test]
    #[ignore]
    fn aperta_o_jogar_atras_da_arte() {
        assert!(std::env::var_os("VITRINE_OUTRO_DESKTOP").is_some(), "só na área de trabalho de teste");
        for (senha, espera_apertar) in [(false, true), (true, false)] {
            let dir = std::env::temp_dir().join(format!("vitrine-launcher-{}-{senha}", std::process::id()));
            std::fs::create_dir_all(&dir).unwrap();
            let (script, marca) = (dir.join("l.ps1"), dir.join("apertou.txt"));
            let campo = if senha { "$t=New-Object Windows.Forms.TextBox;$t.UseSystemPasswordChar=$true;$t.Top=60;$f.Controls.Add($t);" } else { "" };
            std::fs::write(&script, format!("Add-Type -A System.Windows.Forms;$f=New-Object Windows.Forms.Form;$f.Text='Launcher falso';$b=New-Object Windows.Forms.Button;$b.Text='Jogar';$b.Add_Click({{Add-Content '{}' 'x';$f.Hide();Start-Sleep 1;$f.Close()}});$f.Controls.Add($b);{campo}[void]$f.ShowDialog()", marca.display())).unwrap();
            let ps = "C:\\Windows\\System32\\WindowsPowerShell\\v1.0\\powershell.exe";
            let mut filho = std::process::Command::new(ps).creation_flags(0x08000000).args(["-NoProfile", "-STA", "-ExecutionPolicy", "Bypass", "-File"]).arg(&script).spawn().unwrap();
            let alvo = (0..200).find_map(|_| unsafe {
                std::thread::sleep(Duration::from_millis(100));
                FindWindowW(None, &windows::core::HSTRING::from("Launcher falso")).ok().and_then(|h| bridge_win::target(h))
            }).expect("a janela do launcher falso");
            let (tx, rx) = crate::wake::channel();
            let mut w = unsafe { Worker::new(tx, Arc::new(AtomicU32::new(0)), true, Arc::new(AtomicU64::new(1))) };
            w.scope = Some(Scope { root: "c:\\windows\\system32\\windowspowershell\\".into(), until: None });
            assert!(unsafe { w.skip(&alvo) }, "é o launcher do jogo: {} [{}]", alvo.exe, alvo.class);
            let (mut atras, mut mostrou) = (0, false);
            let fim = Instant::now() + Duration::from_secs(15);
            while Instant::now() < fim && !mostrou && w.skipping.as_ref().is_some_and(|s| s.window.is_some()) {
                unsafe { w.poll_reply(); w.skip_step(); }
                while let Ok((_, e)) = rx.try_recv() {
                    match e { Event::Behind(Some(_)) => atras += 1, Event::Fallback(..) => mostrou = true, _ => {} }
                }
                std::thread::sleep(Duration::from_millis(15));
            }
            let vezes = std::fs::read_to_string(&marca).unwrap_or_default().lines().count();
            let _ = filho.kill(); let _ = filho.wait();
            let _ = std::fs::remove_dir_all(&dir);
            println!("senha={senha}: atrás={atras} apertou={vezes} mostrou={mostrou}");
            assert_eq!((atras, vezes, mostrou), (1, espera_apertar as usize, !espera_apertar));
        }
    }
}
