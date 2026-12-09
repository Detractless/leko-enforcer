//! `leko request-pass --id RULE`: earns the rule's own pass. Only `rule.pass` is used; the
//! requirement is checked by Leko itself (a real wait, a typed challenge, the rule's verifier or
//! tracked focus time), and the per-window cap still holds.

use std::io::Write;

use chrono::Datelike;
use leko_core::domain::pass_active;
use leko_core::domain::seal_eval::TypingChallenge;
use leko_core::models::{Pass, PassRequirement, TypingMode};
use leko_core::services::{
    addon_dir_for, domain_state, load_pass_state, load_usage_state, record_pass, reset_engagement,
    save_pass_state, save_usage_state, verify_rule_spec, wait_for_requirement, Verification,
};

use super::{gather, with_real_env, ProofEnv};
use crate::arguments::CliArgs;
use crate::commands::{emit_json, find_rule, load, refused, store_path, CommandResult};
use crate::services::addon;
use crate::services::output_human;
use crate::services::usage_tracker::{pass_state_path_for, usage_state_path_for};

/// Length of the random text a typing pass asks for.
pub const TYPING_PASS_LENGTH: u32 = 30;

pub fn run_with(args: &CliArgs, out: &mut dyn Write, env: &mut ProofEnv) -> CommandResult {
    if !addon::check_pinned(args).map_err(|error| refused(error, 1))? {
        return Err(refused("the custom verifier was not satisfied", 1));
    }
    let id = args
        .flags
        .get("id")
        .ok_or_else(|| refused("The flag --id needs a value.", 2))?;
    let store = load(args)?;
    let rule = find_rule(&store, id)?;
    let pass: Pass = rule.pass.clone();
    let requirement = match &pass {
        Pass::EarnPass { requirement, .. } => requirement,
        Pass::NoPass => return Err(refused("This rule has no pass, so none can be earned.", 1)),
    };

    let store_file = store_path(args);
    let usage_path = usage_state_path_for(args, &store_file);
    let mut usage_state = load_usage_state(&usage_path).unwrap_or_default();
    if let PassRequirement::EngagementPass { required_seconds, .. } = requirement {
        let tracked = usage_state.rules.get(id).map(|e| e.engagement_seconds).unwrap_or(0);
        let total = tracked;
        if total < *required_seconds {
            return Err(refused(
                format!("Engagement Pass requires {} active focus seconds ({} completed).", required_seconds, total),
                1,
            ));
        }
    }

    check_requirement(requirement, &store_file, env)?;

    let moment = env.now().moment;
    let local = moment.utc.with_timezone(&moment.zone);
    let window_key = format!("{:04}-{:02}-{:02}", local.year(), local.month(), local.day());
    let path = pass_state_path_for(args, &store_file);
    let mut state = load_pass_state(&path).map_err(|error| refused(error.to_string(), 1))?;
    record_pass(&mut state, rule, &moment, window_key)
        .map_err(|error| refused(error.to_string(), 1))?;
    save_pass_state(&path, &state).map_err(|error| refused(error.to_string(), 1))?;

    if matches!(requirement, PassRequirement::EngagementPass { .. }) && usage_state.rules.contains_key(id) {
        reset_engagement(&mut usage_state, id);
        let _ = save_usage_state(&usage_path, &usage_state);
    }

    let domain = domain_state(&state, id);
    let active = pass_active(&pass, &domain, &moment);
    let earned_at = moment.utc.to_rfc3339();
    let req_name = output_human::requirement_name(requirement);
    if args.flags.contains_key("json") {
        emit_json(
            serde_json::json!({
                "pass": output_human::pass_name(&pass),
                "requirement": req_name,
                "active": active,
                "earned_at": earned_at,
                "waited_ms": env.sleeper.waited_ms(),
            }),
            out,
        )
    } else {
        writeln!(out, "Pass: {}", output_human::pass_name(&pass))
            .map_err(|error| refused(error.to_string(), 1))?;
        writeln!(out, "Requirement: {}", req_name)
            .map_err(|error| refused(error.to_string(), 1))?;
        writeln!(out, "Active: {}", active)
            .map_err(|error| refused(error.to_string(), 1))?;
        writeln!(out, "Earned At: {}", earned_at)
            .map_err(|error| refused(error.to_string(), 1))?;
        writeln!(out, "Waited Ms: {}", env.sleeper.waited_ms())
            .map_err(|error| refused(error.to_string(), 1))
    }
}

pub fn run(args: &CliArgs, out: &mut dyn Write, err: &mut dyn Write) -> CommandResult {
    with_real_env(err, |env| run_with(args, out, env))
}

/// Runs the check the pass needs. Physical and mental passes have no check Leko can run, so
/// they are refused instead of granted.
fn check_requirement(requirement: &PassRequirement, store_file: &std::path::Path, env: &mut ProofEnv) -> CommandResult {
    match requirement {
        PassRequirement::PhysicalPass | PassRequirement::MentalPass => Err(refused(
            "This pass needs a physical or mental check that Leko cannot run yet, so no pass was granted.",
            1,
        )),
        PassRequirement::CountdownPass { .. } => {
            wait_for_requirement(requirement, env.sleeper).map_err(|error| refused(error.to_string(), 1))
        }
        PassRequirement::TypingPass => {
            let now = env.now();
            gather::typing(TypingChallenge::issue(TypingMode::RandomText, TYPING_PASS_LENGTH, &now.moment), store_file, env)
        }
        PassRequirement::CustomVerifier(spec) => {
            match verify_rule_spec(spec, &addon_dir_for(store_file), env.runner) {
                Verification::Satisfied => Ok(()),
                _ => Err(refused("The custom verifier was not satisfied, so no pass was granted.", 1)),
            }
        }
        PassRequirement::EngagementPass { .. } => Ok(()),
    }
}
