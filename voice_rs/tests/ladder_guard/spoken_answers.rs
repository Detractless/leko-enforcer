//! Talk tests for whole spoken sentences at the guided questions: an app named next to a choice
//! word, the always-on words, a refusal of a pass or a seal, and a name said with the schedule.

use leko_core::models::{TimeBasedSchedule, Window};
use leko_voice::dialog::rule_draft::NameChoice;
use leko_voice::dialog::spec;

use crate::guided_flows::scripted_thread::{serial, site_rule, Thread};
use crate::guided_flows::{at_target, labels, last_rule, settle, walk, TO_SCHEDULE};

const REFUSALS: [&str; 5] = ["no pass", "no seal", "without a pass", "without a seal", "don't seal it"];
const FIRST_TWO: [&str; 2] = ["use my sketch pad application", "all the time, no pass, no seal, name it something default"];

/// A thread at the target question with the made-up app Sketchpad installed next to Steam.
fn with_sketchpad() -> Thread {
    let mut thread = at_target();
    thread.install(&[("Sketchpad", "com.example.Sketchpad")], &[]);
    thread
}

/// The names of the apps in the rule being made.
fn draft_apps(thread: &Thread) -> Vec<String> {
    thread.ctx.dialog.frame.draft.iter().flat_map(|draft| draft.apps.iter().map(|app| app.name.clone())).collect()
}

/// The ready-to-save card as text, or nothing when another card is shown.
fn review_card(thread: &Thread) -> String {
    let form = thread.ctx.dialog.frame.payload.as_ref().map(|payload| payload["rule_form"].clone()).unwrap_or_default();
    if form["stage"] == "review" { form.to_string() } else { String::new() }
}

/// True when the thread waits for a seal or a pass to be picked.
fn seal_or_pass_started(thread: &Thread) -> bool {
    thread.ctx.dialog.frame.pending_question.is_some() || matches!(thread.open_node().as_deref(), Some("ask_pass_kind" | "ask_seal" | "ask_term"))
}

/// AC-001: "an app named with a choice word is picked and the app list is skipped"
#[test]
fn an_app_named_with_a_choice_word_is_picked_and_the_app_list_is_skipped() {
    let _lock = serial();
    let schedule = spec::node_say("ask_schedule", &[("target", "the application Sketchpad")]);
    let mut target = with_sketchpad();
    assert_eq!(target.say("use my sketch pad application"), schedule, "at the target question");
    assert_eq!((target.open_node().as_deref(), draft_apps(&target)), (Some("ask_schedule"), vec!["Sketchpad".to_string()]));
    assert_eq!(labels(&target), ["Time-Based", "Usage-Based"], "the schedule choices, not the list of apps");

    let mut kind = with_sketchpad();
    walk(&mut kind, &[("apps", "ask_app_kind")]);
    assert_eq!(kind.say("specific apps, I just want sketch pad"), schedule, "at the app-kind question");
    assert_eq!((kind.open_node().as_deref(), draft_apps(&kind)), (Some("ask_schedule"), vec!["Sketchpad".to_string()]));

    // The choice alone, or with a name no installed app has, still opens the next question.
    for (said, opens) in [("apps", "ask_app_kind"), ("specific apps", "pick_app"), ("specific apps, I just want paintbox", "pick_app"), ("allow only apps", "pick_app")] {
        let mut plain = with_sketchpad();
        plain.say(said);
        assert_eq!((plain.open_node().as_deref(), draft_apps(&plain)), (Some(opens), vec![]), "{said}");
    }
    println!("an app named with a choice word is picked and the app list is skipped: ok");
}

/// AC-003: "all the time and its neighbours mean always on but not after not"
#[test]
fn all_the_time_and_its_neighbours_mean_always_on_but_not_after_not() {
    let _lock = serial();
    for said in ["all the time", "always", "forever", "permanently", "indefinitely", "around the clock", "24 7", "block it all the time please"] {
        let mut thread = at_target();
        walk(&mut thread, &TO_SCHEDULE);
        let reply = thread.say(said);
        assert_eq!(thread.ctx.dialog.frame.draft.as_ref().map(|draft| draft.always_on), Some(true), "{said}: {reply}");
        settle(&mut thread, reply);
        assert_eq!(last_rule(&thread).schedule.time_based, TimeBasedSchedule::AlwaysOnSchedule, "{said}");
    }
    for said in ["not all the time", "not always"] {
        let mut thread = at_target();
        walk(&mut thread, &TO_SCHEDULE);
        let reply = thread.say(said);
        assert_ne!(thread.ctx.dialog.frame.draft.as_ref().map(|draft| draft.always_on), Some(true), "{said}: {reply}");
        assert!(thread.saved().is_empty() && review_card(&thread).is_empty(), "{said}: {reply}");
    }
    println!("all the time and its neighbours mean always on but not after not: ok");
}

/// AC-004: "no pass and no seal never start a pass or a seal"
#[test]
fn no_pass_and_no_seal_never_start_a_pass_or_a_seal() {
    let _lock = serial();
    let refused = spec::say("general.refused_extra", &[]);
    // At an open question the refusal adds nothing and the question still waits.
    let mut open = at_target();
    walk(&mut open, &TO_SCHEDULE);
    for said in REFUSALS {
        assert_eq!(open.say(said), refused, "{said}");
        assert_eq!((open.open_node().as_deref(), seal_or_pass_started(&open)), (Some("ask_schedule"), false), "{said}");
    }
    walk(&mut open, &[("one hour, no pass and no seal", "ask_rule_name")]);

    // On the card after a new rule.
    let mut card = at_target();
    walk(&mut card, &TO_SCHEDULE);
    walk(&mut card, &[("one hour", "rule_applied")]);
    for said in REFUSALS {
        assert_eq!(card.say(said), refused, "{said}");
        assert_eq!((card.open_node().as_deref(), seal_or_pass_started(&card)), (Some("rule_applied"), false), "{said}");
    }
    assert_eq!((card.saved().len(), labels(&card)), (1, vec!["Add Seal".to_string(), "Add Pass".into(), "Undo".into(), "Show Rules".into()]));
    for (said, starts) in [("add a pass", true), ("Add Seal", true)] {
        let mut after = at_target();
        walk(&mut after, &TO_SCHEDULE);
        walk(&mut after, &[("one hour", "rule_applied")]);
        let reply = after.say(said);
        assert_eq!(seal_or_pass_started(&after) || after.open_node().as_deref() != Some("rule_applied"), starts, "{said}: {reply}");
    }

    // In a sentence the rule-change reader gets, with a rule saved and with none.
    for rules in [vec![], vec![site_rule("yt", "Videos", &["youtube.com"], true)]] {
        let before = rules.len();
        let mut thread = Thread::with(rules);
        let reply = thread.say("Block example.com for an hour, no pass, no seal");
        assert!(reply.starts_with("Blocked") && !reply.to_lowercase().contains("which rule"), "{reply}");
        assert_eq!((thread.saved().len(), seal_or_pass_started(&thread)), (before + 1, false), "{reply}");
        let mut alone = Thread::with(thread.saved());
        for said in REFUSALS {
            let reply = alone.say(said);
            assert!(!reply.to_lowercase().contains("which rule") && !seal_or_pass_started(&alone), "{said}: {reply}");
        }
        assert_eq!(alone.saved(), thread.saved(), "a refusal changes no rule");
    }
    println!("no pass and no seal never start a pass or a seal: ok");
}

/// AC-005: "a name said with the schedule is kept and default means the default name"
#[test]
fn a_name_said_with_the_schedule_is_kept_and_default_means_the_default_name() {
    let _lock = serial();
    let mut named = at_target();
    walk(&mut named, &TO_SCHEDULE);
    walk(&mut named, &[("every weekday 9 to 5, call it Work", "review_rule"), ("save rule", "rule_applied")]);
    let rule = last_rule(&named);
    let weekdays = TimeBasedSchedule::RoutineSchedule { days: vec![1, 2, 3, 4, 5], windows: vec![Window { start_minute: 540, end_minute: 1020 }] };
    assert_eq!((rule.name.as_str(), rule.schedule.time_based), ("Work", weekdays), "the name question was skipped");

    for said in ["name it something default", "default name", "anything", "whatever", "use the default"] {
        let mut asked = at_target();
        walk(&mut asked, &TO_SCHEDULE);
        walk(&mut asked, &[("one hour", "ask_rule_name"), (said, "review_rule")]);
        assert_eq!(asked.ctx.dialog.frame.draft.as_ref().and_then(|draft| draft.name.clone()), Some(NameChoice::Default), "{said}");
        walk(&mut asked, &[("save rule", "rule_applied")]);
        assert_eq!(last_rule(&asked).name, "Rule 001", "{said}");
    }
    let mut both = at_target();
    walk(&mut both, &TO_SCHEDULE);
    walk(&mut both, &[("one hour, name it something default", "review_rule"), ("save rule", "rule_applied")]);
    assert_eq!(last_rule(&both).name, "Rule 001");
    // A real name that holds one of those words is still a name.
    let mut real = at_target();
    walk(&mut real, &TO_SCHEDULE);
    walk(&mut real, &[("one hour", "ask_rule_name"), ("Whatever Works", "review_rule"), ("save rule", "rule_applied")]);
    assert_eq!(last_rule(&real).name, "Whatever Works");
    println!("a name said with the schedule is kept and default means the default name: ok");
}

/// AC-006: "two sentences and one answer reach the ready to save card"
#[test]
fn two_sentences_and_one_answer_reach_the_ready_to_save_card() {
    let _lock = serial();
    let mut thread = with_sketchpad();
    let bytes = |thread: &Thread| std::fs::read(&thread.rules).ok();
    let before = bytes(&thread);
    assert_eq!(thread.say(FIRST_TWO[0]), spec::node_say("ask_schedule", &[("target", "the application Sketchpad")]));
    let reply = thread.say(FIRST_TWO[1]);
    assert_eq!((thread.open_node().as_deref(), seal_or_pass_started(&thread)), (Some("ask_penalty"), false), "{reply}");
    assert!(!reply.to_lowercase().contains("which rule"), "{reply}");
    assert!(review_card(&thread).is_empty(), "one question is still open");
    thread.say("force close");
    let card = review_card(&thread);
    assert_eq!(thread.open_node().as_deref(), Some("review_rule"), "{card}");
    for shown in ["Sketchpad", "Always On", "Rule 001"] {
        assert!(card.contains(shown), "the card lacks {shown}: {card}");
    }
    assert!(!card.to_lowercase().contains("something default"), "{card}");
    assert_eq!(bytes(&thread), before, "nothing is saved before Save Rule");
    println!("two sentences and one answer reach the ready to save card: ok");
}
