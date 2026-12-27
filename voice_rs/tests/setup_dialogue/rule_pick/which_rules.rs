//! A pick that fits nothing the user has is asked about, never guessed; and a sentence that is
//! not a command about saved rules is left to the usual handling.

use leko_core::models::Seal;
use leko_voice::dialog::actions::turn_steps::TurnIn;
use leko_voice::dialog::spec;
use leko_voice::dialog::term_help::label_reply;

use super::{four, on, two};
use crate::Thread;

#[test]
fn both_with_four_rules_and_no_list_asks_and_the_next_sentence_can_be_only_a_pick() {
    let mut thread = four();
    assert_eq!(thread.say("Turn them both off"), "You have 4 rules. Which ones do you mean?");
    assert_eq!(on(&thread), [true; 4], "asking changes nothing");
    // The question showed the rules, so the place follows a list the user can see.
    assert_eq!(thread.say("The first two"), "Block YouTube and Block Reddit are off now. Say undo to turn them back on.");
    assert_eq!(on(&thread), [false, false, true, true]);

    let mut cancelled = four();
    cancelled.say("Turn them both off");
    assert_eq!(cancelled.say("never mind"), "Got it. No changes made.");
    cancelled.say("The first two");
    assert_eq!(on(&cancelled), [true; 4], "the wait lasted one turn, so a later pick alone changes nothing");
}

/// The calm line is for venting only. A chat turn the router gave no topic gets the plain
/// fallback, which is what "Can you turn them both off?" should have had at worst.
#[test]
fn a_chat_turn_with_no_topic_never_gets_the_calm_line() {
    let mut thread = Thread::open();
    let apps = thread.ctx.apps.clone();
    let input = TurnIn { text: "Can you sort that out?", rules_path: &thread.rules, apps: &apps, now: crate::start_now() };
    let plain = spec::say("general.all_clear", &[]);
    for label in ["", "none_of_these", "something_new"] {
        assert_eq!(label_reply(label, &mut thread.ctx.dialog.frame, &input), plain, "label {label:?}");
    }
    assert_ne!(label_reply("coaching_or_venting", &mut thread.ctx.dialog.frame, &input), plain, "venting keeps the calm line");
}

#[test]
fn one_rule_or_none_gets_a_sentence_that_fits() {
    let mut one = Thread::with(vec![crate::youtube(Seal::NoSeal)]);
    assert_eq!(one.say("Turn both off"), "You have 1 rule, Block YouTube. Say its name and I'll change it.");
    assert_eq!(one.say("Block YouTube"), "Block YouTube is now off.");

    let mut all = Thread::with(vec![crate::youtube(Seal::NoSeal)]);
    assert_eq!(
        all.say("Delete all rules."),
        "Delete every rule without a seal? Block YouTube will be open again right away.",
        "all keeps its own question with one rule"
    );

    let mut none = Thread::open();
    assert_eq!(none.say("Turn off all my rules"), "You have no rules yet.");
}

#[test]
fn a_question_about_what_is_possible_or_an_unknown_word_is_not_taken_as_a_pick() {
    for text in ["Can you turn rules off?", "Turn off YouTube for an hour", "Turn off the lights", "Pause it", "Turn on the YouTube pack"] {
        let mut thread = two(Seal::NoSeal);
        let reply = thread.say(text);
        assert!(thread.ctx.dialog.frame.last_picked.is_empty(), "{text} was read as a pick: {reply}");
        assert!(!reply.starts_with("Both rules") && !reply.starts_with("You have 2 rules"), "{text}: {reply}");
    }
}
