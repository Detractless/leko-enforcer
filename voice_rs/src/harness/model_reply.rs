//! Reads what the picked cloud model sent back: words for the user and up to three tool calls.
//! Everything is checked here before anything runs. An unknown tool, an unknown key or a value out
//! of range makes the whole reply unusable, so one bad call stops every call.

mod call_parse;
pub mod press_check;

use leko_core::models::{Penalty, Window};
use serde_json::Value;

use self::call_parse::{call, Keys, Sender};
use crate::dialog::model_calls::shown_card::Shown;
use crate::dialog::rule_draft::NameChoice;
use crate::dialog::usage_answers::period_words::Period;

/// The most tool calls one reply may hold.
pub const MAX_CALLS: usize = 3;
/// The longest answer that is shown.
pub const SAY_CHARS: usize = 1200;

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
    /// A new rule, or parts for the one being made. The name and what happens when an app is opened
    /// come from a cloud model only; None means the call does not say.
    AddRule { sites: Vec<String>, apps: Vec<String>, when: When, name: Option<NameChoice>, penalty: Option<Penalty> },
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
    /// A press of a button of the card that waits, by the name the button shows.
    Press { button: String },
}

impl Call {
    /// True for a tool that only looks something up.
    pub fn reads(&self) -> bool {
        matches!(self, Call::SeeUsage { .. } | Call::SeeMost { .. } | Call::SeeAll { .. } | Call::ExplainWord { .. } | Call::Show(_))
    }

    /// The rule the call is about, if it is about a saved one.
    pub fn rule_id(&self) -> Option<&str> {
        match self {
            Call::SeeUsage { .. } | Call::SeeMost { .. } | Call::SeeAll { .. } | Call::ExplainWord { .. } | Call::AddRule { .. } | Call::Press { .. } => None,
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
            Call::Press { .. } => "press",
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
    read_keys(text, object_in(text), Sender::Cloud)
}

/// The same while a new rule is being made: one `add_rule` may hold only the parts the message gives.
pub fn read_for_open_rule(text: &str) -> Result<Said, String> {
    read_keys(text, object_in(text), Sender::OpenRule)
}

/// The same for a model on this Mac. A new rule may lack its schedule, so the app can ask for it.
/// When the message names just a length, a clock time beside the minutes says nothing.
pub fn read_on_this_mac(text: &str, only_length: bool) -> Result<Said, String> {
    let mut keys = object_in(text);
    let calls = keys.as_mut().and_then(|keys| keys.get_mut("tools")).and_then(Value::as_array_mut);
    for call in calls.into_iter().flatten().filter_map(Value::as_object_mut).filter(|call| only_length && call.contains_key("minutes")) {
        ["days", "start", "end"].iter().for_each(|key| drop(call.remove(*key)));
    }
    read_keys(text, keys, Sender::OnThisMac)
}

fn read_keys(text: &str, keys: Option<Keys>, sender: Sender) -> Result<Said, String> {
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
        Some(value) => value.as_array().ok_or("tools must be a list")?.iter().map(|value| call(value, sender)).collect::<Result<Vec<_>, _>>()?,
    };
    if calls.len() > MAX_CALLS || (calls.is_empty() && say.is_empty()) {
        return Err("too many calls, or nothing at all".to_string());
    }
    Ok(Said { say, calls })
}
