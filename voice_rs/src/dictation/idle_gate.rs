//! Idle unload gate, vendored from `modules/rust/idle-worker` (`lifecycle/idle_gate.rs`), std only.
//!
//! Trimmed for the voice UI loop, which already wakes every 5 ms: instead of a reaper thread the
//! loop calls [`IdleGate::poll_unload`]. The burst pin is left out. The rules are the same:
//! unload only when nothing is borrowed, the idle deadline has passed, and the generation is
//! unchanged since the deadline was armed. A [`Borrow`] stamps the last-use time when it ends,
//! on success or error.

use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Decision {
    /// Nothing loaded.
    WaitForActivity,
    /// A request is running.
    WaitForBorrowEnd,
    /// Not idle long enough yet.
    WaitUntil(Instant),
    /// Deadline passed, no borrows, generation unchanged: unload now.
    Unload,
}

/// Pure decision, kept apart so tests need no sleeping.
pub fn decide(loaded: bool, active: usize, generation: u64, armed_generation: Option<u64>, deadline: Instant, now: Instant) -> Decision {
    if !loaded {
        return Decision::WaitForActivity;
    }
    if active > 0 {
        return Decision::WaitForBorrowEnd;
    }
    if now < deadline {
        return Decision::WaitUntil(deadline);
    }
    match armed_generation {
        Some(g) if g == generation => Decision::Unload,
        _ => Decision::WaitUntil(deadline.max(now) + Duration::from_nanos(1)),
    }
}

struct State {
    loaded: bool,
    active: usize,
    generation: u64,
    last_activity: Instant,
    unloads: u64,
    armed_generation: Option<u64>,
}

pub struct IdleGate {
    state: Arc<Mutex<State>>,
    idle_timeout: Duration,
}

/// RAII request borrow. While alive the worker cannot be unloaded.
pub struct Borrow {
    state: Arc<Mutex<State>>,
}

impl Drop for Borrow {
    fn drop(&mut self) {
        let mut st = lock(&self.state);
        st.active -= 1;
        st.last_activity = Instant::now();
    }
}

fn lock(state: &Mutex<State>) -> MutexGuard<'_, State> {
    state.lock().unwrap_or_else(|p| p.into_inner())
}

impl IdleGate {
    pub fn new(idle_timeout: Duration) -> Self {
        let state = State { loaded: false, active: 0, generation: 0, last_activity: Instant::now(), unloads: 0, armed_generation: None };
        Self { state: Arc::new(Mutex::new(state)), idle_timeout }
    }

    pub fn idle_timeout(&self) -> Duration {
        self.idle_timeout
    }

    /// Begin a request: marks loaded (it loads lazily) and bumps the generation.
    pub fn begin(&self) -> Borrow {
        let mut st = lock(&self.state);
        st.active += 1;
        st.generation += 1;
        st.loaded = true;
        st.last_activity = Instant::now();
        Borrow { state: Arc::clone(&self.state) }
    }

    /// Record the worker's real loaded state (after a spawn, a failure or a kill).
    pub fn set_loaded(&self, loaded: bool) {
        let mut st = lock(&self.state);
        st.loaded = loaded;
        if loaded {
            st.generation += 1;
            st.last_activity = Instant::now();
        }
    }

    pub fn unload_count(&self) -> u64 {
        lock(&self.state).unloads
    }

    pub fn active_borrows(&self) -> usize {
        lock(&self.state).active
    }

    /// One reaper step. Runs `on_unload` with the gate lock held, so no request can begin
    /// mid-unload; `on_unload` must not call back into the gate. Returns true if it unloaded.
    pub fn poll_unload(&self, on_unload: impl FnOnce()) -> bool {
        if self.idle_timeout.is_zero() {
            return false;
        }
        let mut st = lock(&self.state);
        let deadline = st.last_activity + self.idle_timeout;
        if st.armed_generation.is_none() {
            st.armed_generation = Some(st.generation);
        }
        match decide(st.loaded, st.active, st.generation, st.armed_generation, deadline, Instant::now()) {
            Decision::Unload => {
                on_unload();
                st.loaded = false;
                st.unloads += 1;
                st.armed_generation = None;
                true
            }
            Decision::WaitUntil(_) => {
                if st.armed_generation != Some(st.generation) {
                    st.armed_generation = None;
                }
                false
            }
            Decision::WaitForActivity | Decision::WaitForBorrowEnd => {
                st.armed_generation = None;
                false
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(base: Instant, ms: u64) -> Instant {
        base + Duration::from_millis(ms)
    }

    #[test]
    fn decide_waits_for_deadline_borrows_and_generation() {
        let t0 = Instant::now();
        let dl = at(t0, 1000);
        assert_eq!(decide(true, 0, 5, Some(5), dl, at(t0, 10)), Decision::WaitUntil(dl));
        assert_eq!(decide(true, 0, 5, Some(5), dl, dl), Decision::Unload);
        assert_eq!(decide(true, 1, 5, Some(5), t0, at(t0, 9)), Decision::WaitForBorrowEnd);
        assert_eq!(decide(false, 0, 5, None, t0, at(t0, 9)), Decision::WaitForActivity);
        assert!(matches!(decide(true, 0, 6, Some(5), t0, at(t0, 5)), Decision::WaitUntil(_)));
    }

    #[test]
    fn poll_never_unloads_while_borrowed() {
        let gate = IdleGate::new(Duration::from_millis(1));
        let borrow = gate.begin();
        std::thread::sleep(Duration::from_millis(5));
        assert!(!gate.poll_unload(|| panic!("unloaded during a request")));
        drop(borrow);
        std::thread::sleep(Duration::from_millis(5));
        assert!(gate.poll_unload(|| ()) || gate.poll_unload(|| ()));
        assert_eq!(gate.unload_count(), 1);
    }
}
