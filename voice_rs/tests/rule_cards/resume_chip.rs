use std::sync::Arc;

use leko_core::models::Seal;
use leko_voice::dialog::actions::turn_clock::ScriptedClock;

use crate::{site_rule, start_now, Thread};

fn line(node: &str, id: &str) -> String {
    format!(r#"{{"action":"footer_pick","node":"{node}","id":"{id}"}}"#)
}

/// A thread at the schedule question of a guided setup, with a clock the test can move.
fn at_schedule() -> (Thread, Arc<ScriptedClock>) {
    let mut t = Thread::open();
    let clock = Arc::new(ScriptedClock::new(start_now()));
    t.ctx.clock = clock.clone();
    t.walk(&["make a rule", "websites", "specific websites", "reddit"]);
    assert_eq!(t.node(), "ask_schedule");
    (t, clock)
}

/// AC-008: "A TERM answer offers Continue and reopens the same card."
#[test]
fn term_answer_offers_continue_and_reopens_the_same_card() {
    // A setup is open: the definition comes with a plain Continue rule setup chip, not a filled one.
    let (mut t, _) = at_schedule();
    let reply = t.say("What is a pass?");
    assert!(!reply.is_empty());
    assert_eq!(t.node(), "resume_setup");
    assert_eq!(t.labels(), ["Continue rule setup"]);
    assert!(t.footer()["options"][0].get("primary").is_none(), "{}", t.footer());
    assert!(t.pick(&line("resume_setup", "continue_setup")).is_some());
    assert_eq!(t.node(), "ask_schedule", "the same step is open again");
    assert_eq!(t.payload().unwrap()["rule_form"]["stage"], "step");
    assert!(t.ctx.dialog.frame.draft.as_ref().is_some_and(|d| d.sites == ["reddit.com"]), "the answers are kept");

    // An edit is open: Continue editing NAME reopens the edit card with its staged changes.
    let mut e = Thread::with(vec![site_rule("rule-001", "News", &["news.com"], Seal::NoSeal)]);
    assert!(e.pick(&line("rules_table", "edit:rule-001")).is_some());
    assert!(e.pick(&line("rule_form", "set:enabled:off")).is_some());
    e.say("What is a seal?");
    assert_eq!(e.node(), "resume_edit");
    assert_eq!(e.labels(), ["Continue editing News"]);
    assert!(e.footer()["options"][0].get("primary").is_none(), "{}", e.footer());
    assert!(e.pick(&line("resume_edit", "continue_edit")).is_some());
    assert_eq!(e.node(), "edit_card");
    assert_eq!(e.payload().unwrap()["rule_form"]["staged"], 1, "the staged change is still there");
    assert!(e.saved()[0].enabled, "nothing was written");

    // Nothing open: the definition has no chip.
    let mut n = Thread::open();
    let reply = n.say("What is a pass?");
    assert!(!reply.is_empty());
    assert!(n.labels().is_empty(), "{:?}", n.labels());
    assert_ne!(n.node(), "resume_setup");

    // The 50 second expiry dropped the draft: Continue says so and opens nothing.
    let (mut x, clock) = at_schedule();
    x.say("What is a pass?");
    assert_eq!(x.node(), "resume_setup");
    clock.advance(60);
    let late = leko_voice::conversation::footer::line::parse(&line("resume_setup", "continue_setup")).unwrap();
    let none = std::path::Path::new("");
    let tts = crate::Said(x.said.clone());
    let reply = leko_voice::conversation::footer::stale_pick::run(&x.router, &tts, &mut x.ctx, &late, &x.rules, none, none, None)
        .unwrap()
        .speech
        .unwrap_or_default();
    assert!(reply.contains("timed out"), "{reply}");
    assert_eq!(x.node(), "-", "nothing reopened");
    assert!(x.payload().is_none_or(|p| p["rule_form"].is_null()), "no card is open");
    assert!(x.saved().is_empty());
}
