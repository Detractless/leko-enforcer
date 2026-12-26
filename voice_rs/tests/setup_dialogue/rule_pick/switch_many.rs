//! Several rules turned on or off by one sentence, with one save and so one undo step.

use leko_core::models::Seal;

use super::{four, on, two};
use crate::COUNTDOWN;

/// The sentence from the thumbs down: the rules are shown, then "Can you turn them both off?".
#[test]
fn shown_rules_then_turn_them_both_off_and_one_undo_brings_both_back() {
    let mut thread = two(Seal::NoSeal);
    assert_eq!(thread.say("What rules do I have?"), "You have 2 rules. You can manage them below, or ask me to make a change.");
    let calls = thread.calls();
    assert_eq!(thread.say("Can you turn them both off?"), "Both rules are off now. Say undo to turn them back on.");
    assert_eq!(on(&thread), [false, false]);
    assert_eq!(thread.calls(), calls, "the command never reaches the router");
    assert_eq!(thread.say("Undo that"), "Undone. Block YouTube and Block Reddit are back as they were.");
    assert_eq!(on(&thread), [true, true], "one undo brings both back");
}

/// The setup behind the thumbs down: a site rule that is on and a topic rule that is off.
#[test]
fn a_site_rule_and_a_topic_rule_are_both_picked_and_a_rule_that_is_off_stays_named() {
    let rule = |id: &str, name: &str, enabled: bool, target: &str| -> leko_core::models::TechnologyManagementRule {
        let text = format!(
            r#"{{"id":"{id}","name":"{name}","enabled":{enabled},"target":{target},
            "schedule":{{"time_based":{{"kind":"always_on_schedule"}},"usage_based":{{"kind":"time_limit","minutes":240,"period":"daily"}}}},
            "penalty":"force_close_penalty","pass":{{"kind":"no_pass"}},"seal":{{"kind":"no_seal"}},
            "created_at":"2026-12-19T08:22:41+00:00","updated_at":"2026-12-19T08:22:41+00:00"}}"#
        );
        serde_json::from_str(&text).expect("the rule reads")
    };
    let mut thread = crate::Thread::with(vec![
        rule("rule-013", "Rule 013", true, r#"{"kind":"specific_websites","sites":["spotify.com"]}"#),
        rule("pack-streaming", "Streaming", false, r#"{"kind":"topic_detected_websites","topics":[],"policy_packs":["streaming"]}"#),
    ]);
    thread.say("What rules do I have?");
    let reply = thread.say("Can you turn them both off?");
    assert_eq!(reply, "Rule 013 is now off. Streaming is already off.");
    assert_eq!(on(&thread), [false, false]);
    assert_eq!(thread.say("Turn them both on"), "Both rules are on now. Say undo to turn them back off.");
    assert_eq!(thread.say("Turn off Streaming"), "Streaming is now off.");
    assert_eq!(on(&thread), [true, false]);
    // Turn 489: the rule is called by its own name, never "the streaming pack".
    assert_eq!(thread.say("Turn on the streaming rule"), "Streaming is now on.");
    assert_eq!(thread.say("Turn off the streaming rule"), "Streaming is now off.");
}

#[test]
fn all_rules_go_off_and_on_and_a_repeat_says_they_already_are() {
    let mut thread = four();
    assert_eq!(thread.say("Turn off all my rules."), "All 4 rules are off now. Say undo to turn them back on.");
    assert_eq!(on(&thread), [false; 4]);
    assert_eq!(thread.say("Turn everything off"), "All 4 rules are already off.");
    assert_eq!(thread.say("Please turn them all back on"), "All 4 rules are on now. Say undo to turn them back off.");
    assert_eq!(on(&thread), [true; 4]);
    assert_eq!(thread.say("Enable every rule"), "All 4 rules are already on.");
}

#[test]
fn places_follow_the_list_last_shown() {
    let mut thread = four();
    thread.say("What rules do I have?");
    assert_eq!(thread.say("Turn off the first one"), "Block YouTube is now off.");
    assert_eq!(thread.say("Turn off the last two"), "TikTok time and Instagram are off now. Say undo to turn them back on.");
    assert_eq!(on(&thread), [false, true, false, false]);
    assert_eq!(thread.say("Switch number 2 off"), "Block Reddit is now off.");
    assert_eq!(thread.say("Turn on the first two"), "Block YouTube and Block Reddit are on now. Say undo to turn them back off.");
    assert_eq!(thread.say("turn the 3rd one on"), "TikTok time is now on.");
    assert_eq!(on(&thread), [true, true, true, false]);
    assert_eq!(thread.say("Turn off the ninth one"), "You have 4 rules, so there's no rule at that place. Which ones do you mean?");
    assert_eq!(on(&thread), [true, true, true, false], "a place that is not there changes nothing");
}

#[test]
fn rules_are_picked_by_name_and_several_names_at_once() {
    let mut thread = four();
    assert_eq!(thread.say("Disable TikTok time"), "TikTok time is now off.");
    thread.say("Turn off Reddit and Instagram");
    assert_eq!(on(&thread), [true, false, false, false]);
    assert_eq!(thread.say("Turn on the Reddit rule and the Instagram one"), "Block Reddit and Instagram are on now. Say undo to turn them back off.");
    assert_eq!(on(&thread), [true, true, false, true]);
    assert_eq!(thread.say("Could you please turn it off?"), "Block Reddit is now off.", "it is the first rule of the last pick");
}

#[test]
fn except_leaves_the_named_rule_alone_and_them_and_the_others_follow() {
    let mut thread = four();
    assert_eq!(thread.say("Turn off everything except Reddit"), "Block YouTube, TikTok time and Instagram are off now. I left Block Reddit alone.");
    assert_eq!(on(&thread), [false, true, false, false]);
    assert_eq!(thread.say("Turn them back on"), "Block YouTube, TikTok time and Instagram are on now. Say undo to turn them back off.");
    assert_eq!(thread.say("Now turn off the other one"), "Block Reddit is now off.");
    assert_eq!(on(&thread), [true, false, true, true]);
}

#[test]
fn the_ones_that_are_off_picks_by_state() {
    let mut thread = four();
    thread.say("Turn off YouTube and Reddit");
    assert_eq!(thread.say("Turn on the ones that are off"), "Block YouTube and Block Reddit are on now. Say undo to turn them back off.");
    assert_eq!(on(&thread), [true; 4]);
    assert_eq!(thread.say("Turn on the ones that are off"), "None of your rules are off right now.");
    assert_eq!(thread.say("Turn off everything that's on"), "All 4 rules are off now. Say undo to turn them back on.");
}

#[test]
fn a_sealed_rule_stays_on_and_is_named() {
    let mut mixed = two(COUNTDOWN);
    assert_eq!(mixed.say("Turn off all my rules"), "Block Reddit is now off. A seal keeps Block YouTube on.");
    assert_eq!(on(&mixed), [true, false]);
    assert_eq!(mixed.say("Undo that"), "Undone. Block Reddit is back as it was.");

    let mut sealed = crate::Thread::with(vec![crate::youtube(COUNTDOWN), crate::site_rule("rd", "Block Reddit", &["reddit.com"], Seal::RestartSeal)]);
    let before = std::fs::read(&sealed.rules).unwrap();
    assert_eq!(sealed.say("Turn both rules off"), "A seal keeps Block YouTube and Block Reddit on, so nothing changed.");
    assert_eq!(std::fs::read(&sealed.rules).unwrap(), before, "sealed rules are left as they were");
}
