//! Reads what the picked cloud model sent back: words for the user and up to three tool calls.
//! Everything is checked here before anything runs. An unknown tool, an unknown key or a value out
//! of range makes the whole reply unusable, so one bad call stops every call.

use std::collections::BTreeSet;

use leko_core::models::Window;
use serde_json::{Map, Value};

use crate::dialog::model_calls::shown_card::Shown;
use crate::dialog::usage_answers::period_words::Period;

/// The most tool calls one reply may hold.
pub const MAX_CALLS: usize = 3;
/// The longest answer that is shown.
pub const SAY_CHARS: usize = 1200;
const MAX_SITES: usize = 10;
const MAX_APPS: usize = 5;
const MAX_MINUTES: u64 = 10_080;

type Keys = Map<String, Value>;

/// When a rule is in force.
#[derive(Debug, Clone, PartialEq)]
pub enum When {
    Always,
    Minutes(u32),
    Routine(Vec<u32>, Window),
    /// Only the days or only an hour, for a saved rule: what is not named stays as the rule has it.
    Part { days: Option<Vec<u32>>, start: Option<u32>, end: Option<u32> },
}

/// One checked tool call.
#[derive(Debug, Clone, PartialEq)]
pub enum Call {
    SeeUsage { name: Option<String>, period: Period },
    /// `see_usage` of "most": the apps and the site used the most.
    SeeMost { period: Period },
    /// `see_usage` of "all": every app and site of the period, up to 10 of each.
    SeeAll { period: Period },
    ExplainWord { word: String },
    /// A card for the rules, one rule or the usage, with the app's own line in place of the model's words.
    Show(Shown),
    AddRule { sites: Vec<String>, apps: Vec<String>, when: When },
    SetSchedule { rule_id: String, when: When },
    SetSites { rule_id: String, sites: Vec<String>, remove: bool },
    Rename { rule_id: String, name: String },
    /// Words a model wrote for a rule's description: shown on the edit card, never saved by the call.
    Describe { rule_id: String, text: String },
    Turn { rule_id: String, on: bool },
    Delete { rule_id: String },
    Seal { rule_id: String },
    Pass { rule_id: String },
    Pomodoro { rule_id: String },
}

impl Call {
    /// True for a tool that only looks something up.
    pub fn reads(&self) -> bool {
        matches!(self, Call::SeeUsage { .. } | Call::SeeMost { .. } | Call::SeeAll { .. } | Call::ExplainWord { .. } | Call::Show(_))
    }

    /// The rule the call is about, if it is about a saved one.
    pub fn rule_id(&self) -> Option<&str> {
        match self {
            Call::SeeUsage { .. } | Call::SeeMost { .. } | Call::SeeAll { .. } | Call::ExplainWord { .. } | Call::AddRule { .. } => None,
            Call::Show(shown) => shown.rule_id(),
            Call::SetSchedule { rule_id, .. }
            | Call::SetSites { rule_id, .. }
            | Call::Rename { rule_id, .. }
            | Call::Describe { rule_id, .. }
            | Call::Turn { rule_id, .. }
            | Call::Delete { rule_id }
            | Call::Seal { rule_id }
            | Call::Pass { rule_id }
            | Call::Pomodoro { rule_id } => Some(rule_id),
        }
    }

    /// The name the model uses for the tool.
    pub fn tool(&self) -> &'static str {
        match self {
            Call::SeeUsage { .. } | Call::SeeMost { .. } | Call::SeeAll { .. } => "see_usage",
            Call::ExplainWord { .. } => "explain_word",
            Call::Show(_) => "show",
            Call::AddRule { .. } => "add_rule",
            Call::SetSchedule { .. } => "set_schedule",
            Call::SetSites { remove: false, .. } => "add_sites",
            Call::SetSites { remove: true, .. } => "remove_sites",
            Call::Rename { .. } => "rename_rule",
            Call::Describe { .. } => "describe_rule",
            Call::Turn { .. } => "turn_rule",
            Call::Delete { .. } => "delete_rule",
            Call::Seal { .. } => "seal_rule",
            Call::Pass { .. } => "ask_pass",
            Call::Pomodoro { .. } => "start_pomodoro",
        }
    }
}

/// A usable reply: the words, and the calls in the order given.
#[derive(Debug, Clone, PartialEq)]
pub struct Said {
    pub say: String,
    pub calls: Vec<Call>,
}

/// One line of at most `most` characters.
fn one_line(text: &str, most: usize) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(most).collect()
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

/// The keys a tool may have besides its name; None for a tool that is not on the list.
fn allowed(tool: &str) -> Option<Vec<&'static str>> {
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
        _ => return None,
    };
    let timed: &[&str] = if matches!(tool, "add_rule" | "set_schedule") { &WHEN_KEYS } else { &[] };
    Some([own, timed].concat())
}

/// One checked call. With `open` a new rule may come without its whole schedule.
fn call(value: &Value, open: bool) -> Result<Call, String> {
    let keys = value.as_object().ok_or("a call must be an object")?;
    let tool = keys.get("tool").and_then(Value::as_str).ok_or("a call has no tool name")?;
    let allowed = allowed(tool).ok_or("the tool is not on the list")?;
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
            if apps.iter().any(|app| app.is_empty() || app.chars().count() > 60) || (sites.is_empty() && apps.is_empty()) {
                return Err("a new rule needs a site or an app".to_string());
            }
            let when = if open && !WHEN_KEYS.iter().any(|key| keys.contains_key(*key)) { When::Part { days: None, start: None, end: None } } else { when_of(keys)? };
            if !open && matches!(when, When::Part { .. }) {
                return Err("a new rule needs its days, its start and its end".to_string());
            }
            Call::AddRule { sites, apps, when }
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
        _ => Call::Pomodoro { rule_id: rule_of(keys)? },
    })
}

/// The object from the first brace to the last one, so a code fence or a sentence around it is fine.
fn object_in(text: &str) -> Option<Keys> {
    let (start, end) = (text.find('{')?, text.rfind('}')?);
    match serde_json::from_str(text.get(start..=end)?).ok()? {
        Value::Object(keys) => Some(keys),
        _ => None,
    }
}

/// Reads one reply. Plain sentences with no object are the answer itself; an error means nothing
/// in the reply may be used.
pub fn read(text: &str) -> Result<Said, String> {
    read_keys(text, object_in(text), false)
}

/// The same for a model on this Mac. A new rule may lack its schedule, so the app can ask for it.
/// When the message names just a length, a clock time beside the minutes says nothing.
pub fn read_on_this_mac(text: &str, only_length: bool) -> Result<Said, String> {
    let mut keys = object_in(text);
    let calls = keys.as_mut().and_then(|keys| keys.get_mut("tools")).and_then(Value::as_array_mut);
    for call in calls.into_iter().flatten().filter_map(Value::as_object_mut).filter(|call| only_length && call.contains_key("minutes")) {
        ["days", "start", "end"].iter().for_each(|key| drop(call.remove(*key)));
    }
    read_keys(text, keys, true)
}

fn read_keys(text: &str, keys: Option<Keys>, open: bool) -> Result<Said, String> {
    let Some(keys) = keys else {
        let say = one_line(text, SAY_CHARS);
        if say.is_empty() || say.starts_with('{') || say.contains("\"tool") {
            return Err("the reply cannot be read".to_string());
        }
        return Ok(Said { say, calls: Vec::new() });
    };
    if keys.keys().any(|key| key != "say" && key != "tools") {
        return Err("the reply has a key that is not agreed".to_string());
    }
    let say = match keys.get("say") {
        None => String::new(),
        Some(value) => one_line(value.as_str().ok_or("say must be text")?, SAY_CHARS),
    };
    let calls = match keys.get("tools") {
        None => Vec::new(),
        Some(value) => value.as_array().ok_or("tools must be a list")?.iter().map(|value| call(value, open)).collect::<Result<Vec<_>, _>>()?,
    };
    if calls.len() > MAX_CALLS || (calls.is_empty() && say.is_empty()) {
        return Err("too many calls, or nothing at all".to_string());
    }
    Ok(Said { say, calls })
}
