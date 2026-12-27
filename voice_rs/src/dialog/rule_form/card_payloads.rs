//! The pieces a card payload carries next to its rows: the settle summary every card collapses
//! into, the outcome of a finished change, the stage and done steps of the guided form and the
//! target picker lists. All of them ride as top level keys of the one held payload.

use std::path::Path;

use serde_json::{json, Value};

use super::payload;
use crate::dialog::candidates::{history_tail, Candidates};
use crate::dialog::rule_draft::{NameChoice, RuleDraft};
use crate::dialog::setup::{AppCatalog, InstalledApp};
use crate::dialog::spec;

/// The most characters a setup line has; a longer one is cut and ends in an ellipsis.
const LINE_CHARS: usize = 34;

/// The order the guided setup asks its steps in.
const ASKED: [&str; 4] = ["target", "schedule", "penalty", "name"];

/// Sites offered after the active tab and the recent pages.
const COMMON_SITES: &[&str] = &["youtube.com", "reddit.com", "x.com", "tiktok.com", "instagram.com", "facebook.com", "netflix.com", "twitch.tv"];

/// `{icon, text}`: the one line a card collapses into.
pub fn settle(icon: &str, text: &str) -> Value {
    json!({ "icon": icon, "text": text })
}

/// `payload` with its settle summary added; a payload that is not an object is returned as it was.
pub fn with_settle(mut payload: Value, icon: &str, text: &str) -> Value {
    if let Some(object) = payload.as_object_mut() {
        object.insert("settle".to_string(), settle(icon, text));
    }
    payload
}

/// The payload of a finished change: its `icon` (check, trash, plus or x) and its text, also the
/// settle summary.
pub fn outcome_card(icon: &str, text: &str) -> Value {
    json!({ "outcome": settle(icon, text), "settle": settle(icon, text) })
}

/// `payload` with an `outcome` card text added next to its own keys; its settle stays as it was.
pub fn add_outcome(mut payload: Value, icon: &str, text: &str) -> Value {
    if let Some(object) = payload.as_object_mut() {
        object.insert("outcome".to_string(), settle(icon, text));
    }
    payload
}

/// The line of `key` for `n` things; exactly one thing has its own `<key>_one` line.
fn counted(key: &str, n: usize) -> String {
    let one = format!("{key}_one");
    spec::say(if n == 1 { &one } else { key }, &[("n", &n.to_string())])
}

/// The settle summary of a rules table of `n` rows; no rows has its own line.
pub fn rules_settle(n: usize) -> Value {
    let text = if n == 0 { spec::say("card.settle_rules_none", &[]) } else { counted("card.settle_rules", n) };
    settle("list", &text)
}

/// The settle summary of an edit card.
pub fn edit_settle(name: &str) -> Value {
    settle("edit", &spec::say("card.settle_edit", &[("name", name)]))
}

/// The settle summary of the delete confirmation.
pub fn delete_settle(name: &str) -> Value {
    settle("trash", &spec::say("card.settle_delete", &[("name", name)]))
}

/// The most rules the delete confirmation lists by name; the rest are a count, so the card
/// stays short.
pub const DELETE_LINES: usize = 4;

/// The delete confirmation of several rules, each a `(name, target, schedule)`. `node` is the
/// question the card's Cancel and Delete answer.
pub fn delete_many(node: &str, rules: &[(String, String, String)]) -> Value {
    let listed: Vec<Value> = rules
        .iter()
        .take(DELETE_LINES)
        .map(|(name, target, schedule)| json!({ "name": name, "target": target, "schedule": schedule }))
        .collect();
    json!({
        "delete_confirm": { "node": node, "rules": listed, "more": rules.len().saturating_sub(DELETE_LINES) },
        "settle": settle("trash", &counted("card.settle_delete_many", rules.len())),
    })
}

/// The seal confirmation: the rule, its target and the seal in words. `node` is the question the
/// card's Cancel and Seal answer.
pub fn seal_confirm(node: &str, name: &str, target: &str, seal: &str) -> Value {
    json!({
        "seal_confirm": { "node": node, "name": name, "target": target, "seal": seal },
        "settle": settle("edit", &spec::say("card.settle_seal", &[("name", name)])),
    })
}

/// The settle summary of a rule card that is not being edited.
pub fn rule_settle(name: &str) -> Value {
    settle("check", &spec::say("card.settle_rule", &[("name", name)]))
}

/// The card of a rule that was just saved: its form, the outcome text and the "Created" summary.
pub fn created_card(form: Value, name: &str, outcome: &str) -> Value {
    add_outcome(with_settle(form, "check", &spec::say("card.settle_created", &[("name", name)])), "plus", outcome)
}

/// `{icon, text}` with a text over the line length cut to end in an ellipsis. The shipped lines
/// all fit; a line made longer in the user's own wording file is the one this cuts.
pub fn short(icon: &str, mut text: String) -> Value {
    if text.chars().count() > LINE_CHARS {
        text = text.chars().take(LINE_CHARS - 1).chain(['\u{2026}']).collect();
    }
    settle(icon, &text)
}

/// The settle summary of the card that asks `node`: what that card asked or showed, so the user's
/// next message reads as its answer. `again` picks the line of a step opened again from the review
/// card. None for a question with no line of its own.
pub fn question_settle(node: &str, again: bool) -> Option<Value> {
    let has = |key: &String| spec::current().texts.contains_key(key);
    let key = Some(format!("card.settle_at_{node}_again")).filter(|key| again && has(key)).unwrap_or_else(|| format!("card.settle_at_{node}"));
    let icon = if node == "offer_first_rule" { "list" } else { "edit" };
    has(&key).then(|| short(icon, spec::say(&key, &[])))
}

/// The settle summary of a picker that listed `n` things: `key` is its counted line.
fn picker_settle(key: &str, n: usize) -> Value {
    short("apps", counted(key, n))
}

/// The stable id of an installed app: two apps with one name in different folders differ.
pub fn app_id(app: &InstalledApp) -> String {
    format!("app:{}", app.path.display())
}

/// The name the draft will be saved with, for the review card.
fn review_name(draft: &RuleDraft, rules_path: &Path) -> String {
    use crate::dialog::actions::apply_rule::{default_name, suggested_name};
    match &draft.name {
        Some(NameChoice::Typed(text)) => text.clone(),
        Some(NameChoice::Default) => default_name(&crate::dialog::spec::dialogue_flow::guided_finish::preview_id(rules_path)),
        _ => suggested_name(draft),
    }
}

/// The guided form with its `stage` ("step" while asking, "review" once every question is
/// answered) and `done`: the answered steps in the order they were asked. The review stage also
/// shows the name the rule will get.
pub fn draft_card(draft: &RuleDraft, node: &str, rules_path: &Path) -> Option<Value> {
    let mut card = payload::draft_form(draft, node)?;
    let review = node == "review_rule";
    let name = review.then(|| review_name(draft, rules_path));
    let form = card.get_mut("rule_form")?.as_object_mut()?;
    if let (Some(name), Some(fields)) = (name, form.get_mut("fields").and_then(Value::as_array_mut)) {
        if let Some(field) = fields.iter_mut().find(|f| f["field"] == "name") {
            field["value"] = Value::from(name);
        }
    }
    let fields = form.get("fields").and_then(Value::as_array).cloned().unwrap_or_default();
    let done: Vec<Value> = ASKED
        .iter()
        .filter_map(|key| fields.iter().find(|f| f["field"] == *key && f["chosen"] == true)?.as_object().cloned())
        .map(|mut step| {
            step.remove("chosen");
            Value::Object(step)
        })
        .collect();
    form.insert("stage".to_string(), Value::from(if review { "review" } else { "step" }));
    form.insert("done".to_string(), Value::Array(done));
    card["settle"] = question_settle(node, draft.returning).unwrap_or_else(|| short("edit", spec::say("card.settle_setup", &[])));
    Some(card)
}

/// The apps picker: every installed app, running ones first, each with a stable id.
fn app_items(apps: &AppCatalog) -> Vec<Value> {
    let mut list = apps.apps().to_vec();
    list.sort_by_key(|app| !app.running);
    list.iter()
        .map(|app| {
            let mut item = json!({ "id": app_id(app), "name": app.name });
            if app.running {
                item["tag"] = Value::from("Running");
            }
            item
        })
        .collect()
}

/// The websites picker: the active tab of a browser in front, then the recent pages, then the
/// common sites, each site once.
fn site_items(tabs: &Candidates) -> Vec<Value> {
    let mut seen: Vec<String> = Vec::new();
    let mut items = Vec::new();
    let mut add = |domain: &str, tag: Option<&str>| {
        if seen.iter().any(|s| s == domain) {
            return;
        }
        seen.push(domain.to_string());
        let mut item = json!({ "id": domain, "name": domain });
        if let Some(tag) = tag {
            item["tag"] = Value::from(tag);
        }
        items.push(item);
    };
    if let Some(active) = tabs.active.as_deref() {
        add(active, Some("Active tab"));
    }
    for row in history_tail::recent(&history_tail::log_path()).iter().rev().filter(|row| row.web) {
        add(&row.domain, None);
    }
    for site in COMMON_SITES {
        add(site, None);
    }
    items
}

/// The target picker of `node` (`pick_app` or `pick_site`) with what the draft already holds as
/// `chosen`. None for any other node.
pub fn target_picker(node: &str, draft: &RuleDraft, tabs: &Candidates, apps: &AppCatalog) -> Option<Value> {
    let (kind, items, chosen, line) = match node {
        "pick_app" => ("apps", app_items(apps), draft.apps.iter().map(app_id).collect::<Vec<_>>(), "card.settle_shown_apps"),
        "pick_site" => ("sites", site_items(tabs), draft.sites.clone(), "card.settle_shown_sites"),
        _ => return None,
    };
    let settle = picker_settle(line, items.len());
    Some(json!({ "target_picker": { "kind": kind, "items": items, "chosen": chosen }, "settle": settle }))
}

/// The payload of a guided question: the form, plus the picker while a target is being picked.
/// A picker card settles into the picker's summary, which says how many things it listed.
pub fn step_payload(draft: &RuleDraft, node: &str, rules_path: &Path, tabs: &Candidates, apps: &AppCatalog) -> Option<Value> {
    let mut card = draft_card(draft, node, rules_path);
    if let Some(picker) = target_picker(node, draft, tabs, apps) {
        let base = card.get_or_insert_with(|| json!({}));
        if let (Some(base), Some(extra)) = (base.as_object_mut(), picker.as_object()) {
            base.extend(extra.clone());
        }
    }
    card
}
