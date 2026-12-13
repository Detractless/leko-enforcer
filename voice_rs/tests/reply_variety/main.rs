//! teacher-spec-lock-and-playbook: a key of the dialogue file is one line or, for the twelve
//! variety keys, a list that Maeve rotates through. These tests read the real built-in file and
//! speak through the real `spec::say`.

mod variant_lines;

use std::sync::{Mutex, MutexGuard};

use leko_voice::dialog::spec::spec_lists::{start_launch_rotation_at, stop_launch_rotation, VARIETY_KEYS};
use leko_voice::dialog::spec::{self, default_spec, parse};

/// The rotation switch for the live program is process wide, so these tests take turns.
pub fn serial() -> MutexGuard<'static, ()> {
    static LOCK: Mutex<()> = Mutex::new(());
    let guard = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    stop_launch_rotation();
    spec::detach();
    guard
}

/// "a key can be one line or a list and the twelve variety keys have four or five lines"
#[test]
fn a_key_can_be_one_line_or_a_list_and_the_twelve_variety_keys_have_four_or_five_lines() {
    let _lock = serial();
    let words = default_spec();
    assert_eq!(VARIETY_KEYS.len(), 12);
    for key in VARIETY_KEYS {
        let lines = words.lists.get(key).unwrap_or_else(|| panic!("{key} is not a list in the built-in file"));
        assert!((4..=5).contains(&lines.len()), "{key} has {} lines", lines.len());
        assert_eq!(words.texts.get(key), lines.first(), "{key}: the first line stands for the key");
    }

    // The reader takes one line, a list of 2 to 5, and nothing else.
    let read = parse("one = \"a\"\nlist = [\"a\", \"b\"]\nfive = [\"a\", \"b\", \"c\", \"d\", \"e\"]\n").unwrap();
    assert_eq!(read.texts["one"], "a");
    assert!(!read.lists.contains_key("one"), "a one line key has no list");
    assert_eq!(read.lists["list"], ["a", "b"]);
    assert_eq!(read.texts["list"], "a", "the first line stands for the key");
    assert_eq!(read.lists["five"].len(), 5);
    assert!(read.problems.is_empty(), "{:?}", read.problems);
    for bad in ["x = [\"a\"]", "x = [\"a\", \"b\", \"c\", \"d\", \"e\", \"f\"]", "x = [\"a\", 2]", "x = []"] {
        let read = parse(bad).unwrap();
        assert!(read.lists.is_empty() && read.texts.is_empty(), "{bad} was taken");
        assert_eq!(read.problems.len(), 1, "{bad} gets one problem: {:?}", read.problems);
    }

    // Every other key still holds exactly one line.
    let others = words.texts.keys().filter(|key| !VARIETY_KEYS.contains(&key.as_str())).count();
    assert!(others > 200, "only {others} one line keys");
    assert!(words.lists.keys().all(|key| VARIETY_KEYS.contains(&key.as_str())));
    println!("a key can be one line or a list and the twelve variety keys have four or five lines: ok");
}

/// "a key never repeats a line back to back and uses every line"
#[test]
fn a_key_never_repeats_a_line_back_to_back_and_uses_every_line() {
    let _lock = serial();
    let words = default_spec();
    for seed in [0u64, 1, 7, 12_345_678_901, u64::MAX] {
        start_launch_rotation_at(seed);
        for key in VARIETY_KEYS {
            let lines = &words.lists[key];
            let spoken: Vec<String> = (0..lines.len() * 3).map(|_| spec::say(key, &[])).collect();
            assert!(spoken.windows(2).all(|pair| pair[0] != pair[1]), "{key} repeats a line back to back with seed {seed}: {spoken:?}");
            for round in spoken.chunks(lines.len()) {
                let mut seen: Vec<&String> = round.iter().collect();
                seen.sort();
                seen.dedup();
                assert_eq!(seen.len(), lines.len(), "{key}: a round of {} turns misses a line: {round:?}", lines.len());
            }
        }
    }
    // The per-launch offset moves where each key starts: not every key opens on its first line.
    start_launch_rotation_at(3);
    let opens: Vec<bool> = VARIETY_KEYS.iter().map(|key| spec::say(key, &[]) == words.lists[*key][0]).collect();
    stop_launch_rotation();
    assert!(opens.iter().any(|first| !first), "a launch offset of 3 changed no key: {opens:?}");
    println!("a key never repeats a line back to back and uses every line: ok");
}

/// "the first line comes first in tests and the helper returns a chosen line"
#[test]
fn the_first_line_comes_first_in_tests_and_the_helper_returns_a_chosen_line() {
    let _lock = serial();
    let words = default_spec();
    // With no setup, a fresh thread says each list in order from its first line.
    let spoken = std::thread::spawn(|| (0..9).map(|_| spec::say("general.greeting", &[])).collect::<Vec<_>>()).join().unwrap();
    let lines = &words.lists["general.greeting"];
    let wanted: Vec<&String> = (0..9).map(|n| &lines[n % lines.len()]).collect();
    assert_eq!(spoken.iter().collect::<Vec<_>>(), wanted, "tests start at the first line and step in order");
    assert_eq!(spoken[0], "I'm here. What do you need?", "the first line is today's sentence");

    // The helper returns any chosen line without stepping the rotation.
    for key in VARIETY_KEYS {
        for (index, line) in words.lists[key].iter().enumerate() {
            assert_eq!(&spec::say_line(key, index, &[]), line, "{key} line {index}");
        }
        assert_eq!(spec::say_line(key, 99, &[]), words.lists[key][0], "a line number past the end gives the first line");
    }
    let fresh = std::thread::spawn(|| {
        let _ = spec::say_line("general.cancel", 3, &[]);
        spec::say("general.cancel", &[])
    })
    .join()
    .unwrap();
    assert_eq!(fresh, words.lists["general.cancel"][0], "reading a chosen line leaves the rotation where it was");
    // A one line key is the same through both.
    assert_eq!(spec::say_line("general.done", 2, &[]), spec::say("general.done", &[]));
    println!("the first line comes first in tests and the helper returns a chosen line: ok");
}
