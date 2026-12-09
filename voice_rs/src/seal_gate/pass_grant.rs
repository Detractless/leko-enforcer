//! A spoken pass, recorded only through core's pass functions, for the named rule, at the real
//! time, and only when core's own state shows the requirement is met.

use std::path::Path;

use leko_core::models::{Pass, PassRequirement};
use leko_core::services::{
    load_pass_state, load_usage_state, pass_state_path, record_pass, reset_engagement,
    save_pass_state, save_usage_state, usage_state_path, wait_for_requirement, RecordingSleeper,
    Sleeper,
};
use leko_core::{Moment, TechnologyManagementRule};

/// Records a pass for `rule` when its requirement is met and its cap allows one more.
pub fn grant(rule: &TechnologyManagementRule, rules_path: &Path, now: &Moment) -> String {
    let name = &rule.name;
    let Pass::EarnPass { requirement, .. } = &rule.pass else {
        return format!("{name} has no pass, so none was recorded.");
    };
    let usage_path = usage_state_path(rules_path);
    let mut usage = None;
    if let PassRequirement::EngagementPass { required_seconds, .. } = requirement {
        let Ok(state) = load_usage_state(&usage_path) else {
            return "I couldn't read your usage file, so no pass was recorded.".to_string();
        };
        let done = state.rules.get(&rule.id).map(|entry| entry.engagement_seconds).unwrap_or(0);
        if done < *required_seconds {
            return format!("No pass for {name} yet: it needs {required_seconds} focus seconds and {done} are done.");
        }
        usage = Some(state);
    } else if let Err(reason) = met_without_waiting(requirement) {
        return format!("No pass for {name} yet: {reason}");
    }

    let pass_path = pass_state_path(rules_path);
    let Ok(mut state) = load_pass_state(&pass_path) else {
        return "I couldn't read your pass file, so I left it unchanged.".to_string();
    };
    let window_key = now.utc.with_timezone(&now.zone).format("%Y-%m-%d").to_string();
    if let Err(error) = record_pass(&mut state, rule, now, window_key) {
        return format!("No pass for {name}: {error}.");
    }
    if save_pass_state(&pass_path, &state).is_err() {
        return "I couldn't save your pass file, so no pass was recorded.".to_string();
    }
    if let Some(mut usage) = usage {
        if usage.rules.contains_key(&rule.id) {
            reset_engagement(&mut usage, &rule.id);
            let _ = save_usage_state(&usage_path, &usage);
        }
    }
    format!("Recorded a pass for {name}.")
}

/// Voice cannot wait out a countdown, watch a task or run a verifier, so a requirement counts
/// only when core's wait needs no time at all.
fn met_without_waiting(requirement: &PassRequirement) -> Result<(), String> {
    match requirement {
        PassRequirement::CountdownPass { wait_seconds } => {
            let mut sleeper = RecordingSleeper::default();
            wait_for_requirement(requirement, &mut sleeper).map_err(|error| error.to_string())?;
            if sleeper.waited_ms() > 0 {
                Err(format!("its {wait_seconds} second countdown has to run in the leko app."))
            } else {
                Ok(())
            }
        }
        _ => Err("its requirement has to be done in the leko app.".to_string()),
    }
}
