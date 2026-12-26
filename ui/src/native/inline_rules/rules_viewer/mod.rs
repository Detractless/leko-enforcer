//! The Rules Viewer card's data: the rows of a `rules_table` payload, or the one rule of a
//! `rule_form` payload that carries a `view` (that rule's own card), the search filter and what a
//! click sends. Every click but the search is a message; an `in_place` reply swaps the rows
//! without a new turn.

pub mod detail_slide;
pub mod viewer_layout;

use super::card_shell::names_list::Names;
use super::card_shell::search_box::matches;
use super::{pick_line, Act, Hit};
use serde_json::Value;

#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    pub id: String,
    pub name: String,
    pub target: String,
    pub schedule: String,
    pub penalty: String,
    pub seal: String,
    pub pass: String,
    pub enabled: bool,
    pub sealed: bool,
    pub actions: Vec<String>,
    /// Every target name, for the list the count opens.
    pub names: Names,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Viewer {
    pub rows: Vec<Row>,
    /// True for the card of one rule: its page takes the whole card and there is no list.
    pub single: bool,
    /// The one line about a damaged descriptions file, or empty.
    pub note: String,
}

fn text(v: &Value, key: &str) -> String { v.get(key).and_then(Value::as_str).unwrap_or("").to_string() }

fn or_none(s: String) -> String { if s.is_empty() { "None".to_string() } else { s } }

fn read_row(v: &Value) -> Option<Row> {
    let id = text(v, "id");
    if id.is_empty() { return None; }
    let flag = |k: &str| v.get(k).and_then(Value::as_bool).unwrap_or(false);
    let actions = v.get("actions").and_then(Value::as_array).map(|a| a.iter().filter_map(Value::as_str).map(str::to_string).collect()).unwrap_or_default();
    let (penalty, modifier) = (or_none(text(v, "penalty")), text(v, "modifier"));
    Some(Row {
        name: text(v, "name"), target: or_none(text(v, "target")), schedule: or_none(text(v, "schedule")),
        penalty: if modifier.is_empty() || modifier == "None" { penalty } else { format!("{penalty}, {modifier}") },
        seal: or_none(text(v, "seal")), pass: or_none(text(v, "pass")), enabled: flag("enabled"), sealed: flag("sealed"), actions, id,
        names: Names::read(v),
    })
}

/// The card of the one rule in a `rule_form` payload with a `view`, else the viewer of a
/// `rules_table` payload with at least one row; None otherwise.
pub fn parse(event: &Value) -> Option<Viewer> {
    let note = text(event, "description_note");
    if let Some(row) = event.get("rule_form").and_then(|form| form.get("view")).and_then(read_row) {
        return Some(Viewer { rows: vec![row], single: true, note });
    }
    let rows: Vec<Row> = event.get("rules_table")?.get("rows")?.as_array()?.iter().filter_map(read_row).collect();
    (!rows.is_empty()).then_some(Viewer { rows, single: false, note })
}

impl Viewer {
    /// The rows (by index) whose name matches `query`.
    pub fn visible(&self, query: &str) -> Vec<usize> {
        (0..self.rows.len()).filter(|&i| matches(query, &self.rows[i].name)).collect()
    }

    /// A click. A row of the list asks for its rule's own card, and that card's top strip asks for
    /// the list again: both are messages, answered by a new card. Toggle, edit and delete always
    /// send too: a refused one is explained out loud by the voice.
    pub fn click(&self, hit: Hit) -> Act {
        let node = if self.single { "rule_card" } else { "rules_table" };
        let send = |i: usize, verb: &str| self.rows.get(i).map_or(Act::None, |r| Act::Send(pick_line(node, &format!("{verb}:{}", r.id))));
        match hit {
            Hit::Search => Act::Search,
            Hit::Clear => Act::ClearSearch,
            Hit::Row(i) if !self.single => send(i, "show"),
            Hit::Toggle(i) => send(i, "toggle"),
            Hit::Pencil(i) => send(i, "edit"),
            Hit::Trash(i) => send(i, "delete"),
            Hit::Chevron(_) if self.single => Act::Send(pick_line(node, "list")),
            _ => Act::None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn event() -> Value {
        json!({ "rules_table": { "rows": [
            { "id": "rule-001", "name": "News", "target": "x", "schedule": "Always On", "penalty": "Force Close", "modifier": "Strict", "enabled": true, "sealed": false },
            { "id": "rule-002", "name": "Video", "enabled": false, "sealed": true } ] } })
    }

    fn line(node: &str, id: &str) -> Act { Act::Send(format!(r#"{{"action":"footer_pick","id":"{id}","node":"{node}"}}"#)) }

    #[test]
    fn rows_filter_and_every_click_sends_its_line() {
        let v = parse(&event()).unwrap();
        assert_eq!((v.rows[0].penalty.as_str(), v.single), ("Force Close, Strict", false));
        assert_eq!(v.visible("vid"), vec![1]);
        assert_eq!(v.click(Hit::Chevron(0)), Act::None, "the list has no way back");
        assert_eq!(v.click(Hit::Row(1)), line("rules_table", "show:rule-002"), "a row asks for its rule's card");
        assert_eq!(v.click(Hit::Toggle(1)), line("rules_table", "toggle:rule-002"));
        assert_eq!(v.click(Hit::Trash(0)), line("rules_table", "delete:rule-001"));
        assert_eq!((v.click(Hit::Row(7)), v.click(Hit::Search)), (Act::None, Act::Search));
        assert!(parse(&json!({ "rules_table": { "rows": [] } })).is_none());
    }

    /// A `rule_form` with a `view` is the card of that one rule; without one it is not a viewer.
    #[test]
    fn a_rule_form_with_a_view_is_one_rules_own_card() {
        let form = |view: Value| json!({ "description_note": "Left alone.", "rule_form": { "rule_id": "rule-002", "editing": false, "fields": [], "view": view } });
        let v = parse(&form(event()["rules_table"]["rows"][1].clone())).unwrap();
        assert_eq!((v.single, v.rows.len(), v.rows[0].name.as_str(), v.note.as_str()), (true, 1, "Video", "Left alone."));
        assert_eq!(v.click(Hit::Chevron(0)), line("rule_card", "list"), "the top strip asks for the list");
        assert_eq!(v.click(Hit::Toggle(0)), line("rule_card", "toggle:rule-002"));
        assert_eq!(v.click(Hit::Pencil(0)), line("rule_card", "edit:rule-002"));
        assert_eq!(v.click(Hit::Trash(0)), line("rule_card", "delete:rule-002"));
        assert_eq!((v.click(Hit::Row(0)), v.click(Hit::Toggle(1))), (Act::None, Act::None), "the card has no list to pick from");
        assert!(parse(&form(Value::Null)).is_none() && parse(&form(json!({ "name": "No id" }))).is_none(), "a saved rule's fields alone draw no card");
    }
}
