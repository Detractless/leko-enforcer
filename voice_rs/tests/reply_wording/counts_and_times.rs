//! Counts, focus time, refused passes and clock days, spoken through the real turn path.

use std::collections::HashMap;
use std::path::Path;

use chrono::{DateTime, Utc};
use leko_core::enforcement::browser_guard::{event_line, GuardEvent, GuardEventKind};
use leko_core::models::{Pass, PassCap, PassLength, PassRequirement, Seal};
use leko_core::services::{pass_state_path, save_pass_state, save_usage_state, usage_state_path, PassStateFile, RuleUsage, StoredPass, UsageStateFile};
use leko_core::TechnologyManagementRule;
use leko_voice::dialog::spec::spec_wording::clock_words::clock_with_day;
use leko_voice::dialog::spec::spec_wording::counts::focus_time;
use leko_voice::seal_gate::pass_grant::refused_reply;
use leko_voice::turn_context::execute_core_command;

use crate::scripted_thread::{config_root, serial, site_rule, start_now, Thread};

fn sealed(wait_seconds: u64) -> TechnologyManagementRule {
    let mut rule = site_rule("yt", "Block YouTube", &["youtube.com"], true);
    rule.seal = Seal::CountdownSeal { wait_seconds, unseal_requested_at: None };
    rule
}

fn passes_file(thread: &Thread, count: usize) {
    let passes: HashMap<String, StoredPass> = (0..count)
        .map(|i| {
            let pass = StoredPass {
                rule_id: format!("r{i}"),
                requirement: "countdown_pass".into(),
                earned_at: "2026-12-10T14:00:00Z".into(),
                window_key: "2026-12-10".into(),
                used_in_window: 1,
            };
            (format!("r{i}"), pass)
        })
        .collect();
    save_pass_state(&pass_state_path(&thread.rules), &PassStateFile { version: 1, passes }).unwrap();
}

/// AC-013: one minute, one second and one recorded pass are singular; two are plural.
pub fn check_counts() {
    let _guard = serial();
    config_root();
    for (wait, unit) in [(60, "1 minute"), (120, "2 minutes")] {
        let mut thread = Thread::with(vec![sealed(wait)]);
        let refused = thread.say("Delete the YouTube rule");
        assert!(refused.contains(&format!("wait {unit}.")), "{refused:?}");
        let started = thread.say("Start unlock for Block YouTube");
        assert!(started.contains(&format!("It opens in {unit}.")), "{started:?}");
        let running = thread.say("Delete the YouTube rule");
        assert!(running.contains(unit) && !running.contains("1 minutes"), "{running:?}");
    }
    for (count, said) in [(1, "You have 1 recorded pass."), (2, "You have 2 recorded passes.")] {
        let thread = Thread::with(vec![sealed(60)]);
        passes_file(&thread, count);
        let reply = execute_core_command("inspect_state", "how many passes do i have", &thread.rules, Path::new(""));
        assert_eq!(reply.as_deref(), Some(said));
    }
    let warn = |seconds_left| GuardEvent {
        id: 1,
        at_ms: 0,
        kind: GuardEventKind::Warning,
        bundle_id: "com.apple.Safari".into(),
        name: "Safari".into(),
        seconds_left,
    };
    assert!(event_line(&warn(1)).contains("close in 1 second unless"), "{}", event_line(&warn(1)));
    assert!(event_line(&warn(5)).contains("close in 5 seconds unless"));
}

fn usage_with(thread: &Thread, engagement_seconds: u64) {
    let entry = RuleUsage { rule_id: "yt".into(), period_key: "2026-12-10".into(), engagement_seconds, ..RuleUsage::default() };
    let usage = UsageStateFile { version: 1, rules: HashMap::from([("yt".to_string(), entry)]) };
    save_usage_state(&usage_state_path(&thread.rules), &usage).unwrap();
}

fn earn(requirement: PassRequirement, cap: PassCap) -> TechnologyManagementRule {
    let mut rule = site_rule("yt", "Block YouTube", &["youtube.com"], true);
    rule.pass = Pass::EarnPass { requirement, length: PassLength::TimedPass { minutes: 10 }, cap };
    rule
}

/// AC-014: focus time is spoken in minutes, and seconds only when under a minute.
pub fn check_focus_time() {
    let _guard = serial();
    config_root();
    assert_eq!(focus_time(1500), "25 minutes");
    assert_eq!(focus_time(90), "1 minute 30 seconds");
    assert_eq!(focus_time(45), "45 seconds");
    let requirement = PassRequirement::EngagementPass { targets: vec![], required_seconds: 1500 };
    let mut thread = Thread::with(vec![earn(requirement, PassCap::UnlimitedPasses)]);
    usage_with(&thread, 300);
    let reply = thread.say("Give me a pass for YouTube");
    assert!(reply.contains("25 minutes of focus") && reply.contains("5 minutes so far"), "{reply:?}");
    assert!(!reply.contains("focus seconds"), "{reply:?}");
}

/// AC-015: a refused pass is said in plain words, and the core error stays out of speech.
pub fn check_refused_pass() {
    let _guard = serial();
    config_root();
    let none = refused_reply("Block YouTube", "invalid input: this rule has no pass");
    let cap = refused_reply("Block YouTube", "invalid input: the pass cap was reached");
    let other = refused_reply("Block YouTube", "invalid input: sqrt(7) exploded");
    assert!(none.contains("no pass"), "{none:?}");
    assert!(cap.contains("used all its passes"), "{cap:?}");
    assert!(other.contains("couldn't give a pass"), "{other:?}");
    for reply in [&none, &cap, &other] {
        assert!(!reply.contains("invalid input") && !reply.contains("exploded"), "{reply:?}");
    }
    assert!(none != cap && cap != other && none != other);
    // Through a turn: the first pass is recorded, the second hits the cap.
    let rule = earn(PassRequirement::CountdownPass { wait_seconds: 0 }, PassCap::LimitedPasses { max_per_window: 1 });
    let mut thread = Thread::with(vec![rule]);
    assert_eq!(thread.say("Give me a pass for YouTube"), "Recorded a pass for Block YouTube.");
    let second = thread.say("Give me a pass for YouTube");
    assert!(second.contains("has used all its passes for now."), "{second:?}");
    assert!(!second.contains("invalid input"), "{second:?}");
}

fn utc(text: &str) -> DateTime<Utc> {
    DateTime::parse_from_rfc3339(text).unwrap().with_timezone(&Utc)
}

/// AC-016: a time after midnight says tomorrow, a later day names the day, today is unchanged.
pub fn check_tomorrow() {
    let _guard = serial();
    config_root();
    let now = start_now();
    assert_eq!(clock_with_day(utc("2026-12-10T23:30:00Z"), &now), "11:30 PM");
    assert_eq!(clock_with_day(utc("2026-12-11T00:15:00Z"), &now), "tomorrow at 12:15 AM");
    assert_eq!(clock_with_day(utc("2026-12-11T00:00:00Z"), &now), "tomorrow at 12:00 AM");
    assert_eq!(clock_with_day(utc("2026-12-14T09:00:00Z"), &now), "Monday at 9:00 AM");
    let mut thread = Thread::open();
    let reply = thread.say("Block YouTube for 10 hours");
    assert!(reply.contains("until tomorrow at 12:42 AM"), "{reply:?}");
}
