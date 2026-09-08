//! Bounded restart policy. Time is supplied by the caller, so suspend and tests
//! never depend on wall-clock timestamps or sleeps.
use std::time::Duration;

pub const STARTUP: Duration = Duration::from_secs(120);
pub const UNRESPONSIVE: Duration = Duration::from_secs(15);
const STABLE: Duration = Duration::from_secs(60);

#[derive(Debug, PartialEq, Eq)]
pub enum Decision {
    Exit,
    Restart(Duration),
    Recovery,
}

#[derive(Default)]
pub struct Policy {
    failures: u8,
}

impl Policy {
    pub fn ended(&mut self, success: bool, ready_for: Option<Duration>) -> Decision {
        if success {
            return Decision::Exit;
        }
        if ready_for.is_some_and(|time| time >= STABLE) {
            self.failures = 0;
        }
        self.failures += 1;
        match self.failures {
            1 => Decision::Restart(Duration::from_millis(250)),
            2 => Decision::Restart(Duration::from_secs(1)),
            _ => Decision::Recovery,
        }
    }
    /// A manual request grants one attempt, never another automatic crash loop.
    pub fn manual(&mut self) {
        self.failures = 2;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn normal_exit_never_restarts() {
        let mut p = Policy::default();
        assert_eq!(p.ended(true, None), Decision::Exit);
    }
    #[test]
    fn startup_crash_loop_stops_after_two_retries() {
        let mut p = Policy::default();
        assert_eq!(
            p.ended(false, None),
            Decision::Restart(Duration::from_millis(250))
        );
        assert_eq!(
            p.ended(false, None),
            Decision::Restart(Duration::from_secs(1))
        );
        assert_eq!(p.ended(false, None), Decision::Recovery);
        p.manual();
        assert_eq!(p.ended(false, None), Decision::Recovery);
    }
    #[test]
    fn only_a_stable_presented_shell_renews_budget() {
        let mut p = Policy::default();
        p.manual();
        assert_eq!(
            p.ended(false, Some(Duration::from_secs(59))),
            Decision::Recovery
        );
        assert_eq!(
            p.ended(false, Some(STABLE)),
            Decision::Restart(Duration::from_millis(250))
        );
    }
}
