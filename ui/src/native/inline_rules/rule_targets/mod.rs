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

/// True when `host` is a dotted domain with at least two valid labels, the last a TLD of two or
/// more letters or hyphens.
fn host_ok(host: &str) -> bool {
    let labels: Vec<&str> = host.split('.').collect();
    let tld_ok = labels.last().is_some_and(|tld| tld.len() >= 2 && tld.chars().all(|c| c.is_ascii_alphabetic() || c == '-'));
    labels.len() >= 2
        && tld_ok
        && labels.iter().all(|label| {
            !label.is_empty()
                && !label.starts_with('-')
                && !label.ends_with('-')
                && label.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
        })
}

/// The typed text as a site `host` or `host/path`, lowercased with any scheme, `www.`, trailing
/// slash, query and fragment removed. None when it is not a site.
pub fn clean_site(typed: &str) -> Option<String> {
    let lower = typed.trim().trim_matches(|c| c == '"' || c == '\'').to_lowercase();
    if lower.is_empty() || lower.contains(char::is_whitespace) { return None; }
    let rest = lower.split_once("://").map_or(lower.as_str(), |(_, rest)| rest);
    let rest = rest.split(['?', '#']).next().unwrap_or("");
    let rest = rest.strip_prefix("www.").unwrap_or(rest).trim_end_matches('/');
    let (host, path) = rest.split_once('/').unwrap_or((rest, ""));
    let path_ok = path.chars().all(|c| c.is_ascii_alphanumeric() || "-_./~%".contains(c)) && !path.contains("//");
    (host_ok(host) && path_ok).then(|| rest.to_string())
}

/// True when a listed item id names the same site as the cleaned `site`.
fn same_site(item_id: &str, site: &str) -> bool {
    let id = item_id.trim().to_lowercase();
    id.strip_prefix("www.").unwrap_or(&id) == site
}

impl Picker {
    pub fn is_checked(&self, id: &str) -> bool { self.checked.iter().any(|c| c == id) }

    /// The cleaned site the query names when no listed id is that exact site; None for the apps
    /// picker or text that is not a site. The site is offered as its own row beside any
    /// suggestions the query also matches.
    pub fn custom_site(&self, query: &str) -> Option<String> {
        if self.apps { return None; }
        let site = clean_site(query)?;
        (!self.items.iter().any(|item| same_site(&item.id, &site))).then_some(site)
    }

    pub fn checked_count(&self) -> usize { self.items.iter().filter(|i| self.is_checked(&i.id)).count() }

    /// The items (by index) whose name matches `query`.
    pub fn visible(&self, query: &str) -> Vec<usize> { (0..self.items.len()).filter(|&i| matches(query, &self.items[i].name)).collect() }

    pub fn placeholder(&self) -> String {
        if self.apps { format!("Search {} apps...", self.items.len()) } else { "Search open tabs or filter sites...".to_string() }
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

    /// Adds `typed` as a checked target. A typed site domain is always offered when no listed
    /// id is that exact site, even beside matching suggestions; a typed app name only when
    /// nothing in the list matches it. True when it was added.
    pub fn add_custom(&mut self, typed: &str) -> bool {
        if self.apps {
            let typed = typed.trim();
            if typed.is_empty() || !self.visible(typed).is_empty() { return false; }
            self.items.push(Item { id: typed.to_string(), name: typed.to_string(), tag: String::new() });
            self.checked.push(typed.to_string());
            return true;
        }
        let Some(site) = self.custom_site(typed) else { return false };
        let tag = "Added".to_string();
        self.items.push(Item { id: site.clone(), name: site.clone(), tag });
        self.checked.push(site);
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
    fn a_typed_site_is_added_beside_a_matching_suggestion() {
        let mut p = parse(&json!({ "target_picker": { "kind": "sites", "items": [{ "id": "open.spotify.com", "name": "open.spotify.com" }], "chosen": [] } })).unwrap();
        assert_eq!(p.custom_site("spotify.com").as_deref(), Some("spotify.com"), "a substring match does not hide the typed site");
        assert!(p.add_custom("https://www.Spotify.com/"));
        assert!(p.is_checked("spotify.com") && p.items.len() == 2);
        assert_eq!(p.items[1].tag, "Added");
        assert!(!p.add_custom("spotify.com"), "already listed");
        assert_eq!(p.custom_site("open.spotify.com"), None, "an exact listed id is not custom");
        assert_eq!(p.click(Hit::Bar(0)), Act::Send(r#"{"action":"footer_targets","ids":["spotify.com"],"node":"pick_site"}"#.into()));
    }

    #[test]
    fn text_that_is_not_a_site_is_never_a_custom_target() {
        let p = parse(&json!({ "target_picker": { "kind": "sites", "items": [], "chosen": [] } })).unwrap();
        for text in ["", "  ", "zzz", "spotify", "not a site", "http://", "-bad.com", "a..com", "x.c"] {
            assert!(p.custom_site(text).is_none(), "{text:?}");
        }
        assert_eq!(clean_site("www.Reddit.com/r/leko/?x=1"), Some("reddit.com/r/leko".to_string()));
    }

    #[test]
    fn typed_text_becomes_a_checked_app_only_when_nothing_matches() {
        let mut p = parse(&json!({ "target_picker": { "kind": "apps", "items": [{ "id": "app:/Arc", "name": "Arc" }], "chosen": [] } })).unwrap();
        assert!(!p.add_custom("Arc"));
        assert!(!p.add_custom("ar"));
        assert!(p.add_custom("Figma"));
        assert_eq!(p.custom_site("spotify.com"), None, "the apps picker has no site row");
    }
}
