//! Talk tests for the values at the bottom of the ladder: whole device, allow-only, routine,
//! usage limits, add pass and the names new rules get.

use leko_core::models::{
    DeviceAction, PackKind, Pass, PassCap, PassLength, PassRequirement, Penalty, Period, Seal, Target, TimeBasedSchedule, UsageLimit,
    Window, POLICY_PACKS,
};
use leko_voice::dialog::spec;

use crate::guided_flows::scripted_thread::{serial, Thread};
use crate::guided_flows::{at_target, labels, last_rule, settle, walk, TO_SCHEDULE};

/// The AC-013 check; its test is in guided_flows.rs, the file the contract names.
pub fn a_whole_device_rule_saves_with_no_penalty() {
    let _lock = serial();
    let actions = [("lock screen", DeviceAction::LockScreen), ("log off", DeviceAction::Logoff), ("restart", DeviceAction::Restart), ("shut down", DeviceAction::Shutdown)];
    for (said, action) in actions {
        let mut thread = at_target();
        walk(&mut thread, &[("whole device", "ask_device_action"), (said, "ask_time_kind"), ("always on schedule", "rule_applied")]);
        let rule = last_rule(&thread);
        assert_eq!(rule.target, Target::WholeDevice { action });
        assert_eq!(rule.penalty, None, "{said}");
        assert_eq!(rule.schedule.time_based, TimeBasedSchedule::AlwaysOnSchedule);
    }
    println!("a whole device rule saves with no penalty: ok");
}

/// The AC-014 check; its test is in guided_flows.rs.
pub fn allow_only_rules_save_the_allowed_list_and_never_say_blocked() {
    let _lock = serial();
    let mut sites = at_target();
    walk(&mut sites, &[("websites", "ask_website_kind"), ("allow-only websites", "pick_site"), ("Reddit", "ask_schedule")]);
    let reply = sites.say("one hour");
    let reply = settle(&mut sites, reply);
    assert!(!reply.to_lowercase().contains("block"), "{reply}");
    match last_rule(&sites).target {
        Target::AllowOnlyWebsites { allowed_sites, .. } => assert_eq!(allowed_sites, ["reddit.com"]),
        other => panic!("not allow-only websites: {other:?}"),
    }
    let mut apps = at_target();
    walk(&mut apps, &[("apps", "ask_app_kind"), ("allow-only apps", "pick_app"), ("Steam", "ask_schedule")]);
    let reply = apps.say("one hour");
    let reply = settle(&mut apps, reply);
    assert!(!reply.to_lowercase().contains("block"), "{reply}");
    match last_rule(&apps).target {
        Target::AllowOnlyApps { allowed_apps } => assert_eq!(allowed_apps, ["com.valvesoftware.steam"]),
        other => panic!("not allow-only apps: {other:?}"),
    }
    println!("allow only rules save the allowed list and never say blocked: ok");
}

/// The thread at the routine question for Reddit.
fn at_routine() -> Thread {
    let mut thread = at_target();
    walk(&mut thread, &TO_SCHEDULE);
    walk(&mut thread, &[("time based", "ask_time_kind"), ("routine schedule", "ask_routine_hours")]);
    thread
}

/// The AC-015 check; its test is in guided_flows.rs.
pub fn a_routine_preset_saves_the_right_days_and_window() {
    let _lock = serial();
    let window = vec![Window { start_minute: 540, end_minute: 1020 }];
    let routine = |days: Vec<u32>| TimeBasedSchedule::RoutineSchedule { days, windows: window.clone() };
    let mut weekdays = at_routine();
    let reply = weekdays.pick(Some("ask_routine_hours"), "Weekdays 9 AM to 5 PM").expect("open");
    settle(&mut weekdays, reply);
    assert_eq!(last_rule(&weekdays).schedule.time_based, routine(vec![1, 2, 3, 4, 5]));
    let mut every = at_routine();
    let reply = every.pick(Some("ask_routine_hours"), "Every Day 9 AM to 5 PM").expect("open");
    settle(&mut every, reply);
    assert_eq!(last_rule(&every).schedule.time_based, routine((1..=7).collect()));
    let mut typed = at_routine();
    let reply = typed.say("weekdays 9 AM to 5 PM");
    settle(&mut typed, reply);
    assert_eq!(last_rule(&typed).schedule.time_based, routine(vec![1, 2, 3, 4, 5]));

    let mut bad = at_routine();
    assert_eq!(bad.say("weekends from noon"), spec::say("errors.ask_routine_again", &[]));
    assert_eq!(bad.open_node().as_deref(), Some("ask_routine_hours"));
    assert!(bad.saved().is_empty(), "unreadable text saves nothing");
    println!("a routine preset saves the right days and window: ok");
}

/// The thread at the usage kind question for Steam, then the limit question `limit` asks.
fn at_limit(limit: &str, node: &str) -> Thread {
    let mut thread = at_target();
    walk(&mut thread, &[("apps", "ask_app_kind"), ("specific apps", "pick_app"), ("Steam", "ask_schedule")]);
    // A usage limit first asks which period it resets over; Daily keeps these limits per day.
    walk(&mut thread, &[("usage based", "ask_usage_kind"), (limit, if limit == "time limit" { "ask_time_period" } else { "ask_session_period" }), ("daily", node)]);
    thread
}

/// The AC-016 check; its test is in guided_flows.rs.
pub fn usage_limits_save_minutes_or_sessions_per_day() {
    let _lock = serial();
    let minutes = |minutes| Some(UsageLimit::TimeLimit { minutes, period: Period::Daily, sharing: Default::default() });
    let sessions = |max_sessions| Some(UsageLimit::SessionLimit { max_sessions, period: Period::Daily });
    for (tap, want) in [("30 minutes a day", 30), ("1 hour a day", 60)] {
        let mut thread = at_limit("time limit", "ask_time_limit");
        let reply = thread.pick(Some("ask_time_limit"), tap).expect("open");
        settle(&mut thread, reply);
        assert_eq!(last_rule(&thread).schedule.usage_based, minutes(want), "{tap}");
    }
    let mut typed = at_limit("time limit", "ask_time_limit");
    let reply = typed.say("45 minutes");
    settle(&mut typed, reply);
    assert_eq!(last_rule(&typed).schedule.usage_based, minutes(45));
    let mut tapped = at_limit("session limit", "ask_session_limit");
    let reply = tapped.pick(Some("ask_session_limit"), "5 a day").expect("open");
    settle(&mut tapped, reply);
    assert_eq!(last_rule(&tapped).schedule.usage_based, sessions(5));
    let mut count = at_limit("session limit", "ask_session_limit");
    let reply = count.say("4");
    settle(&mut count, reply);
    assert_eq!(last_rule(&count).schedule.usage_based, sessions(4));

    let mut zero = at_limit("time limit", "ask_time_limit");
    let reply = zero.say("0 minutes");
    settle(&mut zero, reply);
    assert_eq!(last_rule(&zero).schedule.usage_based, minutes(0));

    for (limit, node, bad) in [
        ("time limit", "ask_time_limit", "-1 minutes"),
        ("time limit", "ask_time_limit", "lots"),
        ("session limit", "ask_session_limit", "0"),
        ("session limit", "ask_session_limit", "lots"),
    ] {
        let mut thread = at_limit(limit, node);
        assert_eq!(thread.say(bad), spec::say("errors.ask_amount_again", &[]), "{limit}: {bad}");
        assert_eq!(thread.open_node().as_deref(), Some(node));
        assert!(thread.saved().is_empty(), "{limit}: {bad} saved a rule");
    }
    println!("usage limits save minutes or sessions per day: ok");
}

/// A thread whose Reddit rule was just applied, with "Add Seal" and "Add Pass" on the card.
fn at_applied() -> Thread {
    let mut thread = at_target();
    walk(&mut thread, &TO_SCHEDULE);
    walk(&mut thread, &[("one hour", "rule_applied")]);
    thread
}

/// The AC-017 check; its test is in guided_flows.rs.
pub fn add_pass_saves_an_earn_pass_and_a_sealed_rule_refuses_it() {
    let _lock = serial();
    let mut thread = at_applied();
    thread.pick(Some("rule_applied"), "Add Pass").expect("open");
    assert_eq!(thread.open_node().as_deref(), Some("ask_pass_kind"));
    assert_eq!(labels(&thread), ["Countdown Pass", "Typing Pass", "Physical Pass", "Mental Pass"]);
    let reply = thread.say("typing pass");
    let name = last_rule(&thread).name;
    assert_eq!(reply, spec::say("pass.added", &[("kind", "Typing Pass"), ("name", &name)]));
    let earn = Pass::EarnPass { requirement: PassRequirement::TypingPass, length: PassLength::TimedPass { minutes: 15 }, cap: PassCap::LimitedPasses { max_per_window: 3 } };
    assert_eq!(last_rule(&thread).pass, earn);

    let mut countdown = at_applied();
    countdown.say("add pass");
    countdown.say("countdown pass");
    assert!(matches!(last_rule(&countdown).pass, Pass::EarnPass { requirement: PassRequirement::CountdownPass { .. }, .. }));

    let mut sealed = at_applied();
    let mut rules = sealed.saved();
    rules[0].seal = Seal::CountdownSeal { wait_seconds: 600, unseal_requested_at: None };
    leko_core::store::atomic::save(&sealed.rules, &leko_core::store::native_json::NativeStore { version: 1, rules }).unwrap();
    let before = std::fs::read(&sealed.rules).unwrap();
    sealed.say("add pass");
    let refused = sealed.say("typing pass");
    assert!(refused.starts_with("The seal blocks"), "{refused}");
    assert_eq!(std::fs::read(&sealed.rules).unwrap(), before, "the sealed rule is unchanged");
    println!("add pass saves an earn pass and a sealed rule refuses it: ok");
}

/// The AC-018 check; its test is in guided_flows.rs. A rule saved in one turn is never asked for a
/// name, so it takes its target's. A guided rule takes the name chosen at the name question, and
/// the numbered default there says nothing of the target.
pub fn a_new_rule_is_named_after_its_target_with_no_block_word() {
    let _lock = serial();
    for (said, name) in [
        ("Block YouTube for an hour", "YouTube"),
        ("Block example.org for an hour", "example.org"),
        ("Block YouTube and Reddit for an hour", "YouTube and Reddit"),
    ] {
        let mut thread = Thread::open();
        thread.say(said);
        let rule = last_rule(&thread);
        assert_eq!(rule.name, name, "{said}");
        assert!(!rule.name.to_lowercase().contains("block"), "{}", rule.name);
        assert_eq!(rule.penalty, Some(Penalty::ForceClosePenalty), "{said}");
    }
    let pack = POLICY_PACKS.iter().find(|p| p.kind == PackKind::Block).unwrap().display_name();
    // A pack rule has no name question either: it keeps its pack's name.
    let cases: Vec<(Vec<&str>, &str)> = vec![
        (vec!["websites", "specific websites", "YouTube", "one hour"], "Rule 001"),
        (vec!["apps", "specific apps", "Steam", "one hour"], "Rule 001"),
        (vec!["websites", "topic-detected websites", pack, "one hour"], pack),
        (vec!["whole device", "shut down", "always on schedule"], "Rule 001"),
    ];
    for (steps, name) in cases {
        let mut thread = at_target();
        for said in &steps {
            let reply = thread.say(said);
            settle(&mut thread, reply);
        }
        let rule = last_rule(&thread);
        assert_eq!(rule.name, name, "{steps:?}");
        assert!(!rule.name.to_lowercase().contains("block"), "{}", rule.name);
        let want = if matches!(rule.target, Target::WholeDevice { .. }) { None } else { Some(Penalty::ForceClosePenalty) };
        assert_eq!(rule.penalty, want, "{steps:?}");
    }
    println!("a new rule is named after its target with no block word: ok");
}
