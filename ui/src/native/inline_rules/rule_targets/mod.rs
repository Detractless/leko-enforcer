//! The target picker's data: the apps or sites of a `target_picker` payload, which ids are
//! checked, custom targets typed into the search, and the one `footer_targets` line that sends
//! every checked id. Nothing is sent while no id is checked.

pub mod picker_layout;

use super::card_shell::search_box::matches;
use super::{Act, Hit};
use serde_json::{json, Value};

/// The voice takes at most this many ids in one line.
pub const MAX_IDS: usize = 50;

#[derive(Clone, Debug, PartialEq)]
pub struct Item { pub id: String, pub name: String, pub tag: String }

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Picker {
    pub apps: bool,
    pub items: Vec<Item>,
    pub checked: Vec<String>,
    /// The footer node the picker belongs to: `pick_app` or `pick_site`.
    pub node: String,
}

fn text(v: &Value, key: &str) -> String { v.get(key).and_then(Value::as_str).unwrap_or("").to_string() }

/// The picker of a `target_picker` payload; None for anything else.
pub fn parse(event: &Value) -> Option<Picker> {
    let p = event.get("target_picker").filter(|p| p.is_object())?;
    let apps = match p.get("kind").and_then(Value::as_str)? { "apps" => true, "sites" => false, _ => return None };
    let items: Vec<Item> = p.get("items")?.as_array()?.iter().filter_map(|i| {
        let id = text(i, "id");
        (!id.is_empty()).then(|| Item { name: if text(i, "name").is_empty() { id.clone() } else { text(i, "name") }, tag: text(i, "tag"), id })
    }).collect();
    let checked = p.get("chosen").and_then(Value::as_array).map(|a| a.iter().filter_map(Value::as_str).map(str::to_string).collect()).unwrap_or_default();
    Some(Picker { apps, items, checked, node: if apps { "pick_app" } else { "pick_site" }.to_string() })
}

impl Picker {
    pub fn is_checked(&self, id: &str) -> bool { self.checked.iter().any(|c| c == id) }

    pub fn checked_count(&self) -> usize { self.items.iter().filter(|i| self.is_checked(&i.id)).count() }

    /// The items (by index) whose name matches `query`.
    pub fn visible(&self, query: &str) -> Vec<usize> { (0..self.items.len()).filter(|&i| matches(query, &self.items[i].name)).collect() }

    pub fn placeholder(&self) -> String {
        if self.apps { format!("Search {} apps...", self.items.len()) } else { "Search open tabs or filter sites..".to_string() }
    }

    /// The chosen names, joined by commas, in list order.
    pub fn chosen_names(&self) -> String {
        self.items.iter().filter(|i| self.is_checked(&i.id)).map(|i| i.name.as_str()).collect::<Vec<_>>().join(", ")
    }

    pub fn use_label(&self) -> String { format!("Use {} {}", self.checked_count(), if self.apps { "Apps" } else { "Websites" }) }

    /// The one line that sends every checked id; None while nothing is checked.
    pub fn line(&self) -> Option<String> {
        let ids: Vec<&str> = self.items.iter().filter(|i| self.is_checked(&i.id)).map(|i| i.id.as_str()).take(MAX_IDS).collect();
        (!ids.is_empty()).then(|| json!({ "action": "footer_targets", "ids": ids, "node": self.node }).to_string())
    }

    /// Adds `typed` as a checked custom target when nothing in the list matches it. True when
    /// it was added.
    pub fn add_custom(&mut self, typed: &str) -> bool {
        let typed = typed.trim();
        if typed.is_empty() || !self.visible(typed).is_empty() { return false; }
        self.items.push(Item { id: typed.to_string(), name: typed.to_string(), tag: String::new() });
        self.checked.push(typed.to_string());
        true
    }

    pub fn click(&mut self, hit: Hit) -> Act {
        match hit {
            Hit::Search => Act::Search,
            Hit::Clear => Act::ClearSearch,
            Hit::Pick(i) => {
                let Some(id) = self.items.get(i).map(|item| item.id.clone()) else { return Act::None };
                if self.is_checked(&id) { self.checked.retain(|c| *c != id); } else { self.checked.push(id); }
                Act::Redraw
            }
            Hit::Bar(_) => self.line().map_or(Act::None, Act::Send),
            _ => Act::None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn picker() -> Picker {
        parse(&json!({ "target_picker": { "kind": "sites", "items": [{ "id": "youtube.com", "name": "youtube.com", "tag": "Active tab" }, { "id": "x.com", "name": "x.com" }], "chosen": ["x.com"] } })).unwrap()
    }

    /// The picker sends every checked id in one line and nothing at zero.
    #[test]
    fn one_line_carries_every_checked_id() {
        let mut p = picker();
        assert_eq!(p.click(Hit::Pick(0)), Act::Redraw);
        assert_eq!(p.click(Hit::Bar(0)), Act::Send(r#"{"action":"footer_targets","ids":["youtube.com","x.com"],"node":"pick_site"}"#.into()));
        p.click(Hit::Pick(0));
        p.click(Hit::Pick(1));
        assert_eq!(p.click(Hit::Bar(0)), Act::None, "nothing is sent at zero");
        assert_eq!(p.use_label(), "Use 0 Websites");
    }

    #[test]
    fn typed_text_becomes_a_checked_custom_target_only_when_nothing_matches() {
        let mut p = picker();
        assert!(!p.add_custom("you"), "a match exists");
        assert!(p.add_custom("reddit.com"));
        assert!(p.is_checked("reddit.com") && p.items.len() == 3);
        assert!(!p.add_custom("  "));
        assert_eq!(p.chosen_names(), "x.com, reddit.com");
    }
}
