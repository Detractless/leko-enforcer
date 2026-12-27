//! AC-016 and AC-017 of `model-hears-everything`: at the name question, with Instant, an answer
//! that leaves the name to Leko gives the default name, and a question is never the name.

use crate::question_tests::{held, instant, waits_unchanged};
use crate::scripted_thread::serial;
use crate::waiting_cards::snapshot;

/// Answers that leave the name to Leko.
const YOU_CHOOSE: [&str; 15] = [
    "you pick",
    "you choose",
    "You decide.",
    "up to you",
    "I don't care",
    "doesn't matter",
    "no name",
    "skip",
    "surprise me",
    "not sure",
    "whatever",
    "anything",
    "whatever sounds good to you",
    "anything works for me",
    "whatever you think is best",
];

/// AC-016: "you choose answers give the default name"
#[test]
fn you_choose_answers_give_the_default_name() {
    let _lock = serial();
    for answer in YOU_CHOOSE {
        let mut chat = instant("name");
        let said = chat.say(answer);
        assert_eq!(chat.open_node().as_deref(), Some("review_rule"), "{answer:?} answers the name question. It said: {said}");
        let rule = held(&snapshot(&chat));
        assert!(rule.contains("name: Some(Default)"), "{answer:?} gives the default name: {rule}");
        assert!(!rule.contains("Typed("), "{answer:?} is not the name: {rule}");
    }
    // Words beside "whatever" that are not small words make it a name of its own.
    let mut chat = instant("name");
    chat.say("Whatever Works Tuesday");
    assert!(held(&snapshot(&chat)).contains("Typed(\"Whatever Works Tuesday\")"), "a real name is kept");
    println!("you choose answers give the default name: ok");
}

/// AC-017: "a question at the name question is never the name"
#[test]
fn a_question_at_the_name_question_is_never_the_name() {
    let _lock = serial();
    // With a question mark, or with four or more words.
    for question in ["what is this?", "Why a name?", "what is a good name for this", "can I skip the name", "Now what is a pass versus a seal?", "tell me what a seal is"] {
        waits_unchanged("name", question);
    }
    println!("a question at the name question is never the name: ok");
}
