//! Decides whether a seal is satisfied from proofs Leko gathered itself. No caller flag can
//! claim a proof: countdowns read the stored request, windows and schedules read the clock,
//! and typing, password and verifier proofs come from checks Leko runs.

pub mod countdown;
pub mod password_hash;
pub mod queued_apply;
pub mod restart;
pub mod typing_challenge;
pub mod windows;

use chrono::Duration;

use crate::clock::Moment;
use crate::models::{QueuedEdit, Seal};
use crate::store::proof_state::ProofState;

pub use countdown::{
    advance_clock_mark, clock_ok, countdown_ready, countdown_state, countdown_wait, start_unseal, CountdownState,
    ProofNow, StartOutcome,
};
pub use password_hash::{check_password, hash_password, verify_password, with_hashed_password, PasswordCheck};
pub use queued_apply::{apply_due_queued_edits, AppliedEdit};
pub use restart::{is_restart, restart_ready, RESTART_UPTIME_LIMIT_MS, UNKNOWN_BOOT};
pub use typing_challenge::{TypingChallenge, TypingFailure};
pub use windows::{in_edit_window, schedule_clear};

/// Proofs gathered by Leko for one unlock attempt. `schedule_clear` is always worked out
/// again by `allow_edit` from the rule's own schedule.
#[derive(Clone, Debug, Default)]
pub struct SealProof {
    pub typing_ok: bool,
    pub task_ok: bool,
    pub password_ok: bool,
    pub verifier_satisfied: bool,
    pub countdown_ok: bool,
    pub restart_ok: bool,
    pub schedule_clear: bool,
}

fn due_at(requested_at: &str, delay_seconds: u64, moment: &Moment) -> bool {
    let Ok(requested) = Moment::parse(requested_at, moment.zone) else {
        return false;
    };
    moment.utc >= requested.utc + Duration::seconds(delay_seconds as i64)
}

pub fn queued_edits_due(seal: &Seal, moment: &Moment) -> Vec<QueuedEdit> {
    match seal {
        Seal::QueuedDelaySeal {
            delay_seconds,
            pending_edits,
        } => pending_edits
            .iter()
            .filter(|edit| !edit.cancelled && due_at(&edit.requested_at, *delay_seconds, moment))
            .cloned()
            .collect(),
        _ => Vec::new(),
    }
}

/// The proofs that need no answer from the person: a ready countdown or a reboot after a
/// restart request for this rule. Voice and the daemon use only these.
pub fn gather_passive(rule_id: &str, seal: &Seal, state: &ProofState, now: &ProofNow) -> SealProof {
    SealProof {
        countdown_ok: countdown_ready(rule_id, seal, state, now),
        restart_ok: restart_ready(rule_id, seal, state, now),
        ..SealProof::default()
    }
}

/// The verifier spec inside a task seal, when `task_spec` is one in JSON. Free text gives
/// None, and the task text must be typed back through the typing check instead.
pub fn task_verifier(task_spec: &str) -> Option<crate::models::CustomVerifierSpec> {
    serde_json::from_str(task_spec.trim()).ok()
}

/// The active-schedule buffer a seal uses: its own, or its custom verifier fallback's.
pub fn schedule_buffer(seal: &Seal) -> Option<u32> {
    match seal {
        Seal::ActiveScheduleSeal { buffer_minutes } => Some(*buffer_minutes),
        Seal::CustomVerifier { fallback_seal: Some(fallback), .. } => schedule_buffer(fallback),
        _ => None,
    }
}

pub fn seal_satisfied(seal: &Seal, moment: &Moment, proof: &SealProof) -> bool {
    match seal {
        Seal::NoSeal => true,
        // The stored request is checked by `countdown_ready`; the old field is not trusted.
        Seal::CountdownSeal { .. } => proof.countdown_ok,
        // Weakenings are queued; due edits land only through `apply_due_queued_edits`.
        Seal::QueuedDelaySeal { .. } => false,
        Seal::TypingSeal { .. } => proof.typing_ok,
        Seal::TaskSeal { .. } => proof.task_ok,
        Seal::EditWindowSeal { days, windows } => in_edit_window(days, windows, moment),
        Seal::ActiveScheduleSeal { .. } => proof.schedule_clear,
        Seal::PartnerPasswordSeal { .. } => proof.password_ok,
        // The stored request and the boot are checked by `restart_ready`.
        Seal::RestartSeal => proof.restart_ok,
        Seal::CustomVerifier { fallback_seal, .. } => {
            let result = if proof.verifier_satisfied {
                crate::services::verifier::Verification::Satisfied
            } else {
                crate::services::verifier::Verification::NotSatisfied
            };
            crate::services::verifier::apply_fallback(result, fallback_seal.as_deref(), moment, proof)
        }
    }
}
