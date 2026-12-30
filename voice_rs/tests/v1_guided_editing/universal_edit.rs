use leko_core::models::{DeviceAction, Pass, Penalty, Period, Schedule, Seal, Target, TimeBasedSchedule, UsageLimit};
use leko_core::TechnologyManagementRule as Rule;

use crate::{app_rule, site_rule, Thread};

fn rule_of(t: &Thread, id: &str) -> Rule {
    t.saved().into_iter().find(|rule| rule.id == id).unwrap_or_else(|| panic!("{id} is saved"))
}

/// One rule of each type: apps, websites, routine, pomodoro, usage limit, whole device.
fn every_type() -> Thread {
    let mut routine = site_rule("rule-003", "Routine Rule", &["a.com"], Seal::NoSeal);
    routine.schedule = Schedule { time_based: TimeBasedSchedule::RoutineSchedule { days: vec![1], windows: vec![leko_core::models::Window { start_minute: 60, end_minute: 120 }] }, usage_based: None };
    let mut pomodoro = site_rule("rule-004", "Pomodoro Rule", &["b.com"], Seal::NoSeal);
    pomodoro.schedule = Schedule { time_based: TimeBasedSchedule::PomodoroSchedule { work_minutes: 25, break_minutes: 5, cycles: 4, started_at: None }, usage_based: None };
    let mut limit = site_rule("rule-005", "Limit Rule", &["c.com"], Seal::NoSeal);
    limit.schedule = Schedule { time_based: TimeBasedSchedule::AlwaysOnSchedule, usage_based: Some(UsageLimit::TimeLimit { minutes: 30, period: Period::Daily, sharing: Default::default() }) };
    let mut device = site_rule("rule-006", "Device Rule", &[], Seal::NoSeal);
    device.target = Target::WholeDevice { action: DeviceAction::LockScreen };
    device.penalty = None;
    let mut t = Thread::with(vec![
        app_rule("rule-001", "Games", &["com.example.game"]),
        site_rule("rule-002", "News", &["news.com"], Seal::NoSeal),
        routine,
        pomodoro,
        limit,
        device,
    ]);
    t.install(&[("Xcode", "com.apple.dt.Xcode")]);
    t
}

/// AC-004: "Every rule type and the rule name can be edited by a spoken command or in edit mode."
#[test]
fn every_rule_type_and_rename_is_editable() {
    let mut t = every_type();
    // Apps: add one, then the penalty.
    t.say("change Games to add Xcode");
    assert!(matches!(rule_of(&t, "rule-001").target, Target::SpecificApps { apps } if apps.contains(&"com.apple.dt.Xcode".to_string())));
    t.say("change Games penalty to force minimize");
    assert_eq!(rule_of(&t, "rule-001").penalty, Some(Penalty::ForceMinimize));
    // Websites: add a site and set a length.
    t.say("change News to add youtube.com");
    assert!(matches!(rule_of(&t, "rule-002").target, Target::SpecificWebsites { sites } if sites.contains(&"youtube.com".to_string())));
    t.say("change News to 2 hours");
    assert!(matches!(rule_of(&t, "rule-002").schedule.time_based, TimeBasedSchedule::OneTimeSchedule { .. }));
    // Routine, Pomodoro and Usage Limit.
    t.say("change Routine Rule to weekdays 9 to 5");
    let TimeBasedSchedule::RoutineSchedule { days, .. } = rule_of(&t, "rule-003").schedule.time_based else { panic!("routine") };
    assert_eq!(days, vec![1, 2, 3, 4, 5]);
    t.say("change Pomodoro Rule to pomodoro 50 10 3");
    assert!(matches!(rule_of(&t, "rule-004").schedule.time_based, TimeBasedSchedule::PomodoroSchedule { work_minutes: 50, break_minutes: 10, cycles: 3, .. }));
    t.say("set Limit Rule time limit 90 minutes weekly");
    assert_eq!(rule_of(&t, "rule-005").schedule.usage_based, Some(UsageLimit::TimeLimit { minutes: 90, period: Period::Weekly, sharing: Default::default() }));
    // Whole Device: the action.
    t.say("change Device Rule to restart");
    assert!(matches!(rule_of(&t, "rule-006").target, Target::WholeDevice { action: DeviceAction::Restart }));
    // Rename, spoken.
    t.say("rename Games to Play Time");
    assert_eq!(rule_of(&t, "rule-001").name, "Play Time");
    // Edit mode (the pill's edit row action): several edits on one rule, then done.
    let line = r#"{"action":"footer_pick","node":"rules_table","id":"edit:rule-002"}"#;
    assert!(t.pick(line).is_some());
    t.say("call it Headlines");
    assert_eq!(rule_of(&t, "rule-002").name, "Headlines");
    t.say("always on");
    assert_eq!(rule_of(&t, "rule-002").schedule.time_based, TimeBasedSchedule::AlwaysOnSchedule);
    t.say("done");
    assert!(t.ctx.dialog.frame.edit.is_none());
    // The old "only timed rules can be edited" refusal is gone.
    assert!(!std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../core/dialogue/maeve.toml")).unwrap().contains("only_timed"));
    println!("every_rule_type_and_rename_is_editable: ok");
}

/// AC-005: "Every edit, rename included, passes core::allow_edit; a weakening edit on a sealed rule does not land at once."
#[test]
fn every_edit_and_rename_passes_allow_edit() {
    let mut sealed = site_rule("rule-001", "Work Focus", &["news.com"], Seal::CountdownSeal { wait_seconds: 600, unseal_requested_at: None });
    sealed.pass = Pass::NoPass;
    let mut t = Thread::with(vec![sealed.clone()]);
    // Weakening: a shorter schedule, a gentler penalty, a different target, turning it off.
    for said in ["change Work Focus to 1 hour", "change Work Focus penalty to force minimize", "change Work Focus to add youtube.com", "turn off Work Focus"] {
        let reply = t.say(said);
        let after = rule_of(&t, "rule-001");
        assert_eq!((after.target, after.schedule, after.penalty, after.enabled), (sealed.target.clone(), sealed.schedule.clone(), sealed.penalty, true), "{said} must not land on a sealed rule: {reply}");
        assert!(!reply.is_empty());
    }
    // A rename only tightens, so core lets it land.
    t.say("rename Work Focus to Study Time");
    assert_eq!(rule_of(&t, "rule-001").name, "Study Time");

    // The one gate call: applied_edit commits through allow_edit, and nothing in rule_edit calls it.
    let src = |path: &str| std::fs::read_to_string(format!("{}/src/dialog/{path}", env!("CARGO_MANIFEST_DIR"))).unwrap();
    assert_eq!(src("applied_edit.rs").matches("allow_edit(").count(), 1);
    for file in ["build_edit.rs", "edit_turn.rs", "read_edit.rs"] {
        assert_eq!(src(&format!("rule_edit/{file}")).matches("allow_edit(").count(), 0, "{file}");
    }
    // An unsealed rename is gated too: it lands only through the same commit.
    let mut t = Thread::with(vec![site_rule("rule-001", "News", &["news.com"], Seal::NoSeal)]);
    t.say("rename News to Headlines");
    assert_eq!(rule_of(&t, "rule-001").name, "Headlines");
    println!("every_edit_and_rename_passes_allow_edit: ok");
}
