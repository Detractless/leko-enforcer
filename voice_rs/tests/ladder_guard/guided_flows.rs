//! Talk tests for the true ladder: every question is one rung and every answer opens the next.

use leko_core::models::{PackKind, POLICY_PACKS};
use leko_core::TechnologyManagementRule;
use leko_voice::conversation::footer_of;
use leko_voice::dialog::spec;

#[path = "../dialogue_spec/scripted_thread.rs"]
#[allow(dead_code)]
pub mod scripted_thread;

use scripted_thread::{serial, Thread};

/// The labels of the question the thread has open.
pub fn labels(thread: &Thread) -> Vec<String> {
    footer_of(&thread.ctx)["options"].as_array().unwrap().iter().map(|o| o["label"].as_str().unwrap().to_string()).collect()
}

/// A thread that has been asked "What target should I use?" with Steam installed.
pub fn at_target() -> Thread {
    let mut thread = Thread::open();
    thread.install(&[("Steam", "com.valvesoftware.steam")], &[]);
    thread.say("Do I have any rules?");
    thread.say("Yes");
    assert_eq!(thread.open_node().as_deref(), Some("ask_target_kind"));
    thread
}

/// Says each answer in turn and checks the node it leaves open.
pub fn walk(thread: &mut Thread, steps: &[(&str, &str)]) {
    for (said, opens) in steps {
        let mut reply = thread.say(said);
        if *opens == "rule_applied" {
            reply = settle(thread, reply);
        }
        assert_eq!(thread.open_node().as_deref(), Some(*opens), "after `{said}` ({reply})");
    }
}

/// Guided setup asks for the penalty (apps) and the rule name, then stops at the review stage. This
/// answers them with Force Close and the suggested name and saves from the review, so a rule that
/// is ready lands on `rule_applied`.
pub fn settle(thread: &mut Thread, mut reply: String) -> String {
    for _ in 0..3 {
        match thread.open_node().as_deref() {
            Some("ask_penalty") => reply = thread.say("force close"),
            Some("ask_rule_name") => reply = thread.say("use suggested name"),
            Some("review_rule") => reply = thread.say("save rule"),
            _ => break,
        }
    }
    reply
}

pub fn last_rule(thread: &Thread) -> TechnologyManagementRule {
    thread.saved().last().cloned().expect("a saved rule")
}

/// The steps from the target question to the schedule question for Reddit.
pub const TO_SCHEDULE: [(&str, &str); 3] = [("websites", "ask_website_kind"), ("specific websites", "pick_site"), ("Reddit", "ask_schedule")];

/// AC-007: "the target question walks the ladder one rung at a time"
#[test]
fn the_target_question_walks_the_ladder_one_rung_at_a_time() {
    let _lock = serial();
    assert_eq!(labels(&at_target()), ["Apps", "Websites", "Whole Device"]);
    let kinds = [
        ("Apps", "ask_app_kind", vec!["Specific Apps", "Allow-Only Apps"]),
        ("Websites", "ask_website_kind", vec!["Specific Websites", "Topic-Detected Websites", "Allow-Only Websites", "Custom Website Rule"]),
        ("Whole Device", "ask_device_action", vec!["Lock Screen", "Log Off", "Restart", "Shut Down"]),
    ];
    for (label, node, offered) in kinds {
        let mut tapped = at_target();
        tapped.pick(Some("ask_target_kind"), label).expect("the target question is open");
        assert_eq!(tapped.open_node().as_deref(), Some(node), "{label}");
        assert_eq!(labels(&tapped), offered, "{label}");
    }
    let schedule = ["Time-Based", "Usage-Based"];
    let paths = [
        [("apps", "ask_app_kind"), ("specific apps", "pick_app"), ("Steam", "ask_schedule")],
        [("apps", "ask_app_kind"), ("allow-only apps", "pick_app"), ("Steam", "ask_schedule")],
        TO_SCHEDULE,
        [("websites", "ask_website_kind"), ("allow-only websites", "pick_site"), ("Reddit", "ask_schedule")],
    ];
    for steps in paths {
        let mut thread = at_target();
        walk(&mut thread, &steps);
        assert_eq!(labels(&thread), schedule, "{steps:?}");
    }
    let mut time = at_target();
    walk(&mut time, &TO_SCHEDULE);
    walk(&mut time, &[("time based", "ask_time_kind")]);
    assert_eq!(labels(&time), ["One-Time Schedule", "Always On Schedule", "Routine Schedule", "Pomodoro Schedule"]);
    for (said, opens) in [("one-time schedule", "ask_one_time_length"), ("routine schedule", "ask_routine_hours")] {
        let mut thread = at_target();
        walk(&mut thread, &TO_SCHEDULE);
        walk(&mut thread, &[("time based", "ask_time_kind"), (said, opens)]);
    }
    let mut usage = at_target();
    walk(&mut usage, &[("apps", "ask_app_kind"), ("specific apps", "pick_app"), ("Steam", "ask_schedule"), ("usage based", "ask_usage_kind")]);
    assert_eq!(labels(&usage), ["Time Limit", "Session Limit"]);
    walk(&mut usage, &[("time limit", "ask_time_period"), ("daily", "ask_time_limit")]);
    assert_eq!(labels(&usage), ["30 minutes a day", "1 hour a day", "Type minutes…"]);
    let mut sessions = at_target();
    walk(&mut sessions, &[("apps", "ask_app_kind"), ("specific apps", "pick_app"), ("Steam", "ask_schedule")]);
    walk(&mut sessions, &[("usage based", "ask_usage_kind"), ("session limit", "ask_session_period"), ("daily", "ask_session_limit")]);
    assert_eq!(labels(&sessions), ["3 a day", "5 a day", "Type sessions…"]);
    let mut device = at_target();
    walk(&mut device, &[("whole device", "ask_device_action"), ("lock screen", "ask_time_kind")]);
    println!("the target question walks the ladder one rung at a time: ok");
}

/// AC-008: "the old spoken words still reach the right rung"
#[test]
fn the_old_spoken_words_still_reach_the_right_rung() {
    let _lock = serial();
    for (said, opens) in [
        ("a website", "ask_website_kind"),
        ("websites", "ask_website_kind"),
        ("an app", "ask_app_kind"),
        ("apps", "ask_app_kind"),
        ("whole device", "ask_device_action"),
        ("whole computer", "ask_device_action"),
        ("entire computer", "ask_device_action"),
        ("my Mac", "ask_device_action"),
        ("computer", "ask_device_action"),
    ] {
        walk(&mut at_target(), &[(said, opens)]);
    }
    for (said, opens) in [("custom rule", "speak_custom"), ("policy pack", "pick_topic"), ("pack", "pick_topic")] {
        walk(&mut at_target(), &[("websites", "ask_website_kind"), (said, opens)]);
    }
    let mut pack = Thread::open();
    pack.say("turn on the gaming pack");
    assert!(pack.saved().iter().any(|r| r.id == "pack-games" && r.enabled), "{:?}", pack.saved());

    let explained = Thread::open().say("what is a policy pack");
    assert!(explained.contains("Topic-Detected Websites"), "{explained}");
    println!("the old spoken words still reach the right rung: ok");
}

/// AC-010: "topic values are title case block packs and allow packs never say blocked"
#[test]
fn topic_values_are_title_case_block_packs_and_allow_packs_never_say_blocked() {
    let _lock = serial();
    let mut thread = at_target();
    walk(&mut thread, &[("websites", "ask_website_kind"), ("topic-detected websites", "pick_topic")]);
    let offered = labels(&thread);
    let blocks: Vec<&str> = POLICY_PACKS.iter().filter(|p| p.kind == PackKind::Block).map(|p| p.display_name()).collect();
    assert_eq!(offered.len(), blocks.len() + 1);
    assert_eq!(offered[..blocks.len()], blocks);
    assert!(offered.len() <= 12, "{} options", offered.len());
    for label in &blocks {
        assert!(label.chars().next().unwrap().is_uppercase(), "{label} is not Title Case");
    }
    for allow in POLICY_PACKS.iter().filter(|p| p.kind != PackKind::Block) {
        assert!(!offered.contains(&allow.display_name().to_string()), "allow pack {} is offered as a topic", allow.display_name());
    }
    walk(&mut thread, &[(blocks[0], "ask_schedule")]);

    for text in ["Allow education sites", "enable work sites"] {
        let mut allow = Thread::open();
        let reply = allow.say(text);
        assert!(!reply.to_lowercase().contains("block"), "{text}: {reply}");
        assert!(allow.saved().iter().any(|r| r.id.starts_with("pack-") && r.enabled), "{text} turned nothing on");
    }
    println!("topic values are title case block packs and allow packs never say blocked: ok");
}

/// AC-011: "time based rules never ask about usage"
#[test]
fn time_based_rules_never_ask_about_usage() {
    let _lock = serial();
    let usage = ["ask_usage_kind", "ask_time_limit", "ask_session_limit"];
    let tails = [
        vec![("one-time schedule", "ask_one_time_length"), ("2 hours", "rule_applied")],
        vec![("always on schedule", "rule_applied")],
        vec![("routine schedule", "ask_routine_hours"), ("weekdays 9 AM to 5 PM", "rule_applied")],
        vec![("pomodoro schedule", "ask_pomodoro"), ("classic pomodoro", "rule_applied")],
    ];
    for tail in tails {
        let mut thread = at_target();
        let mut steps = TO_SCHEDULE.to_vec();
        steps.push(("time based", "ask_time_kind"));
        steps.extend(tail);
        for (said, opens) in steps {
            let mut reply = thread.say(said);
            if opens == "rule_applied" {
                reply = settle(&mut thread, reply);
            }
            let open = thread.open_node().unwrap_or_default();
            assert_eq!(open, opens, "after `{said}` ({reply})");
            assert!(!usage.contains(&open.as_str()), "{said} asked a usage question");
            let lower = reply.to_lowercase();
            assert!(!lower.contains("usage") && !lower.contains("session"), "{said}: {reply}");
        }
        assert_eq!(last_rule(&thread).schedule.usage_based, None);
    }
    walk(&mut at_target(), &[("whole device", "ask_device_action"), ("restart", "ask_time_kind"), ("always on schedule", "rule_applied")]);
    println!("time based rules never ask about usage: ok");
}

/// AC-012: "a direct command or a deeper spoken answer skips the rungs it already fills"
#[test]
fn a_direct_command_or_a_deeper_spoken_answer_skips_the_rungs_it_already_fills() {
    let _lock = serial();
    let mut direct = Thread::open();
    let reply = direct.say("Block YouTube for an hour");
    assert!(reply.starts_with("Blocked"), "{reply}");
    assert_eq!(direct.saved().len(), 1);
    assert_eq!(direct.open_node().as_deref(), Some("rule_applied"));

    walk(&mut at_target(), &[("specific websites", "pick_site")]);
    walk(&mut at_target(), &[("lock screen", "ask_time_kind")]);
    let mut named = at_target();
    walk(&mut named, &[("websites", "ask_website_kind")]);
    assert_eq!(named.say("Reddit"), spec::node_say("ask_schedule", &[("target", "Reddit")]), "a site named at the kind question skips to the schedule");
    walk(&mut named, &[("one hour", "rule_applied")]);
    assert_eq!(named.saved().len(), 1, "the site named at the kind question is kept for the length");
    let mut full = at_target();
    full.say("websites");
    full.say("YouTube for two hours");
    settle(&mut full, String::new());
    assert_eq!(full.saved().len(), 1, "a whole request at the kind question makes the rule");
    let mut length = at_target();
    walk(&mut length, &TO_SCHEDULE);
    walk(&mut length, &[("one hour", "rule_applied")]);
    assert_eq!(length.saved().len(), 1);
    println!("a direct command or a deeper spoken answer skips the rungs it already fills: ok");
}

// AC-013 to AC-018: the value rungs. Each check lives in value_flows.rs to keep this file short.

/// AC-013: "a whole device rule saves with no penalty"
#[test]
fn a_whole_device_rule_saves_with_no_penalty() { crate::value_flows::a_whole_device_rule_saves_with_no_penalty() }

/// AC-014: "allow only rules save the allowed list and never say blocked"
#[test]
fn allow_only_rules_save_the_allowed_list_and_never_say_blocked() { crate::value_flows::allow_only_rules_save_the_allowed_list_and_never_say_blocked() }

/// AC-015: "a routine preset saves the right days and window"
#[test]
fn a_routine_preset_saves_the_right_days_and_window() { crate::value_flows::a_routine_preset_saves_the_right_days_and_window() }

/// AC-016: "usage limits save minutes or sessions per day"
#[test]
fn usage_limits_save_minutes_or_sessions_per_day() { crate::value_flows::usage_limits_save_minutes_or_sessions_per_day() }

/// AC-017: "add pass saves an earn pass and a sealed rule refuses it"
#[test]
fn add_pass_saves_an_earn_pass_and_a_sealed_rule_refuses_it() { crate::value_flows::add_pass_saves_an_earn_pass_and_a_sealed_rule_refuses_it() }

/// AC-018: "a new rule is named after its target with no block word"
#[test]
fn a_new_rule_is_named_after_its_target_with_no_block_word() { crate::value_flows::a_new_rule_is_named_after_its_target_with_no_block_word() }
