//! How many seconds one tick may credit: the time since the last tick, cut to a small cap, and
//! nothing while the screen is locked. A sleep or a 10 minute stall therefore adds the cap at most.

use chrono::{DateTime, Utc};

/// The most a tick may credit on the real clock at the default 1 s interval.
pub const STRICT_CAP_SECONDS: u64 = 2;
/// The cap for a run on an `--at` time, where each run is a single stated moment.
pub const STATED_TIME_CAP_SECONDS: u64 = 3600;

/// The cap for one tick: 2 s at a 1 s interval, one second more than the interval otherwise.
pub fn cap_for(interval_ms: u64, stated_time: bool) -> u64 {
    if stated_time {
        STATED_TIME_CAP_SECONDS
    } else {
        ((interval_ms / 1000).max(1) + 1).max(STRICT_CAP_SECONDS)
    }
}

#[derive(Debug, Default)]
pub struct TickCredit {
    previous: Option<DateTime<Utc>>,
}

impl TickCredit {
    /// Seconds to credit for a tick at `now`. The first tick, a tick that goes back in time and a
    /// locked tick credit nothing; the clock still moves on so the tick after an unlock is short.
    pub fn credit(&mut self, now: DateTime<Utc>, locked: bool, cap: u64) -> u64 {
        let gap = self.previous.map_or(0, |before| now.signed_duration_since(before).num_seconds().max(0) as u64);
        self.previous = Some(now);
        if locked {
            0
        } else {
            gap.min(cap)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    fn at(seconds: i64) -> DateTime<Utc> {
        Utc.timestamp_opt(1_800_000_000 + seconds, 0).unwrap()
    }

    #[test]
    fn a_long_gap_a_lock_and_a_first_tick_are_cut_down() {
        let mut credit = TickCredit::default();
        assert_eq!(credit.credit(at(0), false, 2), 0);
        assert_eq!(credit.credit(at(1), false, 2), 1);
        assert_eq!(credit.credit(at(601), false, 2), 2);
        assert_eq!(credit.credit(at(602), true, 2), 0);
        assert_eq!(credit.credit(at(603), false, 2), 1);
        assert_eq!(credit.credit(at(500), false, 2), 0);
        assert_eq!(cap_for(1000, false), 2);
        assert_eq!(cap_for(1000, true), 3600);
    }
}
