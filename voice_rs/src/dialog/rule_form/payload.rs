//! The structured payloads a reply card carries next to its text: the Rule Form during guided
//! create or edit, and the rules table on "What rules do I have?". The newest payload is held the
//! way the footer is held, so the card sent after a turn carries it. A reply with no payload
//! clears it.

use std::sync::Mutex;

use leko_core::models::{Pass, Sharing, Target, TimeBasedSchedule, UsageLimit};
use leko_core::TechnologyManagementRule as Rule;
use serde_json::{json, Value};

use super::card_payloads;
use crate::conversation::time_style;
use crate::dialog::setup::rule_view::seal_kind;
use crate::times_and_lists::day_words::day_names;
use crate::times_and_lists::target_count::first_and_count;

/// The fields of the Rule Form, in the order the pill shows them. `jump_field` names one of these.
pub const FIELDS: [&str; 8] = ["name", "target", "schedule", "sharing", "penalty", "pass", "seal", "description"];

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

/// Saved app ids as the names the app list found for them ("App Store"); an unknown id stays as is.
fn app_names(ids: &[String]) -> Vec<String> {
    ids.iter().map(|id| crate::app_catalog::app_list::name_of(id).unwrap_or_else(|| id.clone())).collect()
}

/// Every name a rule acts on and what they are called together ("websites", "apps", "targets");
/// no names for a rule on the whole device or on a custom text.
pub fn target_names(target: &Target) -> (Vec<String>, &'static str) {
    match target {
        Target::SpecificApps { apps } => (app_names(apps), "apps"),
        Target::AllowOnlyApps { allowed_apps } => (app_names(allowed_apps), "apps"),
        Target::SpecificWebsites { sites } => (sites.clone(), "websites"),
        Target::AllowOnlyWebsites { allowed_sites, .. } => (allowed_sites.clone(), "websites"),
        Target::TopicDetectedWebsites { topics, policy_packs } => ([topics.clone(), policy_packs.clone()].concat(), "targets"),
        Target::WholeDevice { .. } | Target::CustomWebsiteRule { .. } => (Vec::new(), "targets"),
    }
}

/// What the rule acts on, as plain words: the first name and a count ("youtube.com +20") for
/// websites and apps, the kind in front for the other kinds.
pub fn target_words(target: &Target) -> String {
    let kind = target.display_name();
    let (names, _) = target_names(target);
    let what = match target {
        Target::SpecificApps { .. } | Target::SpecificWebsites { .. } => return if names.is_empty() { kind.to_string() } else { first_and_count(&names) },
        Target::WholeDevice { action } => action.display_name().to_string(),
        Target::CustomWebsiteRule { text, .. } => text.clone(),
        _ => first_and_count(&names),
    };
    if what.is_empty() { kind.to_string() } else { format!("{kind}: {what}") }
}

/// `card` with the `targets` (every name) and `noun` entries next to its target words.
pub fn target_entries(card: Value, target: &Target) -> Value {
    let (names, noun) = target_names(target);
    with_names(card, &names, noun)
}

fn with_names(mut card: Value, names: &[String], noun: &str) -> Value {
    if let Some(object) = card.as_object_mut() {
        object.insert("targets".to_string(), json!(names));
        object.insert("noun".to_string(), json!(noun));
    }
    card
}

/// Minutes after midnight as "09:00" or "9:00 AM", in the style the user chose.
pub fn clock(minute: u32) -> String {
    time_style::clock(minute)
}

/// When the rule is on, as plain words.
pub fn schedule_words(rule: &Rule) -> String {
    let usage = match &rule.schedule.usage_based {
        Some(UsageLimit::TimeLimit { minutes, period, .. }) => Some(format!("Time Limit: {minutes} minutes {period:?}")),
        Some(UsageLimit::SessionLimit { max_sessions, period }) => Some(format!("Session Limit: {max_sessions} sessions {period:?}")),
        None => None,
    };
    if let Some(usage) = usage {
        return usage;
    }
    match &rule.schedule.time_based {
        TimeBasedSchedule::AlwaysOnSchedule => "Always On".to_string(),
        TimeBasedSchedule::OneTimeSchedule { start_at, end_at } => {
            let span = span_in(start_at, end_at, &chrono::Local).unwrap_or_else(|| format!("{start_at} to {end_at}"));
            format!("One-Time: {span}")
        }
        TimeBasedSchedule::RoutineSchedule { days, windows } => {
            let hours: Vec<String> = windows.iter().map(|w| format!("{} to {}", clock(w.start_minute), clock(w.end_minute))).collect();
            format!("{}, {}", day_names(days), hours.join(", "))
        }
        TimeBasedSchedule::PomodoroSchedule { work_minutes, break_minutes, cycles, .. } => {
            format!("Pomodoro: {work_minutes} work, {break_minutes} break, {cycles} cycles")
        }
    }
}

/// A one-time span in `zone` as "Dec 15, 6:52 PM to 7:22 PM"; the end keeps its date only when it
/// falls on another day. None when either time is not an RFC 3339 time.
pub fn span_in<Z: chrono::TimeZone>(start: &str, end: &str, zone: &Z) -> Option<String>
where
    Z::Offset: std::fmt::Display,
{
    let at = |s: &str| chrono::DateTime::parse_from_rfc3339(s).ok().map(|t| t.with_timezone(zone));
    let (start, end) = (at(start)?, at(end)?);
    let time = time_style::pattern();
    let with_date = format!("%b %-d, {time}");
    let end_format = if start.date_naive() == end.date_naive() { time } else { with_date.as_str() };
    Some(format!("{} to {}", start.format(&with_date), end.format(end_format)))
}

/// What a card shows for a field that is not set.
const UNSET: &str = "N/A";

fn pass_words(rule: &Rule) -> &'static str {
    if rule.pass == Pass::NoPass { UNSET } else { "Earn Pass" }
}

fn seal_words(rule: &Rule) -> &'static str {
    if rule.seal == leko_core::models::Seal::NoSeal { UNSET } else { seal_kind(&rule.seal) }
}

fn penalty_words(rule: &Rule) -> Option<String> {
    rule.penalty.map(|penalty| penalty.display_name().to_string())
}

/// "Shared" or "Separate" for a website time limit on two or more sites; None for any other rule.
pub fn sharing_words(rule: &Rule) -> Option<&'static str> {
    match (&rule.schedule.usage_based, &rule.target) {
        (Some(UsageLimit::TimeLimit { sharing, .. }), Target::SpecificWebsites { sites }) if sites.len() >= 2 => {
            Some(if *sharing == Sharing::Separate { "Separate" } else { "Shared" })
        }
        _ => None,
    }
}

/// The Rule Form of one rule: one entry per field, each with its words. A Whole Device rule has no
/// penalty field. `editing` is true while the pill edits an existing rule.
pub fn rule_form(rule: &Rule, editing: bool) -> Value {
    let pass = pass_words(rule);
    let mut fields = vec![
        json!({ "field": "name", "label": "Rule Name", "value": rule.name }),
        target_entries(json!({ "field": "target", "label": "Target", "value": target_words(&rule.target) }), &rule.target),
        json!({ "field": "schedule", "label": "Schedule", "value": schedule_words(rule) }),
    ];
    if let Some(sharing) = sharing_words(rule) {
        fields.push(json!({ "field": "sharing", "label": "Limit", "value": sharing }));
    }
    if let Some(penalty) = penalty_words(rule) {
        fields.push(json!({ "field": "penalty", "label": "Penalty", "value": penalty }));
    }
    fields.push(json!({ "field": "pass", "label": "Pass", "value": pass }));
    fields.push(json!({ "field": "seal", "label": "Seal", "value": seal_words(rule) }));
    let card = json!({ "rule_form": { "rule_id": rule.id, "editing": editing, "enabled": rule.enabled, "fields": fields } });
    let settle = if editing { card_payloads::edit_settle(&rule.name) } else { card_payloads::rule_settle(&rule.name) };
    with_settle_value(card, settle)
}

/// `card` with `settle` set as its summary.
pub(super) fn with_settle_value(mut card: Value, settle: Value) -> Value {
    if let Some(object) = card.as_object_mut() {
        object.insert("settle".to_string(), settle);
    }
    card
}

/// The Rule Form field a guided question fills in; None for a node that is not a form step.
pub fn node_field(node: &str) -> Option<&'static str> {
    Some(match node {
        "ask_target_kind" | "ask_app_kind" | "ask_website_kind" | "ask_device_action" | "pick_site" | "pick_app" | "pick_topic"
        | "speak_custom" | "ask_which_app" | "ask_term" => "target",
        "ask_schedule" | "ask_time_kind" | "ask_one_time_length" | "ask_routine_hours" | "ask_usage_kind" | "ask_time_limit"
        | "ask_session_limit" | "ask_pomodoro" | "ask_time_period" | "ask_session_period" | "ask_time_limit_weekly"
        | "ask_time_limit_monthly" | "ask_session_limit_weekly" | "ask_session_limit_monthly" | "ask_limit_sharing" => "schedule",
        "ask_pass_kind" => "pass",
        "ask_penalty" => "penalty",
        "ask_rule_name" => "name",
        _ => return None,
    })
}

/// The maeve.toml key of the settle label a guided question shows; None for a node with no group,
/// which settles into the general `card.settle_setup` line.
pub fn node_label_key(node: &str) -> Option<&'static str> {
    Some(match node {
        "ask_target_kind" | "ask_app_kind" | "ask_website_kind" | "ask_device_action" | "pick_site" | "pick_app" | "pick_topic"
        | "speak_custom" | "ask_which_app" | "ask_term" => "card.settle_setup_target",
        "ask_schedule" | "ask_time_kind" | "ask_usage_kind" | "ask_time_period" | "ask_session_period" => "card.settle_setup_type",
        "ask_time_limit" | "ask_session_limit" | "ask_time_limit_weekly" | "ask_time_limit_monthly" | "ask_session_limit_weekly"
        | "ask_session_limit_monthly" => "card.settle_setup_limit",
        "ask_one_time_length" | "ask_routine_hours" | "ask_pomodoro" => "card.settle_setup_hours",
        "ask_penalty" => "card.settle_setup_penalty",
        "ask_pass_kind" => "card.settle_setup_pass",
        "ask_rule_name" => "card.settle_setup_name",
        "ask_limit_sharing" => "card.settle_setup_sharing",
        _ => return None,
    })
}

/// The Rule Form while a guided create is still asking: a field is `chosen` only when the draft holds
/// the user's answer for it, so a default or suggested value never shows in an unanswered box. The
/// step being asked is `active`. Pass and seal are answered only once the rule is made.
pub fn draft_form(draft: &crate::dialog::rule_draft::RuleDraft, node: &str) -> Option<Value> {
    let active = if node == "review_rule" { "" } else { node_field(node)? };
    let (names, noun) = {
        let apps: Vec<String> = draft.apps.iter().map(|app| app.name.clone()).collect();
        let others = [draft.sites.clone(), draft.packs.clone(), draft.topics.clone()].concat();
        let noun = crate::times_and_lists::target_count::noun(others.len(), apps.len());
        ([apps, others].concat(), noun)
    };
    let target = match draft.device {
        Some(device) => device.display_name().to_string(),
        None => first_and_count(&names),
    };
    let schedule = if draft.pomodoro {
        "Pomodoro"
    } else if draft.routine.is_some() {
        "Routine"
    } else if draft.usage.is_some() {
        "Usage Limit"
    } else if draft.always_on {
        "Always On"
    } else if draft.minutes.is_some() || draft.until.is_some() {
        "One-Time"
    } else {
        ""
    };
    // A picked model's draft was not answered step by step, so the card says its days and hours in words.
    let said = match (&draft.routine, draft.minutes) {
        (Some((days, window)), _) if draft.asked_by_model => Some(format!("{}, {} to {}", day_names(days), clock(window.start_minute), clock(window.end_minute))),
        (None, Some(minutes)) if draft.asked_by_model && schedule == "One-Time" => Some(format!("One-Time: {}", crate::dialog::spoken_length::say_minutes(minutes))),
        _ => None,
    };
    let schedule = said.as_deref().unwrap_or(schedule);
    let name = match &draft.name {
        Some(crate::dialog::rule_draft::NameChoice::Typed(text)) => text.clone(),
        _ => String::new(),
    };
    let field = |key: &str, label: &str, value: String, chosen: bool| json!({ "field": key, "label": label, "value": value, "chosen": chosen && key != active });
    let mut fields = vec![
        field("name", "Rule Name", name.clone(), draft.name.is_some()),
        with_names(field("target", "Target", target.clone(), !target.is_empty()), if draft.device.is_some() { &[] } else { &names }, noun),
        field("schedule", "Schedule", schedule.to_string(), !schedule.is_empty()),
    ];
    if draft.device.is_none() {
        let words = draft.penalty.map(|p| p.display_name().to_string()).unwrap_or_default();
        fields.push(field("penalty", "Penalty", words, draft.penalty.is_some()));
    }
    fields.push(field("pass", "Pass", String::new(), false));
    fields.push(field("seal", "Seal", String::new(), false));
    Some(json!({ "rule_form": { "rule_id": "", "editing": false, "enabled": true, "active": active, "fields": fields } }))
}

/// The rules table: one row per rule with the actions the pill may send for it.
pub fn rules_table(rules: &[Rule]) -> Value { rules_table_gated(rules, &[]) }

/// The rules table with each row gated by the edit gate. `locked[i]` is true when `core::allow_edit`
/// refuses to weaken rule `i` right now (a sealed rule): its row is shown as sealed and carries only
/// the actions that do not weaken it, so the pill loads no chip for a denied action. A rule with no
/// entry in `locked` is gated by its seal alone.
pub fn rules_table_gated(rules: &[Rule], locked: &[bool]) -> Value {
    let rows: Vec<Value> = rules
        .iter()
        .enumerate()
        .map(|(i, rule)| {
            let sealed = locked.get(i).copied().unwrap_or(rule.seal != leko_core::models::Seal::NoSeal);
            table_row(rule, sealed, locked.get(i).copied().unwrap_or(false))
        })
        .collect();
    let on = rules.iter().filter(|rule| rule.enabled).count();
    let card = json!({ "rules_table": { "rows": rows, "on": on, "off": rules.len() - on } });
    with_settle_value(card, card_payloads::rules_settle(rules.len()))
}

/// One row of the rules table. `sealed` shows its lock; a `denied` row carries no action that weakens it.
fn table_row(rule: &Rule, sealed: bool, denied: bool) -> Value {
    let actions: Vec<&str> = ROW_ACTIONS.iter().copied().filter(|a| !(denied && matches!(*a, "toggle" | "delete"))).collect();
    target_entries(json!({
        "id": rule.id,
        "name": rule.name,
        "target": target_words(&rule.target),
        "schedule": schedule_words(rule),
        "penalty": penalty_words(rule).unwrap_or_else(|| UNSET.to_string()),
        "seal": seal_words(rule),
        "pass": pass_words(rule),
        "enabled": rule.enabled,
        "sealed": sealed,
        "actions": actions,
    }), &rule.target)
}

/// The card of one rule the user asked to see: its Rule Form with the rule's table row as `view`.
/// Only a payload with `view` draws the rule's own card; `locked` gates it as the table gates a row.
pub fn rule_view(rule: &Rule, locked: bool) -> Value {
    let mut card = rule_form(rule, false);
    card["rule_form"]["view"] = table_row(rule, locked, locked);
    card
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

/// The action and rule id of a row pick id such as `edit:rule-003`; None for anything else. A click
/// on the row itself is `show`: it opens the rule's own card.
pub fn row_action(id: &str) -> Option<(&'static str, &str)> {
    let (action, rule_id) = id.split_once(':')?;
    let action = ROW_ACTIONS.iter().copied().chain(["show"]).find(|known| *known == action)?;
    (rule_id.starts_with("rule-") && rule_id.len() > 5).then_some((action, rule_id))
}
