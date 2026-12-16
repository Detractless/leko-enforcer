use std::fs;
use std::path::Path;

use leko_core::domain::pomodoro_started_text;
use leko_core::enforcement::browser_guard::{
    event_line, private_access_off, repair_line, GuardEvent, GuardEventKind, HeartbeatRecord, JsonRead, PINNED_EXTENSION_ID,
};
use leko_core::models::TimeBasedSchedule;
use leko_voice::dialog::spec::{self, DEFAULT_SOURCE};

const CORE_FILES: [&str; 2] = [
    "core/src/domain/enforcement_bridge/browser_guard/guard_speech.rs",
    "core/src/domain/schedule_eval.rs",
];

/// Every string literal on a code line, with `//` comments and the test module left out.
fn literals(source: &str) -> Vec<String> {
    let mut found = Vec::new();
    for line in source.lines() {
        let trimmed = line.trim_start();
        if trimmed.starts_with("#[cfg(test)]") {
            break;
        }
        if trimmed.starts_with("//") {
            continue;
        }
        let mut chars = line.chars().peekable();
        while let Some(character) = chars.next() {
            if character == '/' && chars.peek() == Some(&'/') {
                break;
            }
            if character != '"' {
                continue;
            }
            let mut text = String::new();
            while let Some(next) = chars.next() {
                match next {
                    '\\' => {
                        if let Some(escaped) = chars.next() {
                            text.push(escaped);
                        }
                    }
                    '"' => break,
                    other => text.push(other),
                }
            }
            found.push(text);
        }
    }
    found
}

fn is_dialogue_key(text: &str) -> bool {
    let Some((section, name)) = text.split_once('.') else { return false };
    (section == "browser" || section == "pomodoro") && !name.is_empty() && name.chars().all(|c| c.is_ascii_lowercase() || c == '_')
}

fn warning(seconds_left: i64) -> GuardEvent {
    GuardEvent { id: 1, at_ms: 0, kind: GuardEventKind::Warning, bundle_id: "com.vivaldi.Vivaldi".into(), name: "Vivaldi".into(), seconds_left }
}

fn pomodoro() -> TimeBasedSchedule {
    TimeBasedSchedule::PomodoroSchedule { work_minutes: 25, break_minutes: 5, cycles: 4, started_at: None }
}

/// AC-006: "no user-facing sentence is hardcoded in core; the Pomodoro and browser lines come from maeve.toml"
#[test]
fn no_user_facing_sentence_is_hardcoded_in_core() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let dialogue: toml::Table = DEFAULT_SOURCE.parse().unwrap();
    let has_key = |key: &str| {
        let (section, name) = key.split_once('.').unwrap();
        dialogue.get(section).and_then(|body| body.get(name)).is_some()
    };

    let mut keys_used = Vec::new();
    for file in CORE_FILES {
        for text in literals(&fs::read_to_string(root.join(file)).unwrap()) {
            // A sentence has a lower-case word; Title Case schedule kind labels are names, not speech.
            let wordy = text.contains(' ') && !is_dialogue_key(&text) &&text.split_whitespace().any(|word| word.chars().next().is_some_and(|c| c.is_lowercase()));
            assert!(!wordy, "{file} still holds a sentence: {text:?}");
            if is_dialogue_key(&text) {
                keys_used.push(text);
            }
        }
    }
    for key in ["browser.warning", "browser.closed", "pomodoro.started", "pomodoro.phase_work", "pomodoro.not_pomodoro", "browser.repair_none"] {
        assert!(keys_used.iter().any(|used| used == key), "core no longer asks for {key}");
    }
    assert!(keys_used.len() >= 12, "only {} dialogue keys found in core: {keys_used:?}", keys_used.len());
    for key in &keys_used {
        assert!(has_key(key) || has_key(&format!("{key}_one")),"core asks for `{key}` but maeve.toml has no such line");
    }
    // Counted and one-or-many lines are built from a stem, so both forms must exist.
    for stem in ["pomodoro.minute", "pomodoro.cycle","browser.protected", "browser.unprotected", "browser.starting"] {
        assert!(has_key(&format!("{stem}_one")) && has_key(&format!("{stem}_many")), "{stem} needs a _one and a _many line");
    }

    // With the compiled-in words, core says what it always said.
    assert_eq!(
        event_line(&warning(5)),
        "Vivaldi is not protected by Leko. It will close in 5 seconds unless the Leko extension is on."
    );
    assert!(event_line(&warning(1)).contains("close in 1 second unless"));
    assert_eq!(
        pomodoro_started_text("Study", &pomodoro()),
        "Pomodoro started for Study: 25 minutes of work, then a 5 minute break, 4 cycles."
    );
    assert_eq!(
        repair_line(&["Chrome".to_string()], &["Safari".to_string(), "Vivaldi".to_string()]),
        "Fixed browser protection for Chrome. It was already set up for Safari and Vivaldi."
    );

    // The breaker: edit the dialogue file and the spoken line follows, because core holds no literal.
    let edited = DEFAULT_SOURCE
        .replacen("Pomodoro started for {name}", "Focus round begun for {name}", 1)
        .replacen("was closed because the Leko extension was not on.", "got shut because the Leko extension was off.", 1);
    let dir = std::env::temp_dir().join(format!("leko-v1-wording-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    let live = dir.join("maeve.toml");
    fs::write(&live, edited).unwrap();
    spec::attach(&live);
    assert!(pomodoro_started_text("Study", &pomodoro()).starts_with("Focus round begun for Study:"));
    let closed = GuardEvent { kind: GuardEventKind::Closed, ..warning(0) };
    assert_eq!(event_line(&closed), "Vivaldi got shut because the Leko extension was off.");
    spec::detach();
    let _ = fs::remove_dir_all(&dir);
}

/// A running extension with private-window access off gets the named fix, not "not on"; a missing,
/// stale or foreign heartbeat keeps the plain warning.
#[test]
fn private_access_off_names_the_switch_to_turn_on() {
    let record = |incognito_allowed: bool, received_at_ms: i64, extension_id: &str| {
        JsonRead::Ok(HeartbeatRecord {
            bundle_id: "com.vivaldi.Vivaldi".into(),
            extension_id: extension_id.into(),
            extension_version: "0.1.0".into(),
            incognito_allowed,
            seq: 1,
            sent_at_ms: received_at_ms,
            received_at_ms,
        })
    };
    let now = 100_000;
    assert!(private_access_off(&record(false, now - 400, PINNED_EXTENSION_ID), "com.vivaldi.Vivaldi", now));
    assert!(!private_access_off(&record(true, now - 400, PINNED_EXTENSION_ID), "com.vivaldi.Vivaldi", now), "allowed is healthy");
    assert!(!private_access_off(&record(false, now - 60_000, PINNED_EXTENSION_ID), "com.vivaldi.Vivaldi", now), "stale is not on");
    assert!(!private_access_off(&record(false, now - 400, "someotherextensionid"), "com.vivaldi.Vivaldi", now), "foreign id");
    assert!(!private_access_off(&record(false, now - 400, PINNED_EXTENSION_ID), "com.google.Chrome", now), "other browser");
    assert!(!private_access_off(&JsonRead::Missing, "com.vivaldi.Vivaldi", now));

    let fix = "Open your browser's extension settings, find Leko Enforcer Blocker, and turn on Allow in Incognito or Allow in Private;";
    let warn = GuardEvent { kind: GuardEventKind::WarningPrivate, ..warning(30) };
    assert_eq!(
        event_line(&warn),
        format!("Vivaldi has the Leko extension, but it isn't allowed in private windows. {fix} Vivaldi will close in 30 seconds unless you do.")
    );
    assert!(event_line(&GuardEvent { seconds_left: 1, ..warn.clone() }).ends_with("close in 1 second unless you do."));
    let closed = GuardEvent { kind: GuardEventKind::ClosedPrivate, ..warning(0) };
    assert_eq!(
        event_line(&closed),
        "Vivaldi was closed because the Leko extension isn't allowed in private windows. In your browser's extension settings, turn on Allow in Incognito or Allow in Private for Leko Enforcer Blocker, then reopen Vivaldi."
    );
    assert!(!event_line(&warning(30)).contains("private"), "a missing extension keeps the plain warning");
}

/// A warned browser that got protected before its close thanks the user and says it stays open.
#[test]
fn a_restored_browser_gets_thanked_and_stays_open() {
    let thanks = |kind| event_line(&GuardEvent { kind, ..warning(0) });
    assert_eq!(thanks(GuardEventKind::Restored), "Thanks, the Leko extension is on in Vivaldi now. Vivaldi will stay open.");
    assert_eq!(thanks(GuardEventKind::RestoredPrivate), "Thanks, Leko can now see private windows in Vivaldi. Vivaldi will stay open.");
}
