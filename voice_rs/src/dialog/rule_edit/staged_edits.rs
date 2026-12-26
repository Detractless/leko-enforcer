//! The edit card's staged changes. A `set:FIELD:CHOICE` pick only stages the change and answers in
//! place; Save Changes re-checks every change against the edit gate and writes them in one save, so
//! one Undo takes them all back. Cancel writes nothing. A seal that started between staging and
//! saving refuses the save, names the blocked field and leaves the rule as it was.

use std::path::Path;

use leko_core::domain::{allow_edit, EditDecision, ProofNow, ProposedEdit};
use leko_core::models::{Penalty, Sharing};
use leko_core::TechnologyManagementRule as Rule;
use serde_json::{json, Value};

use super::build_edit::build;
use super::description_edit;
use super::read_edit::Edit;
use crate::dialog::actions::turn_steps::TurnIn;
use crate::dialog::block_step::{is_no, is_yes};
use crate::dialog::model_calls::waiting_edit;
use crate::dialog::actions::undo_step::{note_words, save_noted, words_change};
use crate::dialog::actions::{joined, DialogueFrame};
use crate::dialog::rule_form::{card_payloads, description_entry, payload};
use crate::dialog::slots::Span;
use crate::dialog::spec;
use crate::seal_gate::load_rules;
use crate::seal_gate::unlock_start::passive;

/// The fields a pick may stage, in the order the card shows them.
const STAGED_FIELDS: [&str; 5] = ["penalty", "schedule", "sharing", "enabled", "name"];

/// The footer pick id that stages `choice` for `field`.
pub fn set_id(field: &str, choice: &str) -> String {
    format!("set:{field}:{choice}")
}

/// The field and choice of a `set:FIELD:CHOICE` id; None for anything else.
pub fn parse_set(id: &str) -> Option<(String, String)> {
    let rest = id.strip_prefix("set:")?;
    let (field, choice) = rest.split_once(':')?;
    let field = STAGED_FIELDS.iter().find(|known| **known == field)?;
    (!choice.trim().is_empty()).then(|| (field.to_string(), choice.to_string()))
}

/// The edit a staged choice stands for; None for a choice the field does not offer.
pub fn to_edit(field: &str, choice: &str) -> Option<Edit> {
    Some(match (field, choice) {
        ("penalty", "force_close_penalty") => Edit::Penalty(Penalty::ForceClosePenalty),
        ("penalty", "force_minimize_penalty") => Edit::Penalty(Penalty::ForceMinimize),
        ("schedule", "always_on") => Edit::Span(Span::AlwaysOn),
        ("sharing", "shared") => Edit::Sharing(Sharing::Shared),
        ("sharing", "separate") => Edit::Sharing(Sharing::Separate),
        ("enabled", "on") => Edit::Enabled(true),
        ("enabled", "off") => Edit::Enabled(false),
        ("name", name) => Edit::Rename(name.trim().to_string()),
        // A picked model's new schedule or sites wait here too.
        _ => return waiting_edit::read(field, choice),
    })
}

/// The words of a staged choice.
fn choice_words(field: &str, choice: &str) -> String {
    match (field, choice) {
        ("penalty", "force_close_penalty") => Penalty::ForceClosePenalty.display_name().to_string(),
        ("penalty", "force_minimize_penalty") => Penalty::ForceMinimize.display_name().to_string(),
        ("schedule", "always_on") => "Always On".to_string(),
        ("sharing", "shared") => "Shared".to_string(),
        ("sharing", "separate") => "Separate".to_string(),
        ("enabled", "on") => "On".to_string(),
        ("enabled", "off") => "Off".to_string(),
        _ => waiting_edit::plain(field, choice),
    }
}

/// The picks each field offers: `[{id, label}]`. A name is typed, so it offers none.
fn choices(field: &str) -> Vec<Value> {
    let list: &[&str] = match field {
        "penalty" => &["force_close_penalty", "force_minimize_penalty"],
        "schedule" => &["always_on"],
        "sharing" => &["shared", "separate"],
        "enabled" => &["on", "off"],
        _ => &[],
    };
    list.iter().map(|choice| json!({ "id": set_id(field, choice), "choice": choice, "label": choice_words(field, choice) })).collect()
}

/// True when the edit gate refuses `edit` on `old` right now. A queued edit counts as refused: it
/// would not land in the one save.
pub fn refuses(old: &Rule, work: &Rule, edit: &Edit, rules_path: &Path, now: &ProofNow) -> Option<bool> {
    let change = build(work, edit, now)?;
    let proposed = ProposedEdit { field: change.field.to_string(), direction: change.direction };
    Some(allow_edit(old, &proposed, &now.moment, &passive(old, rules_path, now)) != EditDecision::Allowed)
}

/// True when every change a field offers that would land is refused: the seal blocks the field.
fn locked(rule: &Rule, field: &str, rules_path: &Path, now: &ProofNow) -> bool {
    let verdicts: Vec<bool> = choices(field)
        .iter()
        .filter_map(|c| to_edit(field, c["choice"].as_str()?))
        .filter_map(|edit| refuses(rule, rule, &edit, rules_path, now))
        .collect();
    !verdicts.is_empty() && verdicts.iter().all(|refused| *refused)
}

/// The edit card of `rule`: its fields with a `locked` flag and their `choices`, and the staged
/// picks so far.
pub fn card(rule: &Rule, staged: &[(String, String)], rules_path: &Path, now: &ProofNow) -> Value {
    let mut card = payload::rule_form(rule, true);
    if let Some(form) = card.get_mut("rule_form").and_then(Value::as_object_mut) {
        if let Some(fields) = form.get_mut("fields").and_then(Value::as_array_mut) {
            let status = if rule.enabled { "On" } else { "Off" };
            fields.push(json!({ "field": "enabled", "label": "Status", "value": status }));
            for entry in fields.iter_mut() {
                let field = entry["field"].as_str().unwrap_or("").to_string();
                entry["locked"] = Value::from(locked(rule, &field, rules_path, now));
                entry["choices"] = Value::Array(choices(&field));
            }
        }
        // Each waiting change is said in words beside what the rule has now, never as a code.
        let picks: Vec<Value> = staged
            .iter()
            .map(|(f, c)| {
                let label = if waiting_edit::read(f, c).is_some() { waiting_edit::words(rule, f, c, now) } else { choice_words(f, c) };
                json!({ "field": f, "choice": c, "label": label, "now": waiting_edit::has_now(rule, f) })
            })
            .collect();
        form.insert("staged".to_string(), Value::from(picks.len()));
        form.insert("staged_changes".to_string(), Value::Array(picks));
    }
    let waiting = staged.iter().find(|(f, _)| f == "description").map(|(_, words)| words.as_str());
    description_entry::with_saved(card, rule, rules_path, waiting)
}

/// Opens edit mode on `rule` with the edit card as the held payload.
pub fn open(frame: &mut DialogueFrame, rule: &Rule, rules_path: &Path, now: &ProofNow) {
    let staged = frame.edit.as_ref().map(|mode| mode.staged.clone()).unwrap_or_default();
    frame.payload = Some(card(rule, &staged, rules_path, now));
    frame.next_open = Some("edit_card".to_string());
}

/// A pick stages one change, replacing an earlier pick of the same field. The answer is in place:
/// the card gets `in_place` and the `staged` count and nothing is said. A change the seal blocks
/// from loosening is refused out loud. The returned text is empty when the answer is silent.
pub fn stage(frame: &mut DialogueFrame, field: &str, choice: &str, rules_path: &Path, now: &ProofNow) -> String {
    let Some(mode) = frame.edit.clone() else { return spec::say("edit.row_gone", &[]) };
    let Some(rule) = load_rules(rules_path).ok().and_then(|s| s.rules.into_iter().find(|r| r.id == mode.rule_id)) else {
        frame.edit = None;
        return spec::say("edit.row_gone", &[]);
    };
    let Some(edit) = to_edit(field, choice) else { return spec::say("edit.no_change_read", &[("name", &rule.name)]) };
    if refuses(&rule, &rule, &edit, rules_path, now) == Some(true) {
        frame.payload = Some(card(&rule, &mode.staged, rules_path, now));
        frame.next_open = Some("edit_card".to_string());
        return spec::say("staged.refused", &[("field", field), ("name", &rule.name)]);
    }
    let staged = match frame.edit.as_mut() {
        Some(mode) => {
            mode.staged.retain(|(f, _)| f != field);
            mode.staged.push((field.to_string(), choice.to_string()));
            mode.staged.clone()
        }
        None => Vec::new(),
    };
    let mut held = card(&rule, &staged, rules_path, now);
    held["in_place"] = Value::from(true);
    frame.payload = Some(held);
    String::new()
}

/// The words one saved change adds to "Updated NAME: ...".
fn change_words(field: &str, choice: &str) -> String {
    match (field, choice) {
        ("enabled", "on") => spec::say("staged.change_on", &[]),
        ("enabled", "off") => spec::say("staged.change_off", &[]),
        ("name", name) => spec::say("staged.change_name", &[("value", name)]),
        (waiting_edit::SITES_ADD, sites) => spec::say("staged.change_sites_add", &[("value", &waiting_edit::sites_said(sites))]),
        (waiting_edit::SITES_REMOVE, sites) => spec::say("staged.change_sites_remove", &[("value", &waiting_edit::sites_said(sites))]),
        _ => spec::say("staged.change_set", &[("field", field), ("value", &choice_words(field, choice))]),
    }
}

/// Opens an outcome: the card text, its icon and the chips of `node`.
fn finish(frame: &mut DialogueFrame, icon: &str, text: String, node: &str, card: Option<Value>) -> String {
    let outcome = match card {
        Some(card) => card_payloads::add_outcome(card, icon, &text),
        None => card_payloads::outcome_card(icon, &text),
    };
    frame.payload = Some(outcome);
    frame.next_open = Some(node.to_string());
    text
}

/// Save Changes: every staged change is checked again and written in one save.
pub fn save(frame: &mut DialogueFrame, input: &TurnIn) -> String {
    let Some(mode) = frame.edit.clone() else { return spec::say("edit.row_gone", &[]) };
    let before = match load_rules(input.rules_path) {
        Ok(store) => store,
        Err(reply) => return reply,
    };
    let Some(index) = before.rules.iter().position(|r| r.id == mode.rule_id) else {
        frame.edit = None;
        return spec::say("edit.row_gone", &[]);
    };
    let old = before.rules[index].clone();
    let mut work = old.clone();
    let mut said = Vec::new();
    for (field, choice) in &mode.staged {
        let Some(edit) = to_edit(field, choice) else { continue };
        let Some(change) = build(&work, &edit, &input.now) else { continue };
        if refuses(&old, &work, &edit, input.rules_path, &input.now) == Some(true) {
            let text = spec::say("staged.blocked", &[("field", field), ("name", &old.name)]);
            frame.payload = Some(card(&old, &mode.staged, input.rules_path, &input.now));
            frame.next_open = Some("edit_card".to_string());
            return text;
        }
        work = change.new;
        said.push(change_words(field, choice));
    }
    // A description waits here as the user's or a model's words and is written with the save.
    let words = mode.staged.iter().find(|(f, _)| f == "description").map(|(_, words)| words.clone());
    let stopped = words.as_deref().is_some_and(|w| !description_edit::allowed(&old, input.rules_path, &input.now) || !leko_core::store::description_file::fits(w));
    if stopped {
        frame.payload = Some(card(&old, &mode.staged, input.rules_path, &input.now));
        frame.next_open = Some("edit_card".to_string());
        return spec::say("staged.blocked", &[("field", "description"), ("name", &old.name)]);
    }
    if said.is_empty() && words.is_none() {
        frame.payload = Some(card(&old, &mode.staged, input.rules_path, &input.now));
        frame.next_open = Some("edit_card".to_string());
        return spec::say("staged.nothing", &[("name", &old.name)]);
    }
    let rules_saved = !said.is_empty();
    if rules_saved {
        work.updated_at = input.now.moment.utc.to_rfc3339();
        let mut after = before.clone();
        after.rules[index] = work.clone();
        if let Err(failed) = save_noted(frame, input.rules_path, &before, &after) {
            return failed;
        }
    }
    if let Some(words) = &words {
        let change = words_change(input.rules_path, &old, words);
        if leko_core::store::description_file::save(input.rules_path, &old.id, &old.created_at, words).is_err() {
            return crate::seal_gate::unsaved_reply();
        }
        note_words(frame, change, rules_saved);
        said.push(change_words("description", words));
    }
    frame.edit = None;
    frame.last_rule_id = Some(work.id.clone());
    let text = spec::say("outcome.updated", &[("name", &work.name), ("changes", &joined(&said))]);
    let form = description_entry::with_saved(payload::rule_form(&work, false), &work, input.rules_path, None);
    finish(frame, "check", text, "outcome_edit", Some(form))
}

/// Cancel: the staged picks are dropped and nothing is written.
pub fn cancel(frame: &mut DialogueFrame, rules_path: &Path) -> String {
    let id = frame.edit.take().map(|mode| mode.rule_id);
    let name = id
        .and_then(|id| load_rules(rules_path).ok().and_then(|s| s.rules.into_iter().find(|r| r.id == id)))
        .map_or_else(String::new, |rule| rule.name);
    let text = spec::say("outcome.cancelled_edit", &[("name", &name)]);
    finish(frame, "x", text, "outcome_cancel", None)
}

/// The words of the edit card's two chips, said or tapped.
pub fn answer(frame: &mut DialogueFrame, said: &str, input: &TurnIn) -> Option<String> {
    let by_model = frame.edit.as_ref()?.by_model;
    let padded = format!(" {said} ");
    let has = |phrase: &str| padded.contains(&format!(" {phrase} "));
    if has("save changes") || said == "save" || (by_model && is_yes(said)) {
        return Some(save(frame, input));
    }
    if has("cancel") || has("never mind") || (by_model && is_no(said)) {
        return Some(cancel(frame, input.rules_path));
    }
    None
}
