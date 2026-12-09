use leko_core::domain::seal_eval::{countdown_state, start_unseal, CountdownState, StartOutcome};
use leko_core::domain::{allow_edit, apply_due_queued_edits, gather_passive, EditDecision};
use leko_core::models::{QueuedEdit, Seal};
use leko_core::store::proof_state::ProofState;

use crate::{at, proof_now, sealed, weaken};

fn countdown(wait_seconds: u64) -> Seal {
    Seal::CountdownSeal { wait_seconds, unseal_requested_at: None }
}

fn decision(rule: &leko_core::TechnologyManagementRule, state: &ProofState, now: &leko_core::domain::ProofNow) -> EditDecision {
    let proof = gather_passive(&rule.id, &rule.seal, state, now);
    allow_edit(rule, &weaken(), &now.moment, &proof)
}

#[test]
fn countdown_unlocks_only_after_the_stored_start_plus_wait_and_expires_after_a_day() {
    let rule = sealed(countdown(3_600));
    let mut state = ProofState::default();

    let before = proof_now("2026-03-02T10:00:00Z", 1_000, "boot-a");
    assert_eq!(decision(&rule, &state, &before), EditDecision::Blocked, "no request yet");
    assert_eq!(start_unseal(&mut state, &rule.id, &rule.seal, &before), StartOutcome::Started);
    let stored = state.unseal_requests.get("rule-1").cloned().unwrap();
    assert_eq!(stored.wall_utc, "2026-03-02T10:00:00+00:00");
    assert_eq!(stored.uptime_ms, 1_000_000);

    let half = proof_now("2026-03-02T10:30:00Z", 2_800, "boot-a");
    assert_eq!(decision(&rule, &state, &half), EditDecision::Blocked);
    assert_eq!(
        countdown_state(Some(&stored), 3_600, &half),
        CountdownState::Waiting { remaining_seconds: 1_800 }
    );

    let due = proof_now("2026-03-02T11:00:00Z", 4_600, "boot-a");
    assert_eq!(decision(&rule, &state, &due), EditDecision::Allowed);

    let end_of_day = proof_now("2026-03-03T11:00:00Z", 4_600 + 86_400, "boot-a");
    assert_eq!(decision(&rule, &state, &end_of_day), EditDecision::Allowed, "usable for a day after due");
    let expired = proof_now("2026-03-03T11:00:01Z", 4_601 + 86_400, "boot-a");
    assert_eq!(countdown_state(Some(&stored), 3_600, &expired), CountdownState::Expired);
    assert_eq!(decision(&rule, &state, &expired), EditDecision::Blocked);

    assert_eq!(start_unseal(&mut state, &rule.id, &rule.seal, &expired), StartOutcome::Started, "a new request after expiry");
    assert_eq!(decision(&rule, &state, &expired), EditDecision::Blocked, "the new wait starts over");

    let legacy = sealed(Seal::CountdownSeal { wait_seconds: 60, unseal_requested_at: Some("2020-01-01T00:00:00Z".into()) });
    assert_eq!(decision(&legacy, &ProofState::default(), &due), EditDecision::Blocked, "the rule's own field is not trusted");

    let plain = sealed(Seal::NoSeal);
    assert_eq!(start_unseal(&mut state, &plain.id, &plain.seal, &due), StartOutcome::NoCountdown);
}

fn queued(edits: Vec<QueuedEdit>) -> Seal {
    Seal::QueuedDelaySeal { delay_seconds: 60, pending_edits: edits }
}

fn edit(key: &str, value: &str, requested_at: &str, cancelled: bool) -> QueuedEdit {
    QueuedEdit { key: key.into(), value: value.into(), requested_at: requested_at.into(), cancelled }
}

#[test]
fn only_the_matching_due_queued_edit_lands_and_the_tick_applies_it() {
    let rule = sealed(queued(vec![
        edit("enabled", "false", "2026-03-02T10:00:00Z", false),
        edit("name", "\"Later\"", "2026-03-02T10:01:00Z", false),
        edit("name", "\"Cancelled\"", "2026-03-02T09:00:00Z", true),
    ]));
    let tick = at("2026-03-02T10:01:30Z");
    assert_eq!(
        allow_edit(&rule, &weaken(), &tick, &Default::default()),
        EditDecision::Queued,
        "a due edit never opens another weakening"
    );

    let mut rules = vec![rule];
    let applied = apply_due_queued_edits(&mut rules, &tick, "2026-03-02T10:01:30Z");
    assert_eq!(applied.len(), 1);
    assert_eq!(applied[0].key, "enabled");
    assert!(!rules[0].enabled);
    assert_eq!(rules[0].name, "Study", "the edit that is not due yet waits and a cancelled one never lands");
    assert!(rules[0].penalty.is_some(), "a due pause changes nothing else");
    let Seal::QueuedDelaySeal { pending_edits, .. } = &rules[0].seal else { panic!("seal kept") };
    assert_eq!(pending_edits.len(), 2, "the applied edit is removed");

    let again = apply_due_queued_edits(&mut rules, &tick, "2026-03-02T10:01:30Z");
    assert!(again.is_empty(), "an edit lands once");

    let later = at("2026-03-02T10:02:00Z");
    let applied = apply_due_queued_edits(&mut rules, &later, "2026-03-02T10:02:00Z");
    assert_eq!(applied.len(), 1);
    assert_eq!(rules[0].name, "Later");

    let mut doomed = vec![sealed(queued(vec![edit("rule", "true", "2026-03-02T10:00:00Z", false)]))];
    assert_eq!(apply_due_queued_edits(&mut doomed, &later, "2026-03-02T10:02:00Z").len(), 1);
    assert!(doomed.is_empty(), "a due delete removes the rule");

    let mut broken = vec![sealed(queued(vec![edit("target", "\"not a target\"", "2026-03-02T10:00:00Z", false)]))];
    assert!(apply_due_queued_edits(&mut broken, &later, "2026-03-02T10:02:00Z").is_empty());
    assert_eq!(broken[0].target, sealed(Seal::NoSeal).target, "an invalid edit is dropped, never half applied");
}

/// Earned pass and pass wait checks, kept beside the delay checks.
mod passes {
    use chrono_tz::UTC;
    use leko_core::domain::{pass_active, PassState};
    use leko_core::services::{wait_for_requirement, RecordingSleeper, Sleeper};
    use leko_core::models::{
        Pass, PassCap, PassLength, PassRequirement, Penalty, Schedule, Seal, Target,
        TechnologyManagementRule,
    };
    use leko_core::Moment;

    fn with_pass(pass: Pass) -> TechnologyManagementRule {
        TechnologyManagementRule {
            id: "rule-1".into(),
            name: "Study".into(),
            enabled: true,
            target: Target::SpecificApps { apps: vec!["a".into()] },
            schedule: Schedule::default(),
            penalty: Some(Penalty::ForceClosePenalty),
            pass,
            seal: Seal::default(),
            created_at: "2026-01-01T00:00:00Z".into(),
            updated_at: "2026-01-01T00:00:00Z".into(),
        }
    }

    fn earn(length: PassLength, cap: PassCap) -> Pass {
        Pass::EarnPass {
            requirement: PassRequirement::PhysicalPass,
            length,
            cap,
        }
    }

    #[test]
    fn an_earned_pass_expires_at_its_length_and_respects_its_cap() {
        let timed = earn(PassLength::TimedPass { minutes: 30 }, PassCap::UnlimitedPasses);
        let state = PassState {
            earned_at: Some("2026-01-01T00:00:00Z".into()),
            used_in_window: 0,
            window_key: "2026-01-01".into(),
        };
        let during = Moment::parse("2026-01-01T00:29:00Z", UTC).unwrap();
        let at_end = Moment::parse("2026-01-01T00:30:00Z", UTC).unwrap();
        let before = Moment::parse("2025-12-31T23:59:00Z", UTC).unwrap();
        assert!(pass_active(&timed, &state, &during));
        assert!(!pass_active(&timed, &state, &at_end));
        assert!(!pass_active(&timed, &state, &before));
        assert!(!pass_active(&Pass::NoPass, &state, &during));

        let no_earn = PassState { earned_at: None, ..state.clone() };
        assert!(!pass_active(&timed, &no_earn, &during));

        let capped = earn(
            PassLength::TimedPass { minutes: 30 },
            PassCap::LimitedPasses { max_per_window: 2 },
        );
        let at_cap = PassState { used_in_window: 3, ..state.clone() };
        assert!(!pass_active(&capped, &at_cap, &during));
        assert!(pass_active(&capped, &state, &during));
        let fresh_window = PassState { window_key: "2025-12-31".into(), used_in_window: 9, ..state.clone() };
        assert!(pass_active(&capped, &fresh_window, &during));

        let rest = earn(PassLength::RestOfDayPass, PassCap::UnlimitedPasses);
        let evening = Moment::parse("2026-01-01T23:00:00Z", UTC).unwrap();
        let next_day = Moment::parse("2026-01-02T00:00:00Z", UTC).unwrap();
        assert!(pass_active(&rest, &state, &evening));
        assert!(!pass_active(&rest, &state, &next_day));

        let rule = with_pass(timed.clone());
        let before_json = serde_json::to_string(&rule).unwrap();
        let _ = pass_active(&rule.pass, &state, &during);
        assert_eq!(serde_json::to_string(&rule).unwrap(), before_json);
    }

    #[test]
    fn countdown_wait_is_enforced_with_an_injected_sleeper() {
        let requirement = PassRequirement::CountdownPass { wait_seconds: 5 };
        let mut sleeper = RecordingSleeper::default();
        wait_for_requirement(&requirement, &mut sleeper).unwrap();
        assert_eq!(sleeper.waited, vec![5000]);
        assert_eq!(sleeper.waited_ms(), 5000);

        let mut immediate = RecordingSleeper::default();
        wait_for_requirement(&PassRequirement::TypingPass, &mut immediate).unwrap();
        assert!(immediate.waited.is_empty());
    }

    #[test]
    fn engagement_pass_grants_after_required_focus_duration() {
        use leko_core::services::{
            advance_rule_usage, record_pass, reset_engagement, PassStateFile, UsageStateFile,
        };
        let rule = with_pass(Pass::EarnPass {
            requirement: PassRequirement::EngagementPass {
                targets: vec!["com.example.Reader".into()],
                required_seconds: 60,
            },
            length: PassLength::TimedPass { minutes: 10 },
            cap: PassCap::LimitedPasses { max_per_window: 1 },
        });
        let mut usage = UsageStateFile::default();
        let mut passes = PassStateFile::default();
        let t0 = Moment::parse("2026-01-01T12:00:00Z", UTC).unwrap();
        let t1 = Moment::parse("2026-01-01T12:00:40Z", UTC).unwrap();
        let t2 = Moment::parse("2026-01-01T12:01:05Z", UTC).unwrap();

        assert!(!advance_rule_usage(&mut usage, &rule, &t0, false, true, false, 5, 300).grant_engagement_pass);
        assert!(!advance_rule_usage(&mut usage, &rule, &t1, false, true, false, 5, 300).grant_engagement_pass);
        assert!(advance_rule_usage(&mut usage, &rule, &t2, false, true, false, 5, 300).grant_engagement_pass);

        record_pass(&mut passes, &rule, &t2, "2026-01-01".into()).unwrap();
        reset_engagement(&mut usage, &rule.id);
        let domain_pass = leko_core::services::domain_state(&passes, &rule.id);
        assert!(pass_active(&rule.pass, &domain_pass, &t2));
        assert!(record_pass(&mut passes, &rule, &t2, "2026-01-01".into()).is_err());
    }
}
