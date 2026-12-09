//! Which browsers are running right now. The 16 seeded bundle ids are the fast path; any other
//! running regular app is read from its `.app` folder and judged by the core classifier. Helpers
//! fold into their main app, headless and background processes never count, and the host manifest
//! rescan is rate limited.

use std::collections::{HashMap, HashSet};
use std::path::Path;

use leko_core::enforcement::browser_guard::{classify, fold_to_browser, AppFacts, BrowserVerdict};

use super::super::running_browsers::{is_never_touched, sort_browsers, RunningBrowser, SeenApp};

/// A rescan runs at most this often.
pub const RESCAN_EVERY_MS: i64 = 30_000;

/// Reads the facts of one `.app` folder.
pub type FactsReader<'a> = &'a dyn Fn(&Path) -> Result<AppFacts, String>;

/// Remembers which apps were already judged, so the disk is read once per app folder.
#[derive(Debug, Default)]
pub struct BrowserDiscovery {
    /// App folder to the browser's name, or None when the app is not a browser.
    judged: HashMap<String, Option<String>>,
}

/// True when the app folder sits inside another `.app` (a helper), so it folds into that app.
fn is_nested(bundle_path: &str) -> bool {
    bundle_path.strip_suffix(".app").is_some_and(|front| front.contains(".app/"))
}

impl BrowserDiscovery {
    fn judged_name(&mut self, bundle_path: &str, read: FactsReader) -> Option<String> {
        if let Some(known) = self.judged.get(bundle_path) {
            return known.clone();
        }
        let verdict = read(Path::new(bundle_path)).map(|facts| classify(&facts));
        let name = match verdict {
            Ok(BrowserVerdict::Browser { name, .. }) => Some(name),
            _ => None,
        };
        self.judged.insert(bundle_path.to_string(), name.clone());
        name
    }

    /// The running browsers, one per main bundle id: listed ones in catalog order, then the
    /// unlisted ones by name. Only regular GUI apps count.
    pub fn find(&mut self, apps: &[SeenApp], own_pid: i32, read: FactsReader) -> Vec<RunningBrowser> {
        let mut found: Vec<RunningBrowser> = Vec::new();
        for seen in apps {
            let app = &seen.app;
            if !seen.regular || is_never_touched(app.pid, app.bundle.as_deref(), app.executable.as_deref(), own_pid) {
                continue;
            }
            let Some(bundle) = app.bundle.as_deref() else { continue };
            if found.iter().any(|item| item.bundle_id == bundle) {
                continue;
            }
            let name = match fold_to_browser(bundle) {
                Some(known) if known.bundle_id == bundle => Some(known.name.to_string()),
                Some(_) => None,
                None => match seen.bundle_path.as_deref() {
                    Some(path) if !is_nested(path) => self.judged_name(path, read),
                    _ => None,
                },
            };
            if let Some(name) = name {
                found.push(RunningBrowser { bundle_id: bundle.to_string(), name, pid: app.pid, launched_ms: app.launched_ms });
            }
        }
        sort_browsers(&mut found);
        found
    }
}

/// Decides when the guard may rescan the disk for browser data folders: once for each new
/// unprotected pid, and never twice within 30 seconds.
#[derive(Debug, Default)]
pub struct RescanLimiter {
    last_scan_ms: Option<i64>,
    handled: HashSet<i32>,
}

impl RescanLimiter {
    /// True when a rescan should run now. The pids are marked handled only when it does, so a new
    /// pid seen inside the 30 second window triggers the next allowed rescan.
    pub fn due(&mut self, unprotected_pids: &[i32], now_ms: i64) -> bool {
        if !unprotected_pids.iter().any(|pid| !self.handled.contains(pid)) {
            return false;
        }
        if self.last_scan_ms.is_some_and(|last| (now_ms - last).abs() < RESCAN_EVERY_MS && now_ms >= last) {
            return false;
        }
        self.last_scan_ms = Some(now_ms);
        if self.handled.len() > 1000 {
            self.handled.clear();
        }
        self.handled.extend(unprotected_pids.iter().copied());
        true
    }
}
