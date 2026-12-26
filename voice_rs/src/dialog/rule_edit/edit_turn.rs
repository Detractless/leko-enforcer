//! Finds the rule a sentence or a pill action is about and runs the edit through the one edit gate
//! call in `applied_edit::commit`. A rule is found by its name, by a site or app it blocks, or it is
//! the rule of edit mode or the last rule of the thread. Edit mode keeps one rule open for several
//! edits, and a `jump_field` narrows the next sentence to one field.

use std::path::Path;

use leko_core::domain::ProofNow;
use leko_core::store::native_json::NativeStore;
use leko_core::TechnologyManagementRule as Rule;

use super::build_edit::build;
use super::description_edit;
use super::read_edit::{read, Edit};
use super::staged_edits;
use crate::dialog::actions::turn_steps::TurnIn;
use crate::dialog::actions::{undo_step, DialogueFrame, EditMode};
use crate::dialog::applied_edit::{commit, EditResult};
use crate::dialog::block_sites::named_sites;
use crate::dialog::rule_draft::Said;
use crate::dialog::rule_form::{description_entry, payload};
use crate::dialog::setup::rule_view::unlock_step;
use crate::dialog::slots::{read_aim, Span};
use crate::dialog::spec;
use crate::seal_gate::load_rules;

/// Words that start a spoken edit of a rule.
const EDIT_VERBS: &[&str] = &["rename", "change", "set", "switch", "update", "edit", "modify", "call", "name", "make"];

/// Words that leave edit mode.
const DONE: &[&str] = &["done", "cancel", "never mind", "nevermind", "stop editing", "that's all", "exit"];

/// What a sentence names.
enum Pick {
    /// The index of the rule, and whether the sentence named it.
    One(usize, bool),
    Many,
    Nobody,
}

fn pick(rules: &[Rule], frame: &DialogueFrame, input: &TurnIn) -> Pick {
    // A description sentence names its rule before the description's own words.
    let names: Vec<String> = rules.iter().map(|rule| rule.name.to_lowercase()).collect();
    let about_description = description_edit::read(input.text, None, &names).is_some();
    let lower = if about_description { description_edit::rule_words(input.text, &names) } else { input.text.to_lowercase() };
    // "rename Work Focus to Study": only the words before " to " name the rule. A description
    // sentence is already cut at its own cue, after any rule name that holds one.
    let before = if about_description { lower.clone() } else { lower.split(" to ").next().unwrap_or(&lower).to_string() };
    let named: Vec<usize> = (0..rules.len())
        .filter(|&i| before.contains(&rules[i].name.to_lowercase()) || before.contains(&rules[i].id) || before.contains(&rules[i].id.replace("rule-", "rule ")))
        .collect();
    let longest = named.iter().copied().max_by_key(|&i| rules[i].name.len());
    if let Some(index) = longest {
        return Pick::One(index, true);
    }
    let sites = named_sites(&before);
    let apps: Vec<String> = read_aim(&before, &input.apps.apps()).apps.into_iter().map(|app| app.bundle_id).collect();
    let by_target: Vec<usize> = (0..rules.len()).filter(|&i| mentions(&rules[i], &sites, &apps)).collect();
    match by_target.as_slice() {
        [one] => return Pick::One(*one, true),
        [_, _, ..] => return Pick::Many,
        [] => {}
    }
    match frame.last_rule_id.as_deref().and_then(|id| rules.iter().position(|rule| rule.id == id)) {
        Some(index) => Pick::One(index, false),
        None => Pick::Nobody,
    }
}

fn mentions(rule: &Rule, sites: &[String], apps: &[String]) -> bool {
    use leko_core::models::Target::{AllowOnlyApps, AllowOnlyWebsites, SpecificApps, SpecificWebsites};
    match &rule.target {
        SpecificWebsites { sites: have } | AllowOnlyWebsites { allowed_sites: have, .. } => sites.iter().any(|s| have.contains(s)),
        SpecificApps { apps: have } | AllowOnlyApps { allowed_apps: have } => apps.iter().any(|a| have.contains(a)),
        _ => false,
    }
}

/// What an edit by rule id did: the reply and the rule as it is now.
pub struct Applied {
    pub result: EditResult,
    pub rule: Option<Rule>,
    pub before: Option<NativeStore>,
}

/// Runs `edit` on the rule `rule_id` through the edit gate. Anything unreadable, gone or unchanged
/// is answered without a save.
pub fn apply_to(rule_id: &str, edit: &Edit, rules_path: &Path, at: &ProofNow) -> Applied {
    let said = |reply: String| Applied { result: EditResult::said(reply), rule: None, before: None };
    let mut store = match load_rules(rules_path) {
        Ok(store) => store,
        Err(reply) => return said(reply),
    };
    let Some(index) = store.rules.iter().position(|rule| rule.id == rule_id) else {
        return said(spec::say("edit.rule_gone", &[]));
    };
    let old = store.rules[index].clone();
    let Some(change) = build(&old, edit, at) else {
        return Applied { result: EditResult::said(spec::say("edit.nothing_changed", &[("summary", &old.name)])), rule: Some(old), before: None };
    };
    let before = store.clone();
    let committed = commit(&mut store, index, change, rules_path, at);
    Applied { result: committed.result, rule: Some(store.rules[index].clone()), before: Some(before) }
}

/// The edit a `Said` of the old follow-up reader asks of a rule that is not a timed site block.
pub fn spoken(rule_id: &str, said: &Said, rules_path: &Path, at: &ProofNow) -> EditResult {
    let edit = if said.off {
        Edit::Enabled(false)
    } else if let crate::dialog::spoken_length::Length::Minutes(minutes) = said.length {
        Edit::Span(Span::Minutes(minutes))
    } else if !said.sites.is_empty() {
        Edit::Sites { sites: said.sites.clone(), remove: said.remove }
    } else {
        return EditResult::said(spec::say("edit.no_change_read", &[("name", &rule_name(rule_id, rules_path))]));
    };
    apply_to(rule_id, &edit, rules_path, at).result
}

fn rule_name(rule_id: &str, rules_path: &Path) -> String {
    let store = load_rules(rules_path).ok();
    store.and_then(|s| s.rules.iter().find(|r| r.id == rule_id).map(|r| r.name.clone())).unwrap_or_else(|| rule_id.to_string())
}

/// Opens edit mode on `rule_id`, optionally at one field, and asks what to change.
pub fn start(frame: &mut DialogueFrame, rule_id: &str, field: Option<&str>, rules_path: &Path, now: &ProofNow) -> String {
    let Some(rule) = load_rules(rules_path).ok().and_then(|store| store.rules.into_iter().find(|rule| rule.id == rule_id)) else {
        frame.edit = None;
        return spec::say("edit.row_gone", &[]);
    };
    frame.edit = Some(EditMode { rule_id: rule.id.clone(), field: field.map(str::to_string), staged: Vec::new(), by_model: false });
    frame.last_rule_id = Some(rule.id.clone());
    staged_edits::open(frame, &rule, rules_path, now);
    if field.is_some() {
        frame.next_open = None;
    }
    match field {
        Some(field) => spec::say("edit.which_value", &[("field", field), ("name", &rule.name)]),
        None => spec::say("edit.which_change", &[("name", &rule.name)]),
    }
}

/// A description sentence: the rule is the open one in edit mode, else the one the sentence names.
fn describe(frame: &mut DialogueFrame, input: &TurnIn, ask: description_edit::Ask) -> Option<String> {
    let store = load_rules(input.rules_path).ok()?;
    let index = match frame.edit.clone() {
        Some(mode) => store.rules.iter().position(|rule| rule.id == mode.rule_id),
        None => match pick(&store.rules, frame, input) {
            Pick::One(index, _) => Some(index),
            Pick::Many => return Some(spec::say("edit.which_rule", &[])),
            Pick::Nobody => return None,
        },
    };
    let Some(index) = index else {
        frame.edit = None;
        return Some(spec::say("edit.row_gone", &[]));
    };
    let reply = description_edit::run(frame, input, &store.rules[index], ask);
    if let Some(mode) = frame.edit.as_mut() {
        mode.field = None;
    }
    Some(reply)
}

/// A spoken edit of any rule type, by direct command or in edit mode. None when the sentence is
/// not an edit, so the usual handling runs.
pub fn turn(frame: &mut DialogueFrame, input: &TurnIn) -> Option<String> {
    let mode = frame.edit.clone();
    let lower = input.text.to_lowercase();
    let said_done = DONE.iter().any(|word| lower.trim().trim_end_matches(['.', '!']) == *word);
    if mode.is_some() && said_done {
        frame.edit = None;
        return Some(spec::say("general.cancel", &[]));
    }
    // The card's own words keep their meaning whichever field was picked.
    if mode.is_some() {
        if let Some(reply) = staged_edits::answer(frame, &crate::dialog::block_step::plain(input.text), input) {
            return Some(reply);
        }
    }
    let names: Vec<String> = load_rules(input.rules_path).map(|s| s.rules.iter().map(|r| r.name.to_lowercase()).collect()).unwrap_or_default();
    if let Some(ask) = description_edit::read(input.text, mode.as_ref().and_then(|m| m.field.as_deref()), &names) {
        return describe(frame, input, ask);
    }
    let first = lower.split_whitespace().next().unwrap_or("");
    if mode.is_none() && !EDIT_VERBS.contains(&first) {
        return None;
    }
    let store = load_rules(input.rules_path).ok()?;
    let (index, named) = match &mode {
        Some(mode) => match store.rules.iter().position(|rule| rule.id == mode.rule_id) {
            Some(index) => (index, true),
            None => {
                frame.edit = None;
                return Some(spec::say("edit.row_gone", &[]));
            }
        },
        None => match pick(&store.rules, frame, input) {
            Pick::One(index, named) => (index, named),
            Pick::Many => return Some(spec::say("edit.which_rule", &[])),
            Pick::Nobody => return None,
        },
    };
    let field = mode.as_ref().and_then(|mode| mode.field.clone());
    let rule = &store.rules[index];
    let edit = read(input.text, field.as_deref(), &input.apps.apps(), &input.now.moment);
    let Some(edit) = edit else {
        return field.is_some().then(|| spec::say("edit.no_change_read", &[("name", &rule.name)]));
    };
    // A length, sites or a turn off of the rule this thread just made stay with the follow up.
    if !named && matches!(edit, Edit::Span(Span::Minutes(_)) | Edit::Sites { .. } | Edit::Enabled(_)) {
        return None;
    }
    let id = rule.id.clone();
    let applied = apply_to(&id, &edit, input.rules_path, &input.now);
    let mut reply = applied.result.reply;
    if let (Some(before), Ok(after)) = (&applied.before, load_rules(input.rules_path)) {
        let step = undo_step::diff(before, &after);
        if !step.changes.is_empty() {
            frame.undo = Some(step);
        }
    }
    if applied.result.sealed {
        let snap = input.snap();
        if let Some(view) = snap.rule(&id) {
            reply = format!("{} {}", reply, unlock_step(view, &input.now));
        }
    }
    frame.last_rule_id = Some(id.clone());
    if let Some(rule) = &applied.rule {
        frame.payload = Some(description_entry::with_saved(payload::rule_form(rule, mode.is_some()), rule, input.rules_path, None));
    }
    if let Some(mode) = frame.edit.as_mut() {
        mode.field = None;
    }
    Some(reply)
}
