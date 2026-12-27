use leko_core::models::{Pass, PassRequirement, Penalty, Period, Seal, Target, TimeBasedSchedule, UsageLimit, Window};
use leko_core::TechnologyManagementRule as Rule;

use crate::{start_now, Thread};

/// The open question's node, or "-" when none is open.
fn node(t: &Thread) -> String {
    leko_voice::conversation::footer_of(&t.ctx)["node"].as_str().unwrap_or("-").to_string()
}

/// The option ids of the open question.
fn options(t: &Thread) -> Vec<String> {
    let footer = leko_voice::conversation::footer_of(&t.ctx);
    footer["options"].as_array().map(|list| list.iter().filter_map(|o| o["id"].as_str().map(str::to_string)).collect()).unwrap_or_default()
}

/// A new thread with Xcode installed.
fn thread() -> Thread {
    let mut t = Thread::open();
    t.install(&[("Xcode", "com.apple.dt.Xcode")]);
    t
}

/// Walks `steps` from a Reddit rule to the name question, checks nothing is saved yet, then takes the
/// default name and returns the one saved rule.
fn reddit_rule(steps: &[&str]) -> Rule {
    let mut t = thread();
    t.walk(&["make a rule", "websites", "reddit"]);
    t.walk(steps);
    assert_eq!(node(&t), "ask_rule_name", "{steps:?}");
    assert!(t.saved().is_empty(), "nothing is saved before the name: {steps:?}");
    t.say("use default name");
    assert!(t.saved().is_empty(), "the review step still holds the rule: {steps:?}");
    t.say("save rule");
    let rules = t.saved();
    assert_eq!(rules.len(), 1, "{steps:?}");
    rules[0].clone()
}

fn minutes_to_end(rule: &Rule) -> i64 {
    let TimeBasedSchedule::OneTimeSchedule { end_at, .. } = &rule.schedule.time_based else { panic!("not one time: {:?}", rule.schedule) };
    let end = chrono::DateTime::parse_from_rfc3339(end_at).unwrap().with_timezone(&chrono::Utc);
    (end - start_now().moment.utc).num_minutes()
}

fn usage(rule: &Rule) -> UsageLimit {
    rule.schedule.usage_based.clone().expect("a usage limit")
}

/// AC-001: "The guided flow reaches every Target and Schedule sub-option."
#[test]
fn every_target_and_schedule_suboption_is_reachable() {
    // Targets: each kind question offers its sub-options, and each pick reaches the next question.
    let mut t = thread();
    t.say("make a rule");
    assert_eq!(options(&t), ["apps", "websites", "whole_device"]);
    t.say("websites");
    assert_eq!(options(&t), ["specific_websites", "topic_detected_websites", "allow_only_websites", "custom_website_rule"]);
    for (said, next) in [("allow only websites", "pick_site"), ("topic detected websites", "pick_topic"), ("custom website rule", "speak_custom")] {
        let mut t = thread();
        t.walk(&["make a rule", "websites", said]);
        assert_eq!(node(&t), next, "{said}");
    }
    for said in ["specific apps", "allow only apps"] {
        let mut t = thread();
        t.walk(&["make a rule", "apps"]);
        assert_eq!(options(&t), ["specific_apps", "allow_only_apps"]);
        t.say(said);
        assert_eq!(node(&t), "pick_app", "{said}");
    }
    let mut t = thread();
    t.walk(&["make a rule", "whole device"]);
    assert_eq!(options(&t), ["lock_screen", "log_off", "restart", "shut_down"]);
    t.walk(&["log off", "always on", "use default name", "save rule"]);
    assert!(matches!(t.saved()[0].target, Target::WholeDevice { .. }));

    // Schedules: Time-Based and Usage-Based, then every kind under them.
    let mut t = thread();
    t.walk(&["make a rule", "websites", "reddit"]);
    assert_eq!(options(&t), ["time_based", "usage_based"]);
    t.say("time based");
    assert_eq!(options(&t), ["one_time_schedule", "always_on_schedule", "routine_schedule", "pomodoro_schedule"]);

    let by_hours = reddit_rule(&["time based", "one time", "2 hours"]);
    assert_eq!(minutes_to_end(&by_hours), 120);
    let by_clock = reddit_rule(&["time based", "once", "until 6 pm"]);
    assert_eq!(minutes_to_end(&by_clock), 198, "6 PM is 3 hours 18 minutes after 14:42");
    assert_eq!(reddit_rule(&["time based", "always on"]).schedule.time_based, TimeBasedSchedule::AlwaysOnSchedule);
    match reddit_rule(&["time based", "routine", "weekdays 9 to 5"]).schedule.time_based {
        TimeBasedSchedule::RoutineSchedule { days, windows } => {
            assert_eq!(days, vec![1, 2, 3, 4, 5]);
            assert_eq!(windows, vec![Window { start_minute: 540, end_minute: 1020 }]);
        }
        other => panic!("not a routine: {other:?}"),
    }
    let pomodoro = |steps: &[&str]| match reddit_rule(steps).schedule.time_based {
        TimeBasedSchedule::PomodoroSchedule { work_minutes, break_minutes, cycles, .. } => (work_minutes, break_minutes, cycles),
        other => panic!("not a pomodoro: {other:?}"),
    };
    assert_eq!(pomodoro(&["time based", "pomodoro", "classic"]), (25, 5, 4));
    assert_eq!(pomodoro(&["time based", "pomodoro", "long"]), (50, 10, 3));
    assert_eq!(pomodoro(&["time based", "pomodoro", "30 10 2"]), (30, 10, 2));

    for (period, said, minutes, sessions) in [(Period::Daily, "daily", "90 minutes", "3"), (Period::Weekly, "weekly", "600 minutes", "10 sessions"), (Period::Monthly, "monthly", "2000 minutes", "40 sessions")] {
        let time = usage(&reddit_rule(&["usage limit", "time limit", said, minutes]));
        assert!(matches!(time, UsageLimit::TimeLimit { period: p, .. } if p == period), "time {said}: {time:?}");
        let session = usage(&reddit_rule(&["usage limit", "session limit", said, sessions]));
        assert!(matches!(session, UsageLimit::SessionLimit { period: p, .. } if p == period), "session {said}: {session:?}");
    }
    // The saved sentence says the period the user chose.
    let mut t = thread();
    t.walk(&["make a rule", "websites", "reddit", "usage limit", "session limit", "monthly", "3 sessions"]);
    t.say("use default name");
    assert!(t.say("save rule").contains("sessions a month"));
    println!("every_target_and_schedule_suboption_is_reachable: ok");
}

/// AC-002: "Penalty, Seal, Pass and an explicit Rule Name step are offered; no rule is named silently."
#[test]
fn penalty_seal_pass_and_explicit_name_are_offered() {
    // An app rule asks the penalty, then the name, and saves nothing before the name is chosen.
    let mut t = thread();
    t.walk(&["make a rule", "apps", "xcode", "always on"]);
    assert_eq!(node(&t), "ask_penalty");
    assert_eq!(options(&t), ["force_close_penalty", "force_minimize_penalty"]);
    assert!(t.saved().is_empty());
    let ask = t.say("force minimize");
    assert_eq!(node(&t), "ask_rule_name");
    assert_eq!(options(&t), ["use_default_name"], "one button: any other answer is the name");
    assert!(t.saved().is_empty(), "no rule is saved before its name is chosen");
    assert_eq!(ask, "What should I call this rule? Say or type a name, or use Rule 001.", "only the numbered name is offered");
    let footer = leko_voice::conversation::footer_of(&t.ctx);
    assert_eq!(footer["options"][0]["label"], "Use Rule 001", "the button shows the name it gives");
    // The button, by its click and by its own words, saves the numbered name.
    t.pick(r#"{"action":"footer_pick","node":"ask_rule_name","id":"use_default_name"}"#).expect("the pick runs");
    t.say("save rule");
    assert_eq!(t.saved()[0].name, "Rule 001");
    let mut t = thread();
    t.walk(&["make a rule", "apps", "xcode", "always on", "force close", "Use Rule 001", "save rule"]);
    assert_eq!(t.saved()[0].name, "Rule 001");

    // The default name is core's next rule number, even when the file already has a rule.
    let mut t = thread();
    save_one(&mut t);
    t.walk(&["make a rule", "apps", "xcode", "always on", "force minimize"]);
    t.say("use default name");
    assert!(t.say("save rule").contains("Xcode"));
    let rules = t.saved();
    assert_eq!((rules[1].id.as_str(), rules[1].name.as_str()), ("rule-002", "Rule 002"));
    assert_eq!(rules[1].penalty, Some(Penalty::ForceMinimize));

    // A typed name. The name made from the target is no longer a choice: those words are a name.
    let mut t = thread();
    t.walk(&["make a rule", "apps", "xcode", "always on", "force close", "Xcode", "save rule"]);
    assert_eq!((t.saved()[0].name.as_str(), t.saved()[0].penalty), ("Xcode", Some(Penalty::ForceClosePenalty)));
    let mut t = thread();
    t.walk(&["make a rule", "apps", "xcode", "always on", "force close", "call it Deep Work", "save rule"]);
    assert_eq!(t.saved()[0].name, "Deep Work");
    let mut t = thread();
    t.walk(&["make a rule", "apps", "xcode", "always on", "force close", "type a name"]);
    assert!(t.saved().is_empty() && node(&t) == "ask_rule_name", "asking to type a name is not a name");
    t.say("Study Hours");
    t.say("save rule");
    assert_eq!(t.saved()[0].name, "Study Hours");

    // A website rule has no penalty question but still asks for the name.
    let mut t = thread();
    t.walk(&["make a rule", "websites", "reddit", "always on"]);
    assert_eq!(node(&t), "ask_rule_name");
    t.say("rule 001");
    t.say("save rule");
    assert_eq!(t.saved()[0].name, "Rule 001");

    // After the save, Seal and Pass are offered and both work.
    assert_eq!(options(&t), ["seal", "pass", "undo", "show_rules"]);
    t.say("add pass");
    assert_eq!(node(&t), "ask_pass_kind");
    t.say("typing pass");
    assert!(matches!(t.saved()[0].pass, Pass::EarnPass { requirement: PassRequirement::TypingPass, .. }));
    let mut t = thread();
    t.walk(&["make a rule", "websites", "reddit", "always on", "use default name", "save rule", "add seal"]);
    assert_eq!(node(&t), "rule_applied");
    assert_eq!(t.saved()[0].seal, Seal::NoSeal);
    t.say("10 minute countdown");
    assert!(t.ctx.dialog.frame.pending_question.is_none());
    assert_ne!(t.saved()[0].seal, Seal::NoSeal);
    println!("penalty_seal_pass_and_explicit_name_are_offered: ok");
}

fn save_one(t: &mut Thread) {
    crate::save_rules(&t.rules, vec![crate::site_rule("rule-001", "Rule 001", &["news.com"], Seal::NoSeal)]);
}

/// AC-003: "A one-turn shortcut still completes in one turn and shows the populated Rule Form."
#[test]
fn one_turn_shortcut_shows_the_populated_rule_form() {
    let mut t = thread();
    t.say("Block YouTube for 1 hour");
    let rules = t.saved();
    assert_eq!(rules.len(), 1, "one turn saves the rule");
    assert_eq!(minutes_to_end(&rules[0]), 60);
    let form = t.payload().expect("the populated Rule Form")["rule_form"].clone();
    let value = |field: &str| form["fields"].as_array().unwrap().iter().find(|f| f["field"] == field).map(|f| f["value"].as_str().unwrap().to_string());
    assert_eq!(value("name").as_deref(), Some("YouTube"));
    assert!(value("target").unwrap().contains("youtube.com"));
    for field in ["schedule", "penalty", "pass", "seal"] {
        assert!(value(field).is_some(), "the form has {field}");
    }
    // Any field can be tweaked or renamed afterwards.
    t.say("rename it to Study");
    t.say("make it 2 hours");
    assert_eq!((t.saved()[0].name.as_str(), minutes_to_end(&t.saved()[0])), ("Study", 120));

    let mut t = thread();
    t.say("Minimize Xcode weekdays 9 to 5, call it Work Focus");
    let rule = t.saved()[0].clone();
    assert_eq!((rule.name.as_str(), rule.penalty), ("Work Focus", Some(Penalty::ForceMinimize)));
    assert!(matches!(rule.schedule.time_based, TimeBasedSchedule::RoutineSchedule { .. }));
    assert_eq!(t.saved().len(), 1);
    let penalty = t.payload().unwrap()["rule_form"]["fields"].as_array().unwrap().iter().find(|f| f["field"] == "penalty").unwrap()["value"].clone();
    assert!(penalty.as_str().unwrap().contains("Minimize"));
    t.say("name it Study");
    assert_eq!(t.saved()[0].name, "Study");

    // "call it" with no name falls back to the Rule NNN default.
    let mut t = thread();
    t.say("Block reddit for 1 hour, call it");
    assert_eq!(t.saved()[0].name, "Rule 001");
    println!("one_turn_shortcut_shows_the_populated_rule_form: ok");
}
