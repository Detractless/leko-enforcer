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
