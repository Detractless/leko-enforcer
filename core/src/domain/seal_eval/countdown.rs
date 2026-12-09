//! Countdown waits measured from a stored unseal request. On the same boot the wait is the
//! uptime clock, so moving the wall clock does not shorten it. After a reboot the wall clock
//! is used. A wall clock more than 2 minutes behind the high-water mark refuses every unlock.

use chrono::{DateTime, Duration, Utc};

use crate::clock::Moment;
use crate::models::Seal;
use crate::store::proof_state::{ProofState, UnsealRequest};

/// A request stays usable for one day after it became due.
pub const REQUEST_LIFETIME_SECONDS: u64 = 86_400;
/// How far the wall clock may sit behind the high-water mark.
pub const CLOCK_SLACK_SECONDS: i64 = 120;

/// The real time a proof is checked against.
#[derive(Clone, Debug)]
pub struct ProofNow {
    pub moment: Moment,
    pub uptime_ms: u64,
    pub boot: String,
}

impl ProofNow {
    /// The unseal request this moment would store.
    pub fn request(&self) -> UnsealRequest {
        UnsealRequest {
            wall_utc: self.moment.utc.to_rfc3339(),
            uptime_ms: self.uptime_ms,
            boot: self.boot.clone(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CountdownState {
    NotStarted,
    Waiting { remaining_seconds: u64 },
    Ready,
    Expired,
}

fn parse_utc(text: &str) -> Option<DateTime<Utc>> {
    DateTime::parse_from_rfc3339(text).ok().map(|value| value.with_timezone(&Utc))
}

/// Seconds since the request: uptime on the same boot, the wall clock after a reboot.
/// An unreadable request counts as just made, so it never unlocks early.
pub fn elapsed_seconds(request: &UnsealRequest, now: &ProofNow) -> u64 {
    if request.boot == now.boot && now.uptime_ms >= request.uptime_ms {
        return (now.uptime_ms - request.uptime_ms) / 1000;
    }
    match parse_utc(&request.wall_utc) {
        Some(start) => (now.moment.utc - start).num_seconds().max(0) as u64,
        None => 0,
    }
}

pub fn countdown_state(request: Option<&UnsealRequest>, wait_seconds: u64, now: &ProofNow) -> CountdownState {
    let Some(request) = request else {
        return CountdownState::NotStarted;
    };
    let elapsed = elapsed_seconds(request, now);
    if elapsed < wait_seconds {
        CountdownState::Waiting { remaining_seconds: wait_seconds - elapsed }
    } else if elapsed - wait_seconds > REQUEST_LIFETIME_SECONDS {
        CountdownState::Expired
    } else {
        CountdownState::Ready
    }
}

/// True when there is no mark yet or the wall clock is not more than 2 minutes behind it.
/// An unreadable mark refuses.
pub fn clock_ok(state: &ProofState, now: &ProofNow) -> bool {
    match &state.clock_mark {
        None => true,
        Some(text) => match parse_utc(text) {
            Some(mark) => now.moment.utc >= mark - Duration::seconds(CLOCK_SLACK_SECONDS),
            None => false,
        },
    }
}

/// Moves the high-water mark forward to now. It never moves back.
pub fn advance_clock_mark(state: &mut ProofState, now: &ProofNow) {
    let newer = match state.clock_mark.as_deref().and_then(parse_utc) {
        Some(mark) => now.moment.utc > mark,
        None => true,
    };
    if newer {
        state.clock_mark = Some(now.moment.utc.to_rfc3339());
    }
}

/// The countdown wait a seal uses: its own, or its custom verifier fallback's.
pub fn countdown_wait(seal: &Seal) -> Option<u64> {
    match seal {
        Seal::CountdownSeal { wait_seconds, .. } => Some(*wait_seconds),
        Seal::CustomVerifier { fallback_seal: Some(fallback), .. } => match fallback.as_ref() {
            Seal::CountdownSeal { wait_seconds, .. } => Some(*wait_seconds),
            _ => None,
        },
        _ => None,
    }
}

/// What starting an unlock did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StartOutcome {
    Started,
    AlreadyStarted(CountdownState),
    NoCountdown,
    ClockBehind,
}

/// Stores the request for a rule's countdown. Asking again keeps the first start, unless the
/// first one has expired. A clock behind the mark starts nothing.
/// A restart seal stores its request the same way and opens after the next reboot.
pub fn start_unseal(state: &mut ProofState, rule_id: &str, seal: &Seal, now: &ProofNow) -> StartOutcome {
    if super::restart::is_restart(seal) {
        return super::restart::start_restart_unseal(state, rule_id, now);
    }
    let Some(wait) = countdown_wait(seal) else {
        return StartOutcome::NoCountdown;
    };
    if !clock_ok(state, now) {
        return StartOutcome::ClockBehind;
    }
    advance_clock_mark(state, now);
    let current = countdown_state(state.unseal_requests.get(rule_id), wait, now);
    if current == CountdownState::Expired {
        state.unseal_requests.remove(rule_id);
    }
    if state.request_unseal(rule_id, now.request()) {
        StartOutcome::Started
    } else {
        StartOutcome::AlreadyStarted(current)
    }
}

/// True when the rule's countdown is ready and the wall clock is trusted.
pub fn countdown_ready(rule_id: &str, seal: &Seal, state: &ProofState, now: &ProofNow) -> bool {
    let Some(wait) = countdown_wait(seal) else {
        return false;
    };
    clock_ok(state, now) && countdown_state(state.unseal_requests.get(rule_id), wait, now) == CountdownState::Ready
}
