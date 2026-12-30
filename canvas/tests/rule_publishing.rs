//! Handing a drawn rule to the blocker, and changing it afterwards, always through its seal.

mod drawn_parts;

use std::path::Path;

use chrono::Duration;
use drawn_parts::{closing, noon, part, sites, wait_seal};
use leko_canvas::rule_publishing::{Desk, Outcome, Reply};
use leko_canvas::rule_translation::Part;
use leko_canvas::workspace_file::WorkspaceFile;
use leko_core::domain::ProofNow;
use leko_core::models::{Seal, Target};
use leko_core::store::{load, lock};
use leko_core::TechnologyManagementRule;
use serde_json::json;

const STAMP: &str = "2027-01-04T17:00:00+00:00";

fn at_desk(folder: &Path, at: &ProofNow, change: impl FnOnce(&mut Desk) -> Reply) -> Reply {
    let mut canvas = WorkspaceFile::open(folder, STAMP);
    change(&mut Desk { canvas: &mut canvas, rules_path: &folder.join("rules.json"), at })
}

fn publish(folder: &Path, parts: &[Part]) -> Reply {
    at_desk(folder, &noon(), |desk| desk.publish("a", parts, &[]))
}

fn saved(folder: &Path) -> Vec<TechnologyManagementRule> {
    load(&folder.join("rules.json")).unwrap().rules
}

fn bytes(folder: &Path) -> Vec<u8> {
    std::fs::read(folder.join("rules.json")).unwrap()
}

fn covers(rule: &TechnologyManagementRule) -> Vec<String> {
    match &rule.target {
        Target::SpecificWebsites { sites } => sites.clone(),
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_finished_rule_reaches_the_rules_file_once() {
    let dir = tempfile::tempdir().unwrap();
    let reply = publish(dir.path(), &closing("Focus", sites("youtube.com"), vec![]));
    assert_eq!((reply.outcome, reply.text.as_str()), (Outcome::Saved, "Leko now has Focus."));
    // The second press changes the same rule instead of adding another one.
    let reply = publish(dir.path(), &closing("Focus", sites("youtube.com, reddit.com"), vec![]));
    assert_eq!(reply.outcome, Outcome::Saved);
    let rules = saved(dir.path());
    assert_eq!((rules.len(), covers(&rules[0])), (1, vec!["youtube.com".to_string(), "reddit.com".to_string()]));
}

#[test]
fn a_sealed_rule_refuses_a_weaker_change_and_keeps_the_old_one() {
    let dir = tempfile::tempdir().unwrap();
    let sealed = |names: &str| closing("Focus", sites(names), vec![wait_seal(10)]);
    publish(dir.path(), &sealed("youtube.com, reddit.com"));
    let before = bytes(dir.path());

    let easier = [
        sealed("youtube.com"),
        closing("Focus", sites("youtube.com, reddit.com"), vec![]),
        closing("Focus", sites("youtube.com, reddit.com"), vec![wait_seal(1)]),
        closing("Focus", sites("youtube.com, reddit.com"), vec![part("leko_time_limit", json!({ "LIMIT_AMOUNT": 1, "LIMIT_UNIT": "Hours", "PERIOD": "Daily", "SHARING": "Shared" })), wait_seal(10)]),
    ];
    for parts in easier {
        let reply = publish(dir.path(), &parts);
        assert_eq!(reply.outcome, Outcome::Refused, "{parts:?}");
        assert_eq!((reply.text.as_str(), reply.unlock), ("The seal blocks changing Focus.", true));
        assert_eq!(bytes(dir.path()), before, "the sealed rule changed");
    }
    for change in [|desk: &mut Desk| desk.switch("a", false), |desk: &mut Desk| desk.remove("a")] {
        assert_eq!(at_desk(dir.path(), &noon(), change).outcome, Outcome::Refused);
        assert_eq!(bytes(dir.path()), before, "the sealed rule changed");
    }

    // A change that makes nothing easier is allowed, and the seal stays.
    let renamed = closing("Deep focus", sites("youtube.com, reddit.com"), vec![wait_seal(10)]);
    assert_eq!(publish(dir.path(), &renamed).outcome, Outcome::Saved);
    assert_eq!((saved(dir.path())[0].name.as_str(), covers(&saved(dir.path())[0]).len()), ("Deep focus", 2));
    assert!(matches!(saved(dir.path())[0].seal, Seal::CountdownSeal { wait_seconds: 600, .. }));
}

#[test]
fn a_started_wait_opens_the_seal_only_when_it_is_over() {
    let dir = tempfile::tempdir().unwrap();
    publish(dir.path(), &closing("Focus", sites("youtube.com"), vec![wait_seal(10)]));
    assert_eq!(at_desk(dir.path(), &noon(), |desk| desk.start_unlock("a")).outcome, Outcome::Saved);
    let later = |minutes: i64| {
        let mut at = noon();
        at.moment.utc += Duration::minutes(minutes);
        at.uptime_ms += minutes as u64 * 60_000;
        at
    };
    assert_eq!(at_desk(dir.path(), &later(9), |desk| desk.remove("a")).outcome, Outcome::Refused);
    assert_eq!(at_desk(dir.path(), &later(11), |desk| desk.remove("a")).outcome, Outcome::Saved);
    assert!(saved(dir.path()).is_empty());
}

#[test]
fn a_delay_seal_queues_the_change_and_the_old_rule_stays_for_now() {
    let dir = tempfile::tempdir().unwrap();
    let delayed = |names: &str| closing("Focus", sites(names), vec![part("leko_queued", json!({ "WAIT_AMOUNT": 1, "WAIT_UNIT": "Hours" }))]);
    publish(dir.path(), &delayed("youtube.com, reddit.com"));
    for _ in 0..2 {
        assert_eq!(publish(dir.path(), &delayed("youtube.com")).outcome, Outcome::Queued);
    }
    let rule = saved(dir.path()).remove(0);
    assert_eq!(covers(&rule).len(), 2);
    let Seal::QueuedDelaySeal { pending_edits, .. } = &rule.seal else { panic!("{:?}", rule.seal) };
    let waiting: Vec<&str> = pending_edits.iter().filter(|edit| !edit.cancelled).map(|edit| edit.key.as_str()).collect();
    assert_eq!(waiting, ["target"], "the same change waits twice");
    assert_eq!(at_desk(dir.path(), &noon(), |desk| desk.switch("a", false)).outcome, Outcome::Queued);
    assert_eq!(at_desk(dir.path(), &noon(), |desk| desk.remove("a")).outcome, Outcome::Queued);
    assert_eq!(saved(dir.path()).len(), 1);
}

#[test]
fn a_canvas_only_part_changes_nothing_in_the_rules_file() {
    let dir = tempfile::tempdir().unwrap();
    let reply = publish(dir.path(), &closing("Focus", sites("youtube.com"), vec![part("leko_mute", json!({}))]));
    assert_eq!(reply.outcome, Outcome::NotWired);
    assert!(reply.text.contains("leko_mute name"), "{}", reply.text);
    assert!(!dir.path().join("rules.json").exists());
}

#[test]
fn an_open_rule_can_be_switched_and_removed_and_other_rules_stay() {
    let dir = tempfile::tempdir().unwrap();
    publish(dir.path(), &closing("Focus", sites("youtube.com"), vec![]));
    at_desk(dir.path(), &noon(), |desk| desk.publish("b", &closing("Other", sites("reddit.com"), vec![]), &[]));
    for on in [false, true, true] {
        assert_eq!(at_desk(dir.path(), &noon(), |desk| desk.switch("a", on)).outcome, Outcome::Saved);
        assert_eq!(saved(dir.path())[0].enabled, on);
    }
    assert_eq!(at_desk(dir.path(), &noon(), |desk| desk.remove("a")).outcome, Outcome::Saved);
    assert_eq!(saved(dir.path()).iter().map(|rule| rule.name.as_str()).collect::<Vec<_>>(), ["Other"]);
    assert_eq!(at_desk(dir.path(), &noon(), |desk| desk.remove("a")).outcome, Outcome::Failed);
    assert_eq!(at_desk(dir.path(), &noon(), |desk| desk.switch("nobody", true)).outcome, Outcome::Failed);
}

#[test]
fn a_busy_or_broken_rules_file_saves_nothing_and_says_so() {
    let dir = tempfile::tempdir().unwrap();
    let rules = dir.path().join("rules.json");
    let (held, wait_held) = std::sync::mpsc::channel();
    let (free, wait_free) = std::sync::mpsc::channel::<()>();
    let other = std::thread::spawn({
        let rules = rules.clone();
        move || {
            let _lock = lock(&rules).unwrap();
            held.send(()).unwrap();
            let _ = wait_free.recv();
        }
    });
    wait_held.recv().unwrap();
    let reply = publish(dir.path(), &closing("Focus", sites("youtube.com"), vec![]));
    assert!(reply.outcome == Outcome::Failed && reply.text.contains("nothing changed"), "{reply:?}");
    assert!(!rules.exists());
    drop(free);
    other.join().unwrap();

    std::fs::write(&rules, "{\"broken").unwrap();
    assert_eq!(publish(dir.path(), &closing("Focus", sites("youtube.com"), vec![])).outcome, Outcome::Failed);
    assert_eq!(bytes(dir.path()), b"{\"broken");
}
