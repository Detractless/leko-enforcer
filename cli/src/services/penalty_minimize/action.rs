//! Which action a rule's penalty asks of a blocked app. Force Minimize only ever hides: it goes
//! through `OsExecutor::minimize_app` and never reaches `terminate_app`.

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

/// Apply `action` to one blocked app. Called on every tick, so a window the user brings back
/// or an app they refocus is hidden again on the next pass.
pub fn enforce_app<E: OsExecutor>(executor: &mut E, action: AppAction, app: &ObservedApp) -> Result<(), String> {
    match action {
        AppAction::Close => executor.terminate_app(app),
        AppAction::Minimize => executor.minimize_app(app),
    }
}
