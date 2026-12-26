//! A rule's description by typed or spoken sentence: "describe video as keeps me off video at
//! work", "set the description of news to ...", "change the description to ...", "clear the
//! description". The words are kept as written, joined into one paragraph. A description never
//! touches the rules file, so it does not go through `build` and `commit`; it still meets the one
//! edit gate. A description is cosmetic, so it is judged like a rename: a seal never holds it.

use std::path::Path;

use leko_core::domain::{allow_edit, ChangeDirection, EditDecision, ProofNow, ProposedEdit};
use leko_core::store::description_file;
use leko_core::TechnologyManagementRule as Rule;

use crate::dialog::actions::turn_steps::TurnIn;
use crate::dialog::actions::undo_step::{note_words, words_change};
use crate::dialog::actions::{DialogueFrame, EditMode};
use crate::dialog::rule_form::{description_entry, payload};
use crate::dialog::spec;
use crate::seal_gate::unlock_start::passive;

/// What the sentence asks of the description.
#[derive(Debug, Clone, PartialEq)]
pub enum Ask {
    /// These words, as written.
    Set(String),
    /// Back to the plain description.
    Clear,
    /// Words nobody gave: a model writes them, or Instant gives the plain one.
    Write,
}

/// The words after the first of `cues` that comes after `from`, cut from the original text.
fn after(text: &str, from: usize, cues: &[&str]) -> Option<String> {
    let lower = text.to_lowercase();
    if lower.len() != text.len() {
        return None;
    }
    let at = cues.iter().filter_map(|cue| lower[from..].find(cue).map(|i| from + i + cue.len())).min()?;
    Some(text[at..].trim().to_string()).filter(|words| !words.is_empty())
}

const CUES: [&str; 3] = [" to ", " as ", ": "];
/// Words that start a sentence that changes a description.
const CHANGE_WORDS: [&str; 9] = ["set", "change", "make", "edit", "update", "replace", "put", "rewrite", "reword"];
/// The edit card's own words: with the Description field picked they are not the description.
const CARD_WORDS: [&str; 11] = ["save", "save changes", "save it", "cancel", "cancel edit", "never mind", "nevermind", "done", "stop editing", "that's all", "exit"];

/// Where the sentence's own words begin: after the end of a rule name that holds a cue of its own
/// ("Back to school"), so that cue is not taken for the one that starts the description.
fn start_after_names(lower: &str, from: usize, names: &[String]) -> usize {
    let mut start = from;
    for name in names.iter().filter(|n| CUES.iter().any(|cue| n.contains(*cue))) {
        if let Some(i) = lower.get(from..).and_then(|rest| rest.find(name.as_str())) {
            start = start.max(from + i + name.len());
        }
    }
    start
}

/// The description a sentence asks for. `field` is the field edit mode jumped to: with it set to
/// the description, a bare sentence is the description itself. `names` are the rule names, lower
/// case, so a name with " to " or " as " in it is not cut in two. Only a sentence that starts with a
/// change word counts, so "block job description sites on Video from 9 to 5" is not one.
pub fn read(text: &str, field: Option<&str>, names: &[String]) -> Option<Ask> {
    let lower = text.to_lowercase();
    let first = lower.split_whitespace().next().unwrap_or("");
    let mentions = lower.contains("description");
    if mentions && ["clear", "remove", "reset", "delete", "erase"].contains(&first) {
        return Some(Ask::Clear);
    }
    if first == "describe" {
        let from = start_after_names(&lower, 0, names);
        return Some(after(text, from, &[" as ", ": "]).map_or(Ask::Write, Ask::Set));
    }
    if mentions && ["write", "generate", "draft", "suggest", "create", "give"].contains(&first) {
        return Some(Ask::Write);
    }
    if mentions && CHANGE_WORDS.contains(&first) {
        let from = start_after_names(&lower, lower.find("description")?, names);
        if let Some(words) = after(text, from, &CUES) {
            return Some(Ask::Set(words));
        }
    }
    let said = lower.trim().trim_end_matches(['.', '!']);
    let bare = field == Some("description") && !CARD_WORDS.contains(&said);
    bare.then(|| Ask::Set(text.trim().to_string())).filter(|ask| *ask != Ask::Set(String::new()))
}

/// The text a sentence names its rule in: the words before the description itself.
pub fn rule_words(text: &str, names: &[String]) -> String {
    let lower = text.to_lowercase();
    let from = start_after_names(&lower, 0, names);
    let end = CUES.iter().filter_map(|cue| lower.get(from..).and_then(|rest| rest.find(cue)).map(|i| from + i)).min().unwrap_or(lower.len());
    lower[..end].to_string()
}

/// True when the gate lets the description of `rule` change now. A description is cosmetic and
/// judged as a rename is, so this is a no-op for a plain rule and follows a seal's own lock.
pub(super) fn allowed(rule: &Rule, rules_path: &Path, now: &ProofNow) -> bool {
    let edit = ProposedEdit { field: "description".to_string(), direction: ChangeDirection::Tighten };
    allow_edit(rule, &edit, &now.moment, &passive(rule, rules_path, now)) == EditDecision::Allowed
}

fn over_limit(rule: &Rule) -> String {
    spec::say("edit.which_value", &[("field", &limit_field()), ("name", &rule.name)])
}

fn limit_field() -> String {
    format!("description (up to {} characters)", description_file::MAX_CHARS)
}

fn refused(rule: &Rule) -> String {
    let verb = spec::say("rules.verbs.changing", &[]);
    spec::say("rules.seal_blocks", &[("verb", &verb), ("name", &rule.name)])
}

/// The card of `rule` after a change: its form with the description and, in edit mode, open.
fn card_after(frame: &mut DialogueFrame, rule: &Rule, input: &TurnIn) {
    let editing = frame.edit.is_some();
    let form = payload::rule_form(rule, editing);
    frame.payload = Some(description_entry::with_saved(form, rule, input.rules_path, None));
}

/// Saves, clears or answers `ask` for `rule`. Over the limit nothing is saved and the limit is said.
pub fn run(frame: &mut DialogueFrame, input: &TurnIn, rule: &Rule, ask: Ask) -> String {
    let words = match ask {
        Ask::Write => {
            // The card shows the plain description, which is what Instant gives.
            frame.last_rule_id = Some(rule.id.clone());
            card_after(frame, rule, input);
            return spec::say("general.unsupported", &[]);
        }
        Ask::Clear => String::new(),
        Ask::Set(words) => words,
    };
    if !description_file::fits(&words) {
        return over_limit(rule);
    }
    if !allowed(rule, input.rules_path, &input.now) {
        return refused(rule);
    }
    let change = words_change(input.rules_path, rule, &words);
    if description_file::save(input.rules_path, &rule.id, &rule.created_at, &words).is_err() {
        return crate::seal_gate::unsaved_reply();
    }
    note_words(frame, change, false);
    frame.last_rule_id = Some(rule.id.clone());
    card_after(frame, rule, input);
    spec::say("edit.done_field", &[("name", &rule.name), ("field", "description")])
}

/// A model's description for `rule_id`: it goes on the edit card and waits for Save Changes.
/// Nothing is written here.
pub fn stage_from_model(frame: &mut DialogueFrame, rule: &Rule, words: &str, input: &TurnIn) -> String {
    if !description_file::fits(words) {
        return over_limit(rule);
    }
    if !allowed(rule, input.rules_path, &input.now) {
        return refused(rule);
    }
    let (staged, by_model) = match frame.edit.take() {
        Some(mode) if mode.rule_id == rule.id => (mode.staged, mode.by_model),
        _ => (Vec::new(), false),
    };
    frame.edit = Some(EditMode { rule_id: rule.id.clone(), field: None, staged, by_model });
    if let Some(mode) = frame.edit.as_mut() {
        mode.staged.retain(|(field, _)| field != "description");
        mode.staged.push(("description".to_string(), description_file::clean(words)));
    }
    frame.last_rule_id = Some(rule.id.clone());
    super::staged_edits::open(frame, rule, input.rules_path, &input.now);
    spec::say("edit.which_change", &[("name", &rule.name)])
}
