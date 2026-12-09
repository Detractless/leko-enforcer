//! Close a browser in two steps: ask it to quit, then force-quit it after 5 s if it is still
//! running. Right before each step the pid's current bundle id is read again, and the step is
//! skipped unless that pid still belongs to the same browser, so a reused pid is never touched.

use leko_core::enforcement::browser_guard::fold_to_browser;

use super::running_browsers::{is_never_touched, AppSystem};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CloseStep {
    AskToQuit,
    ForceQuit,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CloseOutcome {
    /// The request was sent.
    Sent,
    /// The pid is gone or now belongs to another app; nothing was done.
    Skipped,
    /// The OS refused or failed.
    Failed(String),
}

/// True when `pid` is still the same known browser (`bundle_id`) and is safe to act on.
fn same_browser<S: AppSystem + ?Sized>(system: &S, pid: i32, bundle_id: &str, own_pid: i32) -> bool {
    let Ok(apps) = system.running() else {
        return false;
    };
    apps.iter().any(|app| {
        app.pid == pid
            && !is_never_touched(app.pid, app.bundle.as_deref(), app.executable.as_deref(), own_pid)
            && app.bundle.as_deref().and_then(fold_to_browser).map(|known| known.bundle_id) == Some(bundle_id)
            && app.bundle.as_deref() == Some(bundle_id)
    })
}

pub fn run_close_step<S: AppSystem + ?Sized>(
    system: &mut S,
    step: CloseStep,
    bundle_id: &str,
    pid: i32,
    own_pid: i32,
) -> CloseOutcome {
    if !same_browser(system, pid, bundle_id, own_pid) {
        return CloseOutcome::Skipped;
    }
    let result = match step {
        CloseStep::AskToQuit => system.ask_to_quit(pid, bundle_id),
        CloseStep::ForceQuit => system.force_quit(pid, bundle_id),
    };
    match result {
        Ok(()) => CloseOutcome::Sent,
        Err(problem) => CloseOutcome::Failed(problem),
    }
}
