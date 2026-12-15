//! Fakes and builders for the browser guard tests: a fake app list that records quit requests, temp
//! folders, heartbeat records and observed browsers. No test here touches a real app or ~/Library.

use std::cell::RefCell;
use std::fs;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use leko_cli::browser_guard::guard_tick::{GuardAction, Observed};
use leko_cli::browser_guard::running_browsers::{AppSystem, RunningApp, SeenApp};
use leko_cli::browser_guard::GuardConfig;
use leko_core::enforcement::browser_guard::{HeartbeatRecord, PINNED_EXTENSION_ID};

pub const VIVALDI: &str = "com.vivaldi.Vivaldi";
pub const CHROME: &str = "com.google.Chrome";
pub const NOW: i64 = 1_800_000_000_000;
pub const OLD: Option<i64> = Some(NOW - 10_000_000);

pub fn temp(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("leko-guard-{}-{}", std::process::id(), name));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

pub fn beat(bundle: &str, received_at_ms: i64) -> HeartbeatRecord {
    HeartbeatRecord {
        bundle_id: bundle.to_string(),
        extension_id: PINNED_EXTENSION_ID.to_string(),
        extension_version: "1.0.0".to_string(),
        incognito_allowed: true,
        seq: 1,
        sent_at_ms: received_at_ms,
        received_at_ms,
    }
}

pub fn app(pid: i32, bundle: Option<&str>) -> RunningApp {
    RunningApp { pid, bundle: bundle.map(str::to_string), executable: None, launched_ms: None }
}

pub fn old_app(pid: i32, bundle: &str) -> RunningApp {
    RunningApp { launched_ms: OLD, ..app(pid, Some(bundle)) }
}

#[derive(Debug, Default)]
pub struct World {
    pub apps: Vec<RunningApp>,
    pub asked: Vec<(i32, String)>,
    pub forced: Vec<(i32, String)>,
}

/// A fake app list. Clones share one world, so a test can change the apps and read the requests.
#[derive(Clone, Debug, Default)]
pub struct FakeApps(pub Rc<RefCell<World>>);

impl FakeApps {
    pub fn with(apps: Vec<RunningApp>) -> Self {
        let fake = FakeApps::default();
        fake.0.borrow_mut().apps = apps;
        fake
    }
}

impl AppSystem for FakeApps {
    fn running(&self) -> Result<Vec<RunningApp>, String> {
        Ok(self.0.borrow().apps.clone())
    }
    fn ask_to_quit(&mut self, pid: i32, bundle_id: &str) -> Result<(), String> {
        self.0.borrow_mut().asked.push((pid, bundle_id.to_string()));
        Ok(())
    }
    fn force_quit(&mut self, pid: i32, bundle_id: &str) -> Result<(), String> {
        self.0.borrow_mut().forced.push((pid, bundle_id.to_string()));
        Ok(())
    }
}

pub fn config(dir: &Path) -> GuardConfig {
    GuardConfig {
        heartbeat_dir: dir.join("browser-heartbeats"),
        events_path: dir.join("browser-guard-events.json"),
        support_dir: dir.to_path_buf(),
    }
}

pub fn seen(bundle: &str, pid: i32, launched_ms: Option<i64>, protected: bool) -> Observed {
    Observed { bundle_id: bundle.to_string(), name: "Vivaldi".to_string(), pid, launched_ms, protected, heartbeat_age_ms: None, private_off: false }
}

pub fn warns(actions: &[GuardAction]) -> usize {
    actions.iter().filter(|action| matches!(action, GuardAction::Warn { .. })).count()
}

pub fn quits(actions: &[GuardAction]) -> usize {
    actions.iter().filter(|action| matches!(action, GuardAction::AskQuit { .. })).count()
}

pub const WEB_SCHEMES: &str = "<key>CFBundleURLTypes</key><array><dict><key>CFBundleURLSchemes</key><array><string>http</string><string>https</string></array></dict></array>";

/// Build a fixture `.app` folder with an XML Info.plist holding `id` and the extra plist entries.
pub fn make_app(root: &Path, relative: &str, id: &str, extra: &str) -> PathBuf {
    let app = root.join(relative);
    fs::create_dir_all(app.join("Contents")).unwrap();
    let plist = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<plist version=\"1.0\"><dict><key>CFBundleIdentifier</key><string>{id}</string>{extra}</dict></plist>\n"
    );
    fs::write(app.join("Contents/Info.plist"), plist).unwrap();
    app
}

/// Add a Chromium engine: `<framework>/Versions/1/Helpers/<helper>.app`.
pub fn add_chromium_engine(app: &Path, framework: &str, helper: &str) {
    fs::create_dir_all(app.join(format!("Contents/Frameworks/{framework}/Versions/1/Helpers/{helper}"))).unwrap();
}

/// A fake app list that also knows each app folder and activation policy. Clones share one list.
#[derive(Clone, Debug, Default)]
pub struct SeenSystem(pub Rc<RefCell<Vec<SeenApp>>>);

impl SeenSystem {
    pub fn with(apps: Vec<SeenApp>) -> Self {
        SeenSystem(Rc::new(RefCell::new(apps)))
    }
}

impl AppSystem for SeenSystem {
    fn running(&self) -> Result<Vec<RunningApp>, String> {
        Ok(self.0.borrow().iter().map(|seen| seen.app.clone()).collect())
    }
    fn running_apps(&self) -> Result<Vec<SeenApp>, String> {
        Ok(self.0.borrow().clone())
    }
    fn ask_to_quit(&mut self, _: i32, _: &str) -> Result<(), String> {
        Ok(())
    }
    fn force_quit(&mut self, _: i32, _: &str) -> Result<(), String> {
        Ok(())
    }
}
