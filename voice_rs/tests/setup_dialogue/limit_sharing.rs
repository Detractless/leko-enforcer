//! site-limit-sharing: the sharing question of guided setup.

use leko_core::models::{Sharing, UsageLimit};
use leko_core::TechnologyManagementRule as Rule;

use crate::Thread;

const QUESTION: &str = "Should these sites share one limit, or each get their own?";

fn sharing_of(rule: &Rule) -> Sharing {
    match rule.schedule.usage_based.clone() {
        Some(UsageLimit::TimeLimit { sharing, .. }) => sharing,
        other => panic!("not a time limit: {other:?}"),
    }
}

fn node(t: &Thread) -> String {
    leko_voice::conversation::footer_of(&t.ctx)["node"].as_str().unwrap_or("-").to_string()
}

/// Walks to the time limit amount for `sites` and returns the thread and the reply to the amount.
fn to_amount(sites: &str) -> (Thread, String) {
    let mut t = Thread::open();
    for line in ["make a rule", "websites", sites, "usage limit", "time limit", "daily"] {
        t.say(line);
    }
    let reply = t.say("90 minutes");
    (t, reply)
}

fn save(t: &mut Thread) -> Rule {
    t.say("use suggested name");
    t.say("save rule");
    let rules = t.saved();
    assert_eq!(rules.len(), 1);
    rules[0].clone()
}

/// AC-007: "During voice setup, the question "Should these sites share one limit, or each get their own?" comes right after the limit amount, only when the rule has two or more websites, and the answer is saved on the rule."
#[test]
fn sharing_question_only_for_two_or_more_sites() {
    // Two sites: the question comes straight after the amount, and "separate" is saved.
    let (mut two, reply) = to_amount("reddit and youtube");
    assert_eq!(reply, QUESTION);
    assert_eq!(node(&two), "ask_limit_sharing");
    assert!(two.saved().is_empty(), "nothing is saved before the answer");
    two.say("each gets its own");
    assert_eq!(node(&two), "ask_rule_name");
    assert_eq!(sharing_of(&save(&mut two)), Sharing::Separate);

    // Two sites, shared answer.
    let (mut shared, reply) = to_amount("reddit and youtube");
    assert_eq!(reply, QUESTION);
    shared.say("share one limit");
    assert_eq!(sharing_of(&save(&mut shared)), Sharing::Shared);

    // One site: never asked, and the rule stays shared.
    let (mut one, reply) = to_amount("reddit");
    assert_ne!(reply, QUESTION);
    assert_eq!(node(&one), "ask_rule_name");
    assert_eq!(sharing_of(&save(&mut one)), Sharing::Shared);
    println!("sharing_question_only_for_two_or_more_sites: ok");
}
