//! Coalesced worker notifications and deadlines for the UI thread.
//! Data is published before SetEvent. The auto-reset event is a hint to drain
//! every queue, never a count of messages; a burst requires only one wake.
use std::{
    sync::{mpsc, OnceLock},
    time::{Duration, Instant},
};
use windows::Win32::{
    Foundation::{CloseHandle, HANDLE},
    System::Threading::{CreateEventW, SetEvent, INFINITE},
};

struct Signal(HANDLE);
// An event handle can be signaled across threads. The process-wide instance is
// never closed while workers or the UI can use it; local test instances join
// their producers before Drop.
unsafe impl Send for Signal {}
unsafe impl Sync for Signal {}
impl Signal {
    fn new() -> Option<Self> {
        unsafe { CreateEventW(None, false, false, None).ok().map(Self) }
    }
    fn notify(&self) {
        unsafe {
            let _ = SetEvent(self.0);
        }
    }
}
impl Drop for Signal {
    fn drop(&mut self) {
        unsafe {
            let _ = CloseHandle(self.0);
        }
    }
}
static SIGNAL: OnceLock<Option<Signal>> = OnceLock::new();
pub fn handle() -> Option<HANDLE> {
    SIGNAL.get_or_init(Signal::new).as_ref().map(|s| s.0)
}
pub fn notify() {
    if let Some(signal) = SIGNAL.get_or_init(Signal::new) {
        signal.notify();
    }
}

pub struct Sender<T>(mpsc::Sender<T>);
impl<T> Clone for Sender<T> {
    fn clone(&self) -> Self {
        Self(self.0.clone())
    }
}
impl<T> Sender<T> {
    pub fn send(&self, value: T) -> Result<(), mpsc::SendError<T>> {
        self.0.send(value)?;
        notify();
        Ok(())
    }
}
pub fn channel<T>() -> (Sender<T>, mpsc::Receiver<T>) {
    let (tx, rx) = mpsc::channel();
    (Sender(tx), rx)
}

/// Relative Win32 timeouts must round UP: a fractional millisecond rounded to
/// zero would busy-spin. INFINITE is reserved for the absence of a deadline.
pub fn timeout_ms(now: Instant, deadline: Option<Instant>) -> u32 {
    deadline.map_or(INFINITE, |at| {
        let ns = at.saturating_duration_since(now).as_nanos();
        ((ns + 999_999) / 1_000_000).min((INFINITE - 1) as u128) as u32
    })
}
pub struct Deadlines {
    now: Instant,
    next: Option<Instant>,
}
impl Deadlines {
    pub fn new(now: Instant) -> Self {
        Self { now, next: None }
    }
    pub fn at(&mut self, deadline: Option<Instant>) {
        if let Some(at) = deadline {
            self.next = Some(self.next.map_or(at, |old| old.min(at)));
        }
    }
    pub fn after(&mut self, delay: Duration) {
        self.at(self.now.checked_add(delay));
    }
    pub fn timeout_ms(&self) -> u32 {
        timeout_ms(self.now, self.next)
    }
}
pub fn next_minute_ms(second: u16, millisecond: u16) -> u64 {
    60_000u64
        .saturating_sub(second as u64 * 1000 + millisecond as u64)
        .max(1)
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::{
        Foundation::{WAIT_OBJECT_0, WAIT_TIMEOUT},
        System::Threading::WaitForSingleObject,
    };
    #[test]
    fn rounds_up_and_never_confuses_long_deadline_with_infinite() {
        let now = Instant::now();
        assert_eq!(timeout_ms(now, None), INFINITE);
        assert_eq!(timeout_ms(now, Some(now - Duration::from_millis(1))), 0);
        assert_eq!(timeout_ms(now, Some(now + Duration::from_nanos(1))), 1);
        assert_eq!(timeout_ms(now, Some(now + Duration::from_micros(1001))), 2);
        assert_eq!(
            timeout_ms(now, Some(now + Duration::from_secs(u32::MAX as u64))),
            INFINITE - 1
        );
    }
    #[test]
    fn earliest_deadline_wins() {
        let now = Instant::now();
        let mut wait = Deadlines::new(now);
        wait.at(None);
        wait.after(Duration::from_secs(1));
        wait.after(Duration::from_millis(16));
        wait.at(Some(now + Duration::from_secs(60)));
        assert_eq!(wait.timeout_ms(), 16);
        assert_eq!(next_minute_ms(59, 999), 1);
        assert_eq!(next_minute_ms(0, 0), 60_000);
        assert_eq!(next_minute_ms(31, 234), 28_766);
    }
    #[test]
    fn pre_wait_notifications_coalesce_without_losing_queued_data() {
        let signal = Signal::new().unwrap();
        let (tx, rx) = mpsc::channel();
        for n in 0..100 {
            tx.send(n).unwrap();
            signal.notify();
        }
        assert_eq!(
            unsafe { WaitForSingleObject(signal.0, 1000) },
            WAIT_OBJECT_0
        );
        assert_eq!(
            rx.try_iter().collect::<Vec<_>>(),
            (0..100).collect::<Vec<_>>()
        );
        assert_eq!(unsafe { WaitForSingleObject(signal.0, 0) }, WAIT_TIMEOUT);
    }
    #[test]
    fn publication_racing_the_wait_does_not_get_lost() {
        let signal = std::sync::Arc::new(Signal::new().unwrap());
        let worker = signal.clone();
        let (tx, rx) = mpsc::channel();
        let (ack, ready) = mpsc::channel();
        let thread = std::thread::spawn(move || {
            for n in 0..5000 {
                ready.recv().unwrap();
                tx.send(n).unwrap();
                worker.notify();
            }
        });
        for n in 0..5000 {
            assert!(rx.try_recv().is_err());
            ack.send(()).unwrap();
            assert_eq!(
                unsafe { WaitForSingleObject(signal.0, 2000) },
                WAIT_OBJECT_0
            );
            assert_eq!(rx.try_recv().unwrap(), n);
        }
        thread.join().unwrap();
    }
}
