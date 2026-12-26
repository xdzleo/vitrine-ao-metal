//! Console handoff policy. Background QA never activates a native window.
use std::time::{Duration, Instant};
use windows::Win32::{Foundation::HWND, UI::WindowsAndMessaging::*};
use windows::Win32::{
    Foundation::{LPARAM, WPARAM},
    UI::Accessibility::*,
};

pub const WM_FOREGROUND_CHANGED: u32 = WM_APP + 33;
thread_local! {static DASHBOARD:std::cell::Cell<HWND>=const{std::cell::Cell::new(HWND(std::ptr::null_mut()))};}
/// O aviso da frente e o do Alt+Tab (que abre e fecha sem, às vezes, nenhuma janela dele aparecer).
pub struct ForegroundWatch(HWINEVENTHOOK, HWINEVENTHOOK);
impl ForegroundWatch {
    pub unsafe fn new(dashboard: HWND, background: bool) -> Option<Self> {
        if background {
            return None;
        }
        DASHBOARD.with(|w| w.set(dashboard));
        let hook = SetWinEventHook(
            EVENT_SYSTEM_FOREGROUND,
            EVENT_SYSTEM_FOREGROUND,
            None,
            Some(foreground_changed),
            0,
            0,
            WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS,
        );
        let troca = SetWinEventHook(EVENT_SYSTEM_SWITCHSTART, EVENT_SYSTEM_SWITCHEND, None, Some(alt_tab), 0, 0, WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS);
        (!hook.0.is_null()).then_some(Self(hook, troca))
    }
}
impl Drop for ForegroundWatch {
    fn drop(&mut self) {
        unsafe {
            let _ = UnhookWinEvent(self.0);
            if !self.1.0.is_null() { let _ = UnhookWinEvent(self.1); }
        }
        DASHBOARD.with(|w| w.set(HWND::default()));
    }
}
unsafe extern "system" fn alt_tab(_: HWINEVENTHOOK, _: u32, _: HWND, _: i32, _: i32, _: u32, _: u32) {
    crate::saida_da_pessoa::gesto();
}
unsafe extern "system" fn foreground_changed(
    _: HWINEVENTHOOK,
    _: u32,
    window: HWND,
    _: i32,
    _: i32,
    _: u32,
    _: u32,
) {
    if !window.0.is_null() {
        crate::saida_da_pessoa::ganhou_a_frente(window);
        DASHBOARD.with(|w| {
            let _ = PostMessageW(w.get(), WM_FOREGROUND_CHANGED, WPARAM(0), LPARAM(0));
        });
    }
}

/// `user32!HungWindowFromGhostWindow` is exported but absent from the import
/// library, so it is resolved once at run time. Missing, ghosts stay foreign.
unsafe fn hung_window_from_ghost(ghost: HWND) -> HWND {
    type Lookup = unsafe extern "system" fn(HWND) -> HWND;
    static LOOKUP: std::sync::OnceLock<Option<Lookup>> = std::sync::OnceLock::new();
    let lookup = LOOKUP.get_or_init(|| {
        use windows::{core::{s, w}, Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress}};
        let user32 = GetModuleHandleW(w!("user32.dll")).ok()?;
        GetProcAddress(user32, s!("HungWindowFromGhostWindow")).map(|f| std::mem::transmute::<_, Lookup>(f))
    });
    lookup.map_or(HWND::default(), |f| f(ghost))
}

/// The foreground root window, seen through a DWM ghost. A game leaving
/// exclusive fullscreen stops pumping messages until it is active again, and
/// Windows covers it with a "Ghost" window from another process. That ghost IS
/// the game for focus decisions: treating it as foreign made the guard pull the
/// dashboard back over the game being resumed.
pub unsafe fn foreground_root() -> HWND {
    let foreground = GetAncestor(GetForegroundWindow(), GA_ROOT);
    let mut class = [0u16; 16];
    let n = GetClassNameW(foreground, &mut class).max(0) as usize;
    if String::from_utf16_lossy(&class[..n]) == "Ghost" {
        let hung = hung_window_from_ghost(foreground);
        if !hung.0.is_null() {
            return hung;
        }
    }
    foreground
}

/// The Steam client's main window (store/library), not one of its dialogs.
/// Launching `steam://rungameid` brings it forward; on the console screen it
/// only covers the dashboard, and a controller cannot dismiss it.
pub unsafe fn is_steam_client(window: HWND) -> bool {
    let Some(target) = crate::bridge_win::target(window) else {
        return false;
    };
    target.class == "SDL_app"
        && target.title == "Steam"
        && target.exe.to_ascii_lowercase().ends_with("\\steamwebhelper.exe")
}

/// Any Steam client window ("Launching...", update and cloud dialogs). While
/// the dashboard is opening a game they belong on the console screen, even
/// though Steam creates them on the screen where its own client lives.
pub unsafe fn is_steam_window(window: HWND) -> bool {
    crate::bridge_win::target(window).is_some_and(|t| t.exe.to_ascii_lowercase().ends_with("\\steamwebhelper.exe"))
}

/// Inspect only on an OS foreground event, never in a frame/polling loop.
pub unsafe fn allows_foreground(
    dashboard: HWND,
    game: Option<&crate::bridge_model::Target>,
    launcher: Option<&crate::bridge_model::Target>,
) -> bool {
    let foreground = foreground_root();
    if foreground == dashboard || foreground.0.is_null() {
        return true;
    }
    let mut pid = 0;
    GetWindowThreadProcessId(foreground, Some(&mut pid));
    if pid == std::process::id() {
        return true;
    }
    [game, launcher]
        .into_iter()
        .flatten()
        .any(|target| pid == target.pid && crate::bridge_win::check(target).is_ok())
}

pub enum ResumeState {
    Waiting,
    Done,
    Failed,
    Cancelled,
}
pub struct Resume {
    target: crate::bridge_model::Target,
    ticket: u64,
    until: Instant,
    /// A última vez que a frente foi pedida com outra janela nela (ver `main::pedir_foco_do_jogo`).
    pub pedida_em: Option<Instant>,
    /// Desde quando o jogo está na frente. A retomada só termina depois de ele
    /// FICAR lá: o Windows chega a mostrá-lo na frente por 10 ms e desfazer a
    /// troca (medido), e uma retomada dada por feita nesse instante deixava o
    /// jogo atrás sem ninguém tentar de novo.
    na_frente_desde: Option<Instant>,
    /// O último pedido da frente: pedir a cada volta do laço só enche a fila de mensagens do jogo.
    pedida_ao_jogo: Option<Instant>,
}

/// Quanto o jogo precisa ficar na frente para a retomada contar.
pub const FICAR_NA_FRENTE: Duration = Duration::from_millis(200);
impl Resume {
    /// The game stopped pumping messages ("Not responding"). It cannot take
    /// the screen back, and the dashboard should say so instead of a generic
    /// activation failure.
    pub unsafe fn game_hung(&self) -> bool {
        IsHungAppWindow(crate::bridge_win::hwnd(&self.target)).as_bool()
    }
    pub fn target(&self) -> &crate::bridge_model::Target {
        &self.target
    }
    pub fn ticket(&self) -> u64 {
        self.ticket
    }
    pub fn new(target: crate::bridge_model::Target, ticket: u64) -> Self {
        Self {
            target,
            ticket,
            pedida_em: None,
            na_frente_desde: None,
            pedida_ao_jogo: None,
            // Exclusive fullscreen games switch the display mode back on
            // activation; 800 ms reported failure while Lies of P was still
            // coming back.
            until: Instant::now() + Duration::from_millis(3000),
        }
    }
    /// Quando olhar de novo. A volta do menu é coisa de um instante e é seguida de perto; um jogo que
    /// ainda está abrindo demora, e é quando ele mais precisa do processador.
    pub fn proxima(&self) -> Duration {
        let resta = self.until.saturating_duration_since(Instant::now());
        Duration::from_millis(if resta > Duration::from_millis(2500) { 8 } else { 40 })
    }
    /// `superseded`: a pessoa está em outra coisa (a outra tela, uma janela por
    /// cima apresentada pelo controle). Qualquer outra janela na frente, na tela
    /// do console, NÃO para a retomada: o jogo volta para a frente dela.
    pub unsafe fn step(&mut self, dashboard: HWND, background: bool, superseded: bool) -> ResumeState {
        if background || !crate::game_session::current_focus(self.ticket) {
            return ResumeState::Cancelled;
        }
        if crate::bridge_win::check(&self.target).is_err() {
            return ResumeState::Failed;
        }
        let game = crate::bridge_win::hwnd(&self.target);
        let foreground = foreground_root();
        if foreground == game && !IsIconic(game).as_bool() {
            let desde = *self.na_frente_desde.get_or_insert_with(Instant::now);
            if desde.elapsed() >= FICAR_NA_FRENTE {
                return ResumeState::Done;
            }
            // Na frente, esperando confirmar: não pede a frente de novo.
            return ResumeState::Waiting;
        }
        self.na_frente_desde = None;
        if Instant::now() >= self.until {
            return ResumeState::Failed;
        }
        // Someone using the other screen, or a presented popup, supersedes a
        // pending resume. Do not repeatedly steal its focus.
        if superseded && foreground != dashboard && foreground != game && !foreground.0.is_null() {
            return ResumeState::Cancelled;
        }
        if self.pedida_ao_jogo.is_none_or(|t| t.elapsed() >= Duration::from_millis(30)) {
            self.pedida_ao_jogo = Some(Instant::now());
            crate::game_session::foreground_at(game, self.ticket);
        }
        // SetForegroundWindow is asynchronous across input queues. Confirm on
        // the next wake; the resident dashboard stays put throughout.
        ResumeState::Waiting
    }
}

#[derive(Default)]
pub struct MessageExpiry {
    value: String,
    until: Option<Instant>,
}
impl MessageExpiry {
    pub fn step(&mut self, message: &mut String, now: Instant) -> bool {
        if *message != self.value {
            self.value.clone_from(message);
            self.until = (!message.is_empty()).then_some(now + Duration::from_secs(15));
        }
        if self.until.is_some_and(|until| now >= until) {
            message.clear();
            self.value.clear();
            self.until = None;
            return true;
        }
        false
    }
    pub fn deadline(&self) -> Option<Instant> {
        self.until
    }
}

#[derive(Default)]
pub struct GuideProbe {
    start: Option<u64>,
    decision_ms: f64,
    focus_ms: Option<f64>,
    sequence: u64,
}
impl GuideProbe {
    pub fn begin(&mut self, at: u64) {
        self.start = Some(at);
        self.focus_ms = None;
        self.sequence += 1;
        self.decision_ms = crate::input::ticks_to_ms(crate::input::qpc().saturating_sub(at));
    }
    pub unsafe fn foreground(&mut self, dashboard: HWND, background: bool) {
        if !background
            && self.focus_ms.is_none()
            && GetAncestor(GetForegroundWindow(), GA_ROOT) == dashboard
        {
            if let Some(at) = self.start {
                self.focus_ms = Some(crate::input::ticks_to_ms(
                    crate::input::qpc().saturating_sub(at),
                ));
            }
        }
    }
    pub unsafe fn submitted(
        &mut self,
        dashboard: HWND,
        background: bool,
        directory: Option<&std::path::Path>,
    ) {
        self.foreground(dashboard, background);
        let Some(at) = self.start.take() else {
            return;
        };
        let elapsed = crate::input::ticks_to_ms(crate::input::qpc().saturating_sub(at));
        let value = serde_json::json!({"sample":self.sequence,"decision_ms":self.decision_ms,
            "foreground_ms":self.focus_ms,"submit_ms":elapsed,"offscreen":background,
            "physical_input_to_photon_measured":false});
        // Disk receipts are opt-in diagnostics only, never normal frame work.
        if let Some(directory) = directory {
            use std::io::Write;
            if let Ok(mut file) = std::fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(directory.join("guide-latency.jsonl"))
            {
                let _ = writeln!(file, "{value}");
            }
        }
        eprintln!("guide latency: {value}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn error_expires_at_fifteen_seconds_and_new_errors_get_their_own_deadline() {
        let now = Instant::now();
        let mut expiry = MessageExpiry::default();
        let mut message = "Falhou".into();
        assert!(!expiry.step(&mut message, now));
        assert!(!expiry.step(&mut message, now + Duration::from_millis(14999)));
        assert!(expiry.step(&mut message, now + Duration::from_secs(15)));
        assert!(message.is_empty());
        message = "Outro erro".into();
        expiry.step(&mut message, now + Duration::from_secs(20));
        assert_eq!(expiry.deadline(), Some(now + Duration::from_secs(35)));
        message.clear();
        expiry.step(&mut message, now + Duration::from_secs(21));
        assert!(expiry.deadline().is_none());
    }
    #[test]
    fn hidden_resume_never_touches_even_an_invalid_window() {
        let mut resume = Resume::new(Default::default(), 0);
        assert!(matches!(
            unsafe { resume.step(HWND::default(), true, false) },
            ResumeState::Cancelled
        ));
    }
}
