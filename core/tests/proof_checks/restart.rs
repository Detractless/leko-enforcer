//! AC-002 and AC-003: the Restart Seal opens only after a real reboot that follows the request,
//! and an unknown boot never opens it.

use leko_core::domain::seal_eval::{restart_ready, start_unseal, StartOutcome, UNKNOWN_BOOT};
use leko_core::domain::{allow_edit, gather_passive, EditDecision};
use leko_core::io::clock_mark::{boot_id, boot_id_from};
use leko_core::models::Seal;
use leko_core::store::proof_state::{load_proof_state, proof_state_path, save_proof_state, ProofState};

use crate::{proof_now, sealed, temp_dir, weaken};

fn decision(state: &ProofState, now: &leko_core::domain::ProofNow) -> EditDecision {
    let rule = sealed(Seal::RestartSeal);
    let proof = gather_passive(&rule.id, &rule.seal, state, now);
    allow_edit(&rule, &weaken(), &now.moment, &proof)
}

#[test]
fn a_restart_seal_opens_only_after_a_real_reboot_that_follows_the_request() {
    let rule = sealed(Seal::RestartSeal);
    let fresh = ProofState::default();
    let after_reboot = proof_now("2026-03-02T11:00:00Z", 120, "boot-b");
    assert_eq!(decision(&fresh, &after_reboot), EditDecision::Blocked, "a reboot with no request does nothing");

    // The reboot to boot-b happened before the request, so asking on boot-b needs another reboot.
    let mut early = ProofState::default();
    let asked_late = proof_now("2026-03-02T11:05:00Z", 420, "boot-b");
    assert_eq!(start_unseal(&mut early, &rule.id, &rule.seal, &asked_late), StartOutcome::Started);
    assert_eq!(decision(&early, &proof_now("2026-03-02T11:10:00Z", 720, "boot-b")), EditDecision::Blocked);

    let mut state = ProofState::default();
    let asked = proof_now("2026-03-02T10:00:00Z", 5_000, "boot-a");
    assert_eq!(start_unseal(&mut state, &rule.id, &rule.seal, &asked), StartOutcome::Started);
    let again = proof_now("2026-03-02T10:30:00Z", 6_800, "boot-a");
    assert!(matches!(start_unseal(&mut state, &rule.id, &rule.seal, &again), StartOutcome::AlreadyStarted(_)));
    assert_eq!(state.unseal_requests["rule-1"].uptime_ms, 5_000_000, "a second request keeps the first");

    for (label, now) in [
        ("an hour later", proof_now("2026-03-02T11:00:00Z", 8_600, "boot-a")),
        ("clock 30 days ahead", proof_now("2026-04-01T10:00:00Z", 5_060, "boot-a")),
        ("clock 30 days back", proof_now("2026-01-31T10:00:00Z", 5_060, "boot-a")),
    ] {
        assert_eq!(decision(&state, &now), EditDecision::Blocked, "{label} on the same boot stays sealed");
    }

    // Restarting Leko reloads the proof state from disk on the same boot: still sealed.
    let directory = temp_dir("restart-seal");
    let path = proof_state_path(&directory.join("rules.json"));
    save_proof_state(&path, &state).unwrap();
    let reloaded = load_proof_state(&path).unwrap();
    assert_eq!(decision(&reloaded, &proof_now("2026-03-02T12:00:00Z", 12_200, "boot-a")), EditDecision::Blocked);

    let rebooted = proof_now("2026-03-02T12:05:00Z", 90, "boot-b");
    assert!(restart_ready(&rule.id, &rule.seal, &reloaded, &rebooted));
    assert_eq!(decision(&reloaded, &rebooted), EditDecision::Allowed, "a reboot after the request opens it");
    let wrong_clock = proof_now("2025-01-01T00:00:00Z", 90, "boot-b");
    assert_eq!(decision(&reloaded, &wrong_clock), EditDecision::Allowed, "the wall clock is never read");

    let day_old = proof_now("2026-03-03T12:06:00Z", 86_400 + 60, "boot-b");
    assert_eq!(decision(&reloaded, &day_old), EditDecision::Blocked, "a reboot more than 24 hours old stays sealed");
    let just_inside = proof_now("2026-03-03T12:04:00Z", 86_399, "boot-b");
    assert_eq!(decision(&reloaded, &just_inside), EditDecision::Allowed);

    let other_rule = sealed(Seal::CountdownSeal { wait_seconds: 60, unseal_requested_at: None });
    assert!(!restart_ready(&other_rule.id, &other_rule.seal, &reloaded, &rebooted), "only a restart seal reads this proof");
}

#[test]
fn an_unknown_boot_on_either_side_fails_closed_and_the_real_boot_id_is_stable() {
    let rule = sealed(Seal::RestartSeal);

    let mut unknown_request = ProofState::default();
    let asked_blind = proof_now("2026-03-02T10:00:00Z", 100, UNKNOWN_BOOT);
    assert_eq!(start_unseal(&mut unknown_request, &rule.id, &rule.seal, &asked_blind), StartOutcome::Started);
    assert_eq!(decision(&unknown_request, &proof_now("2026-03-02T11:00:00Z", 60, "boot-b")), EditDecision::Blocked);
    assert_eq!(decision(&unknown_request, &proof_now("2026-03-02T11:00:00Z", 60, UNKNOWN_BOOT)), EditDecision::Blocked);

    // A request stored on an unknown boot could never open, so asking again replaces it.
    let asked_known = proof_now("2026-03-02T10:10:00Z", 700, "boot-a");
    assert_eq!(start_unseal(&mut unknown_request, &rule.id, &rule.seal, &asked_known), StartOutcome::Started);
    assert_eq!(unknown_request.unseal_requests["rule-1"].boot, "boot-a");

    let mut known_request = ProofState::default();
    start_unseal(&mut known_request, &rule.id, &rule.seal, &proof_now("2026-03-02T10:00:00Z", 100, "boot-a"));
    let blind_now = proof_now("2026-03-02T11:00:00Z", 60, UNKNOWN_BOOT);
    assert_eq!(decision(&known_request, &blind_now), EditDecision::Blocked, "an unreadable boot now never opens it");
    assert_eq!(decision(&known_request, &proof_now("2026-03-02T11:00:00Z", 60, "")), EditDecision::Blocked);

    assert_eq!(boot_id_from(Some("ABC-123".into()), Some((1_700_000_000, 5))), "ABC-123");
    assert_eq!(boot_id_from(None, Some((1_700_000_000, 5))), "boottime-1700000000-5", "falls back to kern.boottime");
    assert_eq!(boot_id_from(None, None), UNKNOWN_BOOT);

    let first = boot_id();
    let second = boot_id();
    assert_ne!(first, UNKNOWN_BOOT, "the real boot id is readable on this Mac");
    assert!(!first.is_empty());
    assert_eq!(first, second, "the boot id is the same across two reads in one boot");
}
