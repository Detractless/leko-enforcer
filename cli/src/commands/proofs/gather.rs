//! Gathers the proof for one rule's seal. Passive proofs (a ready countdown) come from the
//! saved proof state; a typing, task, password or verifier seal is asked only when the change
//! would otherwise be blocked. Any failed or missing answer refuses and writes nothing.

use std::path::Path;

use chrono::Duration;
use leko_core::clock::Moment;
use leko_core::domain::seal_eval::password_hash::stored_password;
use leko_core::domain::seal_eval::typing_challenge::CHALLENGE_LIFETIME_SECONDS;
use leko_core::domain::seal_eval::{check_password, clock_ok, PasswordCheck, TypingChallenge};
use leko_core::domain::{allow_edit, gather_passive, task_verifier, EditDecision, ProofNow, ProposedEdit, SealProof};
use leko_core::models::{CustomVerifierSpec, Seal};
use leko_core::services::{addon_dir_for, verify_rule_spec, Verification};
use leko_core::store::proof_state::{load_proof_state, proof_state_path, update_proof_state, ProofState};
use leko_core::TechnologyManagementRule;

use super::proof_input::ANSWER_WAIT;
use super::ProofEnv;
use crate::commands::refused;

type Refusal = (String, i32);

const CLOCK_BEHIND: &str = "The Mac clock is behind the last time Leko checked it, so unlocks are refused until the clock is right.";

/// The outcome of checking one change against one rule's seal.
pub struct Decided {
    pub decision: EditDecision,
    pub now: ProofNow,
    /// True when a raw legacy password matched and the rule must be saved with a hash.
    pub rehash: bool,
}

/// Seals that need an answer typed now, or a verifier run.
pub fn needs_answer(seal: &Seal) -> bool {
    matches!(
        seal,
        Seal::TypingSeal { .. } | Seal::TaskSeal { .. } | Seal::PartnerPasswordSeal { .. } | Seal::CustomVerifier { .. }
    )
}

fn state_error(error: impl std::fmt::Display) -> Refusal {
    refused(format!("The proof state could not be read ({}), so the seal stays locked. Nothing was changed.", error), 1)
}

/// The proofs that need no answer: a countdown that is ready. A corrupt proof state gives none.
pub fn passive_proof(rule: &TechnologyManagementRule, store_file: &Path, now: &ProofNow) -> SealProof {
    load_proof_state(&proof_state_path(store_file))
        .map(|state| gather_passive(&rule.id, &rule.seal, &state, now))
        .unwrap_or_default()
}

/// Checks `proposal`; asks for an answer only when the seal would block it otherwise.
pub fn decide(rule: &TechnologyManagementRule, proposal: &ProposedEdit, store_file: &Path, env: &mut ProofEnv) -> Result<Decided, Refusal> {
    let now = env.now();
    let passive = passive_proof(rule, store_file, &now);
    let decision = allow_edit(rule, proposal, &now.moment, &passive);
    if decision != EditDecision::Blocked || !needs_answer(&rule.seal) {
        return Ok(Decided { decision, now, rehash: false });
    }
    let (proof, rehash) = answered_proof(rule, store_file, env)?;
    let decision = allow_edit(rule, proposal, &now.moment, &proof);
    Ok(Decided { decision, now, rehash })
}

/// The passive proof plus the answer to the rule's seal. A corrupt proof state or a clock
/// behind the saved mark refuses before anything is asked.
pub fn answered_proof(rule: &TechnologyManagementRule, store_file: &Path, env: &mut ProofEnv) -> Result<(SealProof, bool), Refusal> {
    let now = env.now();
    let state = load_proof_state(&proof_state_path(store_file)).map_err(state_error)?;
    if !clock_ok(&state, &now) {
        return Err(refused(CLOCK_BEHIND, 1));
    }
    let mut proof = gather_passive(&rule.id, &rule.seal, &state, &now);
    let rehash = answer_seal(&rule.id, &rule.seal, store_file, env, &mut proof)?;
    Ok((proof, rehash))
}

/// Runs the check one seal needs and records it in `proof`. Returns true when a legacy raw
/// password matched and must be rehashed.
pub fn answer_seal(rule_id: &str, seal: &Seal, store_file: &Path, env: &mut ProofEnv, proof: &mut SealProof) -> Result<bool, Refusal> {
    match seal {
        Seal::TypingSeal { mode, length } => {
            let now = env.now();
            typing(TypingChallenge::issue(*mode, *length, &now.moment), store_file, env)?;
            proof.typing_ok = true;
        }
        Seal::TaskSeal { task_spec } => {
            match task_verifier(task_spec) {
                Some(spec) => {
                    if !verified(&spec, store_file, env) {
                        return Err(refused("The task check was not satisfied, so nothing was changed.", 1));
                    }
                }
                None => {
                    env.ask("Task for this seal. Type the task text back exactly to confirm it is done:");
                    let now = env.now();
                    typing(TypingChallenge::with_text(task_spec, &now.moment), store_file, env)?;
                }
            }
            proof.task_ok = true;
        }
        Seal::PartnerPasswordSeal { .. } => return password(rule_id, seal, store_file, env, proof),
        Seal::CustomVerifier { spec, fallback_seal } => {
            if verified(spec, store_file, env) {
                proof.verifier_satisfied = true;
            } else if let Some(fallback) = fallback_seal {
                env.ask("The custom verifier was not satisfied, so its fallback seal applies.");
                return answer_seal(rule_id, fallback, store_file, env, proof);
            } else {
                return Err(refused("The custom verifier was not satisfied, so nothing was changed.", 1));
            }
        }
        _ => {}
    }
    Ok(false)
}

fn verified(spec: &CustomVerifierSpec, store_file: &Path, env: &ProofEnv) -> bool {
    verify_rule_spec(spec, &addon_dir_for(store_file), env.runner) == Verification::Satisfied
}

/// Asks a typing challenge on stderr and checks the answer from stdin.
pub fn typing(mut challenge: TypingChallenge, store_file: &Path, env: &mut ProofEnv) -> Result<(), Refusal> {
    env.ask(&format!("Type this text exactly, then press Return:\n{}", challenge.text));
    let answer = env.answers.read_answer(ANSWER_WAIT).map_err(|message| refused(message, 1))?;
    let answered = env.now();
    let path = proof_state_path(store_file);
    update_proof_state(&path, |state| {
        if state.used_challenges.contains_key(&challenge.nonce) {
            return Ok(Err(leko_core::domain::seal_eval::TypingFailure::Reused));
        }
        let result = challenge.check(&answer, &answered.moment);
        forget_old_challenges(state, &answered.moment);
        state.used_challenges.insert(challenge.nonce.clone(), challenge.issued_at.to_rfc3339());
        Ok(result)
    })
    .map_err(state_error)?
    .map_err(|failure| refused(format!("{} Nothing was changed.", failure.message()), 1))
}

fn forget_old_challenges(state: &mut ProofState, moment: &Moment) {
    let oldest = moment.utc - Duration::seconds(CHALLENGE_LIFETIME_SECONDS * 2);
    state.used_challenges.retain(|_, issued| {
        chrono::DateTime::parse_from_rfc3339(issued).map(|at| at.with_timezone(&chrono::Utc) >= oldest).unwrap_or(false)
    });
}

fn password(rule_id: &str, seal: &Seal, store_file: &Path, env: &mut ProofEnv, proof: &mut SealProof) -> Result<bool, Refusal> {
    let stored = stored_password(seal).unwrap_or_default().to_string();
    env.ask("Type the partner password, then press Return:");
    let answer = env.answers.read_answer(ANSWER_WAIT).map_err(|message| refused(message, 1))?;
    let moment = env.now().moment;
    let check = update_proof_state(&proof_state_path(store_file), |state| Ok(check_password(rule_id, &stored, &answer, state, &moment)))
        .map_err(state_error)?;
    match check {
        PasswordCheck::Match => {
            proof.password_ok = true;
            Ok(false)
        }
        PasswordCheck::MatchNeedsRehash => {
            proof.password_ok = true;
            Ok(true)
        }
        PasswordCheck::Wrong { tries_left } => {
            Err(refused(format!("Wrong password. {} tries left before a 15 minute lockout. Nothing was changed.", tries_left), 1))
        }
        PasswordCheck::Locked { until } => {
            Err(refused(format!("Too many wrong passwords. Try again after {}. Nothing was changed.", until), 1))
        }
    }
}
