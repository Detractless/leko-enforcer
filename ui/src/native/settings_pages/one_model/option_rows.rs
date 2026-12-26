//! What one model's page does: opening it for a model of the Models page by its id (or for one
//! found in Browse), following that model through every read of the settings, the dimmed "Remove"
//! of the last ready model, stepping back and the Left and Right arrow keys. Plain state with no drawing.

use super::{Candidate, OneModel};
use crate::native::controller::Controller;
use crate::native::model_strip::model_states::Entry;
use crate::native::model_strip::strip_lists::{Icon, Open, Page, StripLists};
use crate::corner_column::page_width::WIDE_W;
use crate::native::model_strip::strip_sizes::{ICON_GAP, ICON_W, ROWS_X};
use crate::native::settings_pages::model_rows::{fit_name, icon_of};
use crate::native::settings_pages::page_rows::Action;
use crate::native::settings_pages::page_sizes::{title_x, BACK_PAD};
use crate::native::thread::corner_menu::Hot;

const KEY_LEFT: u16 = 123;
const KEY_RIGHT: u16 = 124;
/// A click this soon (ms) after "Remove" is ignored: it is a double click that would land on the Models list.
const QUIET_MS: f64 = 400.0;

impl StripLists {
    /// The model whose page is open, as the settings now say; none when it is gone or the file cannot be read.
    pub fn one_entry(&self) -> Option<Entry> {
        if let Some(c) = &self.one.cand { return Some(c.entry.clone()); }
        let id = self.one.id.as_ref().filter(|_| !self.config.unreadable)?;
        let mut entry = self.config.entries().into_iter().find(|e| e.id == *id)?;
        // A model added before its facts were kept shows what the app learned in this run (never saved).
        let a = &mut entry.about;
        if entry.device && !a.repo.is_empty() && a.maker.is_empty() && a.since.is_empty() && a.description.is_empty() {
            if let Some(l) = crate::native::settings_pages::browse_models::browse_send::learned(&a.repo) {
                (a.maker, a.author, a.since, a.license, a.description, a.tested) = (l.maker, l.author, l.since, l.license, l.description, l.tested);
            }
        }
        Some(entry)
    }

    /// The bold title now shown: the model's name (cut with dots to fit the top row) on its own page.
    pub fn title(&self) -> String {
        if self.page != Page::One { return self.page_title().to_string(); }
        self.one_entry().map_or_else(String::new, |e| fit_name(&e.name, WIDE_W - ROWS_X - title_x() - self.title_icon_w() - BACK_PAD))
    }

    /// The icon in front of the name on a model's own page; none on every other page.
    pub fn title_icon(&self) -> Option<Icon> {
        if self.page != Page::One { return None; }
        self.one_entry().as_ref().and_then(icon_of)
    }

    /// The room the title's icon takes with its gap; nothing when no icon is drawn.
    pub fn title_icon_w(&self) -> f64 { if self.title_icon().is_some() { ICON_W + ICON_GAP } else { 0.0 } }

    /// A right-click on row `i` of the bar's own list opens that model's page in the list's place
    /// (by its id); Back then leads to the Models page. False when the list is not the one open.
    pub fn open_listed(&mut self, i: usize) -> bool {
        if self.open != Open::Models || self.config.unreadable { return false; }
        let Some(row) = self.model_rows().into_iter().nth(i + self.list_offset()) else { return false };
        let Some(id) = row.model.map(|m| m.id()).or_else(|| row.word.strip_prefix("model_").map(str::to_string)) else { return false };
        if !self.config.entries().iter().any(|e| e.id == id) { return false; }
        self.one = OneModel { id: Some(id), ..Default::default() };
        (self.open, self.page, self.scroll) = (Open::Menu, Page::One, 0.0);
        true
    }

    /// A right-click or the Right arrow on tappable row `i` of the Models page opens that model's
    /// page (by its id, from the first row). False when the row is no model or the page is not shown.
    pub fn open_one(&mut self, i: usize) -> bool {
        if self.open != Open::Menu || self.page != Page::Models || self.config.unreadable { return false; }
        let Some(Action::Entry(n)) = self.page_action(i) else { return false };
        let Some(entry) = self.config.entries().into_iter().nth(n) else { return false };
        self.one = OneModel { id: Some(entry.id), back_scroll: self.scroll, ..Default::default() };
        (self.page, self.scroll) = (Page::One, 0.0);
        true
    }

    /// A tap on a model found in Browse opens its page, with an Add button; Back returns to Browse.
    pub fn open_candidate(&mut self, cand: Candidate) {
        self.one = OneModel { id: None, back_scroll: self.scroll, cand: Some(cand), from_browse: true, ..Default::default() };
        (self.page, self.scroll) = (Page::One, 0.0);
    }

    /// A found model that is already in the list opens that model's page (with Remove); Back
    /// returns to Browse. False when no added model has this repo.
    pub fn open_added(&mut self, repo: &str) -> bool {
        let Some(entry) = self.config.entries().into_iter().find(|e| e.device && e.about.repo == repo) else { return false };
        self.one = OneModel { id: Some(entry.id), back_scroll: self.scroll, from_browse: true, ..Default::default() };
        (self.page, self.scroll) = (Page::One, 0.0);
        true
    }

    /// Back from a model's page: to Browse (at its old place) for a found model, else to the Models page.
    pub(crate) fn one_back(&mut self) -> (Page, f64) {
        let to = if self.one.from_browse { (Page::Browse, self.one.back_scroll) } else { (Page::Models, self.one.back_scroll) };
        if self.one.from_browse { self.one = OneModel::default(); }
        to
    }

    /// The settings were read: the page stays on its model, and steps back to the Models page when
    /// that model is gone or the file cannot be read.
    pub(crate) fn one_follow(&mut self) {
        if self.page != Page::One || self.one_entry().is_some() { return; }
        self.page = Page::Models;
        self.scroll = self.one.back_scroll.min(self.max_scroll());
        self.one = OneModel::default();
    }

    /// True for the last model that is both ready and shown: it cannot be removed.
    pub fn remove_dimmed(&self) -> bool {
        let Some(e) = self.one_entry() else { return false };
        let offered = self.config.entries().iter().filter(|x| self.config.is_id_offered(&x.id)).count();
        self.config.is_id_offered(&e.id) && offered <= 1
    }

    /// Leaves the model's page for the Models page at its old scroll place and returns the model's id.
    /// Clicks are ignored for a moment after `now`.
    pub fn leave_one(&mut self, now: f64) -> Option<String> {
        let id = self.one_entry()?.id;
        let back = self.one.back_scroll;
        self.page = Page::Models;
        self.scroll = back.min(self.max_scroll());
        self.one = OneModel { quiet_until: now + QUIET_MS, ..Default::default() };
        Some(id)
    }
}

impl Controller {
    /// Left steps back one page from a model's page; Right on the lit row of the
    /// Models page opens that model's page. Every other page leaves both keys as they were.
    pub(crate) fn side_key(&mut self, code: u16, lit: Option<usize>) {
        let lists = &mut self.thread.menu.lists;
        if code == KEY_RIGHT {
            if lit.is_some_and(|i| lists.open_one(i)) { self.thread.menu.hot = Hot::None; }
        } else if code == KEY_LEFT && lists.page == Page::One {
            self.escape_step();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::fixtures::{entry, mixed, models_page};
    use super::*;
    use crate::native::model_strip::model_states::ModelChoice;
    use crate::native::model_strip::strip_sizes::{StripHit, CLOSED_H, STRIP_H};
    use crate::native::settings_pages::page_rows::PageRow::{self, Button};
    use crate::native::settings_pages::page_sizes::{page_h_of, row_rect_of};
    use serde_json::json;

    fn choice(entries: &[(&str, &str, &str)], hidden: &[&str]) -> ModelChoice {
        let list: Vec<_> = entries.iter().map(|(id, group, st)| entry(id, id, group, st)).collect();
        ModelChoice::from_value(&json!({ "modelList": list, "hiddenModels": hidden }))
    }

    #[test]
    fn a_right_click_on_a_model_opens_its_own_page_with_its_facts_and_remove_and_sends_nothing() {
        let mut c = models_page(mixed());
        c.thread.menu.hot = Hot::Row(0);
        c.right_click(Some(3));
        let lists = &c.thread.menu.lists;
        assert_eq!((lists.open, lists.page), (Open::Menu, Page::One));
        assert_eq!(lists.one.id.as_deref(), Some("codex"), "the row that was clicked, not the lit one");
        assert_eq!(lists.title(), "Codex", "the model's name is the bold title");
        let facts = vec![PageRow::Quiet(0), PageRow::Facts(1)];
        assert_eq!(lists.page_rows(), [vec![PageRow::Fit(240)], facts, vec![PageRow::Foot, Button(Action::Remove)]].concat(), "the grey line, State and Messages go to side by side in a room of their own, then the bar with Remove");
        assert_eq!(Action::Remove.label(), "Remove");
        assert_eq!(lists.choice().entries().len(), 4, "nothing is removed");
        // The page's own back area is the arrow and the name.
        let b = lists.back_area();
        assert_eq!(lists.page_hit(b.0 + 2.0, 10.0), Some(StripHit::Row(usize::MAX)));
        assert!(c.take_posts().is_empty(), "no word is sent");
        // A right-click on a row that is no model, or on the page itself, opens nothing.
        let mut c = models_page(mixed());
        c.right_click(Some(4));
        assert_eq!(c.thread.menu.lists.page, Page::Models, "Add model is no model");
        c.right_click(None);
        assert_eq!(c.thread.menu.lists.page, Page::Models);
        assert!(c.take_posts().is_empty());
    }

    #[test]
    fn a_right_click_on_the_bar_opens_nothing_and_on_a_row_of_the_bars_list_opens_that_models_page() {
        // The bar with every list shut: nothing opens, on a row number or off it.
        let mut c = models_page(mixed());
        c.thread.menu.close();
        (c.right_click(None), c.right_click(Some(0)));
        assert_eq!(c.thread.menu.lists.open, Open::Folded, "only the hold opens Settings");
        // The Settings page: a right-click on its rows or beside them changes nothing.
        c.menu_toggle();
        (c.right_click(Some(1)), c.right_click(None));
        assert_eq!((c.thread.menu.lists.open, c.thread.menu.lists.page), (Open::Menu, Page::Settings));
        c.thread.menu.close();
        // The bar's own list (Instant is in use, so it holds Claude and Codex): the row's model opens.
        c.model_toggle();
        assert_eq!(c.thread.menu.lists.open, Open::Models);
        c.thread.menu.hot = Hot::Row(0);
        c.right_click(None);
        assert_eq!(c.thread.menu.lists.open, Open::Models, "beside the rows the list stays as it is");
        c.right_click(Some(1));
        let lists = &c.thread.menu.lists;
        assert_eq!((lists.open, lists.page, lists.one.id.as_deref()), (Open::Menu, Page::One, Some("codex")));
        assert_eq!((lists.title(), lists.title_icon(), c.thread.menu.hot), ("Codex".to_string(), Some(Icon::Codex), Hot::None));
        assert_eq!(lists.shown().name(), "Instant", "the model in use is not changed");
        // Back leads to the Models page, then to Settings.
        assert!(c.thread.menu.lists.back());
        assert_eq!(c.thread.menu.lists.page, Page::Models);
        assert!(c.take_posts().iter().all(|w| w == "check_models"), "no model word is sent");
    }

    #[test]
    fn the_models_icon_stands_in_front_of_its_name_only_on_its_own_page() {
        let mut c = models_page(mixed());
        assert_eq!((c.thread.menu.lists.title_icon(), c.thread.menu.lists.title_icon_w()), (None, 0.0), "the Models page has none");
        c.right_click(Some(0));
        let lists = &c.thread.menu.lists;
        assert_eq!((lists.title_icon(), lists.title_icon_w()), (Some(Icon::Bolt), ICON_W + ICON_GAP), "Instant's own icon");
        // The back area reaches past the arrow, the icon and the name.
        let name_w = crate::native::model_strip::strip_sizes::name_width("Instant");
        assert_eq!(lists.back_area().2, title_x() + ICON_W + ICON_GAP + name_w + BACK_PAD - ROWS_X);
        for (row, icon) in [(1, Icon::Claude), (2, Icon::Gemini), (3, Icon::Codex)] {
            let mut c = models_page(mixed());
            c.right_click(Some(row));
            assert_eq!(c.thread.menu.lists.title_icon(), Some(icon));
        }
    }

    #[test]
    fn the_page_of_one_model_grows_with_its_facts_and_its_button_takes_its_own_clicks() {
        let mut c = models_page(mixed());
        c.right_click(Some(1));
        let lists = &c.thread.menu.lists;
        let rows = lists.page_rows();
        let remove = row_rect_of(&rows, 0).unwrap();
        assert_eq!(remove.3, 25.0, "one 25 pt pill in the bottom bar");
        assert_eq!(page_h_of(&rows), remove.1 + remove.3 + 10.0, "the foot is below the pill");
        assert_eq!(remove.0 + remove.2, WIDE_W - 12.0, "the last pill is at the right side of the wide page");
        let mid = remove.0 + remove.2 / 2.0;
        assert_eq!(lists.page_hit(mid, remove.1 + 1.0), Some(StripHit::Row(0)));
        assert_eq!(lists.page_hit(mid, remove.1 + remove.3 - 0.1), Some(StripHit::Row(0)));
        assert_eq!(lists.page_hit(remove.0 - 2.0, remove.1 + 1.0), Some(StripHit::Empty), "beside the pill takes no click");
        assert_eq!(lists.page_hit(mid, remove.1 + remove.3 + 1.0), Some(StripHit::Empty), "the foot");
        // The bar moves to this height in the 200 ms it already uses, and not to the Models list's.
        let h = page_h_of(&rows);
        let menu = &mut c.thread.menu;
        assert_eq!(menu.lists.page_extra() + CLOSED_H, h);
        menu.step(5000.0);
        menu.step(5200.0);
        assert_eq!((menu.top_h(), menu.moving()), (STRIP_H + h - CLOSED_H, false));
    }

    #[test]
    fn the_page_follows_its_model_by_id_and_steps_back_when_the_model_is_gone() {
        let mut c = models_page(mixed());
        c.right_click(Some(1));
        // The list is written again with Claude first and not ready: the page stays on Claude.
        c.thread.menu.lists.follow(choice(&[("claude", "tool", "connect"), ("instant", "device", "ready"), ("codex", "tool", "ready")], &[]));
        let lists = &c.thread.menu.lists;
        assert_eq!((lists.page, lists.title()), (Page::One, "claude".to_string()));
        assert_eq!(lists.one_entry().map(|e| e.state), Some(crate::native::model_strip::model_states::State::Connect), "with its new state");
        c.menu_row(0, 100.0);
        assert_eq!(c.take_posts(), ["remove_model_claude"], "Remove still belongs to Claude after the rows were renumbered");
        // The page steps back to Models when its model leaves the list.
        let mut c = models_page(mixed());
        c.right_click(Some(1));
        c.thread.menu.lists.follow(choice(&[("instant", "device", "ready"), ("codex", "tool", "ready")], &[]));
        assert_eq!(c.thread.menu.lists.page, Page::Models);
        assert_eq!(c.thread.menu.lists.one, OneModel::default());
        // An unreadable file does the same, from the model's page, and the Models page shows what it shows today.
        let mut c = models_page(mixed());
        c.right_click(Some(2));
        let mut bad = mixed();
        bad.unreadable = true;
        c.thread.menu.lists.follow(bad);
        assert_eq!(c.thread.menu.lists.page, Page::Models);
        assert_eq!(c.thread.menu.lists.page_items(), 1, "one note row: the file cannot be read");
        // The Models list is where it was left: a scrolled list steps back to the same place.
        let nine: Vec<(String, &str, &str)> = (0..10).map(|i| (format!("tool-{i}"), "tool", "ready")).collect();
        let refs: Vec<(&str, &str, &str)> = nine.iter().map(|(a, b, d)| (a.as_str(), *b, *d)).collect();
        let mut c = models_page(choice(&refs, &[]));
        assert!(c.thread.menu.lists.scroll_by(32.0));
        c.right_click(Some(8));
        assert_eq!(c.thread.menu.lists.one.id.as_deref(), Some("tool-8"));
        c.thread.menu.lists.follow(choice(&refs[..5], &[]));
        assert_eq!((c.thread.menu.lists.page, c.thread.menu.lists.scroll), (Page::Models, 0.0), "the scroll place is held to what the shorter list allows");
    }

    #[test]
    fn remove_sends_one_word_for_the_pages_model_and_steps_back_to_models() {
        let mut c = models_page(mixed());
        c.thread.menu.hot = Hot::Row(0);
        c.right_click(Some(3));
        c.menu_row(0, 1000.0);
        assert_eq!(c.take_posts(), ["remove_model_codex"], "the word carries the page's model, not the lit row's");
        let lists = &c.thread.menu.lists;
        assert_eq!((lists.open, lists.page), (Open::Menu, Page::Models));
        // A second click, as a double click would, lands on the Models list and sends nothing.
        c.menu_row(1, 1100.0);
        assert!(c.take_posts().is_empty(), "a second click sends nothing");
        assert_eq!(c.thread.menu.lists.page, Page::Models);
        // Later the Models list takes clicks again.
        c.menu_row(1, 1500.0);
        assert_eq!(c.take_posts(), ["hide_model_claude"]);
        // Return on the lit row does the same, once.
        let mut c = models_page(mixed());
        c.right_click(Some(2));
        c.page_key(125, 10.0);
        assert_eq!(c.thread.menu.hot, Hot::Row(0));
        c.page_key(36, 12.0);
        c.page_key(36, 13.0);
        assert_eq!(c.take_posts(), ["remove_model_gemini"]);
    }

    #[test]
    fn the_last_ready_model_shows_remove_dimmed_and_a_click_sends_nothing() {
        let only = || choice(&[("instant", "device", "ready"), ("claude", "tool", "ready"), ("gemini", "tool", "connect")], &["instant"]);
        let mut c = models_page(only());
        c.right_click(Some(1));
        assert!(c.thread.menu.lists.remove_dimmed(), "Claude is the last model that is ready and shown");
        c.menu_row(0, 100.0);
        assert!(c.take_posts().is_empty(), "a click sends nothing");
        assert_eq!((c.thread.menu.lists.page, c.thread.menu.lists.one.id.as_deref()), (Page::One, Some("claude")), "the page stays open");
        c.thread.menu.hot = Hot::Row(0);
        c.page_key(36, 101.0);
        assert!(c.take_posts().is_empty(), "Return sends nothing either");
        // A model that is not ready can always be removed.
        let mut c = models_page(only());
        c.right_click(Some(2));
        assert!(!c.thread.menu.lists.remove_dimmed());
        c.menu_row(0, 100.0);
        assert_eq!(c.take_posts(), ["remove_model_gemini"]);
        // Instant has no Remove on its page at all.
        let mut c = models_page(only());
        c.right_click(Some(0));
        assert!(c.thread.menu.lists.page_rows().iter().all(|r| !matches!(r, PageRow::Button(_))));
        // With two ready and shown models neither is the last.
        let mut c = models_page(choice(&[("instant", "device", "ready"), ("claude", "tool", "ready")], &[]));
        c.right_click(Some(1));
        assert!(!c.thread.menu.lists.remove_dimmed());
        // The settings change while the page is open: Instant is hidden and Claude becomes the last.
        c.thread.menu.lists.follow(choice(&[("instant", "device", "ready"), ("claude", "tool", "ready")], &["instant"]));
        assert!(c.thread.menu.lists.remove_dimmed());
    }
}
