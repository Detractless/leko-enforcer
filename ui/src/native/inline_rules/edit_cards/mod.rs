//! The edit card's data: the fields of an `editing` `rule_form` payload with their `locked` flag
//! and `choices`, the staged picks, and what a click sends. A pick only stages; the voice answers
//! in place. Locked fields never expand.

pub mod delete_card;
pub mod edit_layout;

use super::card_shell::names_list::Names;
use super::{pick_line, Act, Hit};
use serde_json::Value;

#[derive(Clone, Debug, PartialEq)]
pub struct Choice { pub id: String, pub choice: String, pub label: String }

#[derive(Clone, Debug, PartialEq)]
pub struct EditField { pub field: String, pub label: String, pub value: String, pub locked: bool, pub choices: Vec<Choice>, pub names: Names }

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Edit {
    pub fields: Vec<EditField>,
    /// How many changes are staged ("N changes ready").
    pub staged: usize,
    /// The staged picks as (field, choice).
    pub staged_picks: Vec<(String, String)>,
    /// The waiting changes no pill offers (a new schedule, sites, a name), as (row, words beside
    /// what the rule has now): said in words, never as a code.
    pub waiting: Vec<(String, String)>,
    /// The row whose choice pills are open.
    pub expanded: Option<usize>,
}

fn text(v: &Value, key: &str) -> String { v.get(key).and_then(Value::as_str).unwrap_or("").to_string() }

fn read_field(v: &Value) -> Option<EditField> {
    let field = text(v, "field");
    if field.is_empty() { return None; }
    let choices = v.get("choices").and_then(Value::as_array).map(|a| a.iter().filter_map(|c| {
        let id = text(c, "id");
        (!id.is_empty()).then(|| Choice { label: if text(c, "label").is_empty() { text(c, "choice") } else { text(c, "label") }, choice: text(c, "choice"), id })
    }).collect()).unwrap_or_default();
    Some(EditField { label: if text(v, "label").is_empty() { field.clone() } else { text(v, "label") }, value: text(v, "value"), locked: v.get("locked").and_then(Value::as_bool).unwrap_or(false), choices, field, names: Names::read(v) })
}

/// The edit card of a `rule_form` payload with `editing: true`; None for anything else.
pub fn parse(event: &Value) -> Option<Edit> {
    let form = event.get("rule_form").filter(|f| f.is_object())?;
    if form.get("editing").and_then(Value::as_bool) != Some(true) { return None; }
    let fields: Vec<EditField> = form.get("fields").and_then(Value::as_array)?.iter().filter_map(read_field).collect();
    let picks: Vec<(String, String)> = form.get("staged_changes").and_then(Value::as_array).map(|a| a.iter().map(|c| (text(c, "field"), text(c, "choice"))).collect()).unwrap_or_default();
    let staged = form.get("staged").and_then(Value::as_u64).map(|n| n as usize).unwrap_or(picks.len());
    let waiting = form.get("staged_changes").and_then(Value::as_array).map(|a| a.iter().filter_map(waiting_words).collect()).unwrap_or_default();
    (!fields.is_empty()).then_some(Edit { fields, staged, staged_picks: picks, waiting, expanded: None })
}

/// The row a waiting change shows on and its words: "Add reddit.com (now YouTube)".
fn waiting_words(pick: &Value) -> Option<(String, String)> {
    let row = match text(pick, "field").as_str() {
        "sites_add" | "sites_remove" => "target".to_string(),
        other => other.to_string(),
    };
    let label = text(pick, "label");
    let now = text(pick, "now");
    (!label.is_empty()).then(|| (row, if now.is_empty() { label } else { format!("{label} (now {now})") }))
}

impl Edit {
    /// True when `choice` is staged for `field`.
    pub fn is_staged(&self, field: &str, choice: &str) -> bool { self.staged_picks.iter().any(|(f, c)| f == field && c == choice) }

    /// The choice of `field` that is set now: the staged one, else the one the current value names.
    fn set_choice<'a>(&self, field: &'a EditField) -> Option<&'a Choice> {
        let staged = self.staged_picks.iter().find(|(f, _)| *f == field.field).map(|(_, c)| c.as_str());
        match staged {
            Some(c) => field.choices.iter().find(|k| k.choice == c),
            None => field.choices.iter().find(|k| k.label.eq_ignore_ascii_case(field.value.trim()) || k.choice == field.value),
        }
    }

    /// True when `choice` of `field` is the one drawn filled.
    pub fn is_filled(&self, field: &EditField, choice: &Choice) -> bool { self.set_choice(field).is_some_and(|c| c.id == choice.id) }

    /// The value text of row `i`. A closed row shows the staged choice's label, else its value. An
    /// open row shows no value (its choices say it), unless no choice matches the value: then the
    /// value stays, so nothing is hidden.
    pub fn shown_value(&self, i: usize) -> String {
        let Some(field) = self.fields.get(i) else { return String::new() };
        let staged = self.staged_picks.iter().any(|(f, _)| *f == field.field);
        let set = self.set_choice(field);
        if self.is_open(i) && set.is_some() { return String::new(); }
        // A waiting change no pill offers is said in words beside the current value.
        if let (Some((_, words)), None) = (self.waiting.iter().find(|(row, _)| *row == field.field), set) { return words.clone(); }
        match set { Some(c) if staged => c.label.clone(), _ => field.value.clone() }
    }

    /// True when row `i` shows its choices.
    pub fn is_open(&self, i: usize) -> bool { self.expanded == Some(i) && self.fields.get(i).is_some_and(|f| !f.locked && !f.choices.is_empty()) }

    /// Takes the fields of an in-place reply and keeps the open row.
    pub fn update(&mut self, fresh: Edit) {
        let expanded = self.expanded.filter(|&i| i < fresh.fields.len());
        *self = Edit { expanded, ..fresh };
    }

    /// A click: a row opens or closes its pills (never a locked one), a pill stages its pick, the
    /// bar cancels or saves.
    pub fn click(&mut self, hit: Hit) -> Act {
        match hit {
            Hit::FieldRow(i) => match self.fields.get(i) {
                Some(f) if !f.locked && !f.choices.is_empty() => {
                    self.expanded = if self.expanded == Some(i) { None } else { Some(i) };
                    Act::Redraw
                }
                _ => Act::None,
            },
            // A pick closes its row; the voice's in-place reply brings the staged value.
            Hit::Choice(i, k) => match self.fields.get(i).filter(|f| !f.locked).and_then(|f| f.choices.get(k)).map(|c| c.id.clone()) {
                Some(id) => {
                    self.expanded = None;
                    Act::Send(pick_line("rule_form", &id))
                }
                None => Act::None,
            },
            Hit::Bar(i) => Act::Send(pick_line("edit_card", if i == 0 { "cancel_edit" } else { "save_changes" })),
            _ => Act::None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn event() -> Value {
        json!({ "rule_form": { "editing": true, "staged": 1, "staged_changes": [{ "field": "penalty", "choice": "force_minimize_penalty", "label": "x" }], "fields": [
            { "field": "name", "label": "Name", "value": "News", "locked": false, "choices": [] },
            { "field": "target", "label": "Target", "value": "x", "locked": true, "choices": [{ "id": "set:target:a", "choice": "a", "label": "A" }] },
            { "field": "penalty", "label": "Penalty", "value": "Force Close", "locked": false, "choices": [{ "id": "set:penalty:force_minimize_penalty", "choice": "force_minimize_penalty", "label": "Force Minimize" }] } ] } })
    }

    #[test]
    fn a_waiting_schedule_sites_and_name_change_are_shown_in_words() {
        let event = json!({ "rule_form": { "editing": true, "staged": 3, "staged_changes": [
            { "field": "schedule", "choice": "routine:6,7:600-720", "label": "Weekends, 10:00 AM to 12:00 PM", "now": "Always On" },
            { "field": "sites_add", "choice": "reddit.com", "label": "Add reddit.com", "now": "YouTube" },
            { "field": "name", "choice": "Clips", "label": "Clips", "now": "Block YouTube" } ], "fields": [
            { "field": "name", "label": "Name", "value": "Block YouTube", "locked": false, "choices": [] },
            { "field": "target", "label": "Target", "value": "YouTube", "locked": false, "choices": [] },
            { "field": "schedule", "label": "Schedule", "value": "Always On", "locked": false, "choices": [{ "id": "set:schedule:always_on", "choice": "always_on", "label": "Always On" }] } ] } });
        let e = parse(&event).unwrap();
        assert_eq!(e.shown_value(0), "Clips (now Block YouTube)");
        assert_eq!(e.shown_value(1), "Add reddit.com (now YouTube)");
        assert_eq!(e.shown_value(2), "Weekends, 10:00 AM to 12:00 PM (now Always On)");
        assert!((0..3).all(|i| !e.shown_value(i).contains("routine:") && !e.shown_value(i).contains("sites_add")));
    }

    #[test]
    fn rows_open_only_when_editable_and_picks_send_their_id() {
        let mut e = parse(&event()).unwrap();
        assert_eq!(e.staged, 1);
        assert!(e.is_staged("penalty", "force_minimize_penalty"));
        assert_eq!(e.click(Hit::FieldRow(1)), Act::None, "locked");
        assert_eq!(e.click(Hit::FieldRow(0)), Act::None, "no choices");
        assert_eq!(e.click(Hit::FieldRow(2)), Act::Redraw);
        assert_eq!(e.expanded, Some(2));
        assert_eq!(e.shown_value(2), "", "an open row shows no value, only its choices");
        assert_eq!(e.click(Hit::Choice(2, 0)), Act::Send(r#"{"action":"footer_pick","id":"set:penalty:force_minimize_penalty","node":"rule_form"}"#.into()));
        assert_eq!(e.expanded, None, "a pick closes the row");
        assert_eq!(e.shown_value(2), "Force Minimize", "the closed row shows the staged choice");
        assert_eq!(e.click(Hit::Choice(1, 0)), Act::None, "no pick on a locked row");
        assert_eq!(e.click(Hit::Bar(1)), Act::Send(r#"{"action":"footer_pick","id":"save_changes","node":"edit_card"}"#.into()));
        assert!(parse(&json!({ "rule_form": { "fields": [] } })).is_none());
    }
}
