//! Which list the bar has open (the models, the menu or none), the rows each list holds, and
//! what a tap on a row does. Plain state with no drawing, so every rule runs in a fast test.

use super::strip_sizes::StripHit;

/// A model the strip can show. Instant answers on this Mac; the other three are outside tools.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Model { #[default] Instant, Claude, Gemini, Codex }

/// The fixed order of the list.
pub const ALL: [Model; 4] = [Model::Instant, Model::Claude, Model::Gemini, Model::Codex];

impl Model {
    pub fn name(self) -> &'static str {
        match self { Model::Instant => "Instant", Model::Claude => "Claude", Model::Gemini => "Gemini", Model::Codex => "Codex" }
    }

    /// The plain action word a pick sends, the way `mute_on` does.
    pub fn word(self) -> &'static str {
        match self { Model::Instant => "model_instant", Model::Claude => "model_claude", Model::Gemini => "model_gemini", Model::Codex => "model_codex" }
    }

    /// The value `chosenModel` and `modelTools` hold; anything else is not a model.
    pub fn parse(text: &str) -> Option<Model> {
        ALL.into_iter().find(|m| m.name().eq_ignore_ascii_case(text.trim()) && m.name().len() == text.trim().len())
    }

    pub fn is_tool(self) -> bool { self != Model::Instant }

    /// Instant has its bolt and each tool its own mark.
    pub fn icon(self) -> Icon {
        match self { Model::Instant => Icon::Bolt, Model::Claude => Icon::Claude, Model::Gemini => Icon::Gemini, Model::Codex => Icon::Codex }
    }
}

/// What `pill-config.json` says: the chosen model and the tools that are set up.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ModelChoice { pub chosen: Model, pub tools: Vec<Model> }

impl ModelChoice {
    /// Reads `chosenModel` and `modelTools`. Missing keys, a wrong kind of value or an unknown
    /// name mean Instant and no tool set up.
    pub fn from_value(value: &serde_json::Value) -> Self {
        let chosen = value.get("chosenModel").and_then(|v| v.as_str()).and_then(Model::parse).unwrap_or_default();
        let tools = value.get("modelTools").and_then(|v| v.as_array())
            .map(|list| list.iter().filter_map(|v| v.as_str().and_then(Model::parse)).filter(|m| m.is_tool()).collect())
            .unwrap_or_default();
        ModelChoice { chosen, tools }
    }

    /// Instant is always ready; a tool is ready when it is in the list.
    pub fn is_set_up(&self, model: Model) -> bool { !model.is_tool() || self.tools.contains(&model) }

    /// The model the strip shows: the chosen one, or Instant when its tool is not set up.
    pub fn shown(&self) -> Model { if self.is_set_up(self.chosen) { self.chosen } else { Model::Instant } }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Open { #[default] Folded, Models, Menu }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Icon { Bolt, Claude, Gemini, Codex }

/// One row of an open list.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ListRow { pub label: &'static str, pub hint: String, pub icon: Option<Icon>, pub dim: bool, pub model: Option<Model> }

/// The model list's rows: every model but the one shown.
pub const MODEL_ROWS: usize = 3;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct StripLists {
    pub open: Open,
    config: ModelChoice,
    /// A model picked in the strip, shown at once until the next read of the settings.
    picked: Option<Model>,
}

impl StripLists {
    pub fn choice(&self) -> &ModelChoice { &self.config }

    /// The model in use: the pick just made, else what the settings say; Instant if its tool is gone.
    pub fn shown(&self) -> Model {
        let want = self.picked.unwrap_or(self.config.chosen);
        if self.config.is_set_up(want) { want } else { Model::Instant }
    }

    /// The settings were read: they win over any earlier pick.
    pub fn follow(&mut self, config: ModelChoice) { self.config = config; self.picked = None; }

    /// How many rows the open list has; none when folded.
    pub fn open_rows(&self) -> Option<usize> {
        match self.open { Open::Folded => None, Open::Models => Some(MODEL_ROWS), Open::Menu => Some(2) }
    }

    pub fn is_open(&self) -> bool { self.open != Open::Folded }

    /// True while the menu is open: the whole bar then shows the settings look.
    pub fn settings(&self) -> bool { self.open == Open::Menu }

    /// Opens `list`, or folds it when it is the one open. Only one list is ever open.
    pub fn toggle(&mut self, list: Open) { self.open = if self.open == list { Open::Folded } else { list }; }

    pub fn fold(&mut self) { self.open = Open::Folded; }

    /// The three other models in the fixed order, with their hints.
    pub fn model_rows(&self) -> Vec<ListRow> {
        let shown = self.shown();
        ALL.into_iter().filter(|m| *m != shown).map(|m| {
            let ready = self.config.is_set_up(m);
            let hint = if !m.is_tool() { "on this Mac".to_string() } else if ready { format!("sends your message to {}", m.name()) } else { "not set up".to_string() };
            ListRow { label: m.name(), hint, icon: Some(m.icon()), dim: !ready, model: Some(m) }
        }).collect()
    }

    /// The menu's two rows: Mute voice with its state, and Close, which ends the conversation.
    pub fn menu_rows(muted: bool) -> Vec<ListRow> {
        let row = |label, hint: &str| ListRow { label, hint: hint.to_string(), icon: None, dim: false, model: None };
        vec![row("Mute voice", if muted { "on" } else { "off" }), row("Close", "")]
    }

    /// A tap on model row `row`: the model goes into the strip at once, the list folds and the
    /// plain word to send comes back. A row that is not set up does nothing.
    pub fn pick(&mut self, row: usize) -> Option<&'static str> {
        if self.open != Open::Models { return None; }
        let model = self.model_rows().get(row).filter(|r| !r.dim).and_then(|r| r.model)?;
        self.picked = Some(model);
        self.open = Open::Folded;
        Some(model.word())
    }
}

/// The list a click on `hit` opens or folds: only the model button has one. The menu opens
/// from a hold or a right-click on the bar.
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
        assert_eq!(hints, ["sends your message to Claude", "not set up", "sends your message to Codex"]);
        lists.follow(choice("claude", &["claude"]));
        assert_eq!(lists.shown(), Model::Claude);
        assert_eq!(names(&lists), ["Instant", "Gemini", "Codex"], "the order does not change with the choice");
        let rows = lists.model_rows();
        assert_eq!((rows[0].hint.as_str(), rows[0].icon), ("on this Mac", Some(Icon::Bolt)));
        assert_eq!((rows[1].icon, rows[2].icon), (Some(Icon::Gemini), Some(Icon::Codex)));
        assert_eq!(ALL.map(Model::icon), [Icon::Bolt, Icon::Claude, Icon::Gemini, Icon::Codex], "every model has its own icon");
        for m in ALL {
            let mut l = StripLists::default();
            l.follow(choice(m.name(), &["claude", "gemini", "codex"]));
            assert_eq!(l.model_rows().len(), MODEL_ROWS, "{m:?} in use leaves exactly 3 rows");
            assert!(l.model_rows().iter().all(|r| r.label != l.shown().name()), "no name shows twice");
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
            [("Claude", false, "sends your message to Claude"), ("Gemini", true, "not set up"), ("Codex", true, "not set up")]);
        c.menu_row(1, 10.0);
        c.menu_row(2, 11.0);
        assert!(c.take_posts().is_empty(), "no line is sent");
        assert_eq!(c.thread.menu.lists.shown(), Model::Instant, "the model in use stays");
        assert_eq!(c.thread.menu.lists.open_rows(), Some(3), "the list stays open");
        // The pointer never lights a row that cannot be picked.
        assert_eq!(StripLists::default().model_rows().iter().filter(|r| r.dim).count(), 3, "with nothing set up all 3 are dim");
    }

    #[test]
    fn a_full_hold_or_a_right_click_opens_the_menu_and_an_early_release_opens_nothing() {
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
        assert_eq!((c.thread.menu.lists.open, c.thread.menu.lists.open_rows()), (Open::Menu, Some(2)), "0.25 s wait plus 0.55 s shade");
        c.hold_tick(1816.0, at, true);
        assert_eq!(c.thread.menu.lists.open, Open::Menu, "still holding does not fold it again");
        // The open menu is the settings look: the whole bar shows it, and the footer drops its typing line.
        c.fit_bar();
        assert!(c.thread.menu.lists.settings() && c.footer.settings, "the bar is in the settings look");
        // It shuts on "Done" or any press off its rows, so no second hold starts on it.
        (c.close_menu(), c.fit_bar());
        assert!(c.thread.menu.lists.open == Open::Folded && !c.footer.settings, "one press folds it at once and the typing line is back");
        c.model_toggle();
        assert!(!c.thread.menu.lists.settings(), "the model list is not the settings look");
        c.close_menu();
        c.open_menu();
        c.open_menu();
        assert_eq!(c.thread.menu.lists.open, Open::Menu, "a right-click opens it, and a second one leaves it open");
        c.model_toggle();
        c.thread.menu.hold.press(3000.0, at);
        c.hold_tick(3800.0, at, true);
        assert_eq!(c.thread.menu.lists.open, Open::Menu, "a hold with the model list open swaps to the menu");
        // Close does what the X did: the column goes and the conversation ends.
        c.menu_row(1, 4000.0);
        assert!(!c.card.active && c.take_posts().contains(&"thread_end".to_string()));
        c.thread.menu.hold.press(5000.0, at);
        c.hold_tick(5800.0, at, true);
        c.open_menu();
        assert!(!c.thread.menu.is_open(), "with no column there is no menu to open");
    }

    #[test]
    fn the_menu_holds_the_mute_row_and_the_close_row_inside_the_bar() {
        let mut c = open_column();
        c.menu_toggle();
        assert_eq!((c.thread.menu.lists.open, c.thread.menu.lists.open_rows()), (Open::Menu, Some(2)));
        assert_eq!(c.thread.menu.rows().map(|r| r.0), ["Mute voice", "Close"]);
        assert_eq!(StripLists::menu_rows(false).iter().map(|r| (r.label, r.hint.as_str())).collect::<Vec<_>>(), [("Mute voice", "off"), ("Close", "")]);
        c.menu_row(0, 10.0);
        assert_eq!(c.take_posts(), ["mute_on"]);
        assert_eq!(StripLists::menu_rows(c.thread.menu.muted)[0].hint, "on", "the row shows its state");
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
