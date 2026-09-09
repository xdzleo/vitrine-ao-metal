//! Console handoff policy. Background QA never activates a native window.
use std::time::{Duration, Instant};
use windows::Win32::{Foundation::HWND, UI::WindowsAndMessaging::*};
use windows::Win32::{
    Foundation::{LPARAM, WPARAM},
    UI::Accessibility::*,
};

pub const WM_FOREGROUND_CHANGED: u32 = WM_APP + 33;
thread_local! {static DASHBOARD:std::cell::Cell<HWND>=const{std::cell::Cell::new(HWND(std::ptr::null_mut()))};}
pub struct ForegroundWatch(HWINEVENTHOOK);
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
        (!hook.0.is_null()).then_some(Self(hook))
    }
}
impl Drop for ForegroundWatch {
    fn drop(&mut self) {
        unsafe {
            let _ = UnhookWinEvent(self.0);
        }
        DASHBOARD.with(|w| w.set(HWND::default()));
    }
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
        DASHBOARD.with(|w| {
            let _ = PostMessageW(w.get(), WM_FOREGROUND_CHANGED, WPARAM(0), LPARAM(0));
        });
    }
}

/// Inspect only on an OS foreground event, never in a frame/polling loop.
pub unsafe fn allows_foreground(
    dashboard: HWND,
    game: Option<&crate::bridge_model::Target>,
    launcher: Option<&crate::bridge_model::Target>,
) -> bool {
    let foreground = GetAncestor(GetForegroundWindow(), GA_ROOT);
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
}
impl Resume {
    pub fn new(target: crate::bridge_model::Target, ticket: u64) -> Self {
        Self {
            target,
            ticket,
            until: Instant::now() + Duration::from_millis(800),
        }
    }
    pub unsafe fn step(&mut self, dashboard: HWND, background: bool) -> ResumeState {
        if background || !crate::game_session::current_focus(self.ticket) {
            return ResumeState::Cancelled;
        }
        if crate::bridge_win::check(&self.target).is_err() {
            return ResumeState::Failed;
        }
        let game = crate::bridge_win::hwnd(&self.target);
        let foreground = GetAncestor(GetForegroundWindow(), GA_ROOT);
        if foreground == game && !IsIconic(game).as_bool() {
            return ResumeState::Done;
        }
        if Instant::now() >= self.until {
            return ResumeState::Failed;
        }
        // An unrelated user-selected app supersedes a pending resume. Do not
        // repeatedly steal its focus while waiting for a hung game's UI thread.
        if foreground != dashboard && foreground != game && !foreground.0.is_null() {
            return ResumeState::Cancelled;
        }
        crate::game_session::foreground_at(game, self.ticket);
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
            unsafe { resume.step(HWND::default(), true) },
            ResumeState::Cancelled
        ));
    }
}
