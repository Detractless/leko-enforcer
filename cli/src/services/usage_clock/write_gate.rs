//! When the usage files may be written: the state file at most every 30 s and the day file at
//! most every 60 s, plus at once when the caller forces it. Time is the tick's own clock, so a
//! test with stated moments sees the same gaps as a real run.

pub const STATE_EVERY_SECONDS: i64 = 30;
/// While a rule's time used is going up: the page's countdown reads the saved state every 10 s,
/// so a 30 s gap would hand it an old count and make it jump back up.
pub const LIVE_STATE_EVERY_SECONDS: i64 = 5;
pub const DAY_EVERY_SECONDS: i64 = 60;

#[derive(Debug, Default)]
pub struct WriteGate {
    state_at: Option<i64>,
    day_at: Option<i64>,
}

fn due(last: Option<i64>, now: i64, every: i64) -> bool {
    last.is_none_or(|at| now - at >= every || now < at)
}

impl WriteGate {
    /// The state file needs a write: it changed, and it is due or the write is forced.
    pub fn state_due(&self, now: i64, dirty: bool, force: bool) -> bool {
        dirty && (force || due(self.state_at, now, STATE_EVERY_SECONDS))
    }

    /// The state file needs a write while time used is counting up: every 5 s.
    pub fn live_state_due(&self, now: i64, dirty: bool) -> bool {
        dirty && due(self.state_at, now, LIVE_STATE_EVERY_SECONDS)
    }

    pub fn day_due(&self, now: i64, dirty: bool, force: bool) -> bool {
        dirty && (force || due(self.day_at, now, DAY_EVERY_SECONDS))
    }

    pub fn state_written(&mut self, now: i64) {
        self.state_at = Some(now);
    }

    pub fn day_written(&mut self, now: i64) {
        self.day_at = Some(now);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn writes_wait_for_their_interval_unless_forced_and_never_happen_when_clean() {
        let mut gate = WriteGate::default();
        assert!(gate.state_due(100, true, false), "the first write is allowed");
        assert!(!gate.state_due(100, false, true), "nothing changed, nothing written");
        gate.state_written(100);
        gate.day_written(100);
        assert!(!gate.state_due(129, true, false));
        assert!(gate.state_due(130, true, false));
        assert!(gate.state_due(101, true, true));
        assert!(!gate.day_due(159, true, false));
        assert!(gate.day_due(160, true, false));
        assert!(gate.day_due(50, true, false), "a clock that went back does not stall writes");
        assert!(!gate.live_state_due(104, true) && gate.live_state_due(105, true), "a live count saves every 5 s");
        assert!(!gate.live_state_due(105, false), "nothing changed, nothing written");
    }
}
