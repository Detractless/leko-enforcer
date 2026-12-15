//! Which known browsers are running right now, taken from the OS running-app list only. Helper
//! processes fold into their main app, and apps the guard must never touch are skipped by exact
//! bundle id or executable name, never by substring.

use std::path::Path;

use leko_core::enforcement::browser_guard::{
    fold_to_browser, heartbeat_age_ms, judge_heartbeat, private_access_off, read_heartbeat, HostManifestKind, JsonRead, KNOWN_BROWSERS,
};
use leko_core::enforcement::ExtensionStatus;
use leko_platform_macos as macos;

use super::guard_tick::Observed;

/// One running app as the OS reports it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RunningApp {
    pub pid: i32,
    pub bundle: Option<String>,
    pub executable: Option<String>,
    pub launched_ms: Option<i64>,
}

/// A running app plus where it lives and whether it is a regular GUI app.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SeenApp {
    pub app: RunningApp,
    /// The `.app` folder, when the OS reports one.
    pub bundle_path: Option<String>,
    /// Activation policy regular. Background, accessory and headless processes are false.
    pub regular: bool,
}

/// The OS operations the guard needs. Tests use fakes, so no test ever quits a real app.
pub trait AppSystem: std::fmt::Debug {
    fn running(&self) -> Result<Vec<RunningApp>, String>;
    /// Running apps with their folder and activation policy. The default treats every app from
    /// `running` as a regular app with no known folder, which keeps simple fakes working.
    fn running_apps(&self) -> Result<Vec<SeenApp>, String> {
        Ok(self.running()?.into_iter().map(|app| SeenApp { app, bundle_path: None, regular: true }).collect())
    }
    /// Ask the app to quit the polite way.
    fn ask_to_quit(&mut self, pid: i32, bundle_id: &str) -> Result<(), String>;
    /// Force the app to quit.
    fn force_quit(&mut self, pid: i32, bundle_id: &str) -> Result<(), String>;
}

/// The real macOS implementation.
#[derive(Debug, Default)]
pub struct MacosApps;

impl AppSystem for MacosApps {
    fn running(&self) -> Result<Vec<RunningApp>, String> {
        Ok(macos::applications::running_details()?
            .into_iter()
            .map(|app| RunningApp { pid: app.pid, bundle: app.bundle, executable: app.executable, launched_ms: app.launched_ms })
            .collect())
    }

    fn running_apps(&self) -> Result<Vec<SeenApp>, String> {
        Ok(macos::applications::running_details()?
            .into_iter()
            .map(|app| SeenApp {
                app: RunningApp { pid: app.pid, bundle: app.bundle, executable: app.executable, launched_ms: app.launched_ms },
                bundle_path: app.bundle_path,
                regular: app.regular,
            })
            .collect())
    }

    fn ask_to_quit(&mut self, pid: i32, bundle_id: &str) -> Result<(), String> {
        macos::terminate(&macos::Application { pid, bundle: Some(bundle_id.to_string()) })
    }

    fn force_quit(&mut self, pid: i32, bundle_id: &str) -> Result<(), String> {
        macos::applications::force_terminate(&macos::Application { pid, bundle: Some(bundle_id.to_string()) })
    }
}

/// Exact bundle ids that are never warned about or closed.
const NEVER_TOUCHED_BUNDLES: [&str; 14] = [
    "com.apple.finder",
    "com.apple.dock",
    "com.apple.loginwindow",
    "loginwindow",
    "com.apple.systemuiserver",
    "com.leko.enforcer",
    "com.leko.daemon",
    "com.leko.pill",
    "com.leko.voice",
    "leko",
    "leko-daemon",
    "leko-voice",
    "leko-pill",
    "leko-nmh",
];

/// Exact executable file names of every Leko binary.
const NEVER_TOUCHED_EXECUTABLES: [&str; 5] = ["leko", "leko-daemon", "leko-voice", "leko-pill", "leko-nmh"];

/// True for apps the guard and the app enforcer must leave alone: system apps, every Leko binary,
/// the enforcer's own process, and any app with no bundle id.
pub fn is_never_touched(pid: i32, bundle: Option<&str>, executable: Option<&str>, own_pid: i32) -> bool {
    if pid == own_pid {
        return true;
    }
    let Some(bundle) = bundle.filter(|value| !value.is_empty()) else {
        return true;
    };
    NEVER_TOUCHED_BUNDLES.contains(&bundle) || executable.is_some_and(|name| NEVER_TOUCHED_EXECUTABLES.contains(&name))
}

/// A known browser that is running, by its main app.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RunningBrowser {
    pub bundle_id: String,
    pub name: String,
    pub pid: i32,
    pub launched_ms: Option<i64>,
}

/// Running known browsers in catalog order, one per main bundle id, using the main app's pid.
/// Helper processes fold into their main app; a helper with no main app listed is ignored.
pub fn running_browsers(apps: &[RunningApp], own_pid: i32) -> Vec<RunningBrowser> {
    let mut found: Vec<RunningBrowser> = Vec::new();
    for app in apps {
        if is_never_touched(app.pid, app.bundle.as_deref(), app.executable.as_deref(), own_pid) {
            continue;
        }
        let Some(browser) = app.bundle.as_deref().and_then(fold_to_browser) else {
            continue;
        };
        if app.bundle.as_deref() != Some(browser.bundle_id) || found.iter().any(|item| item.bundle_id == browser.bundle_id) {
            continue;
        }
        found.push(RunningBrowser { bundle_id: browser.bundle_id.to_string(), name: browser.name.to_string(), pid: app.pid, launched_ms: app.launched_ms });
    }
    sort_browsers(&mut found);
    found
}

/// Listed browsers first in catalog order, then unlisted ones by name.
pub fn sort_browsers(found: &mut [RunningBrowser]) {
    found.sort_by_key(|item| {
        let place = KNOWN_BROWSERS.iter().position(|known| known.bundle_id == item.bundle_id);
        (place.is_none(), place, item.name.to_lowercase())
    });
}

/// Judge each running browser's heartbeat. A missing or bad heartbeat file, and any browser Leko has
/// no extension for, counts as unprotected. Reading never writes. `problems` collects one line per
/// unreadable heartbeat file.
pub fn observe_running_browsers(
    running: &[RunningBrowser],
    heartbeat_dir: &Path,
    now_ms: i64,
    problems: &mut Vec<String>,
) -> Vec<Observed> {
    running
        .iter()
        .map(|browser| {
            let read = read_heartbeat(heartbeat_dir, &browser.bundle_id);
            if let JsonRead::Bad(reason) = &read {
                problems.push(format!("{}: {}", browser.name, reason));
            }
            // A listed browser Leko has no extension for is never protected; an unlisted one can be.
            let supported = KNOWN_BROWSERS
                .iter()
                .find(|known| known.bundle_id == browser.bundle_id)
                .map_or(true, |known| known.manifest_kind != HostManifestKind::Unsupported);
            let protected = supported && judge_heartbeat(&read, &browser.bundle_id, now_ms) == ExtensionStatus::Healthy;
            Observed {
                bundle_id: browser.bundle_id.clone(),
                name: browser.name.clone(),
                pid: browser.pid,
                launched_ms: browser.launched_ms,
                protected,
                heartbeat_age_ms: heartbeat_age_ms(&read, now_ms),
                private_off: supported && private_access_off(&read, &browser.bundle_id, now_ms),
            }
        })
        .collect()
}
