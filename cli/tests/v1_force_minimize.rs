use std::fs;
use std::path::{Path, PathBuf};

use leko_cli::arguments::parse;
use leko_cli::services::enforcement_loop::enforce_with;
use leko_cli::services::os_executor::{MockExecutor, ObservedApp, OsExecutor};
use leko_cli::services::penalty_minimize::QuitWatch;
use leko_core::models::specs::DeviceAction;
use leko_core::models::{Penalty, Schedule, Seal, Target, TechnologyManagementRule};
use leko_core::store::{save, NativeStore};

const MUSIC: &str = "com.example.Music";

fn rule(penalty: Penalty) -> TechnologyManagementRule {
    TechnologyManagementRule {
        id: "rule-001".into(),
        name: "Music".into(),
        enabled: true,
        target: Target::SpecificApps { apps: vec![MUSIC.into()] },
        schedule: Schedule::default(),
        penalty: Some(penalty),
        pass: Default::default(),
        seal: Seal::NoSeal,
        created_at: "2026-01-01T00:00:00Z".into(),
        updated_at: "2026-01-01T00:00:00Z".into(),
    }
}

fn scratch(label: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("leko-v1-minimize-{label}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn one_pass<E: OsExecutor>(store: &Path, executor: &mut E) -> String {
    let argv: Vec<String> = ["enforce", store.to_str().unwrap(), "--once", "--at", "2026-01-01T12:00:00Z"]
        .iter()
        .map(|value| value.to_string())
        .collect();
    let parsed = parse(&argv).unwrap();
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let result = enforce_with(&parsed, &mut out, &mut err, executor);
    assert!(result.is_ok(), "{}", String::from_utf8_lossy(&err));
    String::from_utf8_lossy(&err).into_owned()
}

fn running(bundle: &str, pid: i32) -> ObservedApp {
    ObservedApp { pid, bundle: Some(bundle.to_string()) }
}

/// An executor that can only watch: any terminate call is a failed test.
struct NoKill {
    apps: Vec<ObservedApp>,
}

impl OsExecutor for NoKill {
    fn running_apps(&self) -> Result<Vec<ObservedApp>, String> {
        Ok(self.apps.clone())
    }
    fn terminate_app(&mut self, app: &ObservedApp) -> Result<(), String> {
        panic!("Force Minimize tried to terminate {:?}", app.bundle);
    }
    fn device_action(&mut self, _: DeviceAction) -> Result<(), String> {
        Ok(())
    }
    fn sleep(&self, _: u64) {}
    fn shutdown_requested(&self) -> bool {
        false
    }
}

/// Runs the loop at one tick a second until the executor's `stop_after`; returns the notes.
fn ticks<E: OsExecutor>(store: &Path, executor: &mut E) -> String {
    let argv: Vec<String> = ["enforce", store.to_str().unwrap(), "--interval-ms", "1000", "--at", "2026-01-01T12:00:00Z"]
        .iter()
        .map(|value| value.to_string())
        .collect();
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let result = enforce_with(&parse(&argv).unwrap(), &mut out, &mut err, executor);
    assert!(result.is_ok(), "{}", String::from_utf8_lossy(&err));
    String::from_utf8_lossy(&err).into_owned()
}

/// Force Close asks a named app to quit; one that is still up 5 seconds later is force quit.
#[test]
fn a_named_app_that_ignores_the_quit_is_force_quit_after_five_seconds() {
    let dir = scratch("force");
    let store = dir.join("rules.json");
    save(&store, &NativeStore { version: 1, rules: vec![rule(Penalty::ForceClosePenalty)] }).unwrap();
    // The app never leaves the list: it hid its window and stayed up, as a menu bar app does.
    let mut stuck = MockExecutor { apps: vec![running(MUSIC, 4242)], stop_after: Some(7), ..Default::default() };
    let note = ticks(&store, &mut stuck);
    assert_eq!(stuck.terminated, vec![MUSIC.to_string(); 5], "five polite asks, one a second");
    assert_eq!(stuck.force_quit, vec![MUSIC.to_string(); 2], "then it is force quit until it is gone");
    assert!(note.contains("ignored the quit for 5 seconds"), "{note}");

    // Force Minimize never ends the app, however long it stays up.
    save(&store, &NativeStore { version: 1, rules: vec![rule(Penalty::ForceMinimize)] }).unwrap();
    let mut hidden = MockExecutor { apps: vec![running(MUSIC, 4242)], stop_after: Some(9), ..Default::default() };
    ticks(&store, &mut hidden);
    assert!(hidden.terminated.is_empty() && hidden.force_quit.is_empty());
    assert_eq!(hidden.minimized.len(), 9);

    // An allow-only rule names no app to close, so it only ever asks: no helper is killed.
    let mut only = rule(Penalty::ForceClosePenalty);
    only.target = Target::AllowOnlyApps { allowed_apps: vec!["com.example.Notes".into()] };
    save(&store, &NativeStore { version: 1, rules: vec![only] }).unwrap();
    let mut others = MockExecutor { apps: vec![running(MUSIC, 4242), running("com.example.Notes", 77)], stop_after: Some(9), ..Default::default() };
    ticks(&store, &mut others);
    assert_eq!(others.terminated, vec![MUSIC.to_string(); 9]);
    assert!(others.force_quit.is_empty(), "an allow-only rule force quit {:?}", others.force_quit);

    // The count is per app and per unbroken run of asks.
    let app = running(MUSIC, 9);
    let mut watch = QuitWatch::new(1000);
    for _ in 0..5 {
        assert!(!watch.overdue(&app) && !watch.overdue(&app), "two rules naming one app count one ask a tick");
        watch.end_tick();
    }
    assert!(watch.overdue(&app), "the grace is over on the sixth tick");
    assert!(!watch.overdue(&running("com.example.Notes", 9)), "a pid that is another app now starts again");
    watch.end_tick();
    watch.end_tick();
    assert!(!watch.overdue(&app), "after a tick with no ask (it quit, or the rule paused) the next ask is polite");
    let _ = fs::remove_dir_all(&dir);
}

/// AC-003: "Force Minimize never terminates; it hides the blocked app and re-hides it every pass"
#[test]
fn force_minimize_never_terminates_and_rehides_windows() {
    let dir = scratch("hide");
    let store = dir.join("rules.json");
    save(&store, &NativeStore { version: 1, rules: vec![rule(Penalty::ForceMinimize)] }).unwrap();
    let before = fs::read(&store).unwrap();

    let mut mock = MockExecutor::default();
    mock.apps = vec![running(MUSIC, 4242), running("com.example.Notes", 77)];
    // Three passes stand for: the app is blocked, the user unminimizes or refocuses it, twice.
    for _ in 0..3 {
        one_pass(&store, &mut mock);
    }
    assert!(mock.terminated.is_empty(), "Force Minimize terminated {:?}", mock.terminated);
    assert_eq!(mock.minimized, vec![MUSIC.to_string(); 3], "the blocked app is hidden again on every pass");
    assert_eq!(fs::read(&store).unwrap(), before, "hiding must not change or drop the rule");

    // An executor with no way to hide reports it and still never terminates.
    let mut cannot_hide = NoKill { apps: vec![running(MUSIC, 4242)] };
    let note = one_pass(&store, &mut cannot_hide);
    assert!(note.contains("Could not minimize"), "the failed hide must be reported: {note}");

    // No window to hide: the app is not running, so the pass is a quiet no-op and the rule stays.
    let mut absent = MockExecutor::default();
    absent.apps = vec![running("com.example.Notes", 77)];
    one_pass(&store, &mut absent);
    assert!(absent.terminated.is_empty() && absent.minimized.is_empty());

    // Force Close keeps closing, and does not minimize.
    save(&store, &NativeStore { version: 1, rules: vec![rule(Penalty::ForceClosePenalty)] }).unwrap();
    let mut closing = MockExecutor::default();
    closing.apps = vec![running(MUSIC, 4242)];
    one_pass(&store, &mut closing);
    assert_eq!(closing.terminated, vec![MUSIC.to_string()]);
    assert!(closing.minimized.is_empty());

    // The real macOS path only hides: its code names no terminate, kill or quit call.
    let platform = fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("src/services/penalty_minimize/platform.rs")).unwrap();
    for line in platform.lines().filter(|line| !line.trim_start().starts_with("//")) {
        for banned in ["terminate", "forceTerminate", "kill(", "SIGKILL", "SIGTERM"] {
            assert!(!line.contains(banned), "the minimize path mentions `{banned}`: {line}");
        }
    }
    assert!(platform.contains("AXMinimized") && platform.contains("b\"hide\\0\""));
    let _ = fs::remove_dir_all(&dir);
}
