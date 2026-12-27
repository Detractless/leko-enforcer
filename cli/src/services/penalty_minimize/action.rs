//! Which action a rule's penalty asks of a blocked app. Force Minimize only ever hides: it goes
//! through `OsExecutor::minimize_app` and never reaches `terminate_app`. Force Close asks a named
//! app to quit and force quits it once it has ignored that for the grace.

use std::collections::HashMap;

use leko_core::models::Penalty;

use crate::services::os_executor::{ObservedApp, OsExecutor};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AppAction {
    Close,
    Minimize,
}

impl AppAction {
    pub fn dry_run_verb(self) -> &'static str {
        match self {
            AppAction::Close => "terminate",
            AppAction::Minimize => "minimize",
        }
    }
}

/// A missing penalty (older data) keeps the long-standing behavior, Force Close.
pub fn action_for(penalty: Option<Penalty>) -> AppAction {
    match penalty {
        Some(Penalty::ForceMinimize) => AppAction::Minimize,
        Some(Penalty::ForceClosePenalty) | None => AppAction::Close,
    }
}

/// How long a named app that was asked to quit may keep running before it is force quit.
pub const QUIT_GRACE_MS: u64 = 5_000;

/// The named apps a Force Close rule asked to quit and for how many ticks in a row. An app that
/// stays up (it only hid its window, or it waits on a question) is force quit after the grace.
#[derive(Debug, Default)]
pub struct QuitWatch {
    interval_ms: u64,
    /// By pid: the bundle id, the asks so far, and whether this tick already asked.
    asked: HashMap<i32, (String, u64, bool)>,
}

impl QuitWatch {
    pub fn new(interval_ms: u64) -> Self {
        QuitWatch { interval_ms, asked: HashMap::new() }
    }

    /// Counts this tick's ask for `app` and says whether its grace is over. A pid that now
    /// belongs to another app starts again from the polite ask.
    pub fn overdue(&mut self, app: &ObservedApp) -> bool {
        let bundle = app.bundle.clone().unwrap_or_default();
        let entry = self.asked.entry(app.pid).or_insert_with(|| (bundle.clone(), 0, false));
        if entry.0 != bundle {
            *entry = (bundle, 0, false);
        }
        // A second rule naming the app in the same tick gets the same answer as the first.
        if !entry.2 {
            (entry.1, entry.2) = (entry.1 + 1, true);
        }
        (entry.1 - 1).saturating_mul(self.interval_ms) >= QUIT_GRACE_MS
    }

    /// The tick is over: an app that was not asked in it (it quit, or its rule is off now) is
    /// forgotten, so its next ask is a polite one again.
    pub fn end_tick(&mut self) {
        self.asked.retain(|_, entry| std::mem::take(&mut entry.2));
    }
}

/// Apply `action` to one blocked app. Called on every tick, so a window the user brings back
/// or an app they refocus is hidden again on the next pass.
pub fn enforce_app<E: OsExecutor>(executor: &mut E, action: AppAction, app: &ObservedApp) -> Result<(), String> {
    match action {
        AppAction::Close => executor.terminate_app(app),
        AppAction::Minimize => executor.minimize_app(app),
    }
}
