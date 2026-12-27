//! Which list the bar has open (the models, the menu or none), the rows each list holds, and
//! what a tap on a row does. Plain state with no drawing, so every rule runs in a fast test.

use super::strip_sizes::{self, Rect, StripHit, CLOSED_H, ROWS_X, STRIP_H};
use crate::native::settings_pages::page_rows::{Action, PageRow, ROWS};
use crate::native::settings_pages::{add_model::{form::form_state::Form, add_rows}, browse_models::{browse_rows, search_state::Browse}, model_rows, one_model::{self, OneModel}, page_sizes};

pub use super::model_states::{Model, ModelChoice, ALL};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Open { #[default] Folded, Models, Menu }

/// Which page the open menu shows: Settings, Models on top of it, then Add model, Browse or one model's page.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Page { #[default] Settings, Models, Add, One, Browse, Form }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Icon { Bolt, Claude, Gemini, Codex, Cube }

/// One row of an open list; `word` is what a tap on it sends (`model` is none for an added model).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ListRow { pub label: &'static str, pub hint: String, pub icon: Option<Icon>, pub dim: bool, pub model: Option<Model>, pub word: &'static str }

/// The row number a press on the Models page's title answers with: the back arrow.
pub const BACK_ROW: usize = usize::MAX;

/// The model list's rows: every model but the one shown.
pub const MODEL_ROWS: usize = 3;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct StripLists {
    pub open: Open,
    /// The page the open menu shows, and how far its rows are scrolled up, in points.
    pub page: Page,
    pub scroll: f64,
    pub(crate) config: ModelChoice,
    /// A model picked in the strip, shown at once until the next read of the settings.
    pub(in crate::native::model_strip) picked: Option<Model>,
    /// The same for an added model, by its id.
    pub(in crate::native::model_strip) picked_id: Option<String>,
    /// The model whose own page is open, by id, and what it needs to step back.
    pub(crate) one: OneModel,
    /// The add form that is open (the page `Form`); it is dropped with the page.
    pub(crate) form: Option<Form>, pub(crate) browse: Browse, pub(crate) grab: Option<f64>,
}

impl StripLists {
    pub fn choice(&self) -> &ModelChoice { &self.config }

    /// The model in use: the pick just made, else what the settings say; the first one offered if it is gone.
    pub fn shown(&self) -> Model { self.config.resolve(self.picked.unwrap_or(self.config.chosen)) }

    /// The settings were read: they win over any earlier pick.
    pub fn follow(&mut self, config: ModelChoice) {
        let fetch = std::mem::take(&mut self.config.fetch);
        (self.config, self.picked, self.picked_id, self.config.fetch) = (config, None, None, fetch);
        self.scroll = self.scroll.min(self.max_scroll());
        self.one_follow();
    }

    /// How many rows the open list has; none when folded.
    pub fn open_rows(&self) -> Option<usize> {
        match self.open { Open::Folded => None, Open::Models => Some(self.model_rows().len().min(page_sizes::MAX_ROWS)), Open::Menu => Some(self.page_items()) }
    }

    pub fn is_open(&self) -> bool { self.open != Open::Folded }

    /// True while the menu is open: the whole bar then shows a page.
    pub fn settings(&self) -> bool { self.open == Open::Menu }

    /// Opens `list`, or folds it when it is the one open. Only one list is ever open. With no model
    /// ready the model button opens the Models page instead; with one shown model it opens nothing.
    pub fn toggle(&mut self, list: Open) {
        if list == Open::Models && self.open != Open::Models {
            if self.config.none_ready() { self.open = Open::Menu; (self.page, self.scroll) = (Page::Models, 0.0); return; }
            if self.config.lone() { return; }
        }
        (self.page, self.scroll) = (Page::Settings, 0.0);
        self.open = if self.open == list { Open::Folded } else { list };
    }

    pub fn fold(&mut self) { (self.open, self.page, self.scroll) = (Open::Folded, Page::Settings, 0.0); self.config.fetch.clear_hints(); (self.one, self.form, self.browse) = (OneModel::default(), None, Browse::default()); }

    /// The rows of the page the menu shows now, top to bottom.
    pub fn page_rows(&self) -> Vec<PageRow> {
        match self.page { Page::Models => model_rows::rows(&self.config), Page::Add => add_rows::rows(&self.config), Page::Settings => ROWS.to_vec(), Page::One => one_model::rows(self), Page::Browse => browse_rows::rows(&self.browse), Page::Form => self.form_rows() }
    }

    /// How many rows of the page can be tapped.
    pub fn page_items(&self) -> usize { self.page_rows().iter().filter(|r| r.tap().is_some()).count() }

    /// What tappable row `i` of the page does.
    pub fn page_action(&self, i: usize) -> Option<Action> { self.page_rows().into_iter().filter_map(PageRow::tap).nth(i) }

    /// How far the open rows can scroll (the bar list or the page): nothing up to 8 rows.
    pub fn max_scroll(&self) -> f64 { if self.open == Open::Models { self.list_max_scroll() } else { page_sizes::max_offset(&self.page_rows()) } }

    /// The height the page adds to the closed bar.
    pub fn page_extra(&self) -> f64 { page_sizes::page_h_of(&self.page_rows()) - CLOSED_H }

    /// The bold word of a page that has a fixed one; a model's own page is titled by `title`.
    pub fn page_title(&self) -> &'static str {
        match self.page { Page::Settings => "Settings", Page::Models => "Models", Page::Add => "Add model", Page::One => "", Page::Browse => "Browse models", Page::Form => self.form.as_ref().map_or("Add model", Form::title) }
    }

    /// The back button of the page now shown: the whole top row, from the rows' left edge to
    /// `BACK_PAD` past the end of the title word, which is measured like the model name.
    pub fn back_area(&self) -> Rect {
        (ROWS_X, 0.0, page_sizes::title_x() + self.title_icon_w() + strip_sizes::name_width(&self.title()) + page_sizes::BACK_PAD - ROWS_X, STRIP_H)
    }

    /// What a bar point is over on the page now shown. The back button is `Row(BACK_ROW)`; any
    /// other empty spot, the rest of the top row included, stays `Empty`.
    pub fn page_hit(&self, x: f64, y: f64) -> Option<StripHit> {
        if self.bar_zone(x, y) { return Some(StripHit::Empty); }
        let hit = page_sizes::hit_at(&self.page_rows(), self.scroll, x, y);
        let b = self.back_area();
        if hit == Some(StripHit::Empty) && x >= b.0 && x < b.0 + b.2 && y >= b.1 && y < b.1 + b.3 { Some(StripHit::Row(BACK_ROW)) } else { hit }
    }

    /// The Models page opens on top of the open menu, from its first row.
    pub fn show_models_page(&mut self) { (self.open, self.page, self.scroll) = (Open::Menu, Page::Models, 0.0); }

    /// A tap on model row `i` of the Models page: a switch flips here at once; the word to send comes back.
    pub fn tap_entry(&mut self, i: usize) -> Option<String> { model_rows::tap(&mut self.config, i) }

    /// Moves the rows by `delta` points (the wheel) and keeps them in range; true when they moved.
    pub fn scroll_by(&mut self, delta: f64) -> bool {
        let to = (self.scroll + delta).clamp(0.0, self.max_scroll());
        std::mem::replace(&mut self.scroll, to) != to
    }

    /// Brings tappable row `i` into view (the lit row of a key press).
    pub fn reveal_row(&mut self, i: usize) { self.scroll = page_sizes::reveal(&self.page_rows(), self.scroll, i); }

    /// One page back: a model's page to Browse or Models (at its old scroll place), Browse and
    /// Form to Add, Add to Models, Models to Settings; false on the Settings page.
    pub fn back(&mut self) -> bool {
        let on = self.open == Open::Menu && self.page != Page::Settings;
        if on {
            let to = match self.page { Page::One => self.one_back(), Page::Add => (Page::Models, 0.0), Page::Form | Page::Browse => (Page::Add, 0.0), _ => (Page::Settings, 0.0) };
            if self.page == Page::Form { self.form = None; } (self.page, self.scroll) = to;
            self.scroll = self.scroll.min(self.max_scroll());
        }
        on
    }
}

/// The list a click on `hit` opens or folds: only the model button has one. The menu opens
/// from a hold on the bar, never from a right-click.
pub fn list_of(hit: StripHit) -> Option<Open> {
    match hit { StripHit::Model => Some(Open::Models), _ => None }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native::controller::Controller;
    use serde_json::json;

    fn choice(chosen: &str, tools: &[&str]) -> ModelChoice { ModelChoice::from_value(&json!({"chosenModel": chosen, "modelTools": tools})) }

    fn open_column() -> Controller {
        let mut c = Controller::new(false);
        c.click_down(0.0);
        assert!(c.card.active);
        c
    }

    #[test]
    fn the_model_list_holds_only_the_other_models_in_a_fixed_order_with_their_hints() {
        let mut lists = StripLists::default();
        lists.follow(choice("instant", &["claude", "codex"]));
        let names = |l: &StripLists| l.model_rows().iter().map(|r| r.label).collect::<Vec<_>>();
        assert_eq!(names(&lists), ["Claude", "Gemini", "Codex"], "Instant is in use and is not listed again");
        let hints: Vec<String> = lists.model_rows().into_iter().map(|r| r.hint).collect();
        assert_eq!(hints, ["Cloud via CLI", "not set up", "Cloud via CLI"]);
        lists.follow(choice("claude", &["claude"]));
        assert_eq!(lists.shown(), Model::Claude);
        assert_eq!(names(&lists), ["Instant", "Gemini", "Codex"], "the order does not change with the choice");
        let rows = lists.model_rows();
        assert_eq!((rows[0].hint.as_str(), rows[0].icon), ("Local on disk", Some(Icon::Bolt)));
        assert_eq!((rows[1].icon, rows[2].icon), (Some(Icon::Gemini), Some(Icon::Codex)));
        assert_eq!(ALL.map(Model::icon), [Icon::Bolt, Icon::Claude, Icon::Gemini, Icon::Codex], "every model has its own icon");
        for m in ALL {
            let mut l = StripLists::default();
            l.follow(choice(m.name(), &["claude", "gemini", "codex"]));
            assert_eq!(l.model_rows().len(), MODEL_ROWS, "{m:?} in use leaves exactly 3 rows");
            assert!(l.model_rows().iter().all(|r| r.label != l.shown().name()), "no name shows twice");
            assert!(l.model_rows().iter().all(|r| ["Local on disk", "Cloud via CLI"].contains(&r.hint.as_str()) && !r.hint.contains(r.label)), "{m:?}: only the new words, and no hint names its tool");
        }
    }

    #[test]
    fn a_tap_on_a_model_row_swaps_it_into_the_strip_folds_the_list_and_sends_one_word() {
        let mut c = open_column();
        c.thread.menu.lists.follow(choice("instant", &["claude", "codex"]));
        c.model_toggle();
        assert_eq!(c.thread.menu.lists.open_rows(), Some(3));
        c.menu_row(0, 10.0);
        assert_eq!(c.thread.menu.lists.shown(), Model::Claude, "the strip shows the pick at once");
        assert_eq!(c.thread.menu.lists.open_rows(), None, "the list folds, so the bar is 68 pt again");
        assert_eq!(c.take_posts(), ["model_claude"], "exactly one word");
        c.menu_row(0, 11.0);
        assert!(c.take_posts().is_empty(), "a quick second tap sends nothing more");
        // Every model has its own word, and the settings read later wins over the pick.
        assert_eq!(ALL.map(Model::word), ["model_instant", "model_claude", "model_gemini", "model_codex"]);
        c.thread.menu.lists.follow(choice("instant", &["claude"]));
        assert_eq!(c.thread.menu.lists.shown(), Model::Instant, "the strip follows the file when the voice refused");
        c.model_toggle();
        c.menu_row(2, 12.0);
        assert!(c.take_posts().is_empty(), "Codex is not set up here");
    }

    #[test]
    fn a_row_that_is_not_set_up_is_dimmed_and_a_tap_on_it_does_nothing() {
        let mut c = open_column();
        c.thread.menu.lists.follow(choice("instant", &["claude"]));
        c.model_toggle();
        let rows = c.thread.menu.lists.model_rows();
        assert_eq!(rows.iter().map(|r| (r.label, r.dim, r.hint.as_str())).collect::<Vec<_>>(),
            [("Claude", false, "Cloud via CLI"), ("Gemini", true, "not set up"), ("Codex", true, "not set up")]);
        c.menu_row(1, 10.0);
        c.menu_row(2, 11.0);
        assert!(c.take_posts().is_empty(), "no line is sent");
        assert_eq!(c.thread.menu.lists.shown(), Model::Instant, "the model in use stays");
        assert_eq!(c.thread.menu.lists.open_rows(), Some(3), "the list stays open");
        // The pointer never lights a row that cannot be picked.
        assert_eq!(StripLists::default().model_rows().iter().filter(|r| r.dim).count(), 3, "with nothing set up all 3 are dim");
    }

    #[test]
    fn a_full_hold_opens_the_menu_and_a_right_click_or_an_early_release_opens_nothing() {
        let (mut c, at) = (open_column(), (100.0, 500.0));
        c.thread.menu.hold.press(0.0, at);
        c.hold_tick(400.0, at, true);
        assert!(!c.thread.menu.is_open() && crate::native::next_wake(&c, 400.0) == Some(416.0), "part way: shut, and redrawn every 16 ms");
        c.hold_tick(450.0, at, false);
        c.hold_tick(900.0, at, true);
        assert!(!c.thread.menu.is_open(), "let go early: nothing opens");
        assert_eq!(crate::native::next_wake(&c, 900.0), None, "and nothing is left running");
        c.thread.menu.hold.press(1000.0, at);
        c.hold_tick(1799.0, at, true);
        assert!(!c.thread.menu.is_open());
        c.hold_tick(1800.0, at, true);
        assert_eq!((c.thread.menu.lists.open, c.thread.menu.lists.open_rows()), (Open::Menu, Some(4)), "0.25 s wait plus 0.55 s shade");
        c.hold_tick(1816.0, at, true);
        assert_eq!(c.thread.menu.lists.open, Open::Menu, "still holding does not fold it again");
        // The open menu is the Settings page: the whole bar shows it, and the footer drops its typing line.
        c.fit_bar();
        assert!(c.thread.menu.lists.settings() && c.footer.settings, "the bar shows the page");
        // It shuts on any press off its rows, so no second hold starts on it.
        (c.close_menu(), c.fit_bar());
        assert!(c.thread.menu.lists.open == Open::Folded && !c.footer.settings, "one press folds it at once and the typing line is back");
        c.model_toggle();
        assert!(!c.thread.menu.lists.settings(), "the model list is not the settings look");
        c.close_menu();
        c.right_click(None);
        assert_eq!(c.thread.menu.lists.open, Open::Folded, "a right-click on the bar opens nothing");
        (c.open_menu(), c.open_menu());
        for p in [Page::Models, Page::One, Page::Browse] { c.thread.menu.lists.page = p; c.right_click(None); assert_eq!(c.thread.menu.lists.page, p, "a right-click off the model rows leaves {p:?}"); }
        c.thread.menu.lists.page = Page::Settings;
        c.model_toggle();
        c.thread.menu.hold.press(3000.0, at);
        c.hold_tick(3800.0, at, true);
        assert_eq!(c.thread.menu.lists.open, Open::Menu, "a hold with the model list open swaps to the menu");
        // Exit shuts the bar to the pill: the bar goes and the one word is sent.
        c.menu_row(3, 4000.0);
        assert!(!c.card.active && c.take_posts().contains(&"thread_end".to_string()));
        c.thread.menu.hold.press(5000.0, at);
        c.hold_tick(5800.0, at, true);
        c.open_menu();
        assert!(!c.thread.menu.is_open(), "with no column there is no menu to open");
    }

    #[test]
    // Cited by the model-choice contract under this name; the menu is the Settings page now.
    fn the_three_dots_open_the_mute_row_inside_the_bar() {
        let mut c = open_column();
        c.menu_toggle();
        assert_eq!((c.thread.menu.lists.open, c.thread.menu.lists.open_rows()), (Open::Menu, Some(4)));
        assert_eq!(c.thread.menu.rows().iter().map(|r| r.0).collect::<Vec<_>>(), ["Voice", "Time style", "Models", "Exit"]);
        c.menu_row(0, 10.0);
        assert_eq!(c.take_posts(), ["mute_on"]);
        assert!(c.thread.menu.muted, "the Voice row shows its state");
        assert_eq!(c.thread.menu.lists.open, Open::Menu, "a tap on the row leaves the menu open");
        c.menu_row(0, 11.0);
        assert_eq!(c.take_posts(), ["mute_off"]);
        assert_eq!(c.thread.menu.lists.open, Open::Menu);
    }

    #[test]
    fn only_one_list_is_open_at_a_time_and_esc_or_an_outside_tap_folds_it() {
        let mut c = open_column();
        c.model_toggle();
        c.menu_toggle();
        assert_eq!(c.thread.menu.lists.open, Open::Menu, "opening the menu folds the models");
        c.model_toggle();
        assert_eq!(c.thread.menu.lists.open, Open::Models, "and the other way round");
        c.model_toggle();
        assert_eq!(c.thread.menu.lists.open, Open::Folded, "a second tap on the same button folds it");
        c.menu_toggle();
        c.menu_toggle();
        assert!(!c.thread.menu.lists.is_open());
        for fold in [0, 1, 2] {
            c.model_toggle();
            match fold {
                0 => c.close_menu(),
                1 => c.escape(20.0),
                _ => c.outside_click(20.0),
            }
            assert!(!c.thread.menu.lists.is_open() && c.card.active, "fold {fold}: the list folds and the column stays");
        }
        c.outside_click(25.0);
        assert!(c.card.active && c.take_posts().is_empty(), "an outside tap with no list open leaves the column open");
        c.escape(30.0);
        assert!(!c.card.active, "Esc with no list open closes the column as today");
        // A reply or a new turn does not fold a list; only a tap, Esc or closing does.
        let mut c = open_column();
        c.menu_toggle();
        c.handle_message(&json!({"type": "reply_card", "text": "Hello there."}), 100.0);
        assert_eq!(c.thread.menu.lists.open, Open::Menu);
    }

    #[test]
    fn the_x_closes_the_column_and_the_next_column_opens_with_the_lists_folded() {
        for list in [Open::Folded, Open::Models, Open::Menu] {
            let mut c = open_column();
            c.thread.menu.lists.follow(choice("claude", &["claude"]));
            if list != Open::Folded { c.thread.menu.lists.toggle(list); }
            c.close_click(50.0);
            assert!(!c.card.active, "the X closes the column with {list:?}");
            assert!(c.take_posts().contains(&"thread_end".to_string()));
            c.click_down(60.0);
            assert!(c.card.active && !c.thread.menu.lists.is_open(), "the next column opens folded after {list:?}");
            assert_eq!(c.thread.menu.lists.shown(), Model::Claude, "the model choice stays");
        }
    }

    #[test]
    fn a_hand_typed_model_or_tool_list_is_never_taken() {
        assert_eq!(choice("gpt", &["claude"]).shown(), Model::Instant);
        assert_eq!(choice("claude", &[]).shown(), Model::Instant, "a chosen tool that is not set up shows as Instant");
        assert_eq!(ModelChoice::from_value(&json!({"chosenModel": "claude", "modelTools": "claude"})).shown(), Model::Instant);
        assert_eq!(ModelChoice::from_value(&json!({})), ModelChoice::default());
        assert_eq!(Model::parse("Claude"), Some(Model::Claude));
    }
}
