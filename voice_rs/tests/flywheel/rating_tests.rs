//! A thumbs down is taken at the start of the next turn: a learned entry is rejected at once and
//! queued to be graded again, a local reply is queued as rated down.

use std::io::Write;

use leko_voice::playbook::entry::Status;
use leko_voice::teacher::flywheel::{enqueue, grader, learn};
use leko_voice::teacher::turn_guard;
use serde_json::{json, Value};

use crate::harness::{Lab, UNSUPPORTED};
use crate::scripted_thread::{site_rule, Thread};

/// Adds one line to the pill's ratings file, as the pill does.
pub fn rate(lab: &Lab, row: &Value) {
    let mut file = std::fs::OpenOptions::new().create(true).append(true).open(lab.dir().join("reply_ratings.jsonl")).unwrap();
    writeln!(file, "{row}").unwrap();
}

pub fn last_turn(lab: &Lab) -> u64 {
    lab.log_rows().last().unwrap()["turn_id"].as_u64().unwrap()
}

fn kinds(lab: &Lab) -> Vec<String> {
    lab.queue().iter().map(|r| r["kind"].as_str().unwrap().to_string()).collect()
}

pub fn thumbs_down_rejects_the_entry_before_the_next_turn() {
    let mut lab = Lab::new();
    let id = learn::id_for(UNSUPPORTED);
    lab.say(UNSUPPORTED);
    let served = lab.say(UNSUPPORTED);
    assert_eq!(lab.calls(), 1);
    assert_eq!(learn::entry(lab.dir(), &id).map(|e| e.status), Some(Status::Live));
    rate(&lab, &json!({"rating": "down", "turn_id": last_turn(&lab), "reply": served}));

    // Taken when the next turn starts, before it is routed.
    drop(turn_guard(&lab.log).expect("a guard for the support folder"));
    assert_eq!(learn::entry(lab.dir(), &id).map(|e| e.status), Some(Status::Rejected), "rejected before the next turn");
    let queue = lab.queue();
    assert_eq!(queue.len(), 1, "{queue:?}");
    assert_eq!((queue[0]["kind"].as_str(), queue[0]["entry_id"].as_str()), (Some("regrade"), Some(id.as_str())));
    assert_eq!(queue[0]["utterance"], UNSUPPORTED);

    // A rejected entry is not served: the Teacher is asked again.
    lab.say(UNSUPPORTED);
    assert_eq!(lab.calls(), 2, "the CLI is asked again");
    assert_eq!(kinds(&lab), ["regrade"], "the same thumb is not taken twice");

    // A row without a turn id, a thumbs up and a cleared rating do nothing.
    rate(&lab, &json!({"rating": "down", "reply": "old row"}));
    rate(&lab, &json!({"rating": "up", "turn_id": last_turn(&lab), "reply": "fine"}));
    rate(&lab, &json!({"rating": "none", "turn_id": last_turn(&lab)}));
    drop(turn_guard(&lab.log));
    assert_eq!(kinds(&lab), ["regrade"]);
}

/// AC-008: "a thumbs down on a learned reply still rejects it at once"
pub fn thumbs_down_on_a_learned_reply_still_rejects_it_at_once() {
    let mut lab = Lab::new();
    let id = learn::id_for(UNSUPPORTED);
    lab.say(UNSUPPORTED);
    let served = lab.say(UNSUPPORTED);
    assert_eq!(lab.log_rows().last().unwrap()["playbook_id"], id.as_str(), "the learned entry answered");
    rate(&lab, &json!({"rating": "down", "turn_id": last_turn(&lab), "reply": served, "note": "wrong answer"}));
    drop(turn_guard(&lab.log));
    assert_eq!(learn::entry(lab.dir(), &id).map(|e| e.status), Some(Status::Rejected), "rejected with no grader run");
    assert_eq!(lab.calls(), 1, "the grader was not needed");
    let queue = lab.queue();
    assert_eq!((queue[0]["kind"].as_str(), queue[0]["entry_id"].as_str(), queue[0]["note"].as_str()), (Some("regrade"), Some(id.as_str()), Some("wrong answer")));
}

/// A thumbs down cannot loop: the same lesson is never saved again, live or by the grader.
pub fn rated_down_lesson_is_never_saved_again_as_it_was() {
    let mut lab = Lab::new();
    let id = learn::id_for(UNSUPPORTED);
    let state = |lab: &Lab| learn::entry(lab.dir(), &id).map(|e| (e.status, e.templates)).unwrap();
    lab.say(UNSUPPORTED);
    let served = lab.say(UNSUPPORTED);
    rate(&lab, &json!({"rating": "down", "turn_id": last_turn(&lab), "reply": served}));
    drop(turn_guard(&lab.log).expect("a guard for the support folder"));
    let rejected = (Status::Rejected, vec!["It's {local_time}.".to_string()]);
    assert_eq!(state(&lab), rejected);

    // The live Teacher gives the same answer again: it is spoken once more, but not saved.
    assert!(!lab.say(UNSUPPORTED).is_empty());
    assert_eq!(lab.calls(), 2, "the Teacher was asked");
    assert_eq!(state(&lab), rejected, "the same answer does not go live again");
    assert_eq!(lab.log_rows().last().unwrap()["playbook_id"], "", "no learned entry answered");

    // The grader gives the same answer for the queued thumbs down: still rejected.
    grader::drain(lab.dir());
    assert_eq!(lab.calls(), 3, "the grader asked once");
    assert_eq!(state(&lab), rejected, "the grader cannot bring the same answer back");

    // A different answer takes its place and goes live.
    enqueue(lab.dir(), "regrade", "thumbs_down", UNSUPPORTED, 9, &[("entry_id", json!(id))]);
    lab.reply(&json!({"kind": "answer", "text": "It's {local_day}.", "confidence": 0.9}));
    grader::drain(lab.dir());
    assert_eq!(state(&lab), (Status::Live, vec!["It's {local_day}.".to_string()]));
}

pub fn thumbs_down_on_a_local_reply_is_queued_for_the_grader() {
    let mut lab = Lab::new();
    lab.thread = Thread::with(vec![site_rule("yt", "Block YouTube", &["youtube.com"], true)]);
    let said = lab.say("is youtube blocked");
    assert!(!said.is_empty());
    assert_eq!(lab.calls(), 0, "a local reply");
    assert_eq!(lab.log_rows().last().unwrap()["playbook_id"], "", "no learned entry answered");
    rate(&lab, &json!({"rating": "down", "turn_id": last_turn(&lab), "reply": said}));
    drop(turn_guard(&lab.log));
    let queue = lab.queue();
    assert_eq!(queue.len(), 1, "{queue:?}");
    assert_eq!(queue[0]["kind"], "rated_down");
    assert_eq!(queue[0]["reply"], said.as_str(), "the reply that was heard is kept");
    assert_eq!(queue[0]["utterance"], "is youtube blocked");
    assert_eq!(lab.calls(), 0, "nothing asks the CLI at that moment");
    assert!(!lab.dir().join("learned_playbook.toml").exists(), "nothing was changed");
}
