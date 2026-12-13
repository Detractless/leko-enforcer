//! When the Teacher is asked, what it is sent, and what is done with what it says.

use leko_core::spec_lock::hash_text;
use serde_json::{json, Value};

use crate::harness::{Lab, MUMBLE, UNSUPPORTED};
use crate::scripted_thread::site_rule;
use crate::scripted_thread::Thread;

/// The request object at the end of the recorded stdin.
fn request(lab: &Lab) -> Value {
    let stdin = lab.recorded("stdin");
    let tail = stdin.split("Request:\n").last().unwrap_or_default();
    serde_json::from_str(tail.trim()).unwrap_or_else(|e| panic!("the request is not json ({e}): {tail}"))
}

pub fn teacher_is_asked_only_after_the_local_path_gives_up() {
    let mut lab = Lab::new();
    lab.thread = Thread::with(vec![site_rule("yt", "Block YouTube", &["youtube.com"], true)]);
    for text in ["hello", "what time is it", "is youtube blocked", "turn off youtube", "thank you"] {
        lab.say(text);
        assert_eq!(lab.calls(), 0, "{text:?} is handled locally");
    }
    assert!(!lab.log_rows().is_empty(), "the local turns were logged");
    lab.say(UNSUPPORTED);
    assert_eq!(lab.calls(), 1, "an unsupported request is asked once");
    lab.say(MUMBLE);
    assert_eq!(lab.calls(), 2, "an unclear one is asked too");
    // Off, the same sentences start nothing.
    lab.toml("enabled = false");
    lab.say("what is the capital of Spain");
    assert_eq!(lab.calls(), 2);
}

pub fn payload_has_only_the_allowed_fields_and_never_the_full_app_list() {
    let mut lab = Lab::new();
    lab.thread.install(&[("Notion", "com.example.notion"), ("Slack", "com.example.slack"), ("Spotify", "com.example.spotify")], &["Slack"]);
    lab.say(UNSUPPORTED);
    let body = request(&lab);
    let mut keys: Vec<&str> = body.as_object().unwrap().keys().map(String::as_str).collect();
    keys.sort_unstable();
    assert_eq!(keys, ["active_rules", "local_time", "mentioned_apps", "running_apps", "utterance", "waiting_question_id", "weekday"]);
    assert_eq!(body["utterance"], UNSUPPORTED);
    assert_eq!(body["running_apps"], json!(["Slack"]), "only the running apps");
    assert_eq!(body["mentioned_apps"], json!([]));
    let stdin = lab.recorded("stdin");
    for name in ["Notion", "Spotify"] {
        assert!(!stdin.contains(name), "{name} is installed but neither running nor mentioned");
    }
    lab.say("what is the capital of notion");
    assert_eq!(request(&lab)["mentioned_apps"], json!(["Notion"]), "a named app is sent");
}

pub fn same_spec_gives_same_prompt_bytes_and_the_hash_is_logged() {
    let (mut one, mut two) = (Lab::new(), Lab::new());
    one.say(UNSUPPORTED);
    two.say(UNSUPPORTED);
    let (a, b) = (one.recorded("stdin"), two.recorded("stdin"));
    assert!(!a.is_empty() && a == b, "the same spec and request give the same bytes");
    let hash = one.log_rows().last().unwrap()["prompt_hash"].as_str().unwrap().to_string();
    assert_eq!(hash, hash_text(&a), "the logged hash is the hash of the bytes sent");
    assert_eq!(two.log_rows().last().unwrap()["prompt_hash"], hash.as_str());
    one.say("what is the capital of Spain");
    assert_ne!(one.recorded("stdin"), a, "another request is other bytes");
}

pub fn anything_but_the_agreed_json_is_dropped_and_never_spoken() {
    let mut lab = Lab::new();
    lab.toml("pause_after_failures = 0");
    let good = json!({"kind": "answer", "text": "It's {local_time}.", "confidence": 0.9}).to_string();
    let bad = [
        format!("Sure, here you go: {good}"),
        format!("```json\n{good}\n```"),
        json!({"kind": "answer", "text": "PWNED one", "confidence": 0.9, "extra": 1}).to_string(),
        json!({"kind": "answer", "text": "PWNED two", "confidence": "high"}).to_string(),
        json!({"kind": "answer", "text": 5, "confidence": 0.9}).to_string(),
        json!({"kind": "shout", "text": "PWNED three"}).to_string(),
        json!(["PWNED four"]).to_string(),
        "PWNED five".to_string(),
        String::new(),
        json!({"kind": "answer", "text": "PWNED six", "confidence": 7}).to_string(),
    ];
    for (i, text) in bad.iter().enumerate() {
        lab.raw_out(&json!({"result": text}).to_string());
        let said = lab.say(&format!("what is the capital of place number {i}"));
        assert!(!said.contains("PWNED") && !said.starts_with("It's "), "{text:?} was spoken as {said:?}");
        assert_eq!(lab.queue().len(), i + 1, "{text:?} is queued");
    }
    lab.raw_out("PWNED raw output, not even json");
    assert!(!lab.say("what is the capital of the moon").contains("PWNED"));
    assert!(lab.playbook().is_empty(), "nothing was learned from any of them");
}

pub fn answer_describing_an_outside_app_is_refused_and_queued() {
    let mut lab = Lab::new();
    lab.thread.install(&[("Notion", "com.example.notion"), ("Spotify", "com.example.spotify")], &[]);
    lab.reply(&json!({"kind": "answer", "text": "Notion is a note-taking app.", "confidence": 0.9}));
    let said = lab.say("what is the capital of Notion");
    assert!(!said.contains("note-taking"), "{said:?}");
    lab.reply(&json!({"kind": "answer", "text": "You could open Spotify instead.", "confidence": 0.9}));
    let said = lab.say(UNSUPPORTED);
    assert!(!said.contains("Spotify"), "{said:?}");
    let queue = lab.queue();
    assert_eq!(queue.len(), 2);
    for row in &queue {
        let reason = row["reason"].as_str().unwrap();
        assert!(reason.starts_with("refused"), "the row names the rule broken: {reason}");
        assert_eq!(row["kind"], "failed");
    }
    assert!(queue[0]["reason"].as_str().unwrap().contains("OutsideApp"), "{:?}", queue[0]);
    assert!(lab.playbook().is_empty(), "a refused answer is never learned");
}
