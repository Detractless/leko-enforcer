//! The picked tool decides a turn, or hands it to Instant, through real turns with a fake tool.

use std::collections::BTreeMap;
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use leko_core::models::Seal;
use leko_glide::DecisionError;
use leko_voice::replies::{handle_voice_turn_cancellable, VoiceTurnResult};
use leko_voice::workers::{SttBackend, TtsBackend};
use serde_json::{json, Value};

use crate::harness::{Lab, UNSUPPORTED};
use crate::scripted_thread::{serial, site_rule, Thread};

const OFF: &str = "Turn off YouTube.";
const CLAUDE_LATE: &str = "Claude took too long, so Instant answered.";
const CLAUDE_FAILED: &str = "Claude did not answer, so Instant answered.";

struct NoStt;
impl SttBackend for NoStt {
    fn transcribe_primary(&self, _: &[f32]) -> Result<String, String> {
        Ok(String::new())
    }
    fn is_loaded(&self) -> bool {
        false
    }
    fn unload(&self) {}
}

struct Said(Arc<std::sync::Mutex<Vec<String>>>);
impl TtsBackend for Said {
    fn speak(&self, text: &str) -> Result<(), String> {
        self.0.lock().unwrap().push(text.to_string());
        Ok(())
    }
    fn is_loaded(&self) -> bool {
        false
    }
    fn unload(&self) {}
}

fn config_with(lab: &Lab, chosen: &str) {
    lab.put("pill-config.json", &format!(r#"{{"theme":"dark","chosenModel":"{chosen}"}}"#));
}

/// A lab whose bar has `chosen` picked, the rule "Block YouTube" on, and the fake tool findable.
fn lab_with(chosen: &str, seal: Seal) -> Lab {
    let mut lab = Lab::new();
    std::env::set_var("LEKO_TEACHER_FAKE_CLI", &lab.fake);
    config_with(&lab, chosen);
    let mut rule = site_rule("yt", "Block YouTube", &["youtube.com"], true);
    rule.seal = seal;
    lab.thread = Thread::with(vec![rule]);
    lab
}

fn lab(chosen: &str) -> Lab {
    lab_with(chosen, Seal::NoSeal)
}

fn go(lab: &mut Lab, text: &str, cancel: Option<&AtomicBool>) -> Result<VoiceTurnResult, DecisionError> {
    let tts = Said(Arc::clone(&lab.thread.said));
    let config = lab.support.join("pill-config.json");
    handle_voice_turn_cancellable(&lab.router, &NoStt, &tts, &mut lab.thread.ctx, &[], text, &lab.thread.rules, &config, &lab.log, cancel)
}

fn say(lab: &mut Lab, text: &str) -> String {
    go(lab, text, None).unwrap().speech.unwrap_or_default()
}

fn pick(label: &str, sentence: &str, confidence: f64) -> Value {
    json!({"kind": "route", "label": label, "sub_label": "", "sentence": sentence, "confidence": confidence})
}

fn rule_on(lab: &Lab) -> bool {
    lab.thread.saved()[0].enabled
}

fn last_row(lab: &Lab) -> Value {
    lab.log_rows().last().cloned().expect("a decision log row")
}

// Instant's engine names today: the router (`glide`) or a front reader (`maeve`).
fn by_instant(row: &Value) -> bool { matches!(row["engine"].as_str(), Some("glide" | "maeve")) }

fn helper_gone(lab: &Lab) -> bool {
    let pid = lab.recorded("helper.pid").trim().to_string();
    assert!(!pid.is_empty(), "the fake tool started a helper");
    let end = Instant::now() + Duration::from_secs(2);
    while Instant::now() < end {
        if !Command::new("kill").args(["-0", &pid]).stderr(std::process::Stdio::null()).status().is_ok_and(|s| s.success()) {
            return true;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    false
}

/// Every file of the support folder the Teacher owns, by name.
fn teacher_files(lab: &Lab) -> BTreeMap<String, Vec<u8>> {
    let skip = ["decision_log.jsonl", "pill-config.json", "teacher.toml"];
    let mut files = BTreeMap::new();
    for entry in std::fs::read_dir(lab.dir()).unwrap().flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        if entry.path().is_file() && !skip.contains(&name.as_str()) {
            files.insert(name, std::fs::read(entry.path()).unwrap());
        }
    }
    files
}

#[test]
fn a_picked_tool_is_asked_first_even_when_instant_is_sure() {
    let _lock = serial();
    let mut lab = lab("claude");
    lab.toml("enabled = false");
    // Instant would turn the rule off; the tool picks a look instead, and the tool decides.
    lab.reply(&pick("inspect_state", "What rules are on?", 0.9));
    let said = say(&mut lab, OFF);
    assert_eq!(lab.calls(), 1, "the tool was asked once");
    assert!(lab.recorded("stdin").contains(OFF), "the message is in the request");
    assert!(rule_on(&lab), "the tool's pick was carried out, not Instant's");
    assert!(!said.is_empty() && !said.starts_with("Claude"), "{said:?}");
    assert_eq!(last_row(&lab)["engine"], "claude");
    // A confident change goes through the app's own handler, for words Instant would not know.
    lab.reply(&pick("change_state", OFF, 0.9));
    say(&mut lab, "zorp the video site for me");
    assert_eq!(lab.calls(), 2);
    assert!(!rule_on(&lab), "the real handler turned the rule off");
}

#[test]
fn a_picked_tool_cannot_change_a_sealed_rule() {
    let _lock = serial();
    let seal = || Seal::CountdownSeal { wait_seconds: 600, unseal_requested_at: None };
    let mut instant = lab_with("instant", seal());
    let by_instant = say(&mut instant, OFF);
    let mut tool = lab_with("claude", seal());
    tool.reply(&pick("change_state", OFF, 0.95));
    let before = std::fs::read(&tool.thread.rules).unwrap();
    let said = say(&mut tool, "zorp the video site for me");
    assert_eq!(tool.calls(), 1);
    assert_eq!(std::fs::read(&tool.thread.rules).unwrap(), before, "the rule file is the same byte for byte");
    assert!(rule_on(&tool));
    assert!(said.to_lowercase().contains("seal"), "{said:?}");
    assert_eq!(said, by_instant, "the same words as with Instant");
}

#[test]
fn a_reply_that_is_not_a_confident_pick_goes_to_instant_and_its_words_are_never_shown() {
    let _lock = serial();
    let cases = [
        json!({"kind": "answer", "text": "Banana plan is great.", "confidence": 0.99}),
        json!({"kind": "abstain"}),
        pick("change_state", "Banana plan.", 0.4),
        pick("delete_everything", "Banana plan.", 0.99),
        pick("unsupported_feature_request", "Banana plan.", 0.99),
    ];
    for reply in cases {
        let mut lab = lab("claude");
        lab.reply(&reply);
        let said = say(&mut lab, OFF);
        assert_eq!(lab.calls(), 1, "{reply}");
        assert!(!rule_on(&lab), "Instant decided the turn: {reply}");
        assert!(!said.contains("Banana") && !said.contains("delete_everything"), "{said:?}");
        assert!(!said.contains("Instant answered"), "no line for a reply with no usable pick: {said:?}");
        let row = last_row(&lab);
        assert!(by_instant(&row), "{row}");
        assert_eq!(row["model_fallback"], "no_pick", "{reply}");
        assert!(!row.to_string().contains("Banana"), "the tool's words are not in the log");
    }
}

#[test]
fn instant_starts_no_tool_for_a_turn_it_can_decide() {
    let _lock = serial();
    // A value that is not one of the four means Instant too.
    for chosen in ["instant", "gemini ", "cluade"] {
        let mut lab = lab(chosen);
        say(&mut lab, OFF);
        assert_eq!(lab.calls(), 0, "{chosen}: no tool started");
        assert!(!rule_on(&lab), "{chosen}");
        assert!(last_row(&lab).get("model_fallback").is_none());
    }
    // No config file at all is Instant as well, and the Teacher is asked as before.
    let mut lab = lab("instant");
    std::fs::remove_file(lab.dir().join("pill-config.json")).unwrap();
    say(&mut lab, OFF);
    assert_eq!(lab.calls(), 0);
    assert!(say(&mut lab, UNSUPPORTED).starts_with("It's "), "the Teacher answers a sentence Instant gave up on");
    assert_eq!(lab.calls(), 1);
}

#[test]
fn an_answer_to_an_open_question_never_starts_the_tool() {
    let _lock = serial();
    let mut lab = lab("instant");
    lab.thread = Thread::open();
    say(&mut lab, "Do I have any rules?");
    say(&mut lab, "Yes");
    assert_eq!(lab.thread.open_node().as_deref(), Some("ask_target_kind"), "a question is waiting");
    config_with(&lab, "claude");
    lab.reply(&pick("change_state", OFF, 0.99));
    let said = say(&mut lab, "Websites");
    assert_eq!(lab.calls(), 0, "the answer stayed with Instant");
    assert!(!said.is_empty());
    assert_ne!(lab.thread.open_node().as_deref(), Some("ask_target_kind"), "the question moved on");
    // A tapped chip is a typed answer and stays with Instant too.
    let mut chip = lab_with("instant", Seal::NoSeal);
    chip.thread = Thread::open();
    say(&mut chip, "Do I have any rules?");
    say(&mut chip, "Yes");
    config_with(&chip, "claude");
    chip.thread.pick(Some("ask_target_kind"), "Apps");
    assert_eq!(chip.calls(), 0);
    // An empty message starts nothing either.
    let _ = go(&mut chip, "  ", None);
    assert_eq!(chip.calls(), 0);
}

#[test]
fn a_slow_tool_is_cut_off_at_the_time_limit_and_instant_answers_and_says_so() {
    let _lock = serial();
    let mut lab = lab("claude");
    lab.slow();
    let started = Instant::now();
    let said = say(&mut lab, OFF);
    let took = started.elapsed();
    assert!(took >= Duration::from_millis(7900) && took < Duration::from_secs(12), "cut at the 8 second limit: {took:?}");
    assert!(said.starts_with(CLAUDE_LATE), "{said:?}");
    assert!(said.len() > CLAUDE_LATE.len(), "Instant's own reply follows the line: {said:?}");
    assert!(!rule_on(&lab), "Instant decided the turn");
    assert!(helper_gone(&lab), "the tool and its helper were stopped");
    assert_eq!(last_row(&lab)["model_fallback"], "timeout");
    assert_eq!(lab.thread.said.lock().unwrap().last().map(String::as_str), Some(said.as_str()), "the line is spoken with the reply");
}

#[test]
fn a_tool_that_fails_hands_the_turn_to_instant_and_the_reply_says_so() {
    let _lock = serial();
    let outs: [(&str, Option<i32>); 4] = [("", Some(1)), ("not json at all", None), ("{\"result\":\"\"}", None), ("{\"result\":\"Not logged in. Please run /login\"}", Some(1))];
    for (raw, code) in outs {
        let mut lab = lab("claude");
        lab.raw_out(raw);
        code.iter().for_each(|c| lab.exit_code(*c));
        let said = say(&mut lab, OFF);
        assert!(said.starts_with(CLAUDE_FAILED), "{raw:?}: {said:?}");
        assert!(!rule_on(&lab), "Instant decided the turn");
        assert_eq!(last_row(&lab)["model_fallback"], "failed");
    }
    // A tool that is gone between the pick and the message cannot be started.
    let mut gone = lab("claude");
    std::env::remove_var("LEKO_TEACHER_FAKE_CLI");
    assert!(say(&mut gone, OFF).starts_with(CLAUDE_FAILED));
    assert_eq!(gone.calls(), 0);
    // Gemini and Codex are named in their own line.
    for (name, tool) in [("Gemini", "gemini"), ("Codex", "codex")] {
        let mut other = lab(tool);
        other.reply(&pick("inspect_state", "x", 0.9));
        assert!(say(&mut other, OFF).starts_with(&format!("{name} did not answer, so Instant answered.")));
    }
}

#[test]
fn a_cancelled_turn_stops_the_tool_and_says_nothing() {
    let _lock = serial();
    let mut lab = lab("claude");
    lab.slow();
    let cancel = AtomicBool::new(false);
    let pid_file = lab.rec.join("helper.pid");
    let started = Instant::now();
    let result = std::thread::scope(|scope| {
        scope.spawn(|| {
            let end = Instant::now() + Duration::from_secs(3);
            while Instant::now() < end && std::fs::read_to_string(&pid_file).unwrap_or_default().trim().is_empty() {
                std::thread::sleep(Duration::from_millis(10));
            }
            cancel.store(true, Ordering::SeqCst);
        });
        go(&mut lab, OFF, Some(&cancel))
    });
    assert!(result.is_err(), "a cancelled turn gives no reply");
    assert!(started.elapsed() < Duration::from_secs(5), "{:?}", started.elapsed());
    assert!(helper_gone(&lab), "the tool and its helper were stopped");
    assert!(lab.thread.said.lock().unwrap().is_empty(), "nothing was spoken");
    assert!(rule_on(&lab), "nothing was done");
    assert!(lab.log_rows().iter().all(|r| r.get("model_fallback").is_none()), "no Instant answered line was logged");
}

#[test]
fn a_picked_turn_leaves_every_teacher_file_as_it_was() {
    let _lock = serial();
    let mut lab = lab("instant");
    assert!(say(&mut lab, UNSUPPORTED).starts_with("It's "));
    let before = teacher_files(&lab);
    assert!(before.contains_key("teacher_counter.json") && before.contains_key("learned_playbook.toml"), "{:?}", before.keys());
    config_with(&lab, "claude");
    let steps: [(Value, Option<i32>, &str); 4] = [
        (pick("change_state", OFF, 0.9), None, "zorp the video site for me"),
        (json!({"kind": "answer", "text": "It's {local_time}.", "confidence": 0.9}), None, UNSUPPORTED),
        (pick("change_state", OFF, 0.3), None, "what is the capital of Spain"),
        (json!({"kind": "abstain"}), Some(1), "what is the capital of Italy"),
    ];
    for (reply, code, text) in steps {
        lab.reply(&reply);
        match code {
            Some(c) => lab.exit_code(c),
            None => drop(std::fs::remove_file(lab.rec.join("code"))),
        }
        say(&mut lab, text);
        assert_eq!(teacher_files(&lab), before, "after {text:?}");
    }
    assert_eq!(lab.calls(), 5, "the tool ran for every picked turn");
    std::fs::remove_file(lab.rec.join("code")).unwrap();
    lab.reply(&json!({"kind": "answer", "text": "It's {local_time}.", "confidence": 0.9}));
    config_with(&lab, "instant");
    assert!(say(&mut lab, "what is the capital of Peru").starts_with("It's "));
    let counter: Value = serde_json::from_str(&lab.file("teacher_counter.json")).unwrap();
    assert_eq!(counter["live"], 2, "only the two Teacher calls were counted");
}

#[test]
fn the_decision_log_names_who_decided_and_why_a_turn_was_handed_back() {
    let _lock = serial();
    let mut lab = lab("claude");
    lab.reply(&pick("change_state", OFF, 0.9));
    say(&mut lab, "zorp the video site for me");
    assert_eq!(last_row(&lab)["engine"], "claude");
    assert!(last_row(&lab).get("model_fallback").is_none());
    lab.reply(&json!({"kind": "abstain"}));
    say(&mut lab, "what time is it");
    let row = last_row(&lab);
    assert!(by_instant(&row), "{row}");
    assert_eq!(row["model_fallback"], "no_pick");
    lab.exit_code(1);
    say(&mut lab, "what time is it now");
    let row = last_row(&lab);
    assert!(by_instant(&row), "{row}");
    assert_eq!(row["model_fallback"], "failed");
    config_with(&lab, "instant");
    say(&mut lab, "what time is it today");
    let row = last_row(&lab);
    assert!(by_instant(&row), "{row}");
    assert!(row.get("model_fallback").is_none(), "{row}");
    assert_eq!(lab.log_rows().len(), 4, "one row for every turn");
}
