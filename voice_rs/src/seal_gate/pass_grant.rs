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

use crate::dialog::spec;
use crate::dialog::spec::spec_wording::counts::focus_time;

/// Records a pass for `rule` when its requirement is met and its cap allows one more.
pub fn grant(rule: &TechnologyManagementRule, rules_path: &Path, now: &Moment) -> String {
    let name = &rule.name;
    let Pass::EarnPass { requirement, .. } = &rule.pass else {
        return spec::say("pass.no_pass", &[("name", name)]);
    };
    let usage_path = usage_state_path(rules_path);
    let mut usage = None;
    if let PassRequirement::EngagementPass { required_seconds, .. } = requirement {
        let Ok(state) = load_usage_state(&usage_path) else {
            return spec::say("pass.usage_unreadable", &[]);
        };
        let done = state.rules.get(&rule.id).map(|entry| entry.engagement_seconds).unwrap_or(0);
        if done < *required_seconds {
            let (required, done) = (focus_time(*required_seconds), focus_time(done));
            return spec::say("pass.needs_focus", &[("name", name), ("required", &required), ("done", &done)]);
        }
        usage = Some(state);
    } else if let Err(reason) = met_without_waiting(requirement) {
        return spec::say("pass.not_yet", &[("name", name), ("reason", &reason)]);
    }

    let pass_path = pass_state_path(rules_path);
    let Ok(mut state) = load_pass_state(&pass_path) else {
        return spec::say("pass.file_unreadable", &[]);
    };
    let window_key = now.utc.with_timezone(&now.zone).format("%Y-%m-%d").to_string();
    if let Err(error) = record_pass(&mut state, rule, now, window_key) {
        return refused_reply(name, &error.to_string());
    }
    if save_pass_state(&pass_path, &state).is_err() {
        return spec::say("pass.save_failed", &[]);
    }
    if let Some(mut usage) = usage {
        if usage.rules.contains_key(&rule.id) {
            reset_engagement(&mut usage, &rule.id);
            let _ = save_usage_state(&usage_path, &usage);
        }
    }
    spec::say("pass.recorded", &[("name", name)])
}

/// Why core refused a pass, in plain words. The raw core text goes to the log, never to speech.
pub fn refused_reply(name: &str, core_error: &str) -> String {
    eprintln!("[leko-voice] pass refused for {name}: {core_error}");
    let lower = core_error.to_lowercase();
    let key = if lower.contains("no pass") {
        "pass.refused_none"
    } else if lower.contains("cap") {
        "pass.refused_cap"
    } else {
        "pass.refused"
    };
    spec::say(key, &[("name", name)])
}

/// Voice cannot wait out a countdown, watch a task or run a verifier, so a requirement counts
/// only when core's wait needs no time at all.
fn met_without_waiting(requirement: &PassRequirement) -> Result<(), String> {
    match requirement {
        PassRequirement::CountdownPass { wait_seconds } => {
            let mut sleeper = RecordingSleeper::default();
            wait_for_requirement(requirement, &mut sleeper).map_err(|error| error.to_string())?;
            if sleeper.waited_ms() > 0 {
                Err(spec::say("pass.reason_countdown", &[("seconds", &wait_seconds.to_string())]))
            } else {
                Ok(())
            }
        }
        _ => Err(spec::say("pass.reason_other", &[])),
    }
}
