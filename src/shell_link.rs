//! Private named events connect the supervisor to exactly the child it spawned.
//! No network listener, shared tokens, per-frame file I/O or background heartbeat
//! thread: only progress of the actual UI loop proves that the UI is alive.
use std::time::{Duration, Instant};
use windows::{
    core::PCWSTR,
    Win32::{Foundation::*, System::Threading::*},
};

pub const ENV: &str = "VITRINE_SUPERVISOR_EVENTS";
pub fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}
pub struct Event(pub HANDLE);
impl Drop for Event {
    fn drop(&mut self) {
        unsafe {
            let _ = CloseHandle(self.0);
        }
    }
}
impl Event {
    pub fn create(name: &str, manual: bool) -> windows::core::Result<Self> {
        unsafe { CreateEventW(None, manual, false, PCWSTR(wide(name).as_ptr())).map(Self) }
    }
    fn open(name: &str) -> Option<Self> {
        unsafe {
            OpenEventW(
                EVENT_MODIFY_STATE | SYNCHRONIZATION_SYNCHRONIZE,
                false,
                PCWSTR(wide(name).as_ptr()),
            )
            .ok()
            .map(Self)
        }
    }
    pub fn set(&self) {
        unsafe {
            let _ = SetEvent(self.0);
        }
    }
    pub fn reset(&self) {
        unsafe {
            let _ = ResetEvent(self.0);
        }
    }
    pub fn take(&self) -> bool {
        if self.signaled() {
            self.reset();
            true
        } else {
            false
        }
    }
    pub fn signaled(&self) -> bool {
        unsafe { WaitForSingleObject(self.0, 0) == WAIT_OBJECT_0 }
    }
}

pub struct Link {
    restart: Option<Event>,
    ready: Event,
    pulse: Event,
    pause: Event,
    last: Instant,
    presented: bool,
    paused: bool,
}
impl Link {
    pub fn from_parent() -> Option<Self> {
        let prefix = std::env::var(ENV).ok()?;
        // Never pass the supervisor connection on to a launched game/helper.
        std::env::remove_var(ENV);
        if !prefix.starts_with("Local\\Vitrine.Child.") || prefix.len() > 128 {
            return None;
        }
        Some(Self {
            restart: Event::open(&format!("{prefix}.restart")),
            ready: Event::open(&format!("{prefix}.ready"))?,
            pulse: Event::open(&format!("{prefix}.pulse"))?,
            pause: Event::open(&format!("{prefix}.pause"))?,
            last: Instant::now(),
            presented: false,
            paused: false,
        })
    }
    pub fn restart(&self)->bool{if let Some(event)=&self.restart{event.set();true}else{false}}
    pub fn presented(&mut self) {
        if !self.presented {
            self.presented = true;
            self.ready.set();
        }
    }
    /// The UI itself must pulse even while it has no frame to present.
    pub fn deadline(&self) -> Instant { self.last + Duration::from_secs(1) }
    pub fn tick(&mut self) -> bool {
        if self.paused {
            self.paused = self.pause.signaled();
        }
        if self.last.elapsed() >= Duration::from_secs(1) {
            self.pulse.set();
            self.last = Instant::now();
            self.paused = self.pause.signaled();
        }
        self.paused
    }
}
