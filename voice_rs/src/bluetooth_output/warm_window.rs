//! Pure timing of the Bluetooth warm-up window: when the wake tone started, when it must stop,
//! and how long a reply still has to wait. The clock is always passed in, so this file has no
//! threads and no sound.

use std::time::{Duration, Instant};

/// The three times of the feature. `LIVE` is what the voice service uses.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Timing {
    /// How long the earbuds need the tone before a reply can start without losing words.
    pub target: Duration,
    /// How long the tone stays on after a reply ends, or after a stop.
    pub after_reply: Duration,
    /// The longest the tone may stay on after the last press or release with no reply.
    pub cap: Duration,
}

impl Timing {
    pub const LIVE: Timing = Timing {
        target: Duration::from_millis(650),
        after_reply: Duration::from_secs(5),
        cap: Duration::from_secs(30),
    };
}

/// Where the tone is: not playing, being opened by its thread, or playing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    Off,
    Opening,
    On,
}

/// The state shared by the turn steps and the tone thread.
#[derive(Debug)]
pub struct WarmWindow {
    phase: Phase,
    started_at: Option<Instant>,
    release_at: Option<Instant>,
    broken: bool,
}

impl Default for WarmWindow {
    fn default() -> Self {
        Self::new()
    }
}

impl WarmWindow {
    pub fn new() -> WarmWindow {
        WarmWindow { phase: Phase::Off, started_at: None, release_at: None, broken: false }
    }

    pub fn phase(&self) -> Phase {
        self.phase
    }

    /// A new press or a new reply may try the speaker again after an earlier failed open.
    pub fn retry_allowed(&mut self) {
        self.broken = false;
    }

    /// Asks for the tone to be on until `now + hold`. Returns true when a tone thread must be
    /// started (the tone was off). After a failed open it stays off until `retry_allowed`.
    pub fn request(&mut self, now: Instant, hold: Duration) -> bool {
        if self.phase == Phase::Off {
            if self.broken {
                return false;
            }
            self.phase = Phase::Opening;
            self.started_at = None;
            self.release_at = Some(now + hold);
            return true;
        }
        self.release_at = Some(now + hold);
        false
    }

    /// The tone thread opened its stream at `now`.
    pub fn opened(&mut self, now: Instant) {
        if self.phase == Phase::Opening {
            self.phase = Phase::On;
            self.started_at = Some(now);
        }
    }

    /// The tone thread could not open a stream. Nothing waits on a tone that is not there.
    pub fn failed(&mut self) {
        self.close();
        self.broken = true;
    }

    /// Moves the stop time to `now + hold` when the tone is on or opening. An off tone stays off.
    pub fn release_in(&mut self, now: Instant, hold: Duration) {
        if self.phase != Phase::Off {
            self.release_at = Some(now + hold);
        }
    }

    /// Time left until the tone must stop. `None` when it is off; zero when it is due now.
    pub fn due(&self, now: Instant) -> Option<Duration> {
        if self.phase == Phase::Off {
            return None;
        }
        Some(self.release_at.map(|at| at.saturating_duration_since(now)).unwrap_or(Duration::ZERO))
    }

    /// The tone thread is stopping its stream.
    pub fn close(&mut self) {
        self.phase = Phase::Off;
        self.started_at = None;
        self.release_at = None;
    }

    /// How long a reply starting at `now` still has to wait for the earbuds: the part of
    /// `target` the tone has not yet played. Never more than `target`, and zero when off.
    pub fn missing_wait(&self, now: Instant, target: Duration) -> Duration {
        match (self.phase, self.started_at) {
            (Phase::Off, _) => Duration::ZERO,
            (Phase::On, Some(at)) => target.saturating_sub(now.saturating_duration_since(at)),
            _ => target,
        }
    }
}
