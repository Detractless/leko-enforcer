//! The structured payloads a reply card carries next to its text: the Rule Form during guided
//! create or edit, and the rules table on "What rules do I have?". The newest payload is held the
//! way the footer is held, so the card sent after a turn carries it. A reply with no payload
//! clears it.

use std::sync::Mutex;

use leko_core::models::{Pass, Target, TimeBasedSchedule, UsageLimit};
use leko_core::TechnologyManagementRule as Rule;
use serde_json::{json, Value};

use crate::dialog::setup::rule_view::seal_kind;

/// The fields of the Rule Form, in the order the pill shows them. `jump_field` names one of these.
pub const FIELDS: [&str; 6] = ["name", "target", "schedule", "penalty", "pass", "seal"];

/// The row actions of the rules table.
pub const ROW_ACTIONS: [&str; 4] = ["edit", "rename", "toggle", "delete"];

static LAST: Mutex<Option<Value>> = Mutex::new(None);

/// Holds the payload of the newest reply; None clears it.
pub fn set(payload: Option<Value>) {
    if let Ok(mut last) = LAST.lock() {
        *last = payload;
    }
}

/// The payload of the newest reply, if it had one.
pub fn current() -> Option<Value> {
    LAST.lock().ok().and_then(|last| last.clone())
}

fn list(items: &[String]) -> String {
    items.join(", ")
}

/// What the rule acts on, as plain words.
pub fn target_words(target: &Target) -> String {
    let kind = target.display_name();
    let what = match target {
        Target::SpecificApps { apps } => list(apps),
        Target::AllowOnlyApps { allowed_apps } => list(allowed_apps),
        Target::SpecificWebsites { sites } => list(sites),
        Target::AllowOnlyWebsites { allowed_sites, .. } => list(allowed_sites),
        Target::TopicDetectedWebsites { topics, policy_packs } => list(&[topics.clone(), policy_packs.clone()].concat()),
        Target::WholeDevice { action } => action.display_name().to_string(),
        Target::CustomWebsiteRule { text, .. } => text.clone(),
    };
    if what.is_empty() { kind.to_string() } else { format!("{kind}: {what}") }
}

fn clock(minute: u32) -> String {
    format!("{:02}:{:02}", minute / 60, minute % 60)
}

/// When the rule is on, as plain words.
pub fn schedule_words(rule: &Rule) -> String {
    let usage = match &rule.schedule.usage_based {
        Some(UsageLimit::TimeLimit { minutes, period }) => Some(format!("Time Limit: {minutes} minutes {period:?}")),
        Some(UsageLimit::SessionLimit { max_sessions, period }) => Some(format!("Session Limit: {max_sessions} sessions {period:?}")),
        None => None,
    };
    if let Some(usage) = usage {
        return usage;
    }
    match &rule.schedule.time_based {
        TimeBasedSchedule::AlwaysOnSchedule => "Always On".to_string(),
        TimeBasedSchedule::OneTimeSchedule { start_at, end_at } => format!("One-Time: {start_at} to {end_at}"),
        TimeBasedSchedule::RoutineSchedule { days, windows } => {
            let hours: Vec<String> = windows.iter().map(|w| format!("{} to {}", clock(w.start_minute), clock(w.end_minute))).collect();
            let days: Vec<String> = days.iter().map(u32::to_string).collect();
            format!("Routine: days {}, {}", days.join(" "), hours.join(", "))
        }
        TimeBasedSchedule::PomodoroSchedule { work_minutes, break_minutes, cycles, .. } => {
            format!("Pomodoro: {work_minutes} work, {break_minutes} break, {cycles} cycles")
        }
    }
}

fn penalty_words(rule: &Rule) -> Option<String> {
    rule.penalty.map(|penalty| penalty.display_name().to_string())
}

/// The Rule Form of one rule: one entry per field, each with its words. A Whole Device rule has no
/// penalty field. `editing` is true while the pill edits an existing rule.
pub fn rule_form(rule: &Rule, editing: bool) -> Value {
    let pass = if rule.pass == Pass::NoPass { "No Pass" } else { "Earn Pass" };
    let mut fields = vec![
        json!({ "field": "name", "label": "Rule Name", "value": rule.name }),
        json!({ "field": "target", "label": "Target", "value": target_words(&rule.target) }),
        json!({ "field": "schedule", "label": "Schedule", "value": schedule_words(rule) }),
    ];
    if let Some(penalty) = penalty_words(rule) {
        fields.push(json!({ "field": "penalty", "label": "Penalty", "value": penalty }));
    }
    fields.push(json!({ "field": "pass", "label": "Pass", "value": pass }));
    fields.push(json!({ "field": "seal", "label": "Seal", "value": seal_kind(&rule.seal) }));
    json!({ "rule_form": { "rule_id": rule.id, "editing": editing, "enabled": rule.enabled, "fields": fields } })
}

/// The rules table: one row per rule with the actions the pill may send for it.
pub fn rules_table(rules: &[Rule]) -> Value {
    let rows: Vec<Value> = rules
        .iter()
        .map(|rule| {
            json!({
                "id": rule.id,
                "name": rule.name,
                "target": target_words(&rule.target),
                "schedule": schedule_words(rule),
                "enabled": rule.enabled,
                "sealed": rule.seal != leko_core::models::Seal::NoSeal,
                "actions": ROW_ACTIONS,
            })
        })
        .collect();
    json!({ "rules_table": { "rows": rows } })
}

/// The footer pick id of a field jump: `jump:<field>`.
pub fn jump_id(field: &str) -> String {
    format!("jump:{field}")
}

/// The field of a `jump:<field>` pick id; None for an unknown field or a malformed id.
pub fn jump_field(id: &str) -> Option<&'static str> {
    let field = id.strip_prefix("jump:")?;
    FIELDS.iter().copied().find(|known| *known == field)
}

/// The action and rule id of a row pick id such as `edit:rule-003`; None for anything else.
pub fn row_action(id: &str) -> Option<(&'static str, &str)> {
    let (action, rule_id) = id.split_once(':')?;
    let action = ROW_ACTIONS.iter().copied().find(|known| *known == action)?;
    (rule_id.starts_with("rule-") && rule_id.len() > 5).then_some((action, rule_id))
}
