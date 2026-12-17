//! Pomodoro Schedule in the CLI: create-rule limits, `start-pomodoro` as a tighten, and the
//! phase line in `check-status`.

use std::fs;

use leko_core::models::{Pass, Schedule, Seal, TimeBasedSchedule};
use leko_core::store::load;

use crate::{rule, save_rules, scripted, temp_dir, AT};

fn pomodoro(started_at: Option<&str>) -> Schedule {
    Schedule {
        time_based: TimeBasedSchedule::PomodoroSchedule {
            work_minutes: 25,
            break_minutes: 5,
            cycles: 4,
            started_at: started_at.map(String::from),
        },
        ..Schedule::default()
    }
}

fn sealed_pomodoro(id: &str, started_at: Option<&str>) -> leko_core::TechnologyManagementRule {
    let mut rule = rule(id, Seal::CountdownSeal { wait_seconds: 3600, unseal_requested_at: None }, Pass::NoPass);
    rule.schedule = pomodoro(started_at);
    rule
}

fn from(start: &str, args: &[&str]) -> (i32, String, String) {
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let code = leko_cli::commands::proofs::run_scripted(args, &[], start, &mut out, &mut err);
    (code, String::from_utf8(out).unwrap(), String::from_utf8(err).unwrap())
}

#[test]
fn create_rule_checks_pomodoro_limits_and_old_rules_still_load() {
    let dir = temp_dir("pomodoro-create");
    let store = save_rules(&dir, vec![rule("old", Seal::NoSeal, Pass::NoPass)]);
    let path = store.to_str().unwrap();
    let old = fs::read(&store).unwrap();
    let copy = dir.join("copy.json");
    leko_core::store::save(&copy, &load(&store).unwrap()).unwrap();
    assert_eq!(fs::read(&copy).unwrap(), old, "a rules file from before Pomodoro loads and saves unchanged");

    let create = |schedule: &str| {
        scripted(
            &[
                "create-rule", "--store", path, "--name", "Focus", "--penalty", r#""force_close_penalty""#,
                "--target", r#"{"kind":"specific_apps","apps":["com.example.Bad"]}"#, "--schedule", schedule,
            ],
            &[],
        )
    };
    let shape = |fields: &str| format!(r#"{{"time_based":{{"kind":"pomodoro_schedule",{fields}}}}}"#);
    for bad in [
        r#""work_minutes":0,"break_minutes":5,"cycles":4"#,
        r#""work_minutes":4,"break_minutes":5,"cycles":4"#,
        r#""work_minutes":181,"break_minutes":5,"cycles":4"#,
        r#""work_minutes":25,"break_minutes":0,"cycles":4"#,
        r#""work_minutes":25,"break_minutes":61,"cycles":4"#,
        r#""work_minutes":25,"break_minutes":5,"cycles":0"#,
        r#""work_minutes":25,"break_minutes":5,"cycles":500"#,
        r#""work_minutes":-5,"break_minutes":5,"cycles":4"#,
        r#""work_minutes":25,"break_minutes":5,"cycles":4,"started_at":"yesterday""#,
        r#""work_minutes":25,"break_minutes":5,"cycles":4,"extra":1"#,
        r#""work_minutes":25,"break_minutes":5"#,
    ] {
        let (code, out, err) = create(&shape(bad));
        assert_eq!((code, out.as_str()), (2, ""), "{bad}: {err}");
        assert!(err.contains("Usage: leko create-rule"), "{bad}: {err}");
        assert_eq!(fs::read(&store).unwrap(), old, "{bad} wrote to the store");
    }
    for good in [
        r#""work_minutes":5,"break_minutes":1,"cycles":1"#,
        r#""work_minutes":180,"break_minutes":60,"cycles":12,"started_at":null"#,
        r#""work_minutes":25,"break_minutes":5,"cycles":4,"started_at":"2026-01-01T09:00:00-05:00""#,
    ] {
        let fresh = save_rules(&temp_dir("pomodoro-create-good"), vec![]);
        let (code, _, err) = scripted(
            &[
                "create-rule", "--store", fresh.to_str().unwrap(), "--name", "Focus", "--penalty", r#""force_close_penalty""#,
                "--target", r#"{"kind":"specific_apps","apps":["a"]}"#, "--schedule", &shape(good),
            ],
            &[],
        );
        assert_eq!(code, 0, "{good}: {err}");
        assert!(matches!(load(&fresh).unwrap().rules[0].schedule.time_based, TimeBasedSchedule::PomodoroSchedule { .. }));
    }
}

#[test]
fn start_pomodoro_is_a_tighten_and_stopping_early_needs_the_seal() {
    let dir = temp_dir("pomodoro-start");
    let mut plain = rule("plain", Seal::NoSeal, Pass::NoPass);
    plain.enabled = true;
    let store = save_rules(&dir, vec![sealed_pomodoro("p", None), plain]);
    let path = store.to_str().unwrap();
    let start = ["start-pomodoro", "--store", path, "--id", "p"];

    let (code, out, err) = from(AT, &start);
    assert_eq!((code, out.trim()), (0, "Pomodoro started for p: 25 minutes of work, then a 5 minute break, 4 cycles."), "{err}");
    assert!(err.is_empty(), "no proof was asked: {err}");
    let started = load(&store).unwrap().rules[0].schedule.clone();
    assert_eq!(started, pomodoro(Some("2026-01-01T00:00:00+00:00")));
    let running = fs::read(&store).unwrap();

    let (code, out, err) = from("2026-01-01T00:10:00Z", &start);
    assert_eq!((code, out.as_str()), (1, ""));
    assert!(err.contains("already running for p: work, 15 minutes left, cycle 1 of 4"), "{err}");
    let (code, _, err) = from("2026-01-01T00:27:00Z", &start);
    assert_eq!(code, 1);
    assert!(err.contains("already running for p: break, 3 minutes left, cycle 1 of 4"), "{err}");
    assert_eq!(fs::read(&store).unwrap(), running, "a second start changes nothing");

    // Stopping early or changing the minutes is a weaken, so the seal blocks it.
    let stop = r#"{"time_based":{"kind":"pomodoro_schedule","work_minutes":25,"break_minutes":5,"cycles":4,"started_at":null},"usage_based":null}"#;
    let shorter = r#"{"time_based":{"kind":"pomodoro_schedule","work_minutes":5,"break_minutes":5,"cycles":4,"started_at":"2026-01-01T00:00:00+00:00"},"usage_based":null}"#;
    for value in [stop, shorter] {
        let (code, _, err) = from("2026-01-01T00:12:00Z", &["edit-rule", "--store", path, "--id", "p", "--field", "schedule", "--value", value]);
        assert_eq!((code, err.as_str()), (1, "The seal blocks this change. Nothing was changed.\n"));
        assert_eq!(fs::read(&store).unwrap(), running);
    }

    // A finished session (4 x 25 + 3 x 5 = 115 minutes) can start again.
    let (code, out, err) = from("2026-01-01T01:55:00Z", &start);
    assert_eq!(code, 0, "{err}");
    assert!(out.starts_with("Pomodoro started for p"), "{out}");
    assert_eq!(load(&store).unwrap().rules[0].schedule, pomodoro(Some("2026-01-01T01:55:00+00:00")));

    let (code, _, err) = from(AT, &["start-pomodoro", "--store", path, "--id", "plain"]);
    assert_eq!((code, err.trim()), (1, "plain doesn't have a Pomodoro schedule. Nothing changed."));
    let (code, _, _) = from(AT, &["start-pomodoro", "--store", path, "--id", "nope"]);
    assert_eq!(code, 1);
    let before = fs::read(&store).unwrap();
    for args in [
        &["start-pomodoro", "--store", path][..],
        &["start-pomodoro", "--store", path, "--id", "p", "extra"],
        &["start-pomodoro", "--store", path, "--id", "p", "--field", "x"],
    ] {
        let (code, out, err) = from(AT, args);
        assert_eq!((code, out.as_str()), (2, ""), "{args:?}: {err}");
        assert!(err.contains("Usage: leko"), "{args:?}: {err}");
    }
    let (code, out, err) = from(AT, &["start-pomodoro", "--store", path, "--id"]);
    assert_eq!((code, out.as_str()), (2, ""));
    assert!(err.starts_with("The flag --id needs a value."), "{err}");
    assert_eq!(fs::read(&store).unwrap(), before);
}

#[test]
fn check_status_shows_the_pomodoro_phase_and_minutes_left() {
    let dir = temp_dir("pomodoro-status");
    let store = save_rules(&dir, vec![sealed_pomodoro("p", Some(AT)), sealed_pomodoro("idle", None)]);
    let path = store.to_str().unwrap();
    let status = |id: &str, at: &str| {
        let (code, out, err) = scripted(&["check-status", "--store", path, "--id", id, "--at", at], &[]);
        assert_eq!(code, 0, "{err}");
        out.lines().find(|line| line.starts_with("Pomodoro: ")).unwrap_or_default().to_string()
    };
    assert_eq!(status("p", "2026-01-01T00:37:00Z"), "Pomodoro: work, 18 minutes left, cycle 2 of 4");
    assert_eq!(status("p", "2026-01-01T00:56:00Z"), "Pomodoro: break, 4 minutes left, cycle 2 of 4");
    assert_eq!(status("p", "2026-01-01T00:25:00Z"), "Pomodoro: break, 5 minutes left, cycle 1 of 4");
    assert_eq!(status("p", "2026-01-01T00:24:30Z"), "Pomodoro: work, 1 minute left, cycle 1 of 4");
    assert_eq!(status("p", "2026-01-01T01:54:30Z"), "Pomodoro: work, 1 minute left, cycle 4 of 4");
    assert_eq!(status("p", "2026-01-01T01:55:00Z"), "Pomodoro: finished");
    assert_eq!(status("p", "2025-12-31T23:59:00Z"), "Pomodoro: not started");
    assert_eq!(status("idle", "2026-01-01T00:37:00Z"), "Pomodoro: not started");

    let (code, out, err) = scripted(&["check-status", "--store", path, "--id", "p", "--at", "2026-01-01T00:56:00Z", "--json"], &[]);
    assert_eq!(code, 0, "{err}");
    let value: serde_json::Value = serde_json::from_str(&out).unwrap();
    let pomodoro = value.pointer("/pomodoro").or_else(|| value.pointer("/decision/pomodoro")).unwrap_or_else(|| panic!("{out}"));
    assert_eq!(pomodoro, &serde_json::json!({"phase":"break","minutes_left":4,"cycle":2,"cycles":4}));
}
