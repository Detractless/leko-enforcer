//! Replacing a whole saved rule: what is running stays, and waiting edits never land out of turn.

use std::path::PathBuf;

use leko_core::domain::ProofNow;
use leko_core::models::{DeviceAction, Pass, Penalty, QueuedEdit, Schedule, Seal, Target, TimeBasedSchedule};
use leko_core::seal_gate::rule_replace::{replace, Replaced};
use leko_core::store::{load, save, NativeStore};
use leko_core::{Moment, TechnologyManagementRule};

const CREATED: &str = "2026-01-01T00:00:00Z";

fn rules_file(tag: &str, seal: Seal, time_based: TimeBasedSchedule) -> (PathBuf, NativeStore) {
    let dir = std::env::temp_dir().join(format!("leko-rule-replace-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("rules.json");
    let rule = TechnologyManagementRule {
        id: "r1".to_string(),
        name: "Focus".to_string(),
        enabled: true,
        target: Target::SpecificWebsites { sites: vec!["a.com".to_string(), "b.com".to_string()] },
        schedule: Schedule { time_based, usage_based: None },
        penalty: Some(Penalty::ForceClosePenalty),
        pass: Pass::default(),
        seal,
        created_at: CREATED.to_string(),
        updated_at: CREATED.to_string(),
    };
    save(&path, &NativeStore { rules: vec![rule], ..NativeStore::empty() }).unwrap();
    let store = load(&path).unwrap();
    (path, store)
}

fn now() -> ProofNow {
    let moment = Moment::parse("2027-01-04T17:00:00Z", chrono_tz::America::New_York).unwrap();
    ProofNow { moment, uptime_ms: 5_000_000, boot: "boot-1".to_string() }
}

/// The rule as an editor sends it: with its own id and times, and nothing running.
fn edited(store: &NativeStore, change: impl FnOnce(&mut TechnologyManagementRule)) -> TechnologyManagementRule {
    let mut rule = store.rules[0].clone();
    (rule.id, rule.created_at) = ("other".to_string(), "2027-01-04T17:00:00Z".to_string());
    match &mut rule.seal {
        Seal::QueuedDelaySeal { pending_edits, .. } => pending_edits.clear(),
        Seal::CountdownSeal { unseal_requested_at, .. } => *unseal_requested_at = None,
        _ => {}
    }
    if let TimeBasedSchedule::PomodoroSchedule { started_at, .. } = &mut rule.schedule.time_based {
        *started_at = None;
    }
    change(&mut rule);
    rule
}

fn pomodoro(started_at: Option<&str>) -> TimeBasedSchedule {
    TimeBasedSchedule::PomodoroSchedule { work_minutes: 25, break_minutes: 5, cycles: 4, started_at: started_at.map(str::to_string) }
}

fn waiting(store: &NativeStore) -> Vec<(&str, &str)> {
    let Seal::QueuedDelaySeal { pending_edits, .. } = &store.rules[0].seal else { panic!("{:?}", store.rules[0].seal) };
    pending_edits.iter().filter(|edit| !edit.cancelled).map(|edit| (edit.key.as_str(), edit.value.as_str())).collect()
}

#[test]
fn a_running_session_and_the_identity_stay_with_the_rule() {
    let started = "2027-01-04T16:50:00+00:00";
    let (path, mut store) = rules_file("session", Seal::NoSeal, pomodoro(Some(started)));
    let same = edited(&store, |_| {});
    assert_eq!(replace(&mut store, 0, same, &path, &now()), Replaced::Unchanged);
    let renamed = edited(&store, |rule| rule.name = "Deep focus".to_string());
    assert_eq!(replace(&mut store, 0, renamed, &path, &now()), Replaced::Saved);
    let rule = &load(&path).unwrap().rules[0];
    assert_eq!((rule.id.as_str(), rule.created_at.as_str(), rule.name.as_str()), ("r1", CREATED, "Deep focus"));
    assert_eq!(rule.schedule.time_based, pomodoro(Some(started)));
}

#[test]
fn a_newer_edit_takes_the_place_of_the_one_that_was_waiting() {
    let seal = Seal::QueuedDelaySeal { delay_seconds: 3_600, pending_edits: Vec::new() };
    let (path, mut store) = rules_file("newer", seal, TimeBasedSchedule::AlwaysOnSchedule);
    let only = |site: &str| Target::SpecificWebsites { sites: vec![site.to_string()] };
    for site in ["a.com", "a.com", "b.com"] {
        let wanted = edited(&store, |rule| rule.target = only(site));
        let Replaced::Queued(text) = replace(&mut store, 0, wanted, &path, &now()) else { panic!("{site} was not queued") };
        assert_eq!(text, "Queued changing Focus. It waits for the seal's delay.");
    }
    let kept = load(&path).unwrap();
    let last = serde_json::to_string(&only("b.com")).unwrap();
    assert_eq!(waiting(&kept).len(), 1);
    assert_eq!(serde_json::from_str::<Target>(waiting(&kept)[0].1).unwrap(), serde_json::from_str::<Target>(&last).unwrap());
    assert_eq!(kept.rules[0].target, store.rules[0].target);
    assert_eq!(kept.rules[0].name, "Focus");
}

#[test]
fn an_edit_that_drops_the_seal_lands_after_everything_else() {
    let seal = Seal::QueuedDelaySeal { delay_seconds: 3_600, pending_edits: Vec::new() };
    let (path, mut store) = rules_file("last", seal, TimeBasedSchedule::AlwaysOnSchedule);
    let open = edited(&store, |rule| rule.seal = Seal::NoSeal);
    assert!(matches!(replace(&mut store, 0, open, &path, &now()), Replaced::Queued(_)));
    let open_and_off = edited(&store, |rule| (rule.seal, rule.enabled) = (Seal::NoSeal, false));
    assert!(matches!(replace(&mut store, 0, open_and_off, &path, &now()), Replaced::Queued(_)));
    let order: Vec<&str> = waiting(&store).into_iter().map(|(key, _)| key).collect();
    assert_eq!(order, ["enabled", "seal"]);
}

#[test]
fn a_waiting_edit_is_dropped_once_a_newer_version_is_saved_but_a_waiting_delete_stays() {
    let edit = |key: &str, value: &str| QueuedEdit { key: key.to_string(), value: value.to_string(), requested_at: "2027-01-04T16:59:00Z".to_string(), cancelled: false };
    let pending_edits = vec![edit("enabled", "false"), edit("rule", "true")];
    let (path, mut store) = rules_file("stale", Seal::QueuedDelaySeal { delay_seconds: 3_600, pending_edits }, TimeBasedSchedule::AlwaysOnSchedule);
    let renamed = edited(&store, |rule| rule.name = "Deep focus".to_string());
    assert_eq!(replace(&mut store, 0, renamed, &path, &now()), Replaced::Saved);
    assert_eq!(waiting(&load(&path).unwrap()), [("rule", "true")]);
}

#[test]
fn a_delay_seal_never_lands_half_of_a_change_to_the_whole_device() {
    let seal = Seal::QueuedDelaySeal { delay_seconds: 3_600, pending_edits: Vec::new() };
    let (path, mut store) = rules_file("device", seal, TimeBasedSchedule::AlwaysOnSchedule);
    let before = std::fs::read(&path).unwrap();
    let device = edited(&store, |rule| (rule.target, rule.penalty) = (Target::WholeDevice { action: DeviceAction::LockScreen }, None));
    let reply = replace(&mut store, 0, device, &path, &now());
    assert_eq!(reply, Replaced::Refused("The seal blocks changing Focus.".to_string()));
    assert_eq!(std::fs::read(&path).unwrap(), before);
}
