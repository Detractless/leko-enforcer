//! Maeve and the two new rule pieces: "start unlock" on a Restart Seal and "start pomodoro".
//! A scripted boot stands in for a Mac restart through `seal_gate::run_at`; the real path is
//! also driven through the same change entry the voice turn uses.

use std::path::{Path, PathBuf};

use leko_core::domain::ProofNow;
use leko_core::models::{Pass, Penalty, Schedule, Seal, Target, TimeBasedSchedule};
use leko_core::store::native_json::NativeStore;
use leko_core::store::proof_state::{load_proof_state, proof_state_path};
use leko_core::{Moment, TechnologyManagementRule};
use leko_voice::seal_gate::run_at;

fn rule(id: &str, site: &str, schedule: TimeBasedSchedule, seal: Seal) -> TechnologyManagementRule {
    TechnologyManagementRule {
        id: id.into(),
        name: format!("Block {site}"),
        enabled: true,
        target: Target::SpecificWebsites { sites: vec![site.into()] },
        schedule: Schedule { time_based: schedule, usage_based: None },
        penalty: Some(Penalty::ForceClosePenalty),
        pass: Pass::NoPass,
        seal,
        created_at: "2026-01-01T00:00:00Z".into(),
        updated_at: "2026-01-01T00:00:00Z".into(),
    }
}

fn rules_file(rules: Vec<TechnologyManagementRule>) -> (tempfile::TempDir, PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("rules.json");
    leko_core::store::atomic::save(&path, &NativeStore { version: 1, rules }).unwrap();
    (dir, path)
}

fn saved(path: &Path) -> Vec<TechnologyManagementRule> {
    leko_core::store::atomic::load(path).unwrap().rules
}

/// A change turn at the real time, uptime and boot.
fn say(text: &str, path: &Path) -> String {
    leko_voice::turn_context::execute_core_command("change_state", text, path, Path::new(""))
        .unwrap_or_else(|| panic!("no reply to {text:?}"))
}

/// A scripted reading: wall time `utc`, uptime `uptime_ms` on boot `boot`.
fn at(utc: &str, uptime_ms: u64, boot: &str) -> ProofNow {
    let moment = Moment::parse(utc, "UTC".parse().unwrap()).unwrap();
    ProofNow { moment, uptime_ms, boot: boot.into() }
}

fn say_at(text: &str, site: &str, path: &Path, now: &ProofNow) -> String {
    run_at(text, Some(site.into()), path, now).unwrap_or_else(|| panic!("no reply to {text:?}"))
}

fn pomodoro(started_at: Option<&str>) -> TimeBasedSchedule {
    TimeBasedSchedule::PomodoroSchedule {
        work_minutes: 25,
        break_minutes: 5,
        cycles: 4,
        started_at: started_at.map(str::to_string),
    }
}

fn started_at(path: &Path, index: usize) -> Option<String> {
    match &saved(path)[index].schedule.time_based {
        TimeBasedSchedule::PomodoroSchedule { started_at, .. } => started_at.clone(),
        other => panic!("not a Pomodoro schedule: {other:?}"),
    }
}

#[test]
fn maeve_starts_a_restart_unlock_and_turns_off_only_after_a_new_boot() {
    let (_dir, path) = rules_file(vec![
        rule("rule-1", "x.com", TimeBasedSchedule::default(), Seal::RestartSeal),
        rule("rule-2", "reddit.com", TimeBasedSchedule::default(), Seal::RestartSeal),
    ]);
    let proofs = proof_state_path(&path);
    let boot_a = at("2026-03-02T10:00:00Z", 1_000, "boot-a");

    // Nothing opens before a request, even on a later boot.
    let no_request = at("2026-03-02T11:00:00Z", 60_000, "boot-z");
    assert!(say_at("turn off x.com", "x.com", &path, &no_request).contains("seal blocks"));

    let first = say_at("start unlock for x.com", "x.com", &path, &boot_a);
    assert_eq!(first, "Unlock started for Block x.com. Restart your Mac to finish it.");
    let stored = load_proof_state(&proofs).unwrap().unseal_requests["rule-1"].clone();
    assert_eq!(stored.boot, "boot-a");
    let again = say_at("start unlock for x.com", "x.com", &path, &at("2026-03-02T10:05:00Z", 301_000, "boot-a"));
    assert_eq!(again, "Unlock already started for Block x.com. Restart your Mac to finish it.");
    assert_eq!(load_proof_state(&proofs).unwrap().unseal_requests["rule-1"], stored, "asking again keeps the first");

    // Same boot: a 30 day clock jump or a Leko restart leaves it sealed.
    for later in ["2026-04-01T10:00:00Z", "2026-02-01T10:00:00Z"] {
        let same_boot = at(later, 5_000, "boot-a");
        assert!(say_at("turn off x.com", "x.com", &path, &same_boot).contains("seal blocks"), "{later}");
    }
    // A new boot more than 24 hours old is not proof of a restart after the request.
    let old_boot = at("2026-03-03T12:00:00Z", 90_000_000, "boot-b");
    assert!(say_at("turn off x.com", "x.com", &path, &old_boot).contains("seal blocks"));
    assert!(saved(&path)[0].enabled);

    let boot_b = at("2026-03-02T10:20:00Z", 60_000, "boot-b");
    assert_eq!(say_at("start unlock for x.com", "x.com", &path, &boot_b), "Unlock for Block x.com is ready now.");
    assert!(say_at("turn off x.com", "x.com", &path, &boot_b).contains("is now off"), "a new boot opens it");
    assert!(!saved(&path)[0].enabled);

    // The real path: the request is stored on this boot, so it stays sealed until a restart.
    let reply = say("start unlock for reddit.com", &path);
    assert_eq!(reply, "Unlock started for Block reddit.com. Restart your Mac to finish it.");
    assert!(say("turn off reddit.com", &path).contains("seal blocks"), "same boot stays sealed");
    assert!(saved(&path)[1].enabled);
    for text in [first, again, reply] {
        assert!(!text.contains('\u{2014}') && !text.contains('\u{2013}'), "long dash in {text:?}");
    }
}

#[test]
fn maeve_starts_a_pomodoro_and_reports_one_already_running() {
    let sealed = Seal::CountdownSeal { wait_seconds: 3600, unseal_requested_at: None };
    let (_dir, path) = rules_file(vec![
        rule("rule-1", "youtube.com", pomodoro(None), sealed),
        rule("rule-2", "x.com", TimeBasedSchedule::default(), Seal::NoSeal),
    ]);

    // Starting is a tighten, so a sealed rule starts with no proof.
    let started = say("start pomodoro for youtube.com", &path);
    assert_eq!(started, "Pomodoro started for Block youtube.com: 25 minutes of work, then a 5 minute break, 4 cycles.");
    let first = started_at(&path, 0).expect("the start was saved");
    let running = say("start pomodoro for youtube.com", &path);
    assert!(running.starts_with("A Pomodoro session is already running for Block youtube.com: work, "), "{running}");
    assert!(running.ends_with("cycle 1 of 4. Nothing changed."), "{running}");
    assert_eq!(started_at(&path, 0).as_deref(), Some(first.as_str()), "a second start reset the timer");

    // In a break the session is still running: no restart and no underflow.
    let (_dir2, scripted) = rules_file(vec![rule("rule-1", "youtube.com", pomodoro(Some("2026-03-02T10:00:00Z")), Seal::NoSeal)]);
    let before = std::fs::read(&scripted).unwrap();
    let in_break = say_at("start pomodoro for youtube.com", "youtube.com", &scripted, &at("2026-03-02T10:27:00Z", 1, "b"));
    assert_eq!(
        in_break,
        "A Pomodoro session is already running for Block youtube.com: break, 3 minutes left, cycle 1 of 4. Nothing changed."
    );
    let last_work = say_at("start a pomodoro for youtube.com", "youtube.com", &scripted, &at("2026-03-02T11:54:00Z", 1, "b"));
    assert!(last_work.contains("work, 1 minute left, cycle 4 of 4"), "{last_work}");
    assert_eq!(std::fs::read(&scripted).unwrap(), before, "a running session was changed");

    // Four work blocks and three breaks end at 11:55; a finished session can start again.
    let restarted = say_at("start the pomodoro for youtube.com", "youtube.com", &scripted, &at("2026-03-02T11:55:00Z", 1, "b"));
    assert!(restarted.starts_with("Pomodoro started for Block youtube.com"), "{restarted}");
    assert_eq!(started_at(&scripted, 0).as_deref(), Some("2026-03-02T11:55:00+00:00"));

    // A rule with no Pomodoro schedule is never edited.
    let before = std::fs::read(&path).unwrap();
    assert_eq!(say("start pomodoro for x.com", &path), "Block x.com doesn't have a Pomodoro schedule. Nothing changed.");
    assert_eq!(std::fs::read(&path).unwrap(), before);
    for text in [started, running, in_break] {
        assert!(!text.contains('\u{2014}') && !text.contains('\u{2013}'), "long dash in {text:?}");
    }
}
