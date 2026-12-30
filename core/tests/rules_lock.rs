//! The lock around reading, changing and saving the rules file: programs that save at the same
//! moment never lose each other's change, and a stuck one never makes the others hang.

use std::path::PathBuf;
use std::sync::mpsc;
use std::time::{Duration, Instant};

use leko_core::models::{Pass, Penalty, Schedule, Seal, Target};
use leko_core::store::{load, lock, lock_within, save, save_over, NativeStore};
use leko_core::TechnologyManagementRule;

fn rules_file(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("leko-rules-lock-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir.join("rules.json")
}

fn rule(id: &str) -> TechnologyManagementRule {
    TechnologyManagementRule {
        id: id.to_string(),
        name: id.to_string(),
        enabled: true,
        target: Target::SpecificApps { apps: vec!["com.example.app".to_string()] },
        schedule: Schedule::default(),
        penalty: Some(Penalty::ForceClosePenalty),
        pass: Pass::default(),
        seal: Seal::NoSeal,
        created_at: "2026-01-01T00:00:00Z".to_string(),
        updated_at: "2026-01-01T00:00:00Z".to_string(),
    }
}

/// AC-002: every change made under the lock is in the file at the end, from two writers at once.
#[test]
fn two_writers_at_once_both_keep_their_change() {
    let path = rules_file("two");
    let writers: Vec<_> = ["blocker", "window"]
        .into_iter()
        .map(|who| {
            let path = path.clone();
            std::thread::spawn(move || {
                for n in 0..25 {
                    let _lock = lock(&path).unwrap();
                    let mut store = load(&path).unwrap();
                    store.rules.push(rule(&format!("{who}-{n}")));
                    save(&path, &store).unwrap();
                }
            })
        })
        .collect();
    writers.into_iter().for_each(|writer| writer.join().unwrap());
    let ids: std::collections::BTreeSet<String> = load(&path).unwrap().rules.into_iter().map(|rule| rule.id).collect();
    assert_eq!(ids.len(), 50, "a change was lost");
    let _ = std::fs::remove_dir_all(path.parent().unwrap());
}

#[test]
fn a_stuck_writer_gives_an_error_after_a_short_wait_and_leaves_the_file_alone() {
    let path = rules_file("stuck");
    save(&path, &NativeStore { version: 1, rules: vec![rule("kept")] }).unwrap();
    let (held, wait_for_lock) = mpsc::channel();
    let (finish, wait_for_end) = mpsc::channel::<()>();
    let stuck = std::thread::spawn({
        let path = path.clone();
        move || {
            let _lock = lock(&path).unwrap();
            held.send(()).unwrap();
            let _ = wait_for_end.recv();
        }
    });
    wait_for_lock.recv().unwrap();
    let started = Instant::now();
    let refused = lock_within(&path, Duration::from_millis(100));
    assert!(refused.is_err() && started.elapsed() < Duration::from_secs(1), "it does not hang");
    let error = save(&path, &NativeStore::empty()).unwrap_err().to_string();
    assert!(error.contains("nothing was saved"), "{error}");
    assert_eq!(load(&path).unwrap().rules.len(), 1, "the file is as it was");

    finish.send(()).unwrap();
    stuck.join().unwrap();
    save(&path, &NativeStore::empty()).unwrap();
    let _ = std::fs::remove_dir_all(path.parent().unwrap());
}

#[test]
fn a_save_made_from_older_rules_is_refused_and_the_newer_change_stays() {
    let path = rules_file("older");
    save(&path, &NativeStore { version: 1, rules: vec![rule("first")] }).unwrap();
    let before = load(&path).unwrap();
    let mut mine = before.clone();
    mine.rules[0].enabled = false;

    let mut theirs = before.clone();
    theirs.rules.push(rule("second"));
    save_over(&path, &before, &theirs).unwrap();
    assert!(save_over(&path, &before, &mine).is_err());
    assert_eq!(load(&path).unwrap(), theirs, "the newer rules stay");
    let _ = std::fs::remove_dir_all(path.parent().unwrap());
}

#[test]
fn a_save_inside_a_held_lock_does_not_wait_for_itself() {
    let path = rules_file("nested");
    let outer = lock(&path).unwrap();
    let started = Instant::now();
    save(&path, &NativeStore::empty()).unwrap();
    assert!(started.elapsed() < Duration::from_secs(1));
    let other = path.clone();
    let taken = std::thread::spawn(move || lock_within(&other, Duration::from_millis(50)).is_err()).join().unwrap();
    assert!(taken, "the inner save did not let go of the outer lock");
    drop(outer);
    let _ = std::fs::remove_dir_all(path.parent().unwrap());
}
