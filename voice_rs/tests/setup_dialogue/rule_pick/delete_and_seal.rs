//! Deleting picked rules asks first, and sealing takes one rule at a time.

use leko_core::models::Seal;
use leko_voice::dialog::actions::PendingQuestion;
use leko_voice::dialog::spec;

use super::{four, two};

#[test]
fn delete_asks_first_for_one_rule_a_few_rules_and_all_rules() {
    let mut blind = four();
    assert_eq!(blind.say("Delete the first two"), "You have 4 rules. Which ones do you mean?", "a place needs a list in view");
    assert_eq!(blind.ctx.dialog.frame.pending_question, None, "no delete question is open");

    let mut some = four();
    some.say("What rules do I have?");
    assert_eq!(some.say("Delete the first two"), spec::node_say("confirm_delete_picked", &[("names", "Block YouTube and Block Reddit")]));
    assert_eq!(some.saved().len(), 4, "the question deletes nothing");
    some.say("yes");
    let left: Vec<String> = some.saved().into_iter().map(|rule| rule.id).collect();
    assert_eq!(left, ["tt", "ig"]);

    let mut one = four();
    one.say("What rules do I have?");
    one.say("Delete the last one");
    assert_eq!(one.ctx.dialog.frame.pending_question, Some(PendingQuestion::Delete { rule_id: "ig".into() }));
    assert_eq!(one.saved().len(), 4);

    let mut all = two(Seal::NoSeal);
    assert_eq!(all.say("Delete both my rules"), spec::node_say("confirm_delete_all", &[("names", "Block YouTube and Block Reddit")]));
    assert_eq!(all.say("no"), "Got it. No changes made.");
    assert_eq!(all.saved().len(), 2);
}

#[test]
fn seal_takes_one_rule_at_a_time() {
    let mut thread = two(Seal::NoSeal);
    // The question shows the rules, so a place can answer it.
    assert_eq!(thread.say("Seal both my rules"), "I can seal one rule at a time. Which one first?");
    thread.say("The first one");
    assert!(
        matches!(&thread.ctx.dialog.frame.pending_question, Some(PendingQuestion::Seal { rule_id, .. }) if rule_id == "yt"),
        "the seal question is about the first rule: {:?}",
        thread.ctx.dialog.frame.pending_question
    );
    assert_eq!(thread.saved()[0].seal, Seal::NoSeal, "the question seals nothing");
}
