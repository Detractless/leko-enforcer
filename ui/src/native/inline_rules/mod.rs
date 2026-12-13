//! The inline Rule Form and Rules Table under a reply bubble. This file is the pure state:
//! the payload a `reply_card` carries, what a field or row click sends, and the composer chips
//! a clicked row loads. Geometry and colors sit beside it; the layers are macOS only. Every
//! hit test is plain rect math, and drawing uses Core Animation layers only.

pub mod form_layout;
pub mod rule_colors;
pub mod table_layout;

#[cfg(target_os = "macos")]
pub mod form_layers;
#[cfg(target_os = "macos")]
pub mod table_layers;

use crate::native::footer::payload::{Choice, Footer, Mode};
use serde_json::{json, Value};

/// One field of the Rule Form; `chosen` is false while the step has no value yet.
#[derive(Clone, Debug, PartialEq)]
pub struct Field { pub key: String, pub label: String, pub value: String, pub chosen: bool }

/// One rule of the Rules Table. `actions` holds only the actions the voice side allowed.
#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    pub id: String,
    pub name: String,
    pub target: String,
    pub schedule: String,
    pub modifier: String,
    pub enabled: bool,
    pub sealed: bool,
    pub actions: Vec<String>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub enum View { #[default] None, Form(Vec<Field>), Table(Vec<Row>) }

/// What the pointer is over: a form field by grid slot, or a table row.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Hit { Field(usize), Row(usize) }

/// The inline view of the newest reply, plus its selected row and active step.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct RuleViews {
    pub view: View,
    pub selected: Option<usize>,
    /// The step being asked, when the payload names one; else the first Pending field.
    pub active: Option<String>,
    /// Counts changes that need a redraw, so the card rebuilds once.
    pub rev: u64,
}

fn text(v: &Value, key: &str) -> String { v.get(key).and_then(Value::as_str).unwrap_or("").to_string() }

fn read_field(v: &Value) -> Option<Field> {
    let key = text(v, "field");
    if key.is_empty() { return None; }
    let value = text(v, "value");
    let chosen = v.get("chosen").and_then(Value::as_bool).unwrap_or(true) && !value.is_empty();
    Some(Field { label: if text(v, "label").is_empty() { key.clone() } else { text(v, "label") }, key, value, chosen })
}

fn read_row(v: &Value) -> Option<Row> {
    let id = text(v, "id");
    if id.is_empty() { return None; }
    let flag = |k: &str| v.get(k).and_then(Value::as_bool).unwrap_or(false);
    let actions = v.get("actions").and_then(Value::as_array).map(|a| a.iter().filter_map(Value::as_str).filter(|a| ["edit", "rename", "toggle", "delete"].contains(a)).map(str::to_string).collect()).unwrap_or_default();
    let modifier = text(v, "modifier");
    Some(Row { name: text(v, "name"), target: text(v, "target"), schedule: text(v, "schedule"), modifier: if modifier.is_empty() { "None".into() } else { modifier }, enabled: flag("enabled"), sealed: flag("sealed"), actions, id })
}

impl RuleViews {
    /// A `reply_card` event: its form or table replaces the view; a reply with neither, or with
    /// no fields or rows, clears it.
    pub fn from_reply(&mut self, event: &Value) {
        let form = event.get("rule_form").filter(|f| f.is_object());
        let fields: Vec<Field> = form.and_then(|f| f.get("fields")).and_then(Value::as_array).map(|a| a.iter().filter_map(read_field).collect()).unwrap_or_default();
        let rows: Vec<Row> = event.get("rules_table").and_then(|t| t.get("rows")).and_then(Value::as_array).map(|a| a.iter().filter_map(read_row).collect()).unwrap_or_default();
        self.active = form.and_then(|f| f.get("active")).and_then(Value::as_str).map(str::to_string);
        self.view = if !fields.is_empty() { View::Form(fields) } else if !rows.is_empty() { View::Table(rows) } else { View::None };
        (self.selected, self.rev) = (None, self.rev + 1);
    }

    /// The card closed.
    pub fn clear(&mut self) {
        if self.view != View::None { self.rev += 1; }
        (self.view, self.selected, self.active) = (View::None, None, None);
    }

    pub fn is_empty(&self) -> bool { self.view == View::None }

    /// The key of the step being asked: the payload's, else the first Pending field in grid order.
    pub fn active_key(&self) -> Option<String> {
        if let Some(a) = &self.active { return Some(a.clone()); }
        let View::Form(fields) = &self.view else { return None };
        form_layout::GRID.iter().find(|k| fields.iter().any(|f| f.key == **k && !f.chosen)).map(|k| k.to_string())
    }

    /// A field click makes that step the active one.
    pub fn activate(&mut self, slot: usize) {
        if let Some(key) = self.field_at(slot).map(|f| f.key.clone()) { self.active = Some(key); self.rev += 1; }
    }

    /// The field drawn in grid `slot`, if the form has one there.
    pub fn field_at(&self, slot: usize) -> Option<&Field> {
        let View::Form(fields) = &self.view else { return None };
        let key = form_layout::GRID.get(slot)?;
        fields.iter().find(|f| f.key == *key)
    }

    pub fn row(&self, i: usize) -> Option<&Row> {
        match &self.view { View::Table(rows) => rows.get(i), _ => None }
    }

    /// Selects row `i` (a click on it).
    pub fn select(&mut self, i: usize) {
        if self.row(i).is_some() && self.selected != Some(i) { self.selected = Some(i); self.rev += 1; }
    }

    /// The `footer_pick` line of a field click: the field-jump action.
    pub fn jump_line(&self, slot: usize) -> Option<String> {
        let field = self.field_at(slot)?;
        Some(json!({ "action": "footer_pick", "node": "rule_form", "id": format!("jump:{}", field.key) }).to_string())
    }

    /// The composer chips of row `i`: Edit, Rename..., Turn On or Off, Delete, but only those the
    /// row's allowed actions name. A denied action has no chip at all.
    pub fn row_chips(&self, i: usize) -> Option<Footer> {
        let row = self.row(i)?;
        let label = |a: &str| match a {
            "edit" => "Edit".to_string(),
            "rename" => "Rename\u{2026}".to_string(),
            "toggle" => if row.enabled { "Turn Off".to_string() } else { "Turn On".to_string() },
            _ => "Delete".to_string(),
        };
        let options: Vec<Choice> = ["edit", "rename", "toggle", "delete"].iter().filter(|a| row.actions.iter().any(|x| x == *a))
            .map(|a| Choice { id: format!("{a}:{}", row.id), label: label(a), mode: Mode::Select }).collect();
        (!options.is_empty()).then(|| Footer { node: "rules_table".into(), options, ttl_s: None })
    }

    /// The tooltip words for what the pointer is over.
    pub fn detail(&self, hit: Hit) -> Option<String> {
        match hit {
            Hit::Field(slot) => {
                let f = self.field_at(slot)?;
                let now = if f.chosen { f.value.clone() } else { "Pending. Nothing chosen yet.".to_string() };
                Some(format!("{}: {}\nClick to change this field.", f.label, now))
            }
            Hit::Row(i) => {
                let r = self.row(i)?;
                Some(format!("{}\nTarget: {}\nSchedule: {}\nModifier: {}\nState: {}", table_layout::rule_cell(&r.id, &r.name), r.target, r.schedule, r.modifier, table_layout::state_word(r.enabled, r.sealed)))
            }
        }
    }

    /// The view's pieces for a probe report.
    pub fn report(&self) -> Value {
        match &self.view {
            View::None => json!({ "kind": "none" }),
            View::Form(f) => json!({ "kind": "form", "active": self.active_key(), "fields": f.iter().map(|f| json!({ "field": f.key, "label": f.label, "value": f.value, "chosen": f.chosen })).collect::<Vec<_>>() }),
            View::Table(r) => json!({ "kind": "table", "selected": self.selected, "rows": r.iter().map(|r| json!({ "id": r.id, "state": table_layout::state_word(r.enabled, r.sealed), "actions": r.actions })).collect::<Vec<_>>() }),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn form(values: [&str; 6]) -> Value {
        let keys = ["name", "target", "schedule", "penalty", "pass", "seal"];
        let fields: Vec<Value> = keys.iter().zip(values).map(|(k, v)| json!({ "field": k, "label": k.to_uppercase(), "value": v })).collect();
        json!({ "rule_form": { "rule_id": "rule-001", "fields": fields } })
    }

    #[test]
    fn an_empty_value_is_pending_and_the_first_pending_field_is_active() {
        let mut v = RuleViews::default();
        v.from_reply(&form(["Study", "reddit.com", "", "", "No Pass", "No Seal"]));
        assert!(v.field_at(0).unwrap().chosen);
        assert!(!v.field_at(2).unwrap().chosen);
        assert_eq!(v.active_key().as_deref(), Some("schedule"));
        println!("an_empty_value_is_pending_and_the_first_pending_field_is_active: ok");
    }

    #[test]
    fn a_payload_with_no_fields_clears_the_view() {
        let mut v = RuleViews::default();
        v.from_reply(&form(["a", "b", "c", "d", "e", "f"]));
        assert!(!v.is_empty());
        v.from_reply(&json!({ "rule_form": { "fields": [] } }));
        assert!(v.is_empty());
        v.from_reply(&form(["a", "b", "c", "d", "e", "f"]));
        v.from_reply(&json!({ "text": "hi" }));
        assert!(v.is_empty());
        println!("a_payload_with_no_fields_clears_the_view: ok");
    }

    #[test]
    fn a_field_click_sends_the_jump_line() {
        let mut v = RuleViews::default();
        v.from_reply(&form(["a", "b", "c", "d", "e", "f"]));
        let line: Value = serde_json::from_str(&v.jump_line(4).unwrap()).unwrap();
        assert_eq!((line["node"].as_str(), line["id"].as_str()), (Some("rule_form"), Some("jump:seal")));
        assert!(v.jump_line(9).is_none());
        v.activate(1);
        assert_eq!(v.active_key().as_deref(), Some("target"));
        println!("a_field_click_sends_the_jump_line: ok");
    }

    #[test]
    fn a_denied_action_is_never_a_chip() {
        let mut v = RuleViews::default();
        v.from_reply(&json!({ "rules_table": { "rows": [
            { "id": "rule-001", "name": "A", "enabled": true, "actions": ["edit", "rename", "toggle", "delete"] },
            { "id": "rule-002", "name": "B", "enabled": false, "sealed": true, "actions": ["edit", "rename", "bogus"] },
            { "id": "rule-003", "name": "C", "actions": [] }] } }));
        let labels = |i| v.row_chips(i).map(|f| f.options.iter().map(|o| o.label.clone()).collect::<Vec<_>>());
        assert_eq!(labels(0).unwrap(), ["Edit", "Rename\u{2026}", "Turn Off", "Delete"]);
        assert_eq!(labels(1).unwrap(), ["Edit", "Rename\u{2026}"]);
        assert!(labels(2).is_none());
        assert_eq!(v.row_chips(0).unwrap().options[2].id, "toggle:rule-001");
        v.select(1);
        assert_eq!(v.selected, Some(1));
        println!("a_denied_action_is_never_a_chip: ok");
    }

    #[test]
    fn row_detail_lists_the_whole_rule() {
        let mut v = RuleViews::default();
        v.from_reply(&json!({ "rules_table": { "rows": [{ "id": "rule-001", "name": "YouTube", "target": "Websites: youtube.com", "schedule": "Always On", "enabled": true, "modifier": "Strict" }] } }));
        let d = v.detail(Hit::Row(0)).unwrap();
        assert!(d.starts_with("#001 YouTube") && d.contains("Websites: youtube.com") && d.contains("Always On") && d.contains("Strict") && d.contains("On"));
        assert!(v.detail(Hit::Row(5)).is_none());
        println!("row_detail_lists_the_whole_rule: ok");
    }
}
