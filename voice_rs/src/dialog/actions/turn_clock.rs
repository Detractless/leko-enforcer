//! The clock a turn reads: the real one in the voice process, a scripted one in tests, so the
//! 50 second frame timer, schedule ends and seal checks all move together on one time.

use std::fmt::Debug;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use leko_core::domain::ProofNow;

pub trait TurnClock: Send + Sync + Debug {
    /// The wall time, uptime and boot that seal checks and schedules use.
    fn proof_now(&self) -> ProofNow;
    /// The monotonic time the frame timer uses.
    fn instant(&self) -> Instant;
}

/// The real clock in the Mac's own time zone.
#[derive(Debug, Default)]
pub struct SystemTurnClock;

impl TurnClock for SystemTurnClock {
    fn proof_now(&self) -> ProofNow {
        leko_core::io::clock_mark::system_proof_now()
    }

    fn instant(&self) -> Instant {
        Instant::now()
    }
}

/// A clock that only moves when a test calls `advance`.
#[derive(Debug)]
pub struct ScriptedClock {
    start: ProofNow,
    base: Instant,
    offset_secs: Mutex<u64>,
}

impl ScriptedClock {
    pub fn new(start: ProofNow) -> ScriptedClock {
        ScriptedClock { start, base: Instant::now(), offset_secs: Mutex::new(0) }
    }

    /// Moves the wall time, uptime and timer forward together.
    pub fn advance(&self, secs: u64) {
        *self.offset_secs.lock().unwrap_or_else(|e| e.into_inner()) += secs;
    }

    fn offset(&self) -> u64 {
        *self.offset_secs.lock().unwrap_or_else(|e| e.into_inner())
    }
}

impl TurnClock for ScriptedClock {
    fn proof_now(&self) -> ProofNow {
        let secs = self.offset();
        let mut now = self.start.clone();
        now.moment.utc += chrono::Duration::seconds(i64::try_from(secs).unwrap_or(i64::MAX / 2));
        now.uptime_ms += secs * 1000;
        now
    }

    fn instant(&self) -> Instant {
        self.base + Duration::from_secs(self.offset())
    }
}
