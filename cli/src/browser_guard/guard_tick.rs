//! The guard's decisions for one tick, as a pure function of the clock, the browsers seen and the
//! state kept between ticks. No file, process or clock is touched here.
//!
//! Rules: a browser launched under 20 s ago, or any browser right after the enforcer starts or after
//! a gap of over 30 s between ticks (sleep, wake, a clock jump either way), gets startup grace.
//! After grace an unprotected browser gets one warning and a 30 s countdown; a healthy heartbeat
//! cancels it silently; at the end the browser is asked to quit, and force-quit 5 s later.

use std::collections::{BTreeMap, HashMap};

use leko_core::enforcement::browser_guard::{
    BrowserProtection, BrowserStatusEntry, CLOCK_JUMP_MS, COUNTDOWN_MS, FORCE_QUIT_AFTER_MS, STARTUP_GRACE_MS,
};

use super::countdown_store::{CountdownFile, SavedCountdown};

/// One running browser with its protection already judged.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Observed {
    pub bundle_id: String,
    pub name: String,
    pub pid: i32,
    pub launched_ms: Option<i64>,
    pub protected: bool,
    pub heartbeat_age_ms: Option<i64>,
    /// The extension runs but is not allowed in private windows, so the warning names that fix.
    pub private_off: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum GuardAction {
    /// The browser is unprotected: speak the warning; it closes in `seconds_left`.
    Warn { bundle_id: String, seconds_left: i64 },
    /// The countdown ended: tell the user, then ask the browser to quit.
    AskQuit { bundle_id: String, pid: i32 },
    /// The browser ignored the quit request for 5 s: force it.
    ForceQuit { bundle_id: String, pid: i32 },
}

#[derive(Debug, Default)]
pub struct TickOutput {
    pub actions: Vec<GuardAction>,
    pub entries: Vec<BrowserStatusEntry>,
    /// True when this tick saw a sleep, wake or clock jump and reset every countdown.
    pub reset: bool,
}

#[derive(Clone, Copy, Debug)]
struct Countdown {
    pid: i32,
    started_ms: i64,
}

#[derive(Clone, Copy, Debug)]
struct Closing {
    pid: i32,
    last_step_ms: i64,
}

#[derive(Debug)]
pub struct GuardState {
    grace_until_ms: i64,
    last_tick_ms: Option<i64>,
    first_seen: HashMap<i32, i64>,
    countdowns: BTreeMap<String, Countdown>,
    closing: HashMap<String, Closing>,
}

impl GuardState {
    /// A fresh state for an enforcer that starts at `now_ms`; every browser gets 20 s of grace.
    pub fn new(now_ms: i64) -> Self {
        GuardState {
            grace_until_ms: now_ms + STARTUP_GRACE_MS,
            last_tick_ms: None,
            first_seen: HashMap::new(),
            countdowns: BTreeMap::new(),
            closing: HashMap::new(),
        }
    }

    /// Resume the countdowns a previous enforcer saved. If the gap since its last tick is over 30 s,
    /// the first tick treats it like a wake and resets them.
    pub fn resume(&mut self, saved: &CountdownFile) {
        self.last_tick_ms = Some(saved.last_tick_ms);
        for item in &saved.countdowns {
            self.countdowns.insert(item.bundle_id.clone(), Countdown { pid: item.pid, started_ms: item.started_ms });
        }
    }

    /// The state to save after a tick.
    pub fn snapshot(&self, now_ms: i64) -> CountdownFile {
        CountdownFile {
            last_tick_ms: now_ms,
            countdowns: self
                .countdowns
                .iter()
                .map(|(bundle_id, item)| SavedCountdown { bundle_id: bundle_id.clone(), pid: item.pid, started_ms: item.started_ms })
                .collect(),
        }
    }

    fn grace_end(&self, browser: &Observed, now_ms: i64) -> i64 {
        let launched = browser.launched_ms.or_else(|| self.first_seen.get(&browser.pid).copied()).unwrap_or(now_ms);
        self.grace_until_ms.max(launched + STARTUP_GRACE_MS)
    }

    pub fn tick(&mut self, now_ms: i64, armed: bool, browsers: &[Observed]) -> TickOutput {
        let mut output = TickOutput::default();
        let jumped = self.last_tick_ms.is_some_and(|last| (now_ms - last).abs() > CLOCK_JUMP_MS);
        if jumped {
            self.countdowns.clear();
            self.closing.clear();
            self.grace_until_ms = now_ms + STARTUP_GRACE_MS;
            output.reset = true;
        }
        self.last_tick_ms = Some(now_ms);
        self.first_seen.retain(|pid, _| browsers.iter().any(|item| item.pid == *pid));
        for browser in browsers {
            self.first_seen.entry(browser.pid).or_insert(now_ms);
        }
        self.countdowns.retain(|bundle, item| browsers.iter().any(|b| &b.bundle_id == bundle && b.pid == item.pid));
        self.closing.retain(|bundle, item| browsers.iter().any(|b| &b.bundle_id == bundle && b.pid == item.pid));
        if !armed {
            self.countdowns.clear();
            self.closing.clear();
        }
        for browser in browsers {
            let entry = self.judge(browser, now_ms, armed, &mut output.actions);
            output.entries.push(entry);
        }
        output
    }

    fn judge(&mut self, browser: &Observed, now_ms: i64, armed: bool, actions: &mut Vec<GuardAction>) -> BrowserStatusEntry {
        let entry = |protection: BrowserProtection, closing_in_s: Option<i64>| BrowserStatusEntry {
            bundle_id: browser.bundle_id.clone(),
            name: browser.name.clone(),
            pid: browser.pid,
            protection,
            heartbeat_age_ms: browser.heartbeat_age_ms,
            closing_in_s,
        };
        if browser.protected {
            self.countdowns.remove(&browser.bundle_id);
            self.closing.remove(&browser.bundle_id);
            return entry(BrowserProtection::Protected, None);
        }
        if !armed {
            return entry(BrowserProtection::Unprotected, None);
        }
        if let Some(closing) = self.closing.get_mut(&browser.bundle_id) {
            if now_ms - closing.last_step_ms >= FORCE_QUIT_AFTER_MS || now_ms < closing.last_step_ms {
                closing.last_step_ms = now_ms;
                actions.push(GuardAction::ForceQuit { bundle_id: browser.bundle_id.clone(), pid: browser.pid });
            }
            return entry(BrowserProtection::Closing, Some(0));
        }
        if let Some(countdown) = self.countdowns.get(&browser.bundle_id).copied() {
            let left_ms = (COUNTDOWN_MS - (now_ms - countdown.started_ms)).min(COUNTDOWN_MS);
            if left_ms > 0 {
                return entry(BrowserProtection::Closing, Some((left_ms + 999) / 1000));
            }
            self.countdowns.remove(&browser.bundle_id);
            self.closing.insert(browser.bundle_id.clone(), Closing { pid: browser.pid, last_step_ms: now_ms });
            actions.push(GuardAction::AskQuit { bundle_id: browser.bundle_id.clone(), pid: browser.pid });
            return entry(BrowserProtection::Closing, Some(0));
        }
        if now_ms < self.grace_end(browser, now_ms) {
            return entry(BrowserProtection::StartingUp, None);
        }
        self.countdowns.insert(browser.bundle_id.clone(), Countdown { pid: browser.pid, started_ms: now_ms });
        actions.push(GuardAction::Warn { bundle_id: browser.bundle_id.clone(), seconds_left: COUNTDOWN_MS / 1000 });
        entry(BrowserProtection::Closing, Some(COUNTDOWN_MS / 1000))
    }
}
