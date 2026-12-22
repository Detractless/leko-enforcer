//! Pointing words ("them", "both", "it", "the first one", "the others") mean only what this chat
//! has put in view, and only until the context timer runs out. With nothing in view the rules
//! are shown and asked about, and nothing changes. A sentence that says it all (a name, "all",
//! "both my rules", a state) works any time.

use std::path::Path;

use leko_core::models::Seal;
use leko_voice::replies::handle_voice_turn_with_paths;

use super::{four, on, two};
use crate::Thread;

const ASK: &str = "You have 2 rules. Which ones do you mean?";
const LIST: &str = "What rules do I have?";
/// Puts one rule in view without changing it: Reddit is on already.
const ONE: &str = "Turn on the Reddit rule.";

/// Every pointing word: what puts rules in view, the sentence, and which of the two rules
/// (YouTube, Reddit) are on afterwards. A new pointing word gets a row here, so it is checked
/// against all three states below.
const POINTING: &[(&str, &str, [bool; 2])] = &[
    (LIST, "Turn them off", [false, false]),
    (LIST, "Turn those off", [false, false]),
    (LIST, "Turn these off", [false, false]),
    (LIST, "Turn them both off", [false, false]),
    (LIST, "Turn both of them off", [false, false]),
    (LIST, "Turn both off", [false, false]),
    (LIST, "Can you turn them both off?", [false, false]),
    (LIST, "Turn off the first one", [false, true]),
    (LIST, "Turn off the second one", [true, false]),
    (LIST, "Turn off the last one", [true, false]),
    (LIST, "Turn off the first two", [false, false]),
    (LIST, "Turn off the last two", [false, false]),
    (LIST, "Switch number 2 off", [true, false]),
    (ONE, "Turn it off", [true, false]),
    (ONE, "Turn that one off", [true, false]),
    (ONE, "Turn this one off", [true, false]),
    (ONE, "Turn off the other one", [false, true]),
    (ONE, "Turn off the others", [false, true]),
    (ONE, "Turn off the rest", [false, true]),
];

fn table_shown(thread: &Thread) -> bool {
    let frame = &thread.ctx.dialog.frame;
    frame.payload.as_ref().is_some_and(|card| card.get("rules_table").is_some()) && frame.shown_rule_ids.len() == thread.saved().len()
}

#[test]
fn a_pointing_word_works_while_rules_are_in_view() {
    for (earlier, said, want) in POINTING {
        let mut thread = two(Seal::NoSeal);
        thread.say(earlier);
        let reply = thread.say(said);
        assert_eq!(on(&thread), want, "{said}: {reply}");
        assert_ne!(thread.ctx.dialog.frame.pick_basis, Some("asked"), "{said}: {reply}");
    }
}

#[test]
fn a_pointing_word_with_nothing_shown_asks_shows_the_rules_and_changes_nothing() {
    for (_, said, _) in POINTING {
        let mut thread = two(Seal::NoSeal);
        let calls = thread.calls();
        assert_eq!(thread.say(said), ASK, "{said}");
        assert_eq!(on(&thread), [true, true], "{said} changed a rule");
        assert!(table_shown(&thread), "{said} asked without showing the rules");
        assert_eq!(thread.ctx.dialog.frame.pick_basis, Some("asked"), "{said}");
        assert_eq!(thread.calls(), calls, "{said} reached the router");
    }
}

#[test]
fn a_pointing_word_after_the_timer_ran_out_asks_and_changes_nothing() {
    for (earlier, said, _) in POINTING {
        let mut thread = two(Seal::NoSeal);
        thread.say(earlier);
        thread.clock.advance(51);
        assert_eq!(thread.say(said), ASK, "{said}");
        assert_eq!(on(&thread), [true, true], "{said} changed a rule");
        assert!(table_shown(&thread), "{said} asked without showing the rules");
    }
}

/// Turn 508: the list was shown 24 minutes before "Can you turn them both off?".
#[test]
fn turn_508_a_list_from_long_ago_is_asked_about_and_one_answer_finishes_it() {
    for answer in ["Both", "Both of them", "Them both", "All of them", "The first two"] {
        let mut thread = two(Seal::NoSeal);
        thread.say(LIST);
        thread.clock.advance(24 * 60);
        assert_eq!(thread.say("Can you turn them both off?"), ASK);
        assert_eq!(on(&thread), [true, true], "asking changes nothing");
        assert_eq!(thread.say(answer), "Both rules are off now. Say undo to turn them back on.", "{answer}");
        assert_eq!(on(&thread), [false, false], "{answer}");
    }
    let mut named = two(Seal::NoSeal);
    named.say("Turn them both off");
    assert_eq!(named.say("The Reddit one"), "Block Reddit is now off.");
    let mut placed = two(Seal::NoSeal);
    placed.say("Turn them both off");
    assert_eq!(placed.say("The first one"), "Block YouTube is now off.", "the place follows the list the question showed");
}

#[test]
fn a_sentence_that_says_it_all_needs_nothing_in_view() {
    let rows: [(&str, [bool; 2], &str); 8] = [
        ("Turn off the Reddit rule", [true, false], "named"),
        ("Turn off all my rules", [false, false], "all"),
        ("Turn everything off", [false, false], "all"),
        ("Turn off both my rules", [false, false], "all"),
        ("Turn both rules off", [false, false], "all"),
        ("Turn off my two rules", [false, false], "all"),
        ("Turn off the ones that are on", [false, false], "all"),
        ("Turn off everything except Reddit", [false, true], "all"),
    ];
    for (said, want, basis) in rows {
        let mut thread = two(Seal::NoSeal);
        let reply = thread.say(said);
        assert_eq!(on(&thread), want, "{said}: {reply}");
        assert_eq!(thread.ctx.dialog.frame.pick_basis, Some(basis), "{said}");
    }
    // A count that does not fit the rules the user has is asked about.
    let mut thread = four();
    assert_eq!(thread.say("Turn both rules off"), "You have 4 rules. Which ones do you mean?");
    assert_eq!(on(&thread), [true; 4]);
}

#[test]
fn the_pick_says_what_it_was_based_on_and_the_decision_log_keeps_it() {
    let mut thread = two(Seal::NoSeal);
    let basis = |thread: &mut Thread, text: &str| {
        thread.say(text);
        thread.ctx.dialog.frame.pick_basis
    };
    assert_eq!(basis(&mut thread, LIST), None, "a list is not a pick");
    assert_eq!(basis(&mut thread, "Turn them both off"), Some("list_shown"));
    assert_eq!(basis(&mut thread, "Turn them back on"), Some("just_changed"));
    assert_eq!(basis(&mut thread, "Turn off the Reddit rule"), Some("named"));
    assert_eq!(basis(&mut thread, "Turn it back on"), Some("just_changed"));
    assert_eq!(basis(&mut thread, "What is a seal?"), None, "the next turn starts with no pick");

    let mut logged = two(Seal::NoSeal);
    let log = logged.rules.with_file_name("decision_log.jsonl");
    let tts = crate::Said(std::sync::Arc::clone(&logged.said));
    for text in ["Turn them both off", "Both"] {
        handle_voice_turn_with_paths(&logged.router, &crate::NoStt, &tts, &mut logged.ctx, &[], text, &logged.rules, Path::new(""), &log).unwrap();
    }
    let rows: Vec<serde_json::Value> = std::fs::read_to_string(&log).unwrap().lines().map(|line| serde_json::from_str(line).unwrap()).collect();
    let kept: Vec<&str> = rows.iter().map(|row| row["pick_basis"].as_str().unwrap_or("")).collect();
    assert_eq!(kept, ["asked", "list_shown"]);
}

#[test]
fn a_cancelled_question_keeps_the_list_in_view() {
    let mut thread = four();
    thread.say(LIST);
    thread.say("Turn off the ninth one");
    assert_eq!(thread.say("never mind"), "Got it. No changes made.");
    assert_eq!(thread.say("Turn off the last one"), "Instagram is now off.", "the list is still in view");
}
