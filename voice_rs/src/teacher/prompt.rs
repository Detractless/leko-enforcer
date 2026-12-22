//! The bytes the Teacher is sent. The prompt is the policy's instruction text, the live value
//! names, the allowed labels, the capability list, the ladder, the terms and the dialogue words,
//! all in a fixed order, then the request as one JSON object with a fixed key order. The same
//! spec and the same request give the same bytes, and their hash goes in the log row.

use std::path::Path;

use leko_core::spec_lock::{capability_list, gate_text, hash_text, part_text};
use serde_json::{json, Value};

use super::settings::Settings;
use crate::app_catalog::name_match::in_sentence;
use crate::dialog::spec;
use crate::dialog::term_help::terms::TERM_FILE;
use crate::playbook::live_values::{fill, LiveCtx};
use crate::playbook::teacher_check::closed_words::LIVE_VALUES;
use crate::turn_context::TurnContext;

const LADDER_FILE: &str = include_str!("../../../docs/vocab/leko-ladder.json");

/// The one list of what Maeve can do, with a model sentence for each that a real turn acts on.
const ABILITY_FILE: &str = include_str!("../../dialogue/abilities.toml");

/// One ability as the Teacher is shown it. The other fields of a row are for the replay test.
#[derive(serde::Deserialize)]
pub struct Ability {
    pub does: String,
    pub label: String,
    pub say: String,
}

#[derive(serde::Deserialize)]
struct AbilityList {
    ability: Vec<Ability>,
}

/// The abilities in file order; none when the compiled-in file does not read.
pub fn abilities() -> Vec<Ability> {
    toml::from_str::<AbilityList>(ABILITY_FILE).map(|list| list.ability).unwrap_or_default()
}

/// The labels a route may name: the ones the real dispatch can act on.
pub const ROUTE_LABELS: [&str; 6] =
    ["change_state", "inspect_state", "ask_capability", "explain_term", "coaching_or_venting", "conversation_or_help"];

/// The fields a request may hold, and no others.
#[derive(Clone, Debug, Default)]
pub struct Payload {
    pub utterance: String,
    pub waiting_question_id: Option<String>,
    pub active_rules: String,
    pub local_time: String,
    pub weekday: String,
    pub running_apps: Vec<String>,
    pub mentioned_apps: Vec<String>,
    /// What the user wrote about a thumbs down; only the grader sets it.
    pub note: String,
    /// The turns before a rated one as (query, reply); only the grader sets it.
    pub earlier: Vec<(String, String)>,
}

pub struct Built {
    pub text: String,
    pub hash: String,
}

/// The request fields of one live turn.
pub fn payload_for(ctx: &TurnContext, utterance: &str, rules_path: &Path) -> Payload {
    let now = ctx.clock.proof_now();
    let live = LiveCtx { now: &now, rules_path, apps: &ctx.apps };
    let part = |name: &str| fill(&format!("{{{name}}}"), &live).unwrap_or_default();
    let apps = ctx.apps.apps();
    Payload {
        utterance: utterance.to_string(),
        waiting_question_id: ctx.dialog.frame.open.clone(),
        active_rules: [part("active_rules_summary"), part("rule_time_left")].iter().filter(|s| !s.is_empty()).cloned().collect::<Vec<_>>().join(" "),
        local_time: part("local_time"),
        weekday: part("local_day"),
        running_apps: apps.iter().filter(|a| a.running).map(|a| a.name.clone()).collect(),
        mentioned_apps: in_sentence(utterance, &apps).into_iter().map(|a| a.name).collect(),
        ..Payload::default()
    }
}

/// The request as one JSON value, keys in a fixed order. A note and earlier turns are added after
/// the live fields, and only when there are some, so a live request is the same bytes as before.
pub fn request_json(payload: &Payload) -> Value {
    let mut request = live_json(payload);
    if let Some(map) = request.as_object_mut() {
        if !payload.note.is_empty() {
            map.insert("note".to_string(), json!(payload.note));
        }
        if !payload.earlier.is_empty() {
            let turns: Vec<Value> = payload.earlier.iter().map(|(query, reply)| json!({"query": query, "reply": reply})).collect();
            map.insert("earlier".to_string(), Value::Array(turns));
        }
    }
    request
}

fn live_json(payload: &Payload) -> Value {
    json!({
        "utterance": payload.utterance,
        "waiting_question_id": payload.waiting_question_id,
        "active_rules": payload.active_rules,
        "local_time": payload.local_time,
        "weekday": payload.weekday,
        "running_apps": payload.running_apps,
        "mentioned_apps": payload.mentioned_apps,
    })
}

fn knowledge() -> String {
    let mut out = String::new();
    out.push_str("Live values: ");
    out.push_str(&LIVE_VALUES.join(", "));
    out.push_str("\nAllowed labels: ");
    out.push_str(&ROUTE_LABELS.join(", "));
    out.push_str("\nCapabilities:\n");
    for part in capability_list() {
        out.push_str(&format!("{}: {}\n", part.name, part_text(part.name).replace('\n', ", ")));
    }
    out.push_str(&gate_text());
    out.push_str("\nAbilities, each with a route sentence that works. A route uses one of these sentences, changed only in its names, days and times:\n");
    for ability in abilities() {
        out.push_str(&format!("{} Route: {} \"{}\"\n", ability.does, ability.label, ability.say));
    }
    out.push_str("\nLadder:\n");
    out.push_str(LADDER_FILE);
    out.push_str("\nTerms:\n");
    out.push_str(TERM_FILE);
    let words = spec::current();
    out.push_str("\nDialogue:\n");
    for (key, text) in &words.texts {
        out.push_str(&format!("{key}: {text}\n"));
    }
    out
}

/// The whole request text and its hash.
pub fn build(settings: &Settings, payload: &Payload) -> Built {
    let text = format!("{}\n{}\nRequest:\n{}\n", settings.prompt.trim_end(), knowledge(), request_json(payload));
    let hash = hash_text(&text);
    Built { text, hash }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_teacher_is_shown_every_ability_with_a_label_it_may_use() {
        let (list, shown) = (abilities(), knowledge());
        assert!(list.len() >= 10, "the abilities file reads: {} rows", list.len());
        for ability in &list {
            assert!(ROUTE_LABELS.contains(&ability.label.as_str()), "{} is not a route label", ability.label);
            assert!(shown.contains(&format!("{} Route: {} \"{}\"", ability.does, ability.label, ability.say)), "{}", ability.say);
        }
    }
}
