use std::fs;

use leko_core::domain::seal_eval::{countdown_ready, start_unseal, CountdownState, StartOutcome};
use leko_core::models::Seal;
use leko_core::store::proof_state::{load_proof_state, proof_state_path, update_proof_state, ProofState};

use crate::{proof_now, sealed, temp_dir};

#[test]
fn proof_state_saves_atomically_and_a_corrupt_file_refuses_unlocks_without_overwrite() {
    let directory = temp_dir("proof-state");
    let path = proof_state_path(&directory.join("rules.json"));
    assert_eq!(path, directory.join("rules.proof-state.json"));
    assert_eq!(load_proof_state(&path).unwrap(), ProofState::default(), "a missing file means nothing started");

    let rule = sealed(Seal::CountdownSeal { wait_seconds: 600, unseal_requested_at: None });
    let first = proof_now("2026-03-02T10:00:00Z", 50, "boot-a");
    let outcome = update_proof_state(&path, |state| Ok(start_unseal(state, &rule.id, &rule.seal, &first))).unwrap();
    assert_eq!(outcome, StartOutcome::Started);
    assert!(path.exists());
    assert!(!directory.join(".rules.proof-state.json.tmp").exists(), "the temp file is renamed into place");

    let second = proof_now("2026-03-02T10:05:00Z", 350, "boot-a");
    let again = update_proof_state(&path, |state| Ok(start_unseal(state, &rule.id, &rule.seal, &second))).unwrap();
    assert_eq!(again, StartOutcome::AlreadyStarted(CountdownState::Waiting { remaining_seconds: 300 }));
    let saved = load_proof_state(&path).unwrap();
    assert_eq!(saved.unseal_requests["rule-1"].wall_utc, "2026-03-02T10:00:00+00:00", "a second request keeps the first start");
    assert_eq!(saved.clock_mark.as_deref(), Some("2026-03-02T10:05:00+00:00"));

    fs::write(&path, b"{ not json").unwrap();
    assert!(load_proof_state(&path).is_err(), "a corrupt file is reported");
    let refused = update_proof_state(&path, |state| Ok(start_unseal(state, &rule.id, &rule.seal, &second)));
    assert!(refused.is_err(), "a corrupt file refuses the unlock");
    assert_eq!(fs::read(&path).unwrap(), b"{ not json", "and is never overwritten");
    let due = proof_now("2026-03-02T10:11:00Z", 710, "boot-a");
    let unlocked = load_proof_state(&path).map(|state| countdown_ready(&rule.id, &rule.seal, &state, &due));
    assert!(unlocked.is_err(), "no proof can be read from it");

    fs::write(&path, br#"{"version": 99}"#).unwrap();
    assert!(load_proof_state(&path).is_err(), "an unknown version is refused");
}
