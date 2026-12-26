//! What one model's page does: opening it for a model of the Models page by its id (or for one
//! found in Browse), following that model through every read of the settings, the dimmed "Remove"
//! of the last ready model, stepping back and the Left and Right arrow keys. Plain state with no drawing.

use super::info_lines::{kind_of, kind_width};
use super::{link_open, Candidate, OneModel};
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
/// The room kept between the end of the title and the kind in the corner, besides the title's own side room.
pub const KIND_GAP: f64 = 12.0;
/// How long (ms) the file button says "Link copied" after a tap that copied the link.
pub const COPIED_MS: f64 = 1500.0;
/// "Sure?" takes no click for this long (ms) after it shows, and turns back after `SURE_LIFE_MS`.
pub const SURE_WAIT_MS: f64 = 400.0;
pub const SURE_LIFE_MS: f64 = 4000.0;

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
        let room = |e: &Entry| super::info_lines::kind_end() - title_x()- self.title_icon_w() - BACK_PAD - kind_width(kind_of(e)) - KIND_GAP;
        self.one_entry().map_or_else(String::new, |e| fit_name(&e.name, room(&e)))
    }

    /// True while the file button says "Link copied" (until `OneModel::copied_until`).
    pub fn link_copied(&self) -> bool { self.one.copied_until > 0.0 }

    /// The clock reached `now`: the "Link copied" sign and "Sure?" end at their times.
    pub fn one_tick(&mut self, now: f64) {
        if self.link_copied() && now >= self.one.copied_until { self.one.copied_until = 0.0; }
        if self.one.armed.is_some_and(|at| now >= at + SURE_LIFE_MS) { self.one.armed = None; }
    }

    /// True while "Remove" shows as "Sure?".
    pub fn is_sure(&self) -> bool { self.one.armed.is_some() }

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
        self.one.armed = None;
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
    /// The one button of an added model: `Reveal` shows the file in Finder, and either button copies
    /// the Hugging Face link when the model has one (a file on this Mac has none). A copy shows
    /// "Link copied" for `COPIED_MS`.
    pub(crate) fn file_tap(&mut self, action: Action, now: f64) {
        let Some(e) = self.thread.menu.lists.one_entry() else { return };
        if action == Action::Reveal { link_open::reveal(&e.about.path); }
        if e.device && link_open::copy_link(&e.about.repo) { self.thread.menu.lists.one.copied_until = now + COPIED_MS; }
    }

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
    use super::super::fixtures::{buttons, file_row, hub_row, mixed, models_page, one_page};
    use super::super::link_open::{one_tap_at_a_time, take_copied, take_opened};
    use super::*;
    use crate::native::model_strip::strip_sizes::{StripHit, CLOSED_H, STRIP_H};
    use crate::native::settings_pages::page_rows::PageRow::{self, Button};
    use crate::native::settings_pages::page_sizes::{page_h_of, row_rect_of};

    #[test]
    fn a_right_click_on_a_model_opens_its_own_page_with_its_facts_and_remove_and_sends_nothing() {
        let mut c = models_page(mixed());
        c.thread.menu.hot = Hot::Row(0);
        c.right_click(Some(3));
        let lists = &c.thread.menu.lists;
        assert_eq!((lists.open, lists.page), (Open::Menu, Page::One));
        assert_eq!(lists.one.id.as_deref(), Some("codex"), "the row that was clicked, not the lit one");
        assert_eq!(lists.title(), "Codex", "the model's name is the bold title");
        let facts = vec![PageRow::Facts(0)];
        assert_eq!(lists.page_rows(), [vec![PageRow::Fit(240)], facts, vec![PageRow::Foot, Button(Action::Remove)]].concat(), "State and Messages go to side by side in a room of their own, then the bar with Remove");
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

    const REPO: &str = "Qwen/Qwen3-4B-GGUF";
    const GONE: &str = "/no/such/place.gguf";

    fn temp_file(name: &str) -> (std::path::PathBuf, String) {
        let file = std::env::temp_dir().join(format!("leko-{name}-{}.gguf", std::process::id()));
        std::fs::write(&file, b"x").unwrap();
        let path = file.to_string_lossy().to_string();
        (file, path)
    }

    #[test]
    fn a_long_name_is_cut_before_it_reaches_the_kind() {
        use crate::native::model_strip::strip_sizes::name_width;
        let long = "A very long model name that goes on and on and on past any room the page could have for it";
        let named = |mut row: serde_json::Value| { row["name"] = serde_json::json!(long); row };
        let key = serde_json::json!({ "id": "own-gpt", "name": "x", "group": "tool", "kind": "key", "state": "ready", "service": "openai" });
        let cli = serde_json::json!({ "id": "claude", "name": "x", "group": "tool", "state": "ready" });
        for (row, kind) in [(key, "Cloud via API"), (hub_row(REPO, GONE), "Local on disk"), (cli, "Cloud via CLI")] {
            let c = one_page(named(row));
            let lists = &c.thread.menu.lists;
            let title = lists.title();
            let end = title_x() + lists.title_icon_w() + name_width(&title);
            let kind_start = super::super::info_lines::kind_end() - kind_width(kind);
            assert_eq!(lists.one_entry().map(|e| kind_of(&e)), Some(kind));
            assert!(title.ends_with("..."), "{kind}: the long name is cut with dots: {title}");
            assert!(end + 8.0 <= kind_start, "{kind}: the name ends at {end}, the kind starts at {kind_start}");
        }
        let c = one_page(hub_row(REPO, GONE));
        assert!(!c.thread.menu.lists.title().ends_with("..."), "a short name is not cut");
    }

    #[test]
    fn the_one_button_fits_what_the_model_has() {
        let _one = one_tap_at_a_time();
        let (file, here) = temp_file("one-button");
        let link = format!("https://huggingface.co/{REPO}");
        let shown = |p: &str| vec![vec!["-R".to_string(), p.to_string()]];
        // A Hugging Face model whose file is there: Show in Finder, which also copies the link.
        let mut c = one_page(hub_row(REPO, &here));
        assert_eq!(buttons(&c), [Action::Reveal, Action::Remove]);
        assert_eq!(Action::Reveal.label(), "Show in Finder");
        let _ = (take_opened(), take_copied());
        c.menu_row(0, 10.0);
        assert_eq!((take_opened(), take_copied()), (shown(&here), vec![link.clone()]));
        // Its file is not there: Copy link, and a tap only copies.
        let mut c = one_page(hub_row(REPO, GONE));
        assert_eq!(buttons(&c), [Action::CopyLink, Action::Remove]);
        assert_eq!(Action::CopyLink.label(), "Copy link");
        c.menu_row(0, 10.0);
        assert_eq!((take_opened(), take_copied()), (Vec::<Vec<String>>::new(), vec![link.clone()]), "nothing is shown, the link is copied");
        // A file on this Mac: show it and copy nothing, and no sign.
        let mut c = one_page(file_row(&here));
        assert_eq!(buttons(&c), [Action::Reveal, Action::Remove]);
        c.menu_row(0, 10.0);
        assert_eq!((take_opened(), take_copied(), c.thread.menu.lists.link_copied()), (shown(&here), Vec::<String>::new(), false));
        // A file that was deleted while the page is open: nothing to show.
        assert_eq!(buttons(&one_page(file_row(GONE))), [Action::Remove]);
        // A name that is not a plain owner/name has no link: its file is shown and nothing is copied.
        let mut c = one_page(hub_row("a/b/c", &here));
        assert_eq!(buttons(&c), [Action::Reveal, Action::Remove]);
        c.menu_row(0, 10.0);
        assert_eq!(take_copied(), Vec::<String>::new());
        assert_eq!(buttons(&one_page(hub_row("a/b/c", GONE))), [Action::Remove]);
        // A cloud model has only Remove; Instant has no button at all.
        let mut c = models_page(mixed());
        assert!(c.thread.menu.lists.open_one(1));
        assert_eq!(buttons(&c), [Action::Remove]);
        let mut c = models_page(mixed());
        assert!(c.thread.menu.lists.open_one(0));
        assert!(buttons(&c).is_empty());
        let _ = (take_opened(), std::fs::remove_file(&file));
    }

    #[test]
    fn return_on_the_lit_button_does_what_a_tap_does() {
        let _one = one_tap_at_a_time();
        let (file, here) = temp_file("lit-button");
        let mut c = one_page(hub_row(REPO, &here));
        assert_eq!(c.thread.menu.hot, Hot::None);
        let _ = (take_opened(), take_copied());
        c.page_key(36, 5.0);
        assert_eq!((take_opened(), take_copied()), (Vec::<Vec<String>>::new(), Vec::<String>::new()), "Return with nothing lit does nothing");
        // The arrow keys light the button, then Remove, and back.
        c.page_key(125, 6.0);
        assert_eq!(c.thread.menu.hot, Hot::Row(0), "Down lights the one button");
        c.page_key(125, 7.0);
        assert_eq!(c.thread.menu.hot, Hot::Row(1), "Down again lights Remove");
        c.page_key(126, 8.0);
        assert_eq!(c.thread.menu.hot, Hot::Row(0), "Up lights the button again");
        // Return does what the tap does: shows the file, copies the link and starts the sign.
        c.page_key(36, 20.0);
        let link = "https://huggingface.co/Qwen/Qwen3-4B-GGUF".to_string();
        assert_eq!((take_opened(), take_copied(), c.thread.menu.lists.one.copied_until), (vec![vec!["-R".to_string(), here]], vec![link], 1520.0));
        assert!(c.take_posts().is_empty(), "no word is sent");
        // With no file the lit button is Copy link, and Return copies only.
        let mut c = one_page(hub_row(REPO, GONE));
        c.page_key(125, 6.0);
        c.page_key(36, 7.0);
        assert_eq!((take_opened(), take_copied().len(), c.thread.menu.lists.link_copied()), (Vec::<Vec<String>>::new(), 1, true));
        let _ = std::fs::remove_file(&file);
    }
}

#[cfg(test)]
#[path = "option_rows_tests.rs"]
mod option_rows_tests;
