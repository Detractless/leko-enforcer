//! AC-013 and AC-015 of `model-hears-everything`: with Instant, a question at a form question or a
//! card changes nothing and the same question or card waits, and a real answer is never taken for
//! a question. The names are made up.

use leko_voice::dialog::block_step::asks;

use crate::lab::ChatLab;
use crate::scripted_thread::serial;
use crate::waiting_cards::{at_with, shown, snapshot, tap};

/// Twelve ways to ask: lead-in words, "whats", "tell me", "explain", "difference between",
/// "versus", "I don't understand", a question mark only.
pub const QUESTIONS: [&str; 12] = [
    "Now what is a pass versus a seal?",
    "So what does a seal do",
    "Okay and what is a pass",
    "whats a seal",
    "tell me what a pass is",
    "explain the seal to me",
    "what is the difference between a seal and a pass",
    "a seal versus a pass",
    "I don't understand the seal",
    "wait, when would I add a pass",
    "the seal lasts ten minutes then?",
    "should I add a seal",
];

/// The rule questions, the review card and the saved-rule card.
pub const PLACES: [&str; 7] = ["kind", "pick", "schedule", "when_opened", "name", "review", "saved"];

/// A lab where `state` waits, with Instant picked.
pub fn instant(state: &str) -> ChatLab {
    at_with(state, "instant")
}

/// The rule so far and the saved rules of a snapshot, without what waits and its buttons.
pub fn held(snapshot: &str) -> String {
    let keeps = |line: &&str| !["open ", "waits ", "buttons "].iter().any(|start| line.starts_with(start));
    snapshot.lines().filter(keeps).collect::<Vec<_>>().join("\n")
}

/// Says `text` and checks that nothing was saved, the rule so far is as it was and the same
/// question or card waits: at once, or behind the one "Continue rule setup" button.
pub fn waits_unchanged(state: &str, text: &str) {
    let mut chat = instant(state);
    let before = snapshot(&chat);
    let said = chat.say(text);
    let after = snapshot(&chat);
    assert_eq!(held(&after), held(&before), "{state}: {text:?} saved or changed something. It said: {said}");
    if after == before {
        return;
    }
    assert_eq!(chat.open_node().as_deref(), Some("resume_setup"), "{state}: {text:?} left something else waiting. It said: {said}");
    let buttons = shown(&chat);
    assert_eq!(buttons.len(), 1, "{state}: {text:?} shows {buttons:?}");
    tap(&mut chat, &buttons[0].1).expect("the continue button is offered");
    assert_eq!(snapshot(&chat), before, "{state}: {text:?}, then continue, brings the same question back");
}

/// AC-013: "a question on any form question changes nothing and the question waits"
#[test]
fn a_question_on_any_form_question_changes_nothing_and_the_question_waits() {
    let _lock = serial();
    for state in PLACES {
        for question in QUESTIONS {
            assert!(asks(question), "{question:?} is a question");
            waits_unchanged(state, question);
        }
    }
    println!("a question on any form question changes nothing and the question waits: ok");
}

/// AC-015: "a real answer is never taken for a question"
#[test]
fn a_real_answer_is_never_taken_for_a_question() {
    let _lock = serial();
    // A length that starts like a question is still the length.
    let mut chat = instant("schedule");
    let before = snapshot(&chat);
    chat.say("how about an hour");
    assert_ne!(held(&snapshot(&chat)), held(&before), "the hour is taken as the length");
    assert_ne!(chat.open_node().as_deref(), Some("ask_schedule"), "the schedule question is answered");

    // Every button's own words do what a tap on that button does.
    let mut checked = 0;
    for state in PLACES {
        // A button that ends in "…" opens a typing field in the pill and sends nothing.
        for (_, label) in shown(&instant(state)).into_iter().filter(|(_, label)| !label.ends_with('…')) {
            let (mut spoken, mut tapped) = (instant(state), instant(state));
            spoken.say(&label);
            tap(&mut tapped, &label).unwrap_or_else(|| panic!("{state}: the button {label:?} is offered"));
            assert_eq!(snapshot(&spoken), snapshot(&tapped), "{state}: {label:?} said is {label:?} tapped");
            checked += 1;
        }
    }
    assert!(checked >= 14, "{checked} buttons were checked");

    // A two-word name that starts with a question word and has no question mark is the name.
    for name in ["What Now", "Why Not"] {
        let mut chat = instant("name");
        chat.say(name);
        assert_eq!(chat.open_node().as_deref(), Some("review_rule"), "{name:?} is taken as the name");
        let rule = held(&snapshot(&chat));
        assert!(rule.contains(&format!("Typed({name:?})")), "{name:?} is the name: {rule}");
    }
    println!("a real answer is never taken for a question: ok");
}
