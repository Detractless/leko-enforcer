//! AC-007 and AC-019 of `pill-thread-and-corner-menu`: the mute choice on disk and the
//! conversation boundary. Nothing here needs audio, a model or a pill.

use leko_voice::bluetooth_output::device_lookup::{DeviceLookup, Snapshot};
use leko_voice::bluetooth_output::wake_tone::ToneOutput;
use leko_voice::bluetooth_output::warm_window::Timing;
use leko_voice::bluetooth_output::{Switches, Warmer};
use leko_voice::conversation::mute_setting::{self, ConfigState, Saved};
use leko_voice::conversation::pill_actions::{silence, Silence};
use leko_voice::conversation::Conversation;
use leko_voice::dialog::actions::PendingQuestion;
use leko_voice::turn_context::TurnContext;
use leko_voice::ui_bridge::TurnRunner;
use serde_json::{json, Value};
use std::any::Any;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

struct NoDevices;
impl DeviceLookup for NoDevices {
    fn snapshot(&self) -> Snapshot {
        Snapshot::default()
    }
}

struct NoTone;
impl ToneOutput for NoTone {
    fn open(&self) -> Result<Box<dyn Any>, String> {
        Err("no tone in this test".to_string())
    }
}

fn quiet_warmer() -> Warmer {
    Warmer::new(Arc::new(NoDevices), Arc::new(NoTone), Switches { mic: false, warm: false }, Timing::LIVE)
}

/// A context that holds a pending "are you sure" for the reply `said`.
fn asking(said: &str) -> TurnContext {
    let mut ctx = TurnContext::default();
    ctx.last_assistant_reply = said.to_string();
    ctx.dialog.frame.pending_question = Some(PendingQuestion::Delete { rule_id: "rule-1".to_string() });
    ctx
}

fn is_empty(ctx: &TurnContext) -> bool {
    ctx.last_assistant_reply.is_empty() && !ctx.dialog.frame.is_open() && ctx.last_entities.is_empty()
}

/// "the mute choice is saved atomically and a bad config file is never overwritten"
#[test]
fn the_mute_choice_is_saved_atomically_and_a_bad_config_file_is_never_overwritten() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("pill-config.json");
    let files = || std::fs::read_dir(dir.path()).unwrap().count();
    // `from_config` starts the wording loader, which creates and renews its file. It gets a file
    // of its own here, never the real one in the user's Application Support folder.
    let words = tempfile::tempdir().unwrap();
    let wording = words.path().join("maeve-dialogue.toml");
    std::env::set_var("LEKO_DIALOGUE_FILE", &wording);
    assert_eq!(leko_voice::dialog::spec::live_path(), wording);

    // Missing: voice on, reported, and nothing is created by a mute click.
    let loaded = mute_setting::load(&path);
    assert_eq!((loaded.muted, loaded.state), (false, ConfigState::Missing));
    let mut conv = Conversation::from_config(&path);
    assert!(wording.is_file(), "the loader wrote its file in the test folder");
    assert_eq!(conv.set_muted(true, &path), Saved::Skipped(ConfigState::Missing));
    assert!(conv.muted(), "the flag changes in memory even when nothing is saved");
    assert_eq!(files(), 0, "a missing config is not created");

    // Empty and corrupt files: voice on, reported, byte for byte as they were.
    for (bytes, state) in [("", ConfigState::Empty), ("  \n", ConfigState::Empty), ("{\"theme\":\"li", ConfigState::Corrupt), ("[1,2]", ConfigState::Corrupt), ("null", ConfigState::Corrupt)] {
        std::fs::write(&path, bytes).unwrap();
        let loaded = mute_setting::load(&path);
        assert_eq!((loaded.muted, loaded.state), (false, state), "{bytes:?}");
        assert_eq!(mute_setting::save(&path, true), Saved::Skipped(state), "{bytes:?}");
        assert_eq!(std::fs::read_to_string(&path).unwrap(), bytes, "a bad config is never overwritten");
        assert_eq!(files(), 1, "no temp file is left next to a bad config");
    }

    // An older config with no muteVoice key loads with the voice on and every key kept on save.
    let old = r#"{"theme":"light","anchor":"top-left","quiet_timer":true,"threshold_minutes":10,"quietTimer":false}"#;
    std::fs::write(&path, old).unwrap();
    let loaded = mute_setting::load(&path);
    assert_eq!((loaded.muted, loaded.state), (false, ConfigState::Good));
    assert_eq!(mute_setting::save(&path, true), Saved::Written);
    let saved: Value = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
    let mut expected: Value = serde_json::from_str(old).unwrap();
    expected["muteVoice"] = json!(true);
    assert_eq!(saved, expected, "every other key is kept, muteVoice is a real boolean");
    assert!(mute_setting::load(&path).muted && Conversation::from_config(&path).muted(), "the choice survives a restart");
    assert_eq!(mute_setting::save(&path, false), Saved::Written);
    assert_eq!(serde_json::from_str::<Value>(&std::fs::read_to_string(&path).unwrap()).unwrap()["muteVoice"], json!(false));
    assert!(!mute_setting::load(&path).muted);
    assert_eq!(files(), 1, "the temp file was renamed away");

    // A write that cannot happen leaves the old file whole: the temp name is taken by a folder.
    let before = std::fs::read_to_string(&path).unwrap();
    std::fs::create_dir(path.with_extension("tmp")).unwrap();
    assert!(matches!(mute_setting::save(&path, true), Saved::Failed(_)));
    assert_eq!(std::fs::read_to_string(&path).unwrap(), before, "a failed save never breaks the config");

    // The save is a temp file, a flush and a rename, not a write in place.
    let source = include_str!("../../src/conversation/mute_setting.rs");
    let steps = ["with_extension(\"tmp\")", "File::create(&tmp)", "sync_all()", "fs::rename(&tmp, path)"];
    let mut last = 0;
    for step in steps {
        last += source[last..].find(step).unwrap_or_else(|| panic!("{step} is missing or out of order")) + step.len();
    }
    println!("the mute choice is saved atomically and a bad config file is never overwritten: ok");
}

/// Every `.rs` file under `dir`.
fn rust_files(dir: &std::path::Path, found: &mut Vec<std::path::PathBuf>) {
    for entry in std::fs::read_dir(dir).unwrap().flatten() {
        let path = entry.path();
        if path.is_dir() {
            rust_files(&path, found);
        } else if path.extension().is_some_and(|ext| ext == "rs") {
            found.push(path);
        }
    }
}

/// A test that starts the wording loader names its own wording file first. Without that the
/// loader creates and renews the real file in the user's Application Support folder.
#[test]
fn no_test_starts_the_wording_loader_on_the_real_file() {
    let tests = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests");
    let mut files = Vec::new();
    rust_files(&tests, &mut files);
    assert!(files.len() > 100, "only {} test files found", files.len());
    let starts = ["from_config(", "start_live(", "Conversation::launched("];
    let on_the_real_file: Vec<String> = files
        .iter()
        .filter(|file| {
            let text = std::fs::read_to_string(file).unwrap_or_default();
            starts.iter().any(|start| text.contains(start)) && !text.contains("set_var(\"LEKO_DIALOGUE_FILE\"")
        })
        .map(|file| file.strip_prefix(&tests).unwrap_or(file).display().to_string())
        .collect();
    assert!(on_the_real_file.is_empty(), "these tests start the wording loader without their own file: {on_the_real_file:?}");
}

/// "context is kept after a hush and empty after a stop, a tap or a closed thread"
#[test]
fn context_is_kept_after_a_hush_and_empty_after_a_stop_a_tap_or_a_closed_thread() {
    let warmer = quiet_warmer();
    let mut runner = TurnRunner::new();
    let speech = AtomicBool::new(false);

    // Turn 1 ends by asking "are you sure"; turn 2, a follow-up, is hushed before it answers.
    let mut conv = Conversation::new(false);
    let first = conv.begin_turn(1);
    assert!(conv.accepts(1) && conv.complete(first, asking("Delete it, are you sure?")));
    let follow_up = conv.begin_turn(2);
    silence(Silence::Hush, &mut conv, &mut runner, &speech, &warmer);
    assert!(speech.load(Ordering::SeqCst) && !runner.is_current(2), "the speech is cut and the runner drops the turn");
    assert!(!conv.accepts(2) && !conv.accepts_tag(follow_up), "the hushed follow-up is dead");
    let kept = conv.context();
    assert_eq!(kept.last_assistant_reply, "Delete it, are you sure?");
    assert!(kept.dialog.frame.pending_question.is_some(), "after a hush the pending question is still answerable");

    // Its late result writes nothing and cannot overwrite the earlier context.
    assert!(!conv.complete(follow_up, asking("Something else entirely")));
    assert_eq!(conv.context().last_assistant_reply, "Delete it, are you sure?");

    // The next turn after the hush starts from the kept context, in the same conversation.
    let number = conv.number();
    let third = conv.begin_turn(3);
    assert_eq!((third.conversation, conv.number()), (number, number));
    assert!(conv.context().dialog.frame.pending_question.is_some() && conv.accepts(3));
    assert!(conv.complete(third, asking("Done.")) && !conv.accepts(3), "a turn is taken once");

    // Stop and tap share one branch; thread_end is the quiet close. Each one empties the context
    // and a late result of the old conversation neither speaks nor writes into the next one.
    for (name, kind) in [("stop or tap", Silence::Stop), ("thread_end", Silence::ThreadEnd)] {
        let mut conv = Conversation::new(false);
        let tag = conv.begin_turn(1);
        assert!(conv.complete(tag, asking("Delete it, are you sure?")), "{name}");
        let live = conv.begin_turn(2);
        let before = conv.number();
        silence(kind, &mut conv, &mut runner, &speech, &warmer);
        assert!(is_empty(conv.context()), "{name}: the context is empty");
        assert_eq!(conv.number(), before + 1, "{name}: the conversation number moved on");
        assert!(!conv.accepts(2) && !conv.complete(live, asking("late")), "{name}: the late result is dropped");
        assert!(is_empty(conv.context()), "{name}: the late result wrote nothing");

        // The same turn number in the new conversation is a different turn.
        let fresh = conv.begin_turn(2);
        assert_ne!(fresh, live, "{name}: the conversation number is part of the tag");
        assert!(!conv.accepts_tag(live) && conv.accepts_tag(fresh));
        assert!(!conv.complete(live, asking("from the ended conversation")) && is_empty(conv.context()), "{name}");
    }

    // A reset with no turn running only bumps the number.
    let mut idle = Conversation::new(false);
    silence(Silence::ThreadEnd, &mut idle, &mut runner, &speech, &warmer);
    assert_eq!(idle.number(), 2);

    // The service itself: both numbers are checked before anything is taken, a hush says nothing,
    // and the cancelled speech sends no trailing idle.
    let main = include_str!("../../src/main.rs");
    let at = |needle: &str, from: usize| from + main[from..].find(needle).unwrap_or_else(|| panic!("{needle} is missing or out of order")).min(main.len());
    let gate = at("conv.accepts(signal.turn_id())", 0);
    let complete = at("conv.complete(", gate);
    at("spawn_speech(&tts", complete);
    let hush = at("\"hush\" | \"thread_end\" =>", 0);
    let after = at("leko_voice::model_choice::is_word(word) =>", hush);
    assert!(!main[hush..after].contains("emit_event(&sink"), "hush and thread_end emit nothing");
    let speak = at("fn spawn_speech", 0);
    let idle_at = at("event_state(\"idle\", None)", at("thread::spawn", speak));
    assert!(main[..idle_at].rfind("if !cancel.load(Ordering::Relaxed)").is_some_and(|p| p > speak), "the trailing idle needs a live speech");
    println!("context is kept after a hush and empty after a stop, a tap or a closed thread: ok");
}
