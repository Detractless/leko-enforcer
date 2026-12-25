//! The user's rules as the picked cloud model sees them: seven plain fields per rule and nothing
//! else. No app list, no file path and no seal secret is ever in here.

use leko_core::domain::ProofNow;
use leko_core::models::Pass;
use serde_json::{json, Value};

use crate::dialog::actions::rule_targets;
use crate::dialog::rule_form::payload::schedule_words;
use crate::dialog::setup::rule_view::RuleView;
use crate::dialog::setup::LiveSetupSnapshot;

/// The only fields of a rule that are sent.
pub const RULE_KEYS: [&str; 7] = ["id", "name", "on", "target", "schedule", "seal", "pass"];
/// The most rules sent with one message.
pub const MAX_RULES: usize = 40;

fn schedule(view: &RuleView, now: &ProofNow) -> String {
    let mut words = schedule_words(&view.rule);
    if view.enabled && view.active_now {
        words.push_str(", in force now");
        if let Some(left) = view.ends_at.map(|end| (end - now.moment.utc).num_seconds()).filter(|secs| *secs > 0) {
            words.push_str(&format!(", {} minutes left", (left + 59) / 60));
        }
    }
    words
}

fn seal(view: &RuleView) -> String {
    if view.seal_kind == "no seal" {
        return "none".to_string();
    }
    let mut words = view.seal_kind.to_string();
    if view.sealed_now {
        words.push_str(", holding now");
    }
    if let Some(left) = view.unlock_left_secs {
        words.push_str(&format!(", unlock in {} minutes", left.div_ceil(60)));
    }
    words
}

fn pass(view: &RuleView, now: &ProofNow) -> String {
    match view.pass_ends {
        Some(end) => format!("open for {} more minutes", ((end - now.moment.utc).num_seconds().max(0) + 59) / 60),
        None if view.rule.pass == Pass::NoPass => "none".to_string(),
        None => "can be asked for".to_string(),
    }
}

/// The rules as sent, in the order of the rules file, at most `MAX_RULES`.
pub fn lines(snap: &LiveSetupSnapshot, now: &ProofNow) -> Vec<Value> {
    let line = |view: &RuleView| {
        json!({
            "id": view.id,
            "name": view.name,
            "on": view.enabled,
            "target": rule_targets(view, snap),
            "schedule": schedule(view, now),
            "seal": seal(view),
            "pass": pass(view, now),
        })
    };
    snap.rules.iter().take(MAX_RULES).map(line).collect()
}
