//! The user's rules as the picked cloud model sees them: seven plain fields per rule and nothing
//! else. No app list, no file path and no seal secret is ever in here.

use leko_core::domain::ProofNow;
use leko_core::models::{Pass, TimeBasedSchedule, Window};
use leko_core::TechnologyManagementRule as Rule;
use serde_json::{json, Value};

use crate::dialog::actions::rule_targets;
use crate::dialog::rule_form::payload::{clock, schedule_words};
use crate::dialog::setup::rule_view::RuleView;
use crate::dialog::setup::LiveSetupSnapshot;

/// The only fields of a rule that are sent.
pub const RULE_KEYS: [&str; 7] = ["id", "name", "on", "target", "schedule", "seal", "pass"];
/// The most rules sent with one message.
pub const MAX_RULES: usize = 40;

pub const DAYS: [&str; 7] = ["Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday"];

/// Days 1 to 7 as "every day", as "Monday to Friday" for three or more in a row, else by name.
fn day_words(days: &[u32]) -> String {
    let named = |day: &u32| DAYS[(*day as usize + 6) % 7];
    match days {
        all if all.len() == 7 => "every day".to_string(),
        [first, _, .., last] if days.windows(2).all(|pair| pair[1] == pair[0] + 1) => format!("{} to {}", named(first), named(last)),
        some => some.iter().map(named).collect::<Vec<_>>().join(", "),
    }
}

/// A routine as "Monday to Friday, 09:00 to 17:00".
pub fn routine_words(days: &[u32], windows: &[Window]) -> String {
    let hours: Vec<String> = windows.iter().map(|w| format!("{} to {}", clock(w.start_minute), clock(w.end_minute))).collect();
    format!("{}, {}", day_words(days), hours.join(" and "))
}

/// When a rule runs, in words a person and a model read the same way.
pub fn runs(rule: &Rule) -> String {
    match (&rule.schedule.usage_based, &rule.schedule.time_based) {
        (None, TimeBasedSchedule::AlwaysOnSchedule) => "all the time".to_string(),
        (None, TimeBasedSchedule::RoutineSchedule { days, windows }) => routine_words(days, windows),
        _ => schedule_words(rule),
    }
}

fn schedule(view: &RuleView, now: &ProofNow) -> String {
    let mut words = runs(&view.rule);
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

/// The words of a small model without the marks it puts in: a rule id in brackets and stars for bold.
pub fn without_ids(say: &str, snap: &LiveSetupSnapshot) -> String {
    let marks = snap.rules.iter().flat_map(|view| ["id ", "id: ", "rule id ", ""].map(|word| format!(" ({word}{})", view.id)));
    marks.fold(say.replace("**", ""), |text, mark| text.replace(&mark, ""))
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
