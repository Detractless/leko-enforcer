//! The typed turn memory: a complete command applies at once, the 50 second timer, real yes and
//! no answers, and no rule for a target that was never said.

use std::path::Path;

use leko_voice::dialog::spec;

use crate::{ends_after, saved, sites_of, youtube, Thread};

/// AC-010: "a complete tightening command applies at once and echoes its specifics"
#[test]
fn a_complete_tightening_command_applies_at_once_and_echoes_its_specifics() {
    let mut thread = Thread::open();
    assert_eq!(thread.say("Block YouTube for 1 hour"), "Blocked YouTube for 1 hour, until 3:42 PM.");
    let rules = thread.saved();
    assert_eq!(rules.len(), 1, "applied in the same turn with no question");
    assert_eq!((sites_of(&rules[0]), ends_after(&rules[0])), (vec!["youtube.com".to_string()], 3600));
    assert_eq!(thread.ctx.dialog.frame.last_rule_id.as_deref(), Some(rules[0].id.as_str()));
    assert_eq!(thread.ctx.dialog.frame.pending_question, None);
    println!("a complete tightening command applies at once and echoes its specifics: ok");
}

/// AC-011: "the frame expires fifty seconds after the last reply"
#[test]
fn the_frame_expires_fifty_seconds_after_the_last_reply() {
    // A late yes confirms nothing.
    let mut late = Thread::open();
    late.say("Turn off YouTube");
    assert!(late.ctx.dialog.frame.pending_question.is_some());
    // The offer has Yes and No buttons, so it lasts 15 minutes (live-footer-and-questions).
    late.clock.advance(901);
    assert_eq!(late.say("yes"), spec::say("general.timed_out", &[]));
    assert!(late.saved().is_empty() && late.ctx.dialog.frame.draft.is_none(), "nothing was started");

    // A yes inside the 50 seconds still counts.
    let mut early = Thread::open();
    early.say("Turn off YouTube");
    early.clock.advance(49);
    assert_eq!(early.say("yes"), spec::node_say("ask_schedule", &[("target", "YouTube")]));

    // Every reply restarts the timer; an expired draft is dropped.
    let mut kept = Thread::open();
    assert_eq!(kept.say("Block YouTube"), spec::node_say("ask_schedule", &[("target", "YouTube")]));
    kept.clock.advance(40);
    assert_eq!(kept.say("for hours"), spec::say("errors.ask_length_again", &[]));
    kept.clock.advance(40);
    kept.say("for an hour");
    kept.clock.advance(40);
    kept.say("use suggested name");
    kept.clock.advance(1);
    assert!(kept.say("save rule").starts_with("Blocked YouTube for 1 hour"), "the draft lived 120 seconds over four replies");

    let mut dropped = Thread::open();
    dropped.say("Block YouTube");
    dropped.clock.advance(901);
    assert_eq!(dropped.say("for an hour"), spec::node_say("ask_target_kind", &[]),"the dropped draft is not applied");
    assert!(dropped.saved().is_empty());
    println!("the frame expires fifty seconds after the last reply: ok");
}

/// AC-012: "yes and no answer the pending question and a new request never runs the old action"
#[test]
fn yes_and_no_answer_the_pending_question_and_a_new_request_never_runs_the_old_action() {
    let mut no = Thread::open();
    no.say("Turn off YouTube");
    assert!(spec::default_spec().lists["general.cancel"].contains(&no.say("no")));
    assert_eq!(no.ctx.dialog.frame.pending_question, None);
    assert!(no.saved().is_empty());

    let mut drafts = Thread::open();
    drafts.say("Block YouTube");
    assert!(spec::default_spec().lists["general.cancel"].contains(&drafts.say("cancel")));
    assert!(drafts.ctx.dialog.frame.draft.is_none() && drafts.saved().is_empty());

    // A new request drops the waiting delete; a later yes deletes nothing.
    let mut switch = Thread::with(vec![youtube(leko_core::models::Seal::NoSeal)]);
    assert!(switch.say("Delete the YouTube rule").starts_with("Delete the rule for YouTube?"));
    assert_eq!(switch.say("Block Reddit for 1 hour"), "Blocked Reddit for 1 hour, until 3:42 PM.");
    assert_eq!(switch.ctx.dialog.frame.pending_question, None, "the old question was dropped");
    switch.say("yes");
    let rules = switch.saved();
    assert!(rules.iter().any(|r| r.id == "yt"), "the YouTube rule was never deleted");
    assert_eq!(rules.len(), 2);

    // Yes does exactly what was asked.
    let mut yes = Thread::with(vec![youtube(leko_core::models::Seal::NoSeal)]);
    yes.say("Delete the YouTube rule");
    yes.say("yes");
    assert!(yes.saved().is_empty(), "yes deleted the rule it asked about");
    println!("yes and no answer the pending question and a new request never runs the old action: ok");
}

/// AC-013: "a create with no target asks and saves nothing"
#[test]
fn a_create_with_no_target_asks_and_saves_nothing() {
    for text in ["Block it for an hour", "Create a block", "Block for two hours"] {
        let mut thread = Thread::open();
        assert_eq!(thread.say(text), spec::node_say("ask_target_kind", &[]), "{text}");
        assert!(!thread.rules.exists(), "{text}: nothing is saved");
    }
    let mut thread = Thread::open();
    assert_eq!(thread.say("for two hours"), spec::node_say("ask_target_kind", &[]));
    assert!(!thread.rules.exists());

    // The old change path never invents a site either.
    let thread = Thread::with(Vec::new());
    for text in ["block it for an hour", "make a new block", "block for two hours"] {
        leko_voice::turn_context::execute_core_command("change_state", text, &thread.rules, Path::new(""));
        let rules = saved(&thread.rules);
        assert!(rules.is_empty(), "{text}: {rules:?}");
    }
    let text = std::fs::read_to_string(&thread.rules).unwrap();
    assert!(!text.contains("distracting.example"));
    println!("a create with no target asks and saves nothing: ok");
}
