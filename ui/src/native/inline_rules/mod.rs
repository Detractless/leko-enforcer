//! The Wave 1.5 rule cards under Maeve's prompt. This file is the pure state: which card the
//! newest `reply_card` carries, the inline search text and the list offset, and what a click on a
//! piece sends. Each card kind has its own folder; geometry is plain rect math and drawing (macOS
//! only) uses Core Animation layers.

pub mod card_shell;
pub mod edit_cards;
pub mod rule_colors;
pub mod rule_setup;
pub mod rule_targets;
pub mod rules_viewer;
pub mod usage_card;

use usage_card::Usage;
use card_shell::shell_layout::{compose, Measure, Scene};
use edit_cards::delete_card::DeleteCard;
use edit_cards::Edit;
use rule_setup::Setup;
use rule_targets::Picker;
use rules_viewer::Viewer;
use serde_json::{json, Value};

/// What the pointer is over on a card.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Hit {
    Step(usize), Toggle(usize), Row(usize), Pencil(usize), Trash(usize), Search, Clear,
    Pick(usize), Custom, Bar(usize), Choice(usize, usize), FieldRow(usize), Pill(usize),
    /// The top strip of a rule's page in the viewer: back to the list.
    Chevron(usize),
    /// The "+N" of a long target list, and the way back out of the list it opens.
    Count, NamesBack,
}

/// What the app does after a click.
#[derive(Clone, Debug, PartialEq)]
pub enum Act { None, Redraw, Send(String), Search, ClearSearch, Leave }

/// The `footer_pick` wire line of `id` on footer `node`.
pub fn pick_line(node: &str, id: &str) -> String { json!({ "action": "footer_pick", "id": id, "node": node }).to_string() }

#[derive(Clone, Debug, Default, PartialEq)]
pub enum View { #[default] None, Setup(Setup), Viewer(Viewer), Edit(Edit), Delete(DeleteCard), Picker(Picker), Usage(Usage) }

/// The card of the newest reply, plus its search text and list offset.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct RuleViews {
    pub view: View,
    /// Counts changes that need a redraw, so the card rebuilds once.
    pub rev: u64,
    pub query: String,
    /// True while the one composer field types into the inline search box.
    pub searching: bool,
    /// The composer text put aside while searching.
    pub stash: Option<String>,
    pub list_offset: f64,
    /// Set while the card lists every name of a rule's targets: the list offset to go back to.
    pub names_open: Option<f64>,
    /// What the card collapses into once archived, and the icon of a finished change.
    pub settle: Option<crate::native::thread::settle_bubble::Settle>,
    pub outcome: Option<String>,
}

fn read(event: &Value) -> View {
    if let Some(u) = usage_card::parse(event) { return View::Usage(u); }
    if let Some(d) = edit_cards::delete_card::parse(event) { return View::Delete(d); }
    if let Some(v) = rules_viewer::parse(event) { return View::Viewer(v); }
    if let Some(p) = rule_targets::parse(event) { return View::Picker(p); }
    if let Some(e) = edit_cards::parse(event) { return View::Edit(e); }
    if let Some(s) = rule_setup::parse(event) { return View::Setup(s); }
    View::None
}

impl RuleViews {
    /// A `reply_card` event: its card replaces the view and the search starts empty; a reply with
    /// no readable card clears it, so the normal reply bubble shows.
    pub fn from_reply(&mut self, event: &Value) {
        self.view = read(event);
        (self.settle, self.outcome) = (crate::native::thread::settle_bubble::read(event), crate::native::thread::settle_bubble::outcome_icon(event));
        (self.query, self.searching, self.list_offset, self.rev, self.names_open) = (String::new(), false, 0.0, self.rev + 1, None);
    }

    /// An `in_place` reply: the same kind of card swaps its data and keeps the search, offset and
    /// selection. True when it was taken in place, false when the reply is a normal new turn.
    pub fn in_place(&mut self, event: &Value) -> bool {
        if event.get("in_place").and_then(Value::as_bool) != Some(true) { return false; }
        let shown = self.names().cloned();
        match (&mut self.view, read(event)) {
            (View::Viewer(old), View::Viewer(fresh)) => old.update(fresh),
            (View::Edit(old), View::Edit(fresh)) => old.update(fresh),
            (View::Usage(old), View::Usage(fresh)) => *old = fresh,
            _ => return false,
        }
        // An open list of names closes when it is no longer the same names.
        if self.names() != shown.as_ref() { self.names_escape(); }
        if let Some(s) = crate::native::thread::settle_bubble::read(event) { self.settle = Some(s); }
        self.rev += 1;
        true
    }

    /// The card closed.
    pub fn clear(&mut self) {
        if self.view != View::None { self.rev += 1; }
        (self.view, self.query, self.searching, self.list_offset, self.names_open) = (View::None, String::new(), false, 0.0, None);
        (self.settle, self.outcome) = (None, None);
    }

    pub fn is_empty(&self) -> bool { self.view == View::None }

    pub fn is_picker(&self) -> bool { matches!(self.view, View::Picker(_)) }

    /// Tells the footer which bottom buttons the open card already has: a picker, edit, delete
    /// or usage card has them all; the ready-to-save card has its own Cancel and Save Rule.
    pub fn trim_footer(&self, f: &mut crate::native::footer::mode::FooterState) {
        f.flat = matches!(self.view, View::Picker(_) | View::Edit(_) | View::Delete(_) | View::Usage(_));
        f.hide = match &self.view {
            View::Setup(s) if s.review => &["cancel_rule", "save_rule"],
            _ => &[],
        };
    }

    /// True for the cards with an inline search box.
    pub fn is_searchable(&self) -> bool { matches!(self.view, View::Viewer(_) | View::Picker(_)) }

    /// The whole card for a `prompt_h` tall prompt; None when there is no card.
    pub fn scene(&self, m: Measure, prompt_h: f64) -> Option<Scene> {
        let body = match &self.view {
            View::None => return None,
            View::Setup(s) => rule_setup::setup_layout::body(m, s),
            // A rule's page takes the whole card, so the viewer builds its card itself.
            View::Viewer(v) => return Some(rules_viewer::viewer_layout::card(m, v, (&self.query, self.searching), prompt_h, self.names().filter(|_| self.names_open.is_some()))),
            View::Edit(e) => edit_cards::edit_layout::body(m, e),
            View::Delete(d) => edit_cards::delete_card::body(m, d),
            View::Picker(p) => rule_targets::picker_layout::body(m, p, &self.query, self.searching),
            View::Usage(u) => usage_card::usage_layout::body(m, u),
        };
        Some(compose(prompt_h, self.names_or(m, body)))
    }

    /// The prompt text: a usage card shows the sentence of what is on screen, so a pick that
    /// brings no new speech still changes it; every other card keeps the reply's text.
    pub fn prompt_text<'a>(&'a self, reply: &'a str) -> &'a str {
        match &self.view { View::Usage(u) => u.takeaway(), _ => reply }
    }

    /// A usage card's sentence as its lead, its time (drawn bold) and its tail; None for every
    /// other card and for usage that could not be read.
    pub fn prompt_parts(&self) -> Option<&[String; 3]> {
        match &self.view { View::Usage(u) => u.parts(), _ => None }
    }

    /// The text the search box shows when empty.
    pub fn placeholder(&self) -> String {
        match &self.view {
            View::Picker(p) => p.placeholder(),
            View::Viewer(_) => rules_viewer::viewer_layout::SEARCH_WORDS.to_string(),
            _ => String::new(),
        }
    }

    /// A click on `hit`. Search starts the search, Leave ends it, and the rest follow the card.
    pub fn click(&mut self, hit: Hit) -> Act {
        if let Some(act) = self.names_click(hit) { return act; }
        if hit == Hit::Custom { return if self.submit_search() { Act::Redraw } else { Act::None }; }
        let act = match &mut self.view {
            View::None => Act::None,
            View::Setup(s) => s.click(hit),
            View::Viewer(v) => v.click(hit),
            View::Edit(e) => e.click(hit),
            View::Delete(d) => d.click(hit),
            View::Picker(p) => p.click(hit),
            View::Usage(u) => u.click(hit),
        };
        match act {
            Act::Search => self.searching = true,
            Act::ClearSearch => (self.query, self.list_offset) = (String::new(), 0.0),
            // Out of a search the list starts at its top; with no search it keeps its place.
            Act::Leave => (self.list_offset, self.query, self.searching) = (if self.query.is_empty() { self.list_offset } else { 0.0 }, String::new(), false),
            _ => {}
        }
        // A pick on the edit card closes its row at once.
        if matches!(act, Act::Search | Act::ClearSearch | Act::Leave | Act::Redraw) || matches!((&act, &self.view), (Act::Send(_), View::Edit(_))) { self.rev += 1; }
        act
    }

    /// Leaves search mode with an empty filter.
    pub fn end_search(&mut self) {
        if self.searching || !self.query.is_empty() || self.names_open.is_some() { self.rev += 1; }
        (self.query, self.searching, self.list_offset, self.names_open) = (String::new(), false, 0.0, None);
    }

    /// The typed filter text changed: the filtered rules show, never an open list of names.
    pub fn set_query(&mut self, query: &str) {
        if self.query != query { (self.query, self.list_offset, self.rev, self.names_open) = (query.to_string(), 0.0, self.rev + 1, None); }
    }

    /// Return in the picker's search (or a click on the typed-site row): a typed site domain
    /// becomes a checked target, a typed app name only when nothing matches it. True when the
    /// query was added.
    pub fn submit_search(&mut self) -> bool {
        let View::Picker(p) = &mut self.view else { return false };
        if !p.add_custom(&self.query) { return false; }
        (self.query, self.list_offset, self.rev) = (String::new(), 0.0, self.rev + 1);
        true
    }

    /// The view's facts for a probe report.
    pub fn report(&self) -> Value {
        let kind = match &self.view { View::None => "none", View::Setup(_) => "setup", View::Viewer(_) => "viewer", View::Edit(_) => "edit", View::Delete(_) => "delete", View::Picker(_) => "picker", View::Usage(_) => "usage" };
        json!({ "kind": kind, "query": self.query, "searching": self.searching, "offset": self.list_offset })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn table(on: bool) -> Value {
        json!({ "rules_table": { "rows": [{ "id": "rule-001", "name": "News", "enabled": on }, { "id": "rule-002", "name": "Video" }] } })
    }

    #[test]
    fn an_in_place_reply_keeps_the_search_and_a_new_turn_resets_it() {
        let mut v = RuleViews::default();
        v.from_reply(&table(true));
        assert!(v.is_searchable());
        assert_eq!(v.click(Hit::Search), Act::Search);
        v.set_query("vid");
        let mut event = table(false);
        assert!(!v.in_place(&event), "no in_place flag means a new turn");
        event["in_place"] = json!(true);
        assert!(v.in_place(&event));
        assert_eq!((v.query.as_str(), v.searching), ("vid", true));
        v.from_reply(&table(true));
        assert_eq!((v.query.as_str(), v.searching), ("", false));
        assert!(!v.in_place(&json!({ "in_place": true, "text": "hi" })));
        v.from_reply(&json!({ "text": "hi" }));
        assert!(v.is_empty() && v.scene(&card_shell::shell_layout::fake, 14.0).is_none());
    }

    #[test]
    fn clicking_the_typed_site_row_checks_it_and_the_bar_sends_it() {
        let mut v = RuleViews::default();
        v.from_reply(&json!({ "target_picker": { "kind": "sites", "items": [{ "id": "open.spotify.com", "name": "open.spotify.com" }], "chosen": [] } }));
        v.set_query("spotify.com");
        assert_eq!(v.click(Hit::Custom), Act::Redraw);
        assert!(v.query.is_empty());
        assert_eq!(v.click(Hit::Bar(0)), Act::Send(r#"{"action":"footer_targets","ids":["spotify.com"],"node":"pick_site"}"#.into()));
    }

    #[test]
    fn return_in_the_picker_adds_a_custom_target_only_without_a_match() {
        let mut v = RuleViews::default();
        v.from_reply(&json!({ "target_picker": { "kind": "sites", "items": [{ "id": "x.com", "name": "x.com" }], "chosen": [] } }));
        assert!(v.is_picker());
        v.set_query("x");
        assert!(!v.submit_search());
        v.set_query("reddit.com");
        assert!(v.submit_search() && v.query.is_empty());
        assert_eq!(v.click(Hit::Bar(0)), Act::Send(r#"{"action":"footer_targets","ids":["reddit.com"],"node":"pick_site"}"#.into()));
    }
}
