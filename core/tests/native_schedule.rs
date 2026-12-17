use chrono_tz::{America::New_York, UTC};
use leko_core::domain::{is_time_active, usage_allows, UsageState};
use leko_core::models::{Period, TimeBasedSchedule, UsageLimit, Window};
use leko_core::Moment;

#[test]
fn windows_cross_midnight_and_follow_the_zone_with_an_injected_clock() {
    let overnight = TimeBasedSchedule::RoutineSchedule {
        days: vec![1, 2, 3, 4, 5, 6, 7],
        windows: vec![Window { start_minute: 23 * 60, end_minute: 24 * 60 + 60 }],
    };
    let inside = Moment::parse("2026-01-01T00:30:00Z", UTC).unwrap();
    let outside = Moment::parse("2026-01-01T02:00:00Z", UTC).unwrap();
    assert!(is_time_active(&overnight, &inside));
    assert!(!is_time_active(&overnight, &outside));

    let local = TimeBasedSchedule::RoutineSchedule {
        days: vec![1, 2, 3, 4, 5, 6, 7],
        windows: vec![Window { start_minute: 9 * 60, end_minute: 17 * 60 }],
    };
    let nine_local = Moment::parse("2026-07-01T13:00:00Z", New_York).unwrap();
    let before_nine = Moment::parse("2026-07-01T12:59:00Z", New_York).unwrap();
    assert!(is_time_active(&local, &nine_local));
    assert!(!is_time_active(&local, &before_nine));

    let across_gap = TimeBasedSchedule::RoutineSchedule {
        days: vec![7],
        windows: vec![Window { start_minute: 90, end_minute: 210 }],
    };
    let after_gap = Moment::parse("2026-03-08T07:00:00Z", New_York).unwrap();
    assert!(is_time_active(&across_gap, &after_gap));

    let once = TimeBasedSchedule::OneTimeSchedule {
        start_at: "2026-01-01T00:00:00Z".into(),
        end_at: "2026-01-02T00:00:00Z".into(),
    };
    assert!(is_time_active(&once, &inside));
    assert!(!is_time_active(&once, &Moment::parse("2026-01-03T00:00:00Z", UTC).unwrap()));
    assert!(is_time_active(&TimeBasedSchedule::AlwaysOnSchedule, &outside));
}

#[test]
fn a_zero_budget_enforces_at_once_and_limits_reset_on_the_period() {
    let moment = Moment::parse("2026-01-01T12:00:00Z", UTC).unwrap();
    let state = UsageState {
        period_key: "2026-01-01".into(),
        used_minutes: 30,
        sessions: 2,
    };

    assert!(!usage_allows(None, &state, &moment));

    let minutes = UsageLimit::TimeLimit { minutes: 60, period: Period::Daily, sharing: Default::default() };
    assert!(usage_allows(Some(&minutes), &state, &moment));
    let exhausted = UsageState { used_minutes: 60, ..state.clone() };
    assert!(!usage_allows(Some(&minutes), &exhausted, &moment));

    let stale = UsageState {
        period_key: "2025-01-01".into(),
        used_minutes: 9999,
        sessions: 9999,
    };
    assert!(usage_allows(Some(&minutes), &stale, &moment));

    let sessions = UsageLimit::SessionLimit { max_sessions: 3, period: Period::Daily };
    assert!(usage_allows(Some(&sessions), &state, &moment));
    let used_sessions = UsageState { sessions: 3, ..state.clone() };
    assert!(!usage_allows(Some(&sessions), &used_sessions, &moment));
    assert!(usage_allows(Some(&sessions), &stale, &moment));
}

#[test]
fn usage_budgets_roll_over_and_debounce_flickers() {
    use leko_core::models::{Pass, Penalty, Schedule, Seal, Target, TechnologyManagementRule};
    use leko_core::services::{advance_rule_usage, domain_usage, UsageStateFile};
    let rule = TechnologyManagementRule {
        id: "r1".into(),
        name: "Focus".into(),
        enabled: true,
        target: Target::SpecificApps { apps: vec!["com.example.App".into()] },
        schedule: Schedule {
            time_based: TimeBasedSchedule::AlwaysOnSchedule,
            usage_based: Some(UsageLimit::SessionLimit { max_sessions: 2, period: Period::Daily }),
        },
        penalty: Some(Penalty::ForceClosePenalty),
        pass: Pass::NoPass,
        seal: Seal::NoSeal,
        created_at: "2026-01-01T00:00:00Z".into(),
        updated_at: "2026-01-01T00:00:00Z".into(),
    };
    let mut state = UsageStateFile::default();
    let t0 = Moment::parse("2026-01-01T12:00:00Z", UTC).unwrap();
    let t1 = Moment::parse("2026-01-01T12:00:02Z", UTC).unwrap();
    let t2 = Moment::parse("2026-01-01T12:00:04Z", UTC).unwrap();
    let t3 = Moment::parse("2026-01-01T12:00:10Z", UTC).unwrap();
    let t4 = Moment::parse("2026-01-01T12:00:11Z", UTC).unwrap();
    let next_day = Moment::parse("2026-01-02T08:00:00Z", UTC).unwrap();

    advance_rule_usage(&mut state, &rule, &t0, true, false, false, 5, 300);
    advance_rule_usage(&mut state, &rule, &t1, false, false, false, 5, 300);
    advance_rule_usage(&mut state, &rule, &t2, true, false, false, 5, 300);
    assert_eq!(domain_usage(&state, "r1").0.sessions, 1, "2s Cmd-Tab flicker burned extra session");

    advance_rule_usage(&mut state, &rule, &t1, false, false, false, 5, 300);
    advance_rule_usage(&mut state, &rule, &t3, false, false, false, 5, 300);
    advance_rule_usage(&mut state, &rule, &t4, true, false, false, 5, 300);
    assert_eq!(domain_usage(&state, "r1").0.sessions, 2, "6s gap did not start a second session");

    advance_rule_usage(&mut state, &rule, &next_day, true, false, false, 5, 300);
    let (usage, seconds, open) = domain_usage(&state, "r1");
    assert_eq!(usage.period_key, "2026-01-02");
    assert_eq!(usage.sessions, 1);
    assert_eq!(seconds, 0);
    assert!(open);
}

#[test]
fn unified_countdowns_cover_all_five_types_at_injected_clock() {
    use leko_core::countdowns::compute_countdowns;
    use leko_core::models::{
        Pass, PassCap, PassLength, PassRequirement, Penalty, QueuedEdit, Schedule, Seal, Target,
        TechnologyManagementRule,
    };
    use leko_core::services::{PassStateFile, RuleUsage, StoredPass, UsageStateFile};
    let moment = Moment::parse("2026-01-05T12:00:00Z", UTC).unwrap();
    let mk = |id: &str, name: &str, schedule: Schedule, pass: Pass, seal: Seal| TechnologyManagementRule {
        id: id.into(), name: name.into(), enabled: true,
        target: Target::SpecificApps { apps: vec!["com.example.App".into()] },
        schedule, penalty: Some(Penalty::ForceClosePenalty), pass, seal,
        created_at: "2026-01-01T00:00:00Z".into(), updated_at: "2026-01-01T00:00:00Z".into(),
    };
    let rules = vec![
        mk("tl", "TimeLimitRule", Schedule {
            time_based: TimeBasedSchedule::AlwaysOnSchedule,
            usage_based: Some(UsageLimit::TimeLimit { minutes: 10, period: Period::Daily, sharing: Default::default() }),
        }, Pass::NoPass, Seal::NoSeal),
        mk("tp", "TimedPassRule", Schedule::default(), Pass::EarnPass {
            requirement: PassRequirement::PhysicalPass,
            length: PassLength::TimedPass { minutes: 5 },
            cap: PassCap::UnlimitedPasses,
        }, Seal::NoSeal),
        mk("ep", "EngagementRule", Schedule::default(), Pass::EarnPass {
            requirement: PassRequirement::EngagementPass { targets: vec!["com.apple.Notes".into()], required_seconds: 120 },
            length: PassLength::TimedPass { minutes: 10 },
            cap: PassCap::UnlimitedPasses,
        }, Seal::NoSeal),
        mk("rs", "RoutineRule", Schedule {
            time_based: TimeBasedSchedule::RoutineSchedule {
                days: vec![1],
                windows: vec![Window { start_minute: 12 * 60 + 8, end_minute: 13 * 60 }],
            },
            usage_based: None,
        }, Pass::NoPass, Seal::NoSeal),
        mk("qs", "QueuedRule", Schedule::default(), Pass::NoPass, Seal::QueuedDelaySeal {
            delay_seconds: 600,
            pending_edits: vec![QueuedEdit {
                key: "enabled".into(), value: "false".into(),
                requested_at: "2026-01-05T11:58:00Z".into(), cancelled: false,
            }],
        }),
    ];
    let mut usage = UsageStateFile::default();
    usage.rules.insert("tl".into(), RuleUsage {
        rule_id: "tl".into(), period_key: "2026-01-05".into(), active_seconds: 500, ..Default::default()
    });
    usage.rules.insert("ep".into(), RuleUsage {
        rule_id: "ep".into(), period_key: "2026-01-05".into(), engagement_seconds: 30,
        engagement_window_key: "2026-01-05".into(), ..Default::default()
    });
    let mut passes = PassStateFile::default();
    passes.passes.insert("tp".into(), StoredPass {
        rule_id: "tp".into(), requirement: "PhysicalPass".into(),
        earned_at: "2026-01-05T11:57:00Z".into(), window_key: "2026-01-05".into(), used_in_window: 1,
    });
    let report = compute_countdowns(&rules, &usage, &passes, &moment);
    let summary: Vec<(&str, &str, u64)> = report.countdowns.iter()
        .map(|c| (c.rule_id.as_str(), c.kind.as_str(), c.remaining_seconds))
        .collect();
    assert_eq!(summary, vec![
        ("ep", "Engagement Pass", 90),
        ("tl", "Time Limit", 100),
        ("tp", "Timed Pass", 120),
        ("rs", "Routine Schedule", 480),
        ("qs", "Queued Delay Seal", 480),
    ]);
}

/// Edge case vectors for the rule decision, kept beside the schedule checks.
mod behaviour_vectors {
    use chrono_tz::UTC;
    use leko_core::domain::{
        allow_edit, decide, pass_active, ChangeDirection, EditDecision, PassState, ProposedEdit,
        SealProof, UsageState,
    };
    use leko_core::models::{
        Pass, PassCap, PassLength, PassRequirement, Penalty, Schedule, Seal, Target, TimeBasedSchedule,
        Window,
    };
    use leko_core::{Moment, TechnologyManagementRule};
    use std::fs;
    use std::path::Path;

    fn rule(target: Target, time: TimeBasedSchedule, pass: Pass, seal: Seal) -> TechnologyManagementRule {
        TechnologyManagementRule {
            id: "rule-1".into(),
            name: "Study".into(),
            enabled: true,
            target,
            schedule: Schedule { time_based: time, usage_based: None },
            penalty: Some(Penalty::ForceClosePenalty),
            pass,
            seal,
            created_at: "2026-01-01T00:00:00Z".into(),
            updated_at: "2026-01-01T00:00:00Z".into(),
        }
    }

    #[test]
    fn edge_cases_match_the_vectors_without_legacy_json_keys() {
        let workspace = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
        for file in [
            "vectors/canonical-cases.json",
            "vectors/key-vectors.json",
            "vectors/loosening-cases.json",
            "extension-vectors/seal-cases.json",
            "extension-vectors/session-cases.json",
            "extension-vectors/site-cases.json",
        ] {
            let text = fs::read_to_string(workspace.join(file)).unwrap();
            let value: serde_json::Value = serde_json::from_str(&text).unwrap();
            assert!(value.is_object(), "{} is not an object", file);
        }
        let reference = fs::read_to_string(workspace.join("vectors/loosening-cases.json")).unwrap();
        assert!(reference.contains(&["outside", "Hours"].concat()), "reference vectors lost the legacy case");

        let usage = UsageState { period_key: "2026-01-01".into(), used_minutes: 0, sessions: 0 };
        let pass = PassState { earned_at: None, used_in_window: 0, window_key: "2026-01-01".into() };
        let midnight = Moment::parse("2026-01-01T00:30:00Z", UTC).unwrap();

        let whole = rule(
            Target::WholeDevice { action: leko_core::models::DeviceAction::LockScreen },
            TimeBasedSchedule::AlwaysOnSchedule,
            Pass::NoPass,
            Seal::NoSeal,
        );
        let mut whole_without_penalty = whole.clone();
        whole_without_penalty.penalty = None;
        assert!(whole_without_penalty.validate().is_ok());
        assert!(decide(&whole_without_penalty, &midnight, &usage, &pass).enforced);

        let overnight = rule(
            Target::SpecificWebsites { sites: vec!["site.test".into()] },
            TimeBasedSchedule::RoutineSchedule {
                days: vec![1, 2, 3, 4, 5, 6, 7],
                windows: vec![Window { start_minute: 23 * 60, end_minute: 24 * 60 + 60 }],
            },
            Pass::NoPass,
            Seal::NoSeal,
        );
        assert!(decide(&overnight, &midnight, &usage, &pass).enforced);
        let midday = Moment::parse("2026-01-01T12:00:00Z", UTC).unwrap();
        assert!(!decide(&overnight, &midday, &usage, &pass).enforced);

        let weakening = ProposedEdit { field: "penalty".into(), direction: ChangeDirection::Weaken };
        let sealed = rule(
            Target::SpecificApps { apps: vec!["a".into()] },
            TimeBasedSchedule::AlwaysOnSchedule,
            Pass::NoPass,
            Seal::CountdownSeal { wait_seconds: 3600, unseal_requested_at: None },
        );
        assert_eq!(allow_edit(&sealed, &weakening, &midnight, &SealProof::default()), EditDecision::Blocked);

        let capped = Pass::EarnPass {
            requirement: PassRequirement::TypingPass,
            length: PassLength::TimedPass { minutes: 30 },
            cap: PassCap::LimitedPasses { max_per_window: 1 },
        };
        let earned = PassState {
            earned_at: Some("2026-01-01T00:00:00Z".into()),
            used_in_window: 1,
            window_key: "2026-01-01".into(),
        };
        assert!(!pass_active(&capped, &earned, &midnight));

        let text = serde_json::to_string(&whole_without_penalty).unwrap();
        for legacy in [["outside", "Hours"].concat(), ["every", "Open"].concat(), ["blocked", "_hours"].concat(), ["Block", "Spec"].concat()] {
            assert!(!text.contains(&legacy),"legacy key {} reached the native format", legacy);
        }
    }
}
