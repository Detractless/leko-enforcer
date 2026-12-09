use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};

use leko_core::models::{Pass, Penalty, Schedule, Seal, Target};
use leko_core::store::{load, NativeStore};
use leko_core::TechnologyManagementRule;

fn call(args: &[&str]) -> (i32, String, String) {
    let raw: Vec<OsString> = args.iter().map(OsString::from).collect();
    let mut out = Vec::new();
    let mut err = Vec::new();
    let code = leko_cli::run(&raw, &mut out, &mut err);
    (code, String::from_utf8(out).unwrap(), String::from_utf8(err).unwrap())
}

fn temp_dir(label: &str) -> PathBuf {
    let path = std::env::temp_dir().join(format!("leko-cli-edit-{}-{}", std::process::id(), label));
    let _ = fs::remove_dir_all(&path);
    fs::create_dir_all(&path).unwrap();
    path
}

fn sample(seal: Seal) -> TechnologyManagementRule {
    TechnologyManagementRule {
        id: "r1".to_string(),
        name: "Study".to_string(),
        enabled: true,
        target: Target::SpecificApps { apps: vec!["notes".to_string()] },
        schedule: Schedule::default(),
        penalty: Some(Penalty::ForceClosePenalty),
        pass: Pass::default(),
        seal,
        created_at: "2026-01-01T00:00:00Z".to_string(),
        updated_at: "2026-01-01T00:00:00Z".to_string(),
    }
}

fn store_with(path: &Path, seal: Seal) {
    leko_core::store::save(path, &NativeStore { version: 1, rules: vec![sample(seal)] }).unwrap();
}

const COUNTDOWN: &str = r#"{"kind":"countdown_seal","wait_seconds":3600,"unseal_requested_at":null}"#;
const AT: &str = "2026-01-01T00:00:30Z";

fn earn_pass(cap: &str) -> String {
    format!(r#"{{"kind":"earn_pass","requirement":{{"countdown_pass":{{"wait_seconds":60}}}},"length":{{"kind":"timed_pass","minutes":5}},"cap":{}}}"#, cap)
}

fn countdown() -> Seal {
    Seal::CountdownSeal { wait_seconds: 3600, unseal_requested_at: None }
}

fn store_of(path: &Path, rule: TechnologyManagementRule) {
    leko_core::store::save(path, &NativeStore { version: 1, rules: vec![rule] }).unwrap();
}

#[test]
fn a_tightening_edit_lands_immediately() {
    let dir = temp_dir("tighten");
    let limited = |max: u32| format!(r#"{{"kind":"limited_passes","max_per_window":{}}}"#, max);
    let capped: Pass = serde_json::from_str(&earn_pass(&limited(3))).unwrap();
    let cases = [
        ("turn-on", TechnologyManagementRule { enabled: false, ..sample(countdown()) }, "enabled", "true".to_string()),
        ("rename", sample(countdown()), "name", "\"Deep Study\"".to_string()),
        ("lower-cap", TechnologyManagementRule { pass: capped, ..sample(countdown()) }, "pass", earn_pass(&limited(2))),
        ("seal", sample(Seal::NoSeal), "seal", COUNTDOWN.to_string()),
    ];
    for (label, rule, field, value) in cases {
        let path = dir.join(format!("{}.json", label));
        store_of(&path, rule);
        let args = ["edit-rule", "--store", path.to_str().unwrap(), "--id", "r1", "--field", field, "--value", value.as_str(), "--at", AT];
        let (code, out, err) = call(&args);
        assert_eq!(code, 0, "{}: {} {}", label, out, err);
        assert!(out.contains("Rule edited."), "{}: {}", label, out);
        let once = fs::read(&path).unwrap();
        let saved = serde_json::to_value(&load(&path).unwrap().rules[0]).unwrap();
        assert_eq!(saved[field], serde_json::from_str::<serde_json::Value>(&value).unwrap(), "{}", label);
        let (code, out, err) = call(&args);
        assert_eq!(code, 0, "{} again: {} {}", label, out, err);
        assert_eq!(fs::read(&path).unwrap(), once, "{}: a repeat leaves the same rule", label);
    }
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn weakening_pausing_and_deleting_wait_for_the_seal() {
    let dir = temp_dir("weaken");
    let closed = dir.join("closed.json");
    store_with(&closed, Seal::CountdownSeal {
        wait_seconds: 3600,
        unseal_requested_at: None,
    });
    let flag = closed.to_str().unwrap();
    let attempts: [&[&str]; 3] = [
        &["edit-rule", "--field", "seal", "--value", r#"{"kind":"no_seal"}"#],
        &["edit-rule", "--field", "enabled", "--value", "false"],
        &["delete-rule"],
    ];
    for attempt in attempts {
        let mut args = vec![attempt[0], "--store", flag, "--id", "r1", "--at", AT];
        args.extend(&attempt[1..]);
        let (code, out, err) = call(&args);
        assert_eq!(code, 1, "{:?} was allowed: {} {}", attempt, out, err);
        assert!(err.contains("seal"));
    }
    assert_eq!(load(&closed).unwrap().rules[0], sample(countdown()));

    let open = dir.join("open.json");
    store_with(&open, Seal::CountdownSeal {
        wait_seconds: 60,
        unseal_requested_at: Some("2026-01-01T00:00:00Z".to_string()),
    });
    let (code, out, err) = call(&[
        "edit-rule", "--store", open.to_str().unwrap(), "--id", "r1",
        "--field", "target", "--value", r#"{"kind":"specific_apps","apps":["chat"]}"#,
        "--at", "2026-01-01T00:01:00Z",
    ]);
    assert_eq!(code, 0, "{} {}", out, err);
    assert_eq!(load(&open).unwrap().rules[0].target, Target::SpecificApps { apps: vec!["chat".to_string()] });

    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn edit_commands_refuse_a_direction_flag_and_change_nothing() {
    let dir = temp_dir("direction");
    let path = dir.join("store.json");
    store_with(&path, Seal::NoSeal);
    let flag = path.to_str().unwrap();
    let before = fs::read(&path).unwrap();
    for command in ["edit-rule", "queue-edit", "delete-rule"] {
        for direction in ["tighten", "weaken", "pause", "delete", "sideways"] {
            let (code, out, err) = call(&[
                command, "--store", flag, "--id", "r1", "--direction", direction,
                "--field", "enabled", "--value", "false", "--at", AT,
            ]);
            assert_eq!(code, 2, "{} --direction {}: {} {}", command, direction, out, err);
            assert!(err.contains("Usage: leko edit-rule"), "{} {}: {}", command, direction, err);
            assert_eq!(fs::read(&path).unwrap(), before, "{} --direction {} changed the file", command, direction);
        }
    }
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn a_disguised_weakening_of_a_sealed_rule_never_lands() {
    let dir = temp_dir("disguised");
    let unseal = r#"{"kind":"countdown_seal","wait_seconds":3600,"unseal_requested_at":"2026-01-01T00:00:00Z"}"#;
    let routine = r#"{"time_based":{"kind":"routine_schedule","days":[1],"windows":[{"start_minute":0,"end_minute":60}]},"usage_based":null}"#;
    let weakenings = [
        ("enabled", "false".to_string()),
        ("seal", r#"{"kind":"no_seal"}"#.to_string()),
        ("seal", r#"{"kind":"countdown_seal","wait_seconds":60,"unseal_requested_at":null}"#.to_string()),
        ("seal", r#"{"kind":"task_seal","task_spec":"walk"}"#.to_string()),
        ("seal", unseal.to_string()),
        ("pass", earn_pass(r#"{"kind":"unlimited_passes"}"#)),
        ("target", r#"{"kind":"specific_apps","apps":["chat"]}"#.to_string()),
        ("schedule", routine.to_string()),
        ("penalty", "null".to_string()),
        ("id", "\"r2\"".to_string()),
        ("created_at", "\"2025-01-01T00:00:00Z\"".to_string()),
    ];
    let closed = dir.join("closed.json");
    store_with(&closed, countdown());
    let flag = closed.to_str().unwrap();
    let before = fs::read(&closed).unwrap();
    for command in ["edit-rule", "queue-edit"] {
        for (field, value) in &weakenings {
            for round in ["first", "second"] {
                let (code, out, err) = call(&[command, "--store", flag, "--id", "r1", "--field", *field, "--value", value.as_str(), "--at", AT]);
                assert_eq!(code, 1, "{} {} {} landed: {}", command, field, round, out);
                assert_eq!(err, "The seal blocks this change.\n", "{} {} {}", command, field, round);
                assert_eq!(fs::read(&closed).unwrap(), before, "{} {} {} changed the file", command, field, round);
            }
        }
    }
    for broken in [("enabled", "notjson"), ("colour", "\"red\"")] {
        let (code, _, err) = call(&["edit-rule", "--store", flag, "--id", "r1", "--field", broken.0, "--value", broken.1, "--at", AT]);
        assert_eq!(code, 1, "{:?}: {}", broken, err);
        assert_eq!(fs::read(&closed).unwrap(), before, "{:?} changed the file", broken);
    }

    let queued = dir.join("queued.json");
    let delay = Seal::QueuedDelaySeal { delay_seconds: 60, pending_edits: vec![] };
    store_with(&queued, delay.clone());
    let (field, value) = &weakenings[0];
    let (code, out, err) = call(&["edit-rule", "--store", queued.to_str().unwrap(), "--id", "r1", "--field", *field, "--value", value.as_str(), "--at", AT]);
    assert_eq!(code, 0, "{} {}", out, err);
    assert!(out.contains("Edit queued."), "{}", out);
    let rule = &load(&queued).unwrap().rules[0];
    assert!(rule.enabled, "a queued weakening is not applied");
    assert!(matches!(&rule.seal, Seal::QueuedDelaySeal { pending_edits, .. } if pending_edits.len() == 1 && pending_edits[0].key == "enabled"));
    assert_eq!(TechnologyManagementRule { seal: delay, ..rule.clone() }, sample(Seal::QueuedDelaySeal { delay_seconds: 60, pending_edits: vec![] }));
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn a_queued_edit_can_be_cancelled_before_it_applies() {
    let dir = temp_dir("queue");
    let path = dir.join("store.json");
    store_with(&path, Seal::QueuedDelaySeal {
        delay_seconds: 60,
        pending_edits: vec![],
    });
    let flag = path.to_str().unwrap();

    let (code, out, err) = call(&[
        "queue-edit", "--store", flag, "--id", "r1", "--field", "enabled",
        "--value", "false", "--at", "2026-01-01T00:00:00Z",
    ]);
    assert_eq!(code, 0, "{} {}", out, err);
    let saved = load(&path).unwrap();
    let Seal::QueuedDelaySeal { pending_edits, .. } = &saved.rules[0].seal else {
        panic!("the queued seal was replaced");
    };
    assert_eq!(pending_edits.len(), 1);
    assert!(!pending_edits[0].cancelled);

    let (code, out, err) = call(&["cancel-edit", "--store", flag, "--id", "r1"]);
    assert_eq!(code, 0, "{} {}", out, err);
    let saved = load(&path).unwrap();
    let Seal::QueuedDelaySeal { pending_edits, .. } = &saved.rules[0].seal else {
        panic!("the queued seal was replaced");
    };
    assert!(pending_edits.iter().all(|edit| edit.cancelled));
    assert_eq!(saved.rules[0].name, "Study");
    assert!(saved.rules[0].enabled, "a cancelled weakening never lands");

    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn delete_rule_implies_delete_direction() {
    let dir = std::env::temp_dir().join(format!("leko-m6-delete-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    let store = dir.join("store.json");
    let rule = sample(Seal::NoSeal);
    leko_core::store::save(&store, &NativeStore { version: 1, rules: vec![rule] }).unwrap();
    let flag = store.to_str().unwrap();
    let (code, out, err) = call(&["delete-rule", "--store", flag, "--id", "r1"]);
    assert_eq!(code, 0, "{} {}", out, err);
    assert!(load(&store).unwrap().rules.is_empty());

    store_of(&store, sample(Seal::NoSeal));
    let (code, out, err) = call(&["delete-rule", "--store", flag, "--id", "r1", "--direction", "delete"]);
    assert_eq!(code, 2, "delete-rule takes no direction flag: {} {}", out, err);
    assert_eq!(load(&store).unwrap().rules.len(), 1);
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn a_sealed_delete_still_requires_the_seal() {
    let dir = std::env::temp_dir().join(format!("leko-m6-sealed-delete-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    let store = dir.join("store.json");
    let sealed = Seal::CountdownSeal { wait_seconds: 3600, unseal_requested_at: None };
    leko_core::store::save(&store, &NativeStore { version: 1, rules: vec![sample(sealed)] }).unwrap();
    let (code, _, err) = call(&["delete-rule", "--store", store.to_str().unwrap(), "--id", "r1"]);
    assert_eq!(code, 1);
    assert!(err.contains("seal"));
    assert_eq!(load(&store).unwrap().rules.len(), 1);
    fs::remove_dir_all(dir).unwrap();
}

fn sample_rule(id: &str) -> TechnologyManagementRule {
    TechnologyManagementRule { id: id.to_string(), ..sample(Seal::default()) }
}

fn write_store(path: &Path, rules: Vec<TechnologyManagementRule>) {
    leko_core::store::save(path, &NativeStore { version: 1, rules }).unwrap();
}

#[test]
fn create_rule_writes_a_complete_canonical_rule_to_the_named_store() {
    let dir = temp_dir("create");
    let store = dir.join("store.json");
    let path = store.to_str().unwrap();
    let (code, out, err) = call(&[
        "create-rule", "--store", path, "--id", "r1", "--name", "Study",
        "--target", r#"{"kind":"specific_apps","apps":["notes"]}"#,
        "--schedule", r#"{"time_based":{"kind":"always_on_schedule"},"usage_based":null}"#,
        "--penalty", r#""force_close_penalty""#,
        "--pass", r#"{"kind":"no_pass"}"#,
        "--seal", r#"{"kind":"no_seal"}"#,
        "--at", "2026-01-01T00:00:00Z",
    ]);
    assert_eq!(code, 0, "{} {}", out, err);

    let saved = load(&store).unwrap();
    assert_eq!(saved.version, 1);
    assert_eq!(saved.rules.len(), 1);
    let rule = &saved.rules[0];
    assert_eq!(rule.id, "r1");
    assert_eq!(rule.name, "Study");
    assert!(rule.enabled);
    assert_eq!(rule.created_at, "2026-01-01T00:00:00+00:00");
    assert_eq!(rule.updated_at, rule.created_at);
    assert!(matches!(rule.target, Target::SpecificApps { .. }));
    assert!(rule.penalty.is_some());
    assert_eq!(rule.pass, Pass::NoPass);
    assert_eq!(rule.seal, Seal::NoSeal);

    let whole = dir.join("whole.json");
    let (code, _, err) = call(&[
        "create-rule", "--store", whole.to_str().unwrap(), "--id", "w1", "--name", "Device",
        "--target", r#"{"kind":"whole_device","action":"lock"}"#,
        "--penalty", r#""force_close_penalty""#,
    ]);
    assert_eq!(code, 1);
    assert!(err.contains("penalty"));

    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn list_and_show_print_exact_title_case_vocabulary() {
    let dir = temp_dir("titles");
    let store = dir.join("store.json");
    write_store(&store, vec![sample_rule("r1")]);
    let path = store.to_str().unwrap();

    let (code, out, err) = call(&["list-rules", "--store", path]);
    assert_eq!(code, 0, "{}", err);
    assert!(out.contains("Target: Specific Apps"));
    assert!(out.contains("Seal: No Seal"));

    let (code, out, err) = call(&["show-rule", "--store", path, "--id", "r1"]);
    assert_eq!(code, 0, "{}", err);
    for title in [
        "Rule: Study", "Id: r1", "Enabled: true", "Target: Specific Apps",
        "Schedule: Always On Schedule", "Usage: No Usage Limit",
        "Penalty: Force Close Penalty", "Pass: No Pass", "Seal: No Seal",
        "Created At:", "Updated At:",
    ] {
        assert!(out.contains(title), "missing {}", title);
    }
    for legacy in ["Door", "Lock", "Block", "open hours"] {
        assert!(!out.contains(legacy), "legacy word {} leaked", legacy);
    }

    fs::remove_dir_all(dir).unwrap();
}
