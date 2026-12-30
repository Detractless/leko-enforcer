//! The enforcer lands a due queued edit without losing a rule another program saves in the middle
//! of the same tick, and a save it cannot make is told and tried again.

use std::path::{Path, PathBuf};

use leko_cli::arguments::parse;
use leko_cli::services::enforcement_loop::enforce_with;
use leko_cli::services::os_executor::{ObservedApp, OsExecutor};
use leko_core::models::specs::DeviceAction;
use leko_core::models::{Penalty, QueuedEdit, Schedule, Seal, Target, TechnologyManagementRule};
use leko_core::store::{load, lock, save, FileLock, NativeStore};

const NOW: &str = "2026-01-01T12:00:00Z";

fn rule(id: &str, seal: Seal) -> TechnologyManagementRule {
    TechnologyManagementRule {
        id: id.into(),
        name: id.into(),
        enabled: true,
        target: Target::SpecificApps { apps: vec!["com.example.Music".into()] },
        schedule: Schedule::default(),
        penalty: Some(Penalty::ForceClosePenalty),
        pass: Default::default(),
        seal,
        created_at: "2026-01-01T00:00:00Z".into(),
        updated_at: "2026-01-01T00:00:00Z".into(),
    }
}

/// A rule whose queued "turn off" is due at `NOW`.
fn due_turn_off() -> TechnologyManagementRule {
    let edit = QueuedEdit { key: "enabled".into(), value: "false".into(), requested_at: "2026-01-01T10:00:00Z".into(), cancelled: false };
    rule("waiting", Seal::QueuedDelaySeal { delay_seconds: 60, pending_edits: vec![edit] })
}

fn rules_file(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("leko-queued-lock-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("rules.json");
    save(&path, &NativeStore { version: 1, rules: vec![due_turn_off()] }).unwrap();
    path
}

/// Runs `between` once in the tick, after the enforcer read the rules and before the edit lands.
struct Meanwhile<F: FnMut()> {
    between: F,
}

impl<F: FnMut()> OsExecutor for Meanwhile<F> {
    fn running_apps(&self) -> Result<Vec<ObservedApp>, String> {
        Ok(Vec::new())
    }
    fn terminate_app(&mut self, _: &ObservedApp) -> Result<(), String> {
        Ok(())
    }
    fn device_action(&mut self, _: DeviceAction) -> Result<(), String> {
        Ok(())
    }
    fn sleep(&self, _: u64) {}
    fn shutdown_requested(&self) -> bool {
        false
    }
    fn tick_moment_override(&mut self) -> Option<String> {
        (self.between)();
        Some(NOW.to_string())
    }
}

/// One tick; returns what it logged.
fn tick(path: &Path, between: impl FnMut()) -> String {
    let argv: Vec<String> = ["enforce", path.to_str().unwrap(), "--once"].iter().map(|word| word.to_string()).collect();
    let mut err = Vec::new();
    enforce_with(&parse(&argv).unwrap(), &mut Vec::new(), &mut err, &mut Meanwhile { between }).unwrap();
    String::from_utf8(err).unwrap()
}

fn find(path: &Path, id: &str) -> Option<TechnologyManagementRule> {
    load(path).unwrap().rules.into_iter().find(|rule| rule.id == id)
}

/// AC-003: the window saves a rule between the enforcer's read and its save.
#[test]
fn a_rule_saved_during_the_tick_survives_a_landing_edit() {
    let path = rules_file("survives");
    tick(&path, || {
        let mut store = load(&path).unwrap();
        store.rules.push(rule("from-the-window", Seal::NoSeal));
        save(&path, &store).unwrap();
    });
    assert!(find(&path, "from-the-window").is_some(), "the rule saved in the meantime was lost");
    let landed = find(&path, "waiting").unwrap();
    assert!(!landed.enabled, "the due edit landed");
    assert!(matches!(landed.seal, Seal::QueuedDelaySeal { ref pending_edits, .. } if pending_edits.is_empty()));
    let _ = std::fs::remove_dir_all(path.parent().unwrap());
}

/// The edit was cancelled in the window while the tick ran: the cancel wins.
#[test]
fn an_edit_cancelled_during_the_tick_does_not_land() {
    let path = rules_file("cancelled");
    tick(&path, || {
        let mut store = load(&path).unwrap();
        if let Seal::QueuedDelaySeal { pending_edits, .. } = &mut store.rules[0].seal {
            pending_edits[0].cancelled = true;
        }
        save(&path, &store).unwrap();
    });
    assert!(find(&path, "waiting").unwrap().enabled, "a cancelled edit never lands");
    let _ = std::fs::remove_dir_all(path.parent().unwrap());
}

#[test]
fn a_locked_file_is_told_and_the_edit_lands_on_a_later_tick() {
    let path = rules_file("busy");
    let before = std::fs::read(&path).unwrap();
    let (held, wait_for_lock) = std::sync::mpsc::channel();
    let (finish, wait_for_end) = std::sync::mpsc::channel::<()>();
    let other = path.clone();
    let busy = std::thread::spawn(move || {
        let _lock: FileLock = lock(&other).unwrap();
        held.send(()).unwrap();
        let _ = wait_for_end.recv();
    });
    wait_for_lock.recv().unwrap();
    let log = tick(&path, || {});
    assert!(log.contains("Could not save the due queued edits"), "{log}");
    assert_eq!(std::fs::read(&path).unwrap(), before, "nothing was written past the lock");

    finish.send(()).unwrap();
    busy.join().unwrap();
    assert!(!tick(&path, || {}).contains("Could not save"));
    assert!(!find(&path, "waiting").unwrap().enabled, "the next tick lands it");
    let _ = std::fs::remove_dir_all(path.parent().unwrap());
}
