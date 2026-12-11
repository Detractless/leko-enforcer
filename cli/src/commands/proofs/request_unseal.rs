//! `leko request-unseal RULE` (or `--id RULE`): stores the start of a countdown unlock from the
//! real clock. Asking again keeps the first start. A rule with no countdown seal, a corrupt proof
//! state or a clock behind the saved mark is refused with exit 1 and nothing changes.
//! On a restart seal it stores the request, and the seal opens after the next Mac restart.

use std::io::Write;

use leko_core::domain::seal_eval::{
    countdown_state, countdown_wait, is_restart, restart_ready, start_unseal, CountdownState, StartOutcome,
};
use leko_core::store::proof_state::{proof_state_path, update_proof_state};

use super::{with_real_env, ProofEnv};
use crate::arguments::{CliArgs, EXIT_USAGE};
use crate::commands::{emit_json, emit_text, find_rule, load, refused, store_path, CommandResult};

const USAGE: &str = "Usage: leko request-unseal RULE [--rules-file PATH] [--json]";

fn rule_id(args: &CliArgs) -> Result<String, (String, i32)> {
    match (args.flags.get("id"), args.positional.as_slice()) {
        (Some(id), []) => Ok(id.clone()),
        (None, [id]) => Ok(id.clone()),
        _ => Err(refused(format!("Name one rule. {}", USAGE), EXIT_USAGE)),
    }
}

fn minutes(seconds: u64) -> u64 {
    seconds.div_ceil(60)
}

pub fn run(args: &CliArgs, out: &mut dyn Write, err: &mut dyn Write) -> CommandResult {
    with_real_env(err, |env| run_with(args, out, env))
}

/// Starts the countdown with the time from `env`.
pub fn run_with(args: &CliArgs, out: &mut dyn Write, env: &mut ProofEnv) -> CommandResult {
    let id = rule_id(args)?;
    let store = load(args)?;
    let rule = find_rule(&store, &id)?;
    if is_restart(&rule.seal) {
        return start_restart(args, out, env, rule);
    }
    let Some(wait) = countdown_wait(&rule.seal) else {
        return Err(refused(format!("The rule {} has no countdown seal, so there is nothing to start.", id), 1));
    };
    let now = env.now();
    let path = proof_state_path(&store_path(args));
    let (outcome, state) = update_proof_state(&path, |state| {
        let outcome = start_unseal(state, &rule.id, &rule.seal, &now);
        Ok((outcome, countdown_state(state.unseal_requests.get(&rule.id), wait, &now)))
    })
    .map_err(|error| refused(format!("The proof state could not be read ({}), so nothing was started.", error), 1))?;
    let message = match outcome {
        StartOutcome::NoCountdown => {
            return Err(refused(format!("The rule {} has no countdown seal, so there is nothing to start.", id), 1))
        }
        StartOutcome::ClockBehind => {
            return Err(refused("The Mac clock is behind the last time Leko checked it, so nothing was started.", 1))
        }
        StartOutcome::Started => format!("Unseal started for {}. It opens in {} minutes.", id, minutes(wait)),
        StartOutcome::AlreadyStarted(_) => match state {
            CountdownState::Waiting { remaining_seconds } => {
                format!("Unlock already started for {}. It opens in {} minutes.", id, minutes(remaining_seconds))
            }
            _ => format!("Unlock for {} is ready now.", id),
        },
    };
    if args.flags.contains_key("json") {
        let remaining = match state {
            CountdownState::Waiting { remaining_seconds } => remaining_seconds,
            _ => 0,
        };
        return emit_json(
            serde_json::json!({
                "rule": id,
                "started": outcome == StartOutcome::Started,
                "remaining_seconds": remaining,
                "message": message,
            }),
            out,
        );
    }
    emit_text(&message, out)
}

/// Stores a restart request. Asking again keeps the first one.
fn start_restart(
    args: &CliArgs,
    out: &mut dyn Write,
    env: &mut ProofEnv,
    rule: &leko_core::TechnologyManagementRule,
) -> CommandResult {
    let now = env.now();
    let path = proof_state_path(&store_path(args));
    let (outcome, ready) = update_proof_state(&path, |state| {
        let outcome = start_unseal(state, &rule.id, &rule.seal, &now);
        Ok((outcome, restart_ready(&rule.id, &rule.seal, state, &now)))
    })
    .map_err(|error| refused(format!("The proof state could not be read ({}), so nothing was started.", error), 1))?;
    let id = &rule.id;
    let message = match (outcome, ready) {
        (StartOutcome::Started, _) => format!("Unseal started for {id}. Restart your Mac to finish it."),
        (_, true) => format!("Unlock for {id} is ready now."),
        _ => format!("Unlock already started for {id}. Restart your Mac to finish it."),
    };
    if args.flags.contains_key("json") {
        let started = outcome == StartOutcome::Started;
        return emit_json(serde_json::json!({ "rule": id, "started": started, "ready": ready, "message": message }), out);
    }
    emit_text(&message, out)
}
