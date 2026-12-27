//! Reads one tool call of a model's reply into a checked `Call`: the keys each tool may have and
//! the range of every value. An unknown tool, an unknown key or a value out of range is an error.

use std::collections::BTreeSet;

use leko_core::models::{Penalty, Window};
use serde_json::{Map, Value};

use super::{Call, When};
use crate::dialog::model_calls::shown_card::Shown;
use crate::dialog::rule_draft::NameChoice;
use crate::dialog::spec::dialogue_flow::guided_finish::name_choice;
use crate::dialog::usage_answers::period_words::Period;

const MAX_SITES: usize = 10;
const MAX_APPS: usize = 5;
const MAX_MINUTES: u64 = 10_080;

pub(super) type Keys = Map<String, Value>;

/// Who sent the call, which decides what a new rule may leave out and which keys it may have.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Sender {
    /// A cloud model with no rule open: a new rule comes whole.
    Cloud,
    /// A model on this Mac: a new rule may lack its schedule; it has no name and no open-app choice.
    OnThisMac,
    /// A cloud model while a new rule is open: the call holds only the parts the message gives.
    OpenRule,
}

fn text_of(keys: &Keys, key: &str, most: usize) -> Result<String, String> {
    let text = keys.get(key).and_then(Value::as_str).ok_or_else(|| format!("{key} must be text"))?.trim();
    let clean = !text.is_empty() && text.chars().count() <= most && !text.chars().any(char::is_control);
    clean.then(|| text.to_string()).ok_or_else(|| format!("{key} is empty, too long or not plain"))
}

fn list_of<'a>(keys: &'a Keys, key: &str, most: usize) -> Result<Vec<&'a str>, String> {
    let Some(value) = keys.get(key) else { return Ok(Vec::new()) };
    let items = value.as_array().ok_or_else(|| format!("{key} must be a list"))?;
    if items.len() > most {
        return Err(format!("{key} is too long"));
    }
    items.iter().map(|item| item.as_str().ok_or_else(|| format!("{key} must hold text"))).collect()
}

/// `youtube.com` or `youtube.com/shorts` out of what the model wrote, or an error.
fn site(text: &str) -> Result<String, String> {
    let lower = text.trim().to_lowercase();
    let bare = lower.strip_prefix("https://").or_else(|| lower.strip_prefix("http://")).unwrap_or(&lower);
    let bare = bare.strip_prefix("www.").unwrap_or(bare).trim_end_matches('/');
    let (host, path) = bare.split_once('/').unwrap_or((bare, ""));
    let label = |part: &str| {
        !part.is_empty() && !part.starts_with('-') && !part.ends_with('-') && part.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
    };
    let last = host.rsplit('.').next().unwrap_or("");
    let good_host = host.contains('.') && host.split('.').all(label) && last.len() >= 2 && last.starts_with(|c: char| c.is_ascii_alphabetic());
    let good_path = !path.contains("..") && path.chars().all(|c| c.is_ascii_alphanumeric() || "-_./".contains(c));
    (good_host && good_path && bare.len() <= 100).then(|| bare.to_string()).ok_or_else(|| "a site is not a host name".to_string())
}

fn sites_of(keys: &Keys) -> Result<Vec<String>, String> {
    let mut sites: Vec<String> = Vec::new();
    for text in list_of(keys, "sites", MAX_SITES)? {
        let one = site(text)?;
        if !sites.contains(&one) {
            sites.push(one);
        }
    }
    Ok(sites)
}

fn rule_of(keys: &Keys) -> Result<String, String> {
    let id = text_of(keys, "rule", 40)?;
    let plain = id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_');
    plain.then_some(id).ok_or_else(|| "rule is not a rule id".to_string())
}

/// "HH:MM" as minutes after midnight.
fn clock(keys: &Keys, key: &str) -> Result<u32, String> {
    let text = text_of(keys, key, 5)?;
    let read = || {
        let (hour, minute) = text.split_once(':')?;
        let digits = |part: &str| part.len() == 2 && part.chars().all(|c| c.is_ascii_digit());
        let (hour, minute) = (digits(hour).then(|| hour.parse::<u32>().ok())??, digits(minute).then(|| minute.parse::<u32>().ok())??);
        (hour < 24 && minute < 60).then_some(hour * 60 + minute)
    };
    read().ok_or_else(|| format!("{key} is not a time"))
}

/// The day names a model on this Mac uses, Monday first.
const DAY_NAMES: [&str; 7] = ["mon", "tue", "wed", "thu", "fri", "sat", "sun"];

/// Days as the numbers 1 to 7 or as the short names.
fn days_of(keys: &Keys) -> Result<Vec<u32>, String> {
    let items = keys.get("days").and_then(Value::as_array).ok_or("days must be a list")?;
    let mut days = BTreeSet::new();
    for item in items {
        let named = || DAY_NAMES.iter().position(|name| item.as_str() == Some(name)).map(|at| at as u64 + 1);
        let day = item.as_u64().or_else(named).filter(|day| (1..=7).contains(day)).ok_or("a day is not 1 to 7")?;
        days.insert(day as u32);
    }
    if days.is_empty() || days.len() != items.len() {
        return Err("days are empty or repeated".to_string());
    }
    Ok(days.into_iter().collect())
}

/// Exactly one of the three ways to say when.
fn when_of(keys: &Keys) -> Result<When, String> {
    let has = |key: &str| keys.contains_key(key);
    match (has("always"), has("minutes"), has("days") || has("start") || has("end")) {
        (true, false, false) if keys["always"] == Value::Bool(true) => Ok(When::Always),
        (false, true, false) => {
            let minutes = keys["minutes"].as_u64().filter(|m| (1..=MAX_MINUTES).contains(m)).ok_or("minutes are out of range")?;
            Ok(When::Minutes(minutes as u32))
        }
        (false, false, true) => {
            let hour = |key: &str| has(key).then(|| clock(keys, key)).transpose();
            let days = has("days").then(|| days_of(keys)).transpose()?;
            match (days, hour("start")?, hour("end")?) {
                (_, Some(start), Some(end)) if start == end => Err("the start is the end".to_string()),
                (Some(days), Some(start_minute), Some(end_minute)) => Ok(When::Routine(days, Window { start_minute, end_minute })),
                (days, start, end) => Ok(When::Part { days, start, end }),
            }
        }
        _ => Err("the schedule is not one of the three kinds".to_string()),
    }
}

fn period_of(keys: &Keys) -> Result<Period, String> {
    match keys.get("period").and_then(Value::as_str) {
        Some("today") => Ok(Period::Today),
        Some("yesterday") => Ok(Period::Yesterday),
        Some("this_week") => Ok(Period::ThisWeek),
        Some("last_7_days") => Ok(Period::Last7),
        Some("this_month") => Ok(Period::ThisMonth),
        _ => Err("the period is not known".to_string()),
    }
}

/// `see_usage` of what is used most: the agreed word, and the kinds small models write in its place.
const MOST_WORDS: [&str; 5] = ["most", "site", "website", "websites", "app"];
/// `see_usage` of the full list: the agreed word, and the kinds small models write in its place.
const ALL_WORDS: [&str; 5] = ["all", "everything", "apps", "sites", "list"];
const WHEN_KEYS: [&str; 5] = ["always", "minutes", "days", "start", "end"];
/// What a cloud model may say about a new rule besides its target and its schedule.
const NAMING_KEYS: [&str; 3] = ["name", "default_name", "when_opened"];

/// The name a new rule is given: its own words, or the default one. None when the call names none.
fn name_of(keys: &Keys) -> Result<Option<NameChoice>, String> {
    let default = match keys.get("default_name") {
        None | Some(Value::Bool(false)) => false,
        Some(Value::Bool(true)) => true,
        Some(_) => return Err("default_name must be true or false".to_string()),
    };
    match (keys.contains_key("name"), default) {
        (true, true) => Err("the name is given twice".to_string()),
        (true, false) => Ok(Some(name_choice(&text_of(keys, "name", 60)?))),
        (false, true) => Ok(Some(NameChoice::Default)),
        (false, false) => Ok(None),
    }
}

/// What happens when an app of the rule is opened. None when the call does not say.
fn penalty_of(keys: &Keys) -> Result<Option<Penalty>, String> {
    match keys.get("when_opened").map(Value::as_str) {
        None => Ok(None),
        Some(Some("close")) => Ok(Some(Penalty::ForceClosePenalty)),
        Some(Some("minimize")) => Ok(Some(Penalty::ForceMinimize)),
        Some(_) => Err("when_opened is not close or minimize".to_string()),
    }
}

/// The keys a tool may have besides its name; None for a tool that is not on the list.
fn allowed(tool: &str, sender: Sender) -> Option<Vec<&'static str>> {
    let own: &[&str] = match tool {
        "see_usage" => &["of", "period"],
        "explain_word" => &["word"],
        "show" => &["what", "rule", "period"],
        "add_rule" => &["sites", "apps"],
        "set_schedule" | "delete_rule" | "seal_rule" | "ask_pass" | "start_pomodoro" => &["rule"],
        "add_sites" | "remove_sites" => &["rule", "sites"],
        "rename_rule" => &["rule", "name"],
        "describe_rule" => &["rule", "text"],
        "turn_rule" => &["rule", "on"],
        // Only a cloud model presses a button of the card that waits.
        "press" if sender != Sender::OnThisMac => &["button"],
        _ => return None,
    };
    let timed: &[&str] = if matches!(tool, "add_rule" | "set_schedule") { &WHEN_KEYS } else { &[] };
    let naming: &[&str] = if tool == "add_rule" && sender != Sender::OnThisMac { &NAMING_KEYS } else { &[] };
    Some([own, timed, naming].concat())
}

/// One checked call. What a new rule may leave out depends on who sent it.
pub(super) fn call(value: &Value, sender: Sender) -> Result<Call, String> {
    let keys = value.as_object().ok_or("a call must be an object")?;
    let tool = keys.get("tool").and_then(Value::as_str).ok_or("a call has no tool name")?;
    let allowed = allowed(tool, sender).ok_or("the tool is not on the list")?;
    if keys.keys().any(|key| key != "tool" && !allowed.contains(&key.as_str())) {
        return Err(format!("{tool} has a key it does not take"));
    }
    Ok(match tool {
        "see_usage" => {
            let of = text_of(keys, "of", 60)?;
            if MOST_WORDS.contains(&of.to_lowercase().as_str()) {
                return Ok(Call::SeeMost { period: period_of(keys)? });
            }
            if ALL_WORDS.contains(&of.to_lowercase().as_str()) {
                return Ok(Call::SeeAll { period: period_of(keys)? });
            }
            Call::SeeUsage { name: (!of.eq_ignore_ascii_case("mac")).then_some(of), period: period_of(keys)? }
        }
        "explain_word" => Call::ExplainWord { word: text_of(keys, "word", 60)? },
        "show" => Call::Show(Shown::read(keys)?),
        "add_rule" => {
            let apps: Vec<String> = list_of(keys, "apps", MAX_APPS)?.into_iter().map(|app| app.trim().to_string()).collect();
            let sites = sites_of(keys)?;
            // For a rule that is open, the call adds parts to it: the target may be there already.
            let adds = sender == Sender::OpenRule;
            if apps.iter().any(|app| app.is_empty() || app.chars().count() > 60) || (!adds && sites.is_empty() && apps.is_empty()) {
                return Err("a new rule needs a site or an app".to_string());
            }
            let timed = WHEN_KEYS.iter().any(|key| keys.contains_key(*key));
            let when = if sender != Sender::Cloud && !timed { When::Part { days: None, start: None, end: None } } else { when_of(keys)? };
            if sender != Sender::OnThisMac && matches!(when, When::Part { .. }) && timed {
                return Err("a new rule needs its days, its start and its end".to_string());
            }
            let (name, penalty) = (name_of(keys)?, penalty_of(keys)?);
            if adds && sites.is_empty() && apps.is_empty() && !timed && name.is_none() && penalty.is_none() {
                return Err("the call adds nothing to the rule".to_string());
            }
            Call::AddRule { sites, apps, when, name, penalty }
        }
        "set_schedule" => Call::SetSchedule { rule_id: rule_of(keys)?, when: when_of(keys)? },
        "add_sites" | "remove_sites" => {
            let sites = sites_of(keys)?;
            if sites.is_empty() {
                return Err("no site is named".to_string());
            }
            Call::SetSites { rule_id: rule_of(keys)?, sites, remove: tool == "remove_sites" }
        }
        "rename_rule" => Call::Rename { rule_id: rule_of(keys)?, name: text_of(keys, "name", 60)? },
        "describe_rule" => Call::Describe { rule_id: rule_of(keys)?, text: text_of(keys, "text", 200)? },
        "turn_rule" => Call::Turn { rule_id: rule_of(keys)?, on: keys.get("on").and_then(Value::as_bool).ok_or("on must be true or false")? },
        "delete_rule" => Call::Delete { rule_id: rule_of(keys)? },
        "seal_rule" => Call::Seal { rule_id: rule_of(keys)? },
        "ask_pass" => Call::Pass { rule_id: rule_of(keys)? },
        // Any name is read here, an empty one too: the press check refuses what is not shown.
        "press" => Call::Press { button: keys.get("button").and_then(Value::as_str).unwrap_or("").trim().chars().take(60).collect() },
        _ => Call::Pomodoro { rule_id: rule_of(keys)? },
    })
}
