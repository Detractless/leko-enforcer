//! A thumbs down carries the user's note, the turns before it and the question that was open. They
//! reach the queue row and the grader's prompt, also when the note comes in a later row.

use leko_voice::teacher::flywheel::grader;
use leko_voice::teacher::live_state::counter_file::snapshot;
use leko_voice::teacher::turn_guard;
use serde_json::{json, Value};

use crate::harness::Lab;
use crate::rating_tests::{last_turn, rate};
use crate::scripted_thread::{site_rule, Thread};

fn sync(lab: &Lab) {
    drop(turn_guard(&lab.log));
}

fn skip(lab: &Lab) {
    lab.reply(&json!({"kind": "skip", "reason": "a note, not a phrase"}));
}

/// The request json line of a prompt: the first line after the last "Request:".
fn request_of(prompt: &str) -> Value {
    serde_json::from_str(prompt.rsplit("Request:\n").next().unwrap().lines().next().unwrap()).unwrap()
}

fn notes(lab: &Lab) -> Vec<(String, String)> {
    lab.queue().iter().map(|r| (r["kind"].as_str().unwrap().to_string(), r["note"].as_str().unwrap_or("-").to_string())).collect()
}

/// AC-004: "a note row for a seen turn reaches the queue"
pub fn note_row_for_a_seen_turn_reaches_the_queue() {
    let mut lab = Lab::new();
    lab.thread = Thread::with(vec![site_rule("yt", "YouTube", &["youtube.com"], true)]);
    let heard = lab.say("is youtube blocked");
    let turn = last_turn(&lab);

    // Not graded yet: the note fills the queue row that is already there.
    rate(&lab, &json!({"rating": "down", "turn_id": turn, "reply": heard}));
    sync(&lab);
    assert_eq!(notes(&lab), [("rated_down".to_string(), String::new())]);
    rate(&lab, &json!({"rating": "down", "turn_id": turn, "reply": heard, "note": "it should name the rule"}));
    sync(&lab);
    assert_eq!(notes(&lab), [("rated_down".to_string(), "it should name the rule".to_string())], "{:?}", lab.queue());

    // A repeat row with no note, and the same note again, do nothing.
    rate(&lab, &json!({"rating": "down", "turn_id": turn, "reply": heard}));
    rate(&lab, &json!({"rating": "down", "turn_id": turn, "reply": heard, "note": "it should name the rule"}));
    sync(&lab);
    assert_eq!(lab.queue().len(), 1);

    // Graded already: a new note is one new rated_note row.
    skip(&lab);
    grader::drain(lab.dir());
    assert_eq!(snapshot(lab.dir()).queue_done, 1);
    rate(&lab, &json!({"rating": "down", "turn_id": turn, "reply": heard, "note": "second thought"}));
    sync(&lab);
    let queue = lab.queue();
    assert_eq!(queue.len(), 2, "{queue:?}");
    assert_eq!((queue[1]["kind"].as_str(), queue[1]["note"].as_str()), (Some("rated_note"), Some("second thought")));
    assert_eq!((queue[1]["utterance"].as_str(), queue[1]["reply"].as_str()), (Some("is youtube blocked"), Some(heard.as_str())));
    assert_eq!(queue[1]["turn_id"], turn);

    // A note row that comes before the plain row is taken once.
    let heard = lab.say("what rules do I have");
    let turn = last_turn(&lab);
    rate(&lab, &json!({"rating": "down", "turn_id": turn, "reply": heard, "note": "too long"}));
    rate(&lab, &json!({"rating": "down", "turn_id": turn, "reply": heard}));
    sync(&lab);
    let queue = lab.queue();
    assert_eq!(queue.len(), 3, "{queue:?}");
    assert_eq!((queue[2]["kind"].as_str(), queue[2]["note"].as_str()), (Some("rated_down"), Some("too long")));
}

/// AC-005: "the grader prompt holds the note the earlier turns and the open question"
pub fn grader_prompt_holds_the_note_the_earlier_turns_and_the_open_question() {
    let mut lab = Lab::new();
    lab.say("Make a new rule");
    let heard = lab.say("An app.");
    let rows = lab.log_rows();
    assert_eq!(rows.last().unwrap()["waiting_question"], "ask_target_kind", "{rows:?}");
    let earlier = json!([{"query": "Make a new rule", "reply": "What do you want to block?"}]);
    rate(&lab, &json!({"rating": "down", "turn_id": last_turn(&lab), "reply": heard, "note": "it never asked which target", "earlier": earlier}));
    sync(&lab);
    let row = lab.queue().remove(0);
    assert_eq!(row["note"], "it never asked which target");
    assert_eq!(row["earlier"], earlier);
    assert_eq!(row["waiting_question"], "ask_target_kind");

    skip(&lab);
    grader::drain(lab.dir());
    let prompt = lab.recorded("stdin");
    let request = request_of(&prompt);
    assert_eq!(request["note"], "it never asked which target", "{prompt}");
    assert_eq!(request["earlier"], earlier);
    assert_eq!(request["waiting_question_id"], "ask_target_kind");
    assert_eq!(request["utterance"], "An app.");
    assert!(prompt.contains(&heard), "the reply that got the thumbs down is in the prompt");

    // An older pill row with no `earlier` still queues, with empty context.
    let mut lab = Lab::new();
    let heard = lab.say("what time is it");
    rate(&lab, &json!({"rating": "down", "turn_id": last_turn(&lab), "reply": heard}));
    sync(&lab);
    let queue = lab.queue();
    assert_eq!((queue[0]["note"].as_str(), queue[0]["earlier"].clone(), queue[0]["waiting_question"].clone()), (Some(""), json!([]), Value::Null));
    skip(&lab);
    grader::drain(lab.dir());
    let request = request_of(&lab.recorded("stdin"));
    assert!(request.get("note").is_none() && request.get("earlier").is_none(), "{request}");
    assert_eq!(request["waiting_question_id"], Value::Null);
}
