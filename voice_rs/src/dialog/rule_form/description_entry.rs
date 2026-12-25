//! The description of a rule on its cards. The user's own words come from the descriptions file;
//! a rule with none gets a plain one made from the rule when it is shown and never saved, so it
//! cannot be out of date. Times follow the Time style through the one clock the cards use.

use leko_core::models::{DeviceAction, Penalty, Period, Target, TimeBasedSchedule, UsageLimit};
use leko_core::store::description_file::{Descriptions, MAX_CHARS};
use leko_core::TechnologyManagementRule as Rule;
use serde_json::{json, Value};

use super::payload::{clock, span_in, target_names};
use crate::times_and_lists::day_words::day_names;

/// Names listed one by one; more than this reads as a count.
const LISTED: usize = 3;

fn period_word(period: &Period) -> &'static str {
    match period {
        Period::Daily => "a day",
        Period::Weekly => "a week",
        Period::Monthly => "a month",
    }
}

fn names_words(target: &Target) -> String {
    let (names, noun) = target_names(target);
    match names.as_slice() {
        [] => String::new(),
        [one] => one.clone(),
        all if all.len() <= LISTED => format!("{} and {}", all[..all.len() - 1].join(", "), all[all.len() - 1]),
        all => format!("{} {noun}", all.len()),
    }
}

/// What the rule does to its target: "Closes youtube.com", "Minimizes 5 apps", "Locks the screen".
fn action_words(rule: &Rule) -> String {
    let verb = if rule.penalty == Some(Penalty::ForceMinimize) { "Minimizes" } else { "Closes" };
    let names = names_words(&rule.target);
    match &rule.target {
        Target::WholeDevice { action } => match action {
            DeviceAction::LockScreen => "Locks the screen",
            DeviceAction::Logoff => "Logs you off",
            DeviceAction::Restart => "Restarts the Mac",
            DeviceAction::Shutdown => "Shuts the Mac down",
        }
        .to_string(),
        Target::AllowOnlyApps { .. } | Target::AllowOnlyWebsites { .. } => format!("{verb} everything except {names}"),
        Target::TopicDetectedWebsites { .. } => format!("{verb} sites about {names}"),
        Target::CustomWebsiteRule { .. } => format!("{verb} sites that match its own rule"),
        _ => format!("{verb} {names}"),
    }
}

/// When the rule is on: "all the time", "on weekdays, 9:00 AM to 5:00 PM", "after 60 minutes a day".
fn when_words(rule: &Rule) -> String {
    match &rule.schedule.usage_based {
        Some(UsageLimit::TimeLimit { minutes, period, .. }) => return format!("after {minutes} minutes {}", period_word(period)),
        Some(UsageLimit::SessionLimit { max_sessions, period }) => return format!("after {max_sessions} sessions {}", period_word(period)),
        None => {}
    }
    match &rule.schedule.time_based {
        TimeBasedSchedule::AlwaysOnSchedule => "all the time".to_string(),
        TimeBasedSchedule::OneTimeSchedule { start_at, end_at } => {
            span_in(start_at, end_at, &chrono::Local).map_or_else(|| "for a set time".to_string(), |span| format!("from {span}"))
        }
        TimeBasedSchedule::RoutineSchedule { days, windows } => {
            let hours: Vec<String> = windows.iter().map(|w| format!("{} to {}", clock(w.start_minute), clock(w.end_minute))).collect();
            let named = day_names(days);
            let on = match named.as_str() {
                "Every day" => "every day".to_string(),
                "Weekdays" | "Weekends" => format!("on {}", named.to_lowercase()),
                _ => format!("on {named}"),
            };
            format!("{on}, {}", hours.join(", "))
        }
        TimeBasedSchedule::PomodoroSchedule { work_minutes, break_minutes, cycles, .. } => {
            format!("in {cycles} cycles of {work_minutes} minutes work and {break_minutes} minutes break")
        }
    }
}

/// The plain description of a rule, at most 200 characters. A rule that is off says so.
pub fn plain(rule: &Rule) -> String {
    let when = if matches!(rule.target, Target::WholeDevice { .. }) && matches!(rule.schedule.time_based, TimeBasedSchedule::AlwaysOnSchedule) {
        String::new()
    } else {
        format!(" {}", when_words(rule))
    };
    let mut line = format!("{}{when}", action_words(rule));
    if !rule.enabled {
        line.push_str(" (turned off)");
    }
    line.push('.');
    if line.chars().count() > MAX_CHARS {
        line = line.chars().take(MAX_CHARS - 1).collect::<String>() + "\u{2026}";
    }
    line
}

/// The user's words for the rule, if it has them.
pub fn own<'a>(rule: &Rule, saved: &'a Descriptions) -> Option<&'a str> {
    saved.text_for(&rule.id, &rule.created_at)
}

/// What the card shows: the user's words, or the plain description.
pub fn shown(rule: &Rule, saved: &Descriptions) -> String {
    own(rule, saved).map_or_else(|| plain(rule), str::to_string)
}

fn with_note(mut card: Value, saved: &Descriptions) -> Value {
    if let (Some(note), Some(map)) = (&saved.damaged, card.as_object_mut()) {
        map.insert("description_note".to_string(), Value::from(note.as_str()));
    }
    card
}

/// The rules table with each row's `description` and, when the user wrote it, `own`.
pub fn add_to_table(mut table: Value, rules: &[Rule], saved: &Descriptions) -> Value {
    if let Some(rows) = table.get_mut("rules_table").and_then(|t| t.get_mut("rows")).and_then(Value::as_array_mut) {
        for (row, rule) in rows.iter_mut().zip(rules) {
            row["description"] = Value::from(shown(rule, saved));
            row["own"] = Value::from(own(rule, saved).is_some());
        }
    }
    with_note(table, saved)
}

/// `add_to_form` with the descriptions read from the file next to `rules_path`.
pub fn with_saved(card: Value, rule: &Rule, rules_path: &std::path::Path, waiting: Option<&str>) -> Value {
    add_to_form(card, rule, &leko_core::store::description_file::load(rules_path), waiting)
}

/// The edit card (or any rule form) with a Description field. `waiting` is a model's text that
/// is staged and not saved yet: it shows in place of the saved words.
pub fn add_to_form(mut card: Value, rule: &Rule, saved: &Descriptions, waiting: Option<&str>) -> Value {
    let words = waiting.map_or_else(|| shown(rule, saved), str::to_string);
    let own = waiting.is_some() || own(rule, saved).is_some();
    if let Some(fields) = card.get_mut("rule_form").and_then(|f| f.get_mut("fields")).and_then(Value::as_array_mut) {
        // A model's words are marked on the card until the user saves them.
        let label = if waiting.is_some() { "Description (not saved)" } else { "Description" };
        fields.push(json!({ "field": "description", "label": label, "value": words, "own": own, "locked": false, "choices": [], "waiting": waiting.is_some() }));
    }
    with_note(card, saved)
}
