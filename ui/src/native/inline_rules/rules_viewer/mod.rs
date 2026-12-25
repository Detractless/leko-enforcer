//! The Rules Viewer card's data: the rows of a `rules_table` payload, the selected row, the
//! search filter and what a click sends. An `in_place` reply swaps the rows without a new turn.

pub mod detail_slide;
pub mod viewer_layout;

use detail_slide::{reduce_motion, Slide};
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
    /// The words the user wrote, or the plain description the voice made from the rule.
    pub description: String,
    pub enabled: bool,
    pub sealed: bool,
    pub actions: Vec<String>,
    /// Every target name, for the list the count opens.
    pub names: Names,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Viewer {
    pub rows: Vec<Row>,
    /// The selected rule's id.
    pub selected: Option<String>,
    /// Which of the two views of the picked rule shows, and how far its slide has come.
    pub slide: Slide,
    /// The one line about a damaged descriptions file, or empty.
    pub note: String,
    /// The inspector's height with the signature of the words it was measured for, so a slide
    /// does not measure every rule again on each picture.
    pub tall: std::cell::Cell<Option<(u64, f64)>>,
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
        seal: or_none(text(v, "seal")), pass: or_none(text(v, "pass")), description: text(v, "description"), enabled: flag("enabled"), sealed: flag("sealed"), actions, id,
        names: Names::read(v),
    })
}

/// The viewer of a `rules_table` payload with at least one row; None otherwise.
pub fn parse(event: &Value) -> Option<Viewer> {
    let rows: Vec<Row> = event.get("rules_table")?.get("rows")?.as_array()?.iter().filter_map(read_row).collect();
    let note = text(event, "description_note");
    (!rows.is_empty()).then_some(Viewer { rows, selected: None, slide: Slide::default(), note, tall: Default::default() })
}

impl Viewer {
    /// The rows (by index) whose name matches `query`.
    pub fn visible(&self, query: &str) -> Vec<usize> {
        (0..self.rows.len()).filter(|&i| matches(query, &self.rows[i].name)).collect()
    }

    /// The row the inspector shows: the selected one if it is still listed, else the first listed.
    pub fn current(&self, query: &str) -> Option<usize> {
        let shown = self.visible(query);
        let chosen = self.selected.as_ref().and_then(|id| shown.iter().copied().find(|&i| self.rows[i].id == *id));
        chosen.or_else(|| shown.first().copied())
    }

    /// Takes the rows of an in-place reply, keeping the selection when its rule is still there.
    pub fn update(&mut self, fresh: Viewer) {
        let keep = self.selected.clone().filter(|id| fresh.rows.iter().any(|r| r.id == *id));
        *self = Viewer { selected: keep, slide: self.slide, ..fresh };
    }

    /// A click. Toggle, edit and delete always send: a refused one is explained out loud by the voice.
    pub fn click(&mut self, hit: Hit) -> Act {
        let id = |i: usize| self.rows.get(i).map(|r| r.id.clone());
        match hit {
            Hit::Search => Act::Search,
            Hit::Clear => Act::ClearSearch,
            Hit::Row(i) => match id(i) {
                Some(id) => { self.selected = Some(id); Act::Leave }
                None => Act::None,
            },
            Hit::Toggle(i) => id(i).map_or(Act::None, |id| Act::Send(pick_line("rules_table", &format!("toggle:{id}")))),
            Hit::Pencil(i) => id(i).map_or(Act::None, |id| Act::Send(pick_line("rules_table", &format!("edit:{id}")))),
            Hit::Trash(i) => id(i).map_or(Act::None, |id| Act::Send(pick_line("rules_table", &format!("delete:{id}")))),
            Hit::Chevron(_) => { self.slide.flip(reduce_motion()); Act::Redraw }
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

    #[test]
    fn rows_filter_select_and_send_their_lines() {
        let mut v = parse(&event()).unwrap();
        assert_eq!(v.rows[0].penalty, "Force Close, Strict");
        assert_eq!(v.visible("vid"), vec![1]);
        assert_eq!(v.current(""), Some(0));
        assert_eq!(v.click(Hit::Row(1)), Act::Leave);
        assert_eq!(v.current(""), Some(1));
        assert_eq!(v.current("news"), Some(0), "a selection that is filtered out falls back");
        assert_eq!(v.click(Hit::Toggle(1)), Act::Send(r#"{"action":"footer_pick","id":"toggle:rule-002","node":"rules_table"}"#.into()));
        assert_eq!(v.click(Hit::Trash(0)), Act::Send(r#"{"action":"footer_pick","id":"delete:rule-001","node":"rules_table"}"#.into()));
        let mut fresh = parse(&event()).unwrap();
        fresh.rows[1].enabled = true;
        v.update(fresh);
        assert!(v.rows[1].enabled && v.selected.as_deref() == Some("rule-002"));
        assert!(parse(&json!({ "rules_table": { "rows": [] } })).is_none());
    }
}
