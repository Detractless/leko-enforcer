//! Maeve's "start unlock for RULE": stores the start of a countdown unlock in the proof state,
//! the same way `leko request-unseal` does. Seals that need a typed answer, a password or a
//! verifier are refused, since voice cannot run those checks. Voice changes then see a countdown
//! that is ready through `passive`.

use std::path::Path;

use leko_core::domain::seal_eval::{countdown_state, countdown_wait, start_unseal, CountdownState, StartOutcome};
use leko_core::domain::{gather_passive, ProofNow, SealProof};
use leko_core::io::clock_mark::{boot_id, uptime_ms};
use leko_core::models::Seal;
use leko_core::store::proof_state::{load_proof_state, proof_state_path, update_proof_state};
use leko_core::{Moment, TechnologyManagementRule};

/// `moment` with this Mac's uptime and boot, so a wall clock jump never shortens a wait.
pub fn proof_now(moment: &Moment) -> ProofNow {
    ProofNow { moment: moment.clone(), uptime_ms: uptime_ms(), boot: boot_id() }
}

/// The proof voice can use: a countdown that is ready. A corrupt proof state gives none.
pub fn passive(rule: &TechnologyManagementRule, rules_path: &Path, now: &ProofNow) -> SealProof {
    load_proof_state(&proof_state_path(rules_path))
        .map(|state| gather_passive(&rule.id, &rule.seal, &state, now))
        .unwrap_or_default()
}

fn needs_challenge(seal: &Seal) -> bool {
    matches!(
        seal,
        Seal::TypingSeal { .. } | Seal::TaskSeal { .. } | Seal::PartnerPasswordSeal { .. } | Seal::CustomVerifier { .. }
    )
}

fn minutes(seconds: u64) -> u64 {
    seconds.div_ceil(60)
}

/// Starts the countdown unlock for `rule`. Asking again keeps the first start.
pub fn start(rule: &TechnologyManagementRule, rules_path: &Path, now: &ProofNow) -> String {
    let name = &rule.name;
    let Some(wait) = countdown_wait(&rule.seal) else {
        if needs_challenge(&rule.seal) {
            return format!("{name} has a seal that needs a typed check, a password or a verifier, so unlock it in the leko app. Nothing changed.");
        }
        return format!("{name} has no countdown seal, so there is nothing to start. Nothing changed.");
    };
    let result = update_proof_state(&proof_state_path(rules_path), |state| {
        let outcome = start_unseal(state, &rule.id, &rule.seal, now);
        Ok((outcome, countdown_state(state.unseal_requests.get(&rule.id), wait, now)))
    });
    let Ok((outcome, state)) = result else {
        return "I couldn't read your proof file, so no unlock was started.".to_string();
    };
    match (outcome, state) {
        (StartOutcome::NoCountdown, _) => format!("{name} has no countdown seal, so there is nothing to start."),
        (StartOutcome::ClockBehind, _) => {
            "The Mac clock is behind the last time Leko checked it, so no unlock was started.".to_string()
        }
        (StartOutcome::Started, _) => format!("Unlock started for {name}. It opens in {} minutes.", minutes(wait)),
        (StartOutcome::AlreadyStarted(_), CountdownState::Waiting { remaining_seconds }) => {
            format!("Unlock already started for {name}. It opens in {} minutes.", minutes(remaining_seconds))
        }
        (StartOutcome::AlreadyStarted(_), _) => format!("Unlock for {name} is ready now."),
    }
}
