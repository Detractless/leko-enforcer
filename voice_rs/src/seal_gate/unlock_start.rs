//! Maeve's "start unlock for RULE": stores the start of a countdown unlock in the proof state,
//! the same way `leko request-unseal` does. Seals that need a typed answer, a password or a
//! verifier are refused, since voice cannot run those checks. A restart seal stores the request
//! and opens after the next Mac restart. Voice changes then see a ready countdown or a restart
//! through `passive`.

use std::path::Path;

use leko_core::domain::seal_eval::{
    countdown_state, countdown_wait, is_restart, restart_ready, start_unseal, CountdownState, StartOutcome,
};
use leko_core::domain::{gather_passive, ProofNow, SealProof};
use leko_core::io::clock_mark::{boot_id, uptime_ms};
use leko_core::models::Seal;
use leko_core::store::proof_state::{load_proof_state, proof_state_path, update_proof_state};
use leko_core::{Moment, TechnologyManagementRule};

use crate::dialog::spec;
use crate::dialog::spec::spec_wording::counts::{say_counted, wait_minutes};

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
    wait_minutes(seconds)
}

/// Starts the countdown unlock for `rule`. Asking again keeps the first start.
pub fn start(rule: &TechnologyManagementRule, rules_path: &Path, now: &ProofNow) -> String {
    let name = &rule.name;
    if is_restart(&rule.seal) {
        return start_restart(rule, rules_path, now);
    }
    let Some(wait) = countdown_wait(&rule.seal) else {
        if needs_challenge(&rule.seal) {
            return spec::say("unlock.needs_challenge", &[("name", name)]);
        }
        return spec::say("unlock.no_countdown_changed", &[("name", name)]);
    };
    let result = update_proof_state(&proof_state_path(rules_path), |state| {
        let outcome = start_unseal(state, &rule.id, &rule.seal, now);
        Ok((outcome, countdown_state(state.unseal_requests.get(&rule.id), wait, now)))
    });
    let Ok((outcome, state)) = result else {
        return spec::say("unlock.proof_unreadable", &[]);
    };
    match (outcome, state) {
        (StartOutcome::NoCountdown, _) => spec::say("unlock.no_countdown", &[("name", name)]),
        (StartOutcome::ClockBehind, _) => spec::say("unlock.clock_behind", &[]),
        (StartOutcome::Started, _) => say_counted("unlock.started", minutes(wait), &[("name", name), ("n", &minutes(wait).to_string())]),
        (StartOutcome::AlreadyStarted(_), CountdownState::Waiting { remaining_seconds }) => {
            let n = minutes(remaining_seconds);
            say_counted("unlock.already_started", n, &[("name", name), ("n", &n.to_string())])
        }
        (StartOutcome::AlreadyStarted(_), _) => spec::say("unlock.ready", &[("name", name)]),
    }
}

/// Stores the restart request for `rule`. Asking again keeps the first one.
fn start_restart(rule: &TechnologyManagementRule, rules_path: &Path, now: &ProofNow) -> String {
    let name = &rule.name;
    let result = update_proof_state(&proof_state_path(rules_path), |state| {
        let outcome = start_unseal(state, &rule.id, &rule.seal, now);
        Ok((outcome, restart_ready(&rule.id, &rule.seal, state, now)))
    });
    match result {
        Err(_) => spec::say("unlock.proof_unreadable", &[]),
        Ok((_, true)) => spec::say("unlock.ready", &[("name", name)]),
        Ok((StartOutcome::Started, false)) => spec::say("unlock.restart_started", &[("name", name)]),
        Ok((_, false)) => spec::say("unlock.restart_already", &[("name", name)]),
    }
}
