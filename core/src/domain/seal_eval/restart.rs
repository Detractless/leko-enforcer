//! Restart Seal: opens only after a real macOS reboot that follows a stored unlock request.
//! The proof is a changed boot id plus an uptime under 24 hours. The wall clock is never read,
//! so moving the clock or restarting Leko does nothing. An unknown boot never unlocks.

use crate::models::Seal;
use crate::store::proof_state::ProofState;

use super::countdown::{ProofNow, StartOutcome};

/// The boot id `boot_id()` gives when neither sysctl can be read.
pub const UNKNOWN_BOOT: &str = "unknown-boot";
/// How long after a reboot the restart proof holds, in uptime milliseconds.
pub const RESTART_UPTIME_LIMIT_MS: u64 = 86_400_000;

/// True for a restart seal, or a custom verifier whose fallback is one.
pub fn is_restart(seal: &Seal) -> bool {
    match seal {
        Seal::RestartSeal => true,
        Seal::CustomVerifier { fallback_seal: Some(fallback), .. } => matches!(fallback.as_ref(), Seal::RestartSeal),
        _ => false,
    }
}

fn known(boot: &str) -> bool {
    !boot.trim().is_empty() && boot != UNKNOWN_BOOT
}

/// True when the rule has a restart seal, its request was stored on a known earlier boot, the
/// boot now is known and different, and this boot is under 24 hours old.
pub fn restart_ready(rule_id: &str, seal: &Seal, state: &ProofState, now: &ProofNow) -> bool {
    if !is_restart(seal) {
        return false;
    }
    let Some(request) = state.unseal_requests.get(rule_id) else {
        return false;
    };
    known(&request.boot) && known(&now.boot) && request.boot != now.boot && now.uptime_ms < RESTART_UPTIME_LIMIT_MS
}

/// Stores the restart request. Asking again keeps the first one, unless it was stored on an
/// unknown boot, which could never open.
pub fn start_restart_unseal(state: &mut ProofState, rule_id: &str, now: &ProofNow) -> StartOutcome {
    if state.unseal_requests.get(rule_id).is_some_and(|request| !known(&request.boot)) {
        state.unseal_requests.remove(rule_id);
    }
    if state.request_unseal(rule_id, now.request()) {
        StartOutcome::Started
    } else {
        StartOutcome::AlreadyStarted(super::countdown::CountdownState::NotStarted)
    }
}
