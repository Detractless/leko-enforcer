//! A hello, a thanks, an ok and a presence check reach the picked model; Instant and the
//! fallback keep the pre-written lines.

use serde_json::json;

use crate::scripted_thread::{serial, Thread};
use crate::turn_rig::{config_with, lab, say};

const MODEL_WORDS: &str = "Hello from the model.";
const CLAUDE_FAILED: &str = "Claude did not answer, so Instant answered.";

#[test]
fn a_greeting_goes_to_the_picked_model_and_the_row_names_it() {
    let _lock = serial();
    for hello in ["hi", "Hi Maeve!", "Hello!"] {
        let mut lab = lab("claude");
        lab.reply(&json!({"say": MODEL_WORDS, "tools": []}));
        assert_eq!(say(&mut lab, hello), MODEL_WORDS, "{hello}");
        assert_eq!(lab.calls(), 1, "{hello}");
        let row = lab.log_rows().last().cloned().expect("a decision log row");
        assert_eq!((row["engine"].as_str(), row["path"].as_str()), (Some("claude"), Some("harness")), "{row}");
    }
}

#[test]
fn a_thanks_an_ok_and_a_presence_check_go_to_the_picked_model() {
    let _lock = serial();
    let mut lab = lab("claude");
    lab.reply(&json!({"say": MODEL_WORDS, "tools": []}));
    for (i, words) in ["thanks", "ok", "are you there"].into_iter().enumerate() {
        assert_eq!(say(&mut lab, words), MODEL_WORDS, "{words}");
        assert_eq!(lab.calls(), i + 1, "{words}");
    }
}

#[test]
fn instant_keeps_its_pre_written_greeting() {
    let _lock = serial();
    let mut lab = lab("instant");
    lab.reply(&json!({"say": MODEL_WORDS, "tools": []}));
    for words in ["hi", "thanks", "are you there"] {
        let said = say(&mut lab, words);
        assert!(!said.is_empty() && said != MODEL_WORDS && !said.contains("did not get"), "{words}: {said:?}");
    }
    assert_eq!(lab.calls(), 0, "no model was asked");
}

#[test]
fn a_failed_model_falls_back_to_the_pre_written_line_with_its_lead() {
    let _lock = serial();
    let mut failed = lab("claude");
    failed.raw_out("");
    failed.exit_code(1);
    let said = say(&mut failed, "hi");
    let rest = said.strip_prefix(CLAUDE_FAILED).unwrap_or_else(|| panic!("the lead comes first: {said:?}"));
    assert!(!rest.trim().is_empty() && !rest.contains("did not get"), "a pre-written line follows: {said:?}");
    let row = failed.log_rows().last().cloned().expect("a decision log row");
    assert_eq!(row["model_fallback"], "failed");
    // A model that is gone between the pick and the message ends the same way.
    let mut gone = lab("claude");
    std::env::remove_var("LEKO_TEACHER_FAKE_CLI");
    let said = say(&mut gone, "thanks");
    assert!(said.starts_with(CLAUDE_FAILED) && said.len() > CLAUDE_FAILED.len() + 1, "{said:?}");
    assert_eq!(gone.calls(), 0);
}

#[test]
fn an_answer_to_a_waiting_question_is_not_sent_to_the_model() {
    let _lock = serial();
    let mut lab = lab("instant");
    lab.thread = Thread::open();
    say(&mut lab, "Do I have any rules?");
    say(&mut lab, "Yes");
    assert_eq!(lab.thread.open_node().as_deref(), Some("ask_target_kind"), "a question is waiting");
    config_with(&lab, "claude");
    lab.reply(&json!({"say": MODEL_WORDS, "tools": []}));
    let said = say(&mut lab, "ok");
    assert_eq!(lab.calls(), 0, "the model got no request");
    assert!(!said.is_empty() && said != MODEL_WORDS, "{said:?}");
}
