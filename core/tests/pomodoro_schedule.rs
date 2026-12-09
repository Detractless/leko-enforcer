//! AC-006: Pomodoro phases follow work and break cycles, cross midnight, and only work blocks.

use chrono_tz::America::New_York;
use leko_core::domain::{decide, is_time_active, pomodoro_phase, start_pomodoro, PassState, PomodoroPhase, PomodoroStart, UsageState};
use leko_core::models::{Pass, Penalty, Schedule, Seal, Target, TimeBasedSchedule};
use leko_core::{Moment, TechnologyManagementRule};

fn pomodoro(cycles: u32, started_at: Option<&str>) -> TimeBasedSchedule {
    TimeBasedSchedule::PomodoroSchedule {
        work_minutes: 25,
        break_minutes: 5,
        cycles,
        started_at: started_at.map(str::to_string),
    }
}

/// A New York moment given in UTC, so 04:00Z is 23:00 local the evening before.
fn at(text: &str) -> Moment {
    Moment::parse(text, New_York).unwrap()
}

fn phase(schedule: &TimeBasedSchedule, text: &str) -> PomodoroPhase {
    pomodoro_phase(schedule, &at(text)).unwrap()
}

/// (kind, minutes_left, cycle) for a short comparison.
fn brief(phase: PomodoroPhase) -> (&'static str, u32, u32) {
    match phase {
        PomodoroPhase::NotStarted => ("not started", 0, 0),
        PomodoroPhase::Work { minutes_left, cycle, .. } => ("work", minutes_left, cycle),
        PomodoroPhase::Break { minutes_left, cycle, .. } => ("break", minutes_left, cycle),
        PomodoroPhase::Finished => ("finished", 0, 0),
    }
}

fn rule(schedule: TimeBasedSchedule) -> TechnologyManagementRule {
    TechnologyManagementRule {
        id: "focus".into(),
        name: "Focus".into(),
        enabled: true,
        target: Target::SpecificWebsites { sites: vec!["youtube.com".into()] },
        schedule: Schedule { time_based: schedule, usage_based: None },
        penalty: Some(Penalty::ForceClosePenalty),
        pass: Pass::NoPass,
        seal: Seal::NoSeal,
        created_at: "2026-01-01T00:00:00Z".into(),
        updated_at: "2026-01-01T00:00:00Z".into(),
    }
}

#[test]
fn pomodoro_phases_follow_work_break_cycles_across_midnight() {
    // 23:00 local on 1 January: 4 x 25 minutes of work with 3 x 5 minute breaks ends at 00:55.
    let session = pomodoro(4, Some("2026-01-02T04:00:00Z"));
    let expected = [
        ("2026-01-02T03:59:59Z", ("not started", 0, 0)),
        ("2026-01-02T04:00:00Z", ("work", 25, 1)),
        ("2026-01-02T04:07:00Z", ("work", 18, 1)),
        ("2026-01-02T04:24:59Z", ("work", 1, 1)),
        ("2026-01-02T04:25:00Z", ("break", 5, 1)),
        ("2026-01-02T04:29:59Z", ("break", 1, 1)),
        ("2026-01-02T04:30:00Z", ("work", 25, 2)),
        ("2026-01-02T04:55:00Z", ("break", 5, 2)),
        ("2026-01-02T04:59:59Z", ("break", 1, 2)),
        ("2026-01-02T05:00:00Z", ("work", 25, 3)),
        ("2026-01-02T05:25:00Z", ("break", 5, 3)),
        ("2026-01-02T05:30:00Z", ("work", 25, 4)),
        ("2026-01-02T05:54:59Z", ("work", 1, 4)),
        ("2026-01-02T05:55:00Z", ("finished", 0, 0)),
        ("2026-01-02T06:00:00Z", ("finished", 0, 0)),
        ("2026-01-03T04:00:00Z", ("finished", 0, 0)),
    ];
    for (moment, want) in expected {
        assert_eq!(brief(phase(&session, moment)), want, "at {moment}");
    }
    let mut works = 0;
    let mut breaks = 0;
    let mut last = "";
    for minute in 0..200 {
        let moment = at("2026-01-02T03:50:00Z");
        let shifted = Moment { utc: moment.utc + chrono::Duration::minutes(minute), zone: moment.zone };
        let kind = brief(pomodoro_phase(&session, &shifted).unwrap()).0;
        if kind != last {
            works += (kind == "work") as u32;
            breaks += (kind == "break") as u32;
            last = kind;
        }
    }
    assert_eq!((works, breaks), (4, 3), "N work blocks with N - 1 breaks between them");

    let single = pomodoro(1, Some("2026-01-02T04:00:00Z"));
    assert_eq!(brief(phase(&single, "2026-01-02T04:24:59Z")), ("work", 1, 1));
    assert_eq!(brief(phase(&single, "2026-01-02T04:25:00Z")), ("finished", 0, 0), "one cycle has no break");
    assert_eq!(brief(phase(&pomodoro(4, None), "2026-01-02T04:10:00Z")), ("not started", 0, 0));
    assert_eq!(pomodoro_phase(&TimeBasedSchedule::AlwaysOnSchedule, &at("2026-01-02T04:10:00Z")), None);

    let usage = UsageState { period_key: "2026-01-02".into(), used_minutes: 0, sessions: 0 };
    let pass = PassState { earned_at: None, used_in_window: 0, window_key: "2026-01-02".into() };
    let focus = rule(session.clone());
    for (moment, blocks) in [
        ("2026-01-02T03:59:00Z", false),
        ("2026-01-02T04:10:00Z", true),
        ("2026-01-02T04:26:00Z", false),
        ("2026-01-02T05:05:00Z", true),
        ("2026-01-02T05:56:00Z", false),
    ] {
        assert_eq!(decide(&focus, &at(moment), &usage, &pass).enforced, blocks, "enforcer at {moment}");
        assert_eq!(is_time_active(&session, &at(moment)), blocks);
    }

    let idle = pomodoro(4, None);
    let now = at("2026-01-02T04:00:00Z");
    let PomodoroStart::Started(started) = start_pomodoro(&idle, &now) else { panic!("an idle session starts") };
    assert_eq!(started, pomodoro(4, Some("2026-01-02T04:00:00+00:00")));
    let in_break = at("2026-01-02T04:27:00Z");
    let again = start_pomodoro(&started, &in_break);
    assert!(matches!(again, PomodoroStart::AlreadyRunning(PomodoroPhase::Break { minutes_left: 3, cycle: 1, cycles: 4, .. })));
    let after = at("2026-01-02T06:00:00Z");
    assert!(matches!(start_pomodoro(&started, &after), PomodoroStart::Started(_)), "a finished session starts again");
    assert_eq!(start_pomodoro(&TimeBasedSchedule::AlwaysOnSchedule, &now), PomodoroStart::NotPomodoro);
}
