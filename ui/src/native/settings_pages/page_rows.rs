//! The Settings page's one row list: the "Voice" row, a line and the "Exit" row. The page
//! height, every click area, the keys and the drawing all read this list, so a row added here
//! shows up in each of them. Rows that can be tapped are numbered 0, 1, ... in list order; the
//! line has no number and takes no click.

/// What a tappable row does. `Entry` is a model row of the Models page (its place in the written
/// list) and `Note` a dimmed row that says why there is no list (0: no models, 1: unreadable file,
/// 2: nothing to add, 3: too big for this Mac). `AddModel` opens the Add model page, `AddEntry` is a
/// row of it. `Add`, `Remove`, `OpenPage` (a model not added yet), `Reveal` (shows the file, and copies
/// the Hugging Face link when there is one) and `CopyLink` (no file on this Mac) are the buttons of one model's page. `AddKey`
/// and `AddTool` open the two forms of the Add model page, `FormRow` is a row of an open form.
/// `AddHub` opens Browse models and `AddFile` the file form; `Needs` (0: Hugging Face, 1: file)
/// takes their place, dimmed, when llama.cpp is not on this Mac. On the Browse page `Field` is the
/// search box, `Hit(i)` a model found and `Retry` asks again.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action { Mute, TimeStyle, Models, Exit, Entry(usize), Note(u8), AddModel, AddEntry(usize), Add, Remove, OpenPage, Reveal, CopyLink, AddKey, AddTool, AddHub, AddFile, Needs(u8), FormRow(usize), Field, Hit(usize), Retry }

impl Action {
    /// True for a dimmed row that does nothing when tapped.
    pub fn is_dim(self) -> bool { matches!(self, Action::Note(_) | Action::Needs(_)) }

    /// The row's words; a model row has its name in the list instead.
    pub fn label(self) -> &'static str {
        match self {
            Action::Mute => "Voice",
            Action::TimeStyle => "Time style",
            Action::Models => "Models",
            Action::Exit => "Exit",
            Action::Entry(_) | Action::AddEntry(_) | Action::FormRow(_) | Action::Field | Action::Hit(_) => "",
            Action::Add => "Add",
            Action::OpenPage => "Hugging Face page",
            Action::Reveal => "Show in Finder",
            Action::CopyLink => "Copy link",
            Action::Retry => "Try again",
            Action::Note(3) => "Too big for this Mac",
            Action::Note(4) => "Can't be added here",
            Action::Note(5) => "Not enough free space",
            Action::Note(6) => "Comes in several parts",
            Action::AddModel => "Add model",
            Action::AddKey => "API key",
            Action::AddTool => "Command-line tool",
            Action::AddHub => "Hugging Face",
            Action::AddFile => "File on this Mac",
            Action::Needs(0) => "Hugging Face: Needs llama.cpp",
            Action::Needs(_) => "File on this Mac: Needs llama.cpp",
            Action::Remove => "Remove",
            Action::Note(2) => "No models to add",
            Action::Note(0) => "No models",
            Action::Note(_) => "Can't read settings",
        }
    }
}

/// One part of the page under its title. `Quiet` is a small line of words with no click (a fact of a
/// model's page) and `Text` a line of a description. `Tall` is a tappable row of two lines and
/// `Button` a pill in the bottom bar. `Body(h)` starts the part that scrolls, always `h` pt high;
/// `Fit(h)` starts it at its own height up to `h`; `Foot` ends it. What is before the start and
/// after the end stays in place. With none of them the whole page is the part that scrolls.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PageRow { Item(Action), Line, Quiet(u8), Tall(Action), Text(u8), Facts(u8), Button(Action), Body(u16), Fit(u16), Foot }

impl PageRow {
    /// The action of a row that can be tapped.
    pub fn tap(self) -> Option<Action> { match self { PageRow::Item(a) | PageRow::Tall(a) | PageRow::Button(a) => Some(a), _ => None } }
}

/// The three choices of the "Time style" row, in the order a tap steps through them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TimeChoice { #[default] Mac, Hour12, Hour24 }

impl TimeChoice {
    /// The choice for the word saved in the config (`mac`, `12h`, `24h`); anything else is the Mac's.
    pub fn from_saved(word: &str) -> TimeChoice {
        match word { "12h" => TimeChoice::Hour12, "24h" => TimeChoice::Hour24, _ => TimeChoice::Mac }
    }

    /// The next choice; the last one steps back to the first.
    pub fn next(self) -> TimeChoice {
        match self { TimeChoice::Mac => TimeChoice::Hour12, TimeChoice::Hour12 => TimeChoice::Hour24, TimeChoice::Hour24 => TimeChoice::Mac }
    }

    /// The words shown at the right of the row.
    pub fn label(self) -> &'static str {
        match self { TimeChoice::Mac => "Same as my Mac", TimeChoice::Hour12 => "12-hour", TimeChoice::Hour24 => "24-hour" }
    }

    /// The one word the pill sends to the voice for this choice.
    pub fn word(self) -> &'static str {
        match self { TimeChoice::Mac => "time_style_mac", TimeChoice::Hour12 => "time_style_12h", TimeChoice::Hour24 => "time_style_24h" }
    }
}

/// The page, top to bottom.
pub const ROWS: [PageRow; 5] = [PageRow::Item(Action::Mute), PageRow::Item(Action::TimeStyle), PageRow::Item(Action::Models), PageRow::Line, PageRow::Item(Action::Exit)];

/// How many rows can be tapped.
pub fn item_count() -> usize { ROWS.iter().filter(|r| matches!(r, PageRow::Item(_))).count() }

/// How many lines the page draws.
pub fn line_count() -> usize { ROWS.len() - item_count() }

/// The action of tappable row `i`, or none past the last one.
pub fn action(i: usize) -> Option<Action> {
    ROWS.iter().filter_map(|r| if let PageRow::Item(a) = r { Some(*a) } else { None }).nth(i)
}

/// The tappable rows' labels in order, each with its dimmed flag.
pub fn labels() -> Vec<(&'static str, bool)> { (0..item_count()).filter_map(action).map(|a| (a.label(), false)).collect() }

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native::controller::Controller;
    use crate::native::model_strip::strip_lists::Open;

    fn open_page() -> Controller {
        let mut c = Controller::new(false);
        c.click_down(0.0);
        c.menu_toggle();
        assert_eq!(c.thread.menu.lists.open, Open::Menu);
        c
    }

    #[test]
    fn the_settings_page_lists_its_rows_a_line_and_exit_and_nothing_else() {
        assert_eq!(ROWS, [PageRow::Item(Action::Mute), PageRow::Item(Action::TimeStyle), PageRow::Item(Action::Models), PageRow::Line, PageRow::Item(Action::Exit)]);
        assert_eq!((item_count(), line_count()), (4, 1));
        assert_eq!(labels(), [("Voice", false), ("Time style", false), ("Models", false), ("Exit", false)]);
        assert_eq!((action(0), action(1), action(2), action(3), action(4)), (Some(Action::Mute), Some(Action::TimeStyle), Some(Action::Models), Some(Action::Exit), None));
        for gone in ["Done", "Close"] { assert!(labels().iter().all(|l| l.0 != gone), "{gone} is gone"); }
        let c = open_page();
        assert_eq!(c.thread.menu.rows(), labels());
        assert_eq!(c.thread.menu.lists.open_rows(), Some(4), "four rows can be tapped");
        // Nothing is left of the old look in the strip's own sizes.
        let sizes = include_str!("../model_strip/strip_sizes.rs");
        assert!(!sizes.contains("DONE_W") && !sizes.contains("fn done_rect"), "no Done area is left");
    }

    /// The words about this page that are typed by hand outside the app's code follow its row names.
    #[test]
    fn every_settings_row_name_is_in_the_vocabulary_and_in_the_on_screen_tests() {
        let places = [
            ("docs/vocab/USER_VOCABULARY.md", include_str!("../../../../docs/vocab/USER_VOCABULARY.md"), '"'),
            ("docs/vocab/leko-ladder.json", include_str!("../../../../docs/vocab/leko-ladder.json"), '"'),
            ("tests/ui/native/cards/pill-native-corner-menu.test.mjs", include_str!("../../../../tests/ui/native/cards/pill-native-corner-menu.test.mjs"), '\''),
            ("tests/ui/native/pill-probe.mjs", include_str!("../../../../tests/ui/native/pill-probe.mjs"), ' '),
        ];
        for (path, text, quote) in places {
            for (name, _) in labels() {
                let quoted = if quote == ' ' { name.to_string() } else { format!("{quote}{name}{quote}") };
                assert!(text.contains(&quoted), "{path} does not name the Settings row {quoted}");
            }
            assert!(!text.contains("Mute voice"), "{path} still uses the old row name");
        }
    }

    #[test]
    fn the_settings_page_has_a_models_row_with_an_arrow_and_is_183_points_tall() {
        use crate::native::settings_pages::page_sizes::{page_extra, page_h, row_rect};
        assert_eq!(ROWS.iter().position(|r| *r == PageRow::Item(Action::Models)), Some(2), "after Time style, before the line");
        assert_eq!(ROWS.iter().position(|r| *r == PageRow::Line), Some(3));
        assert_eq!((page_h(), page_extra()), (183.0, 107.0), "32 + 4 + 4 rows of 32 + the line's 9 + 10");
        assert_eq!((row_rect(0).1, row_rect(1).1, row_rect(2).1, row_rect(3).1), (36.0, 68.0, 100.0, 141.0));
        // The arrow at the row's right end is its own picture, 5 by 9, read from a file.
        #[cfg(target_os = "macos")]
        assert_eq!(crate::native::settings_pages::state_icons::Glyph::RowArrow.size(), (5.0, 9.0));
        let c = open_page();
        assert_eq!(c.thread.menu.top_h(), crate::native::model_strip::strip_sizes::STRIP_H + 107.0);
        // A tap on Models opens the Models page on top of Settings and sends nothing.
        let mut c = open_page();
        c.menu_row(2, 10.0);
        assert_eq!(c.thread.menu.lists.page, crate::native::model_strip::strip_lists::Page::Models);
        assert!(c.take_posts().iter().all(|p| p == "check_models"), "only the look-again word may go");
    }

    #[test]
    fn the_voice_row_reads_on_or_muted_and_a_tap_flips_it() {
        use crate::native::palette::{DARK, LIGHT};
        use crate::native::settings_pages::page_layers::{voice_or_style, PageLayers};
        use objc2_quartz_core::CALayer;
        let mut c = open_page();
        assert_eq!((Action::Mute.label(), voice_or_style(Action::Mute, &c.thread.menu)), ("Voice", "On"), "a name and a grey word, not a switch");
        c.menu_row(0, 10.0);
        assert_eq!((voice_or_style(Action::Mute, &c.thread.menu), c.take_posts()), ("Off", vec!["mute_on".to_string()]));
        // Return on the lit row flips it back; the page stays open either way.
        c.thread.menu.hot = crate::native::thread::corner_menu::Hot::Row(0);
        assert_eq!(c.page_key(36, 11.0), Some(true));
        assert_eq!((voice_or_style(Action::Mute, &c.thread.menu), c.take_posts(), c.thread.menu.lists.open), ("On", vec!["mute_off".to_string()], Open::Menu));
        // The row is drawn the way the Time style row is: a name and one grey value, in both looks.
        objc2::rc::autoreleasepool(|_| for p in [&DARK, &LIGHT] {
            let page = PageLayers::new(&CALayer::new(), 2.0);
            page.render(&c.thread.menu, p, 183.0, true);
            assert_eq!(page.part_count(), 1 + 1 + 1 + 4 + (3 + 3 + 3 + 3) + 1, "every row has a background, a name and one more part: no switch is left");
        });
    }

    #[test]
    fn a_tap_on_voice_sends_one_word_and_keeps_the_page_open() {
        let mut c = open_page();
        c.menu_row(0, 10.0);
        assert!(c.thread.menu.muted);
        assert_eq!(c.take_posts(), ["mute_on"]);
        assert_eq!(c.thread.menu.lists.open, Open::Menu, "the page stays open");
        c.menu_row(0, 11.0);
        assert!(!c.thread.menu.muted);
        assert_eq!(c.take_posts(), ["mute_off"]);
        assert!(c.card.active && c.thread.menu.lists.open == Open::Menu);
        c.menu_row(5, 12.0);
        assert!(c.take_posts().is_empty(), "a row past the last does nothing");
    }

    #[test]
    fn the_settings_page_has_a_time_style_row_that_steps_through_three_choices() {
        let mut c = open_page();
        assert_eq!(labels()[1], ("Time style", false));
        assert_eq!(c.thread.menu.time_style.label(), "Same as my Mac", "it starts on the Mac's own style");
        let mut seen = Vec::new();
        // A click on the row steps the three choices round and sends one word each time.
        for now in [10.0, 11.0, 12.0, 13.0] {
            c.menu_row(1, now);
            seen.push((c.thread.menu.time_style.label(), c.take_posts()));
            assert_eq!(c.thread.menu.lists.open, Open::Menu, "the page stays open");
        }
        let words = |w: &str| vec![w.to_string()];
        assert_eq!(seen, [("12-hour", words("time_style_12h")), ("24-hour", words("time_style_24h")), ("Same as my Mac", words("time_style_mac")), ("12-hour", words("time_style_12h"))]);
        // A key press on the lit row does the same, with no restart and no other word.
        c.thread.menu.hot = crate::native::thread::corner_menu::Hot::Row(1);
        assert_eq!(c.page_key(36, 20.0), Some(true));
        assert_eq!((c.thread.menu.time_style.label(), c.take_posts()), ("24-hour", words("time_style_24h")));
        // The saved words come back as the same choices; a missing or odd word is the Mac's.
        for (saved, label) in [("mac", "Same as my Mac"), ("12h", "12-hour"), ("24h", "24-hour"), ("", "Same as my Mac"), ("banana", "Same as my Mac")] {
            assert_eq!(TimeChoice::from_saved(saved).label(), label, "{saved}");
        }
        let read = |v: serde_json::Value| crate::timer_poll::PillSettings::from_value(&v).time_style;
        assert_eq!((read(serde_json::json!({"timeStyle": "24h"})), read(serde_json::json!({})), read(serde_json::json!({"timeStyle": 5}))), (TimeChoice::Hour24, TimeChoice::Mac, TimeChoice::Mac));
    }

    #[test]
    fn exit_shuts_the_bar_to_the_pill_and_sends_no_app_exit() {
        let mut c = open_page();
        c.menu_row(3, 10.0);
        assert_eq!(c.take_posts(), ["card_dismiss", "thread_end"], "the words Esc sends (card_dismiss stays in the app)");
        assert!(!c.card.visible() && !c.thread.menu.is_open(), "the bar and the page are shut, so the pill shows");
        c.menu_row(3, 11.0);
        assert!(c.take_posts().is_empty(), "a second tap sends nothing more");
        // Return on the lit Exit row does the same, once.
        let mut c = open_page();
        c.thread.menu.hot = crate::native::thread::corner_menu::Hot::Row(3);
        assert_eq!(c.page_key(36, 20.0), Some(true));
        assert_eq!(c.page_key(36, 21.0), None, "the page is shut, so the key is no longer taken");
        assert_eq!(c.take_posts(), ["card_dismiss", "thread_end"]);
        assert!(!c.card.visible());
        // A reply still running is stopped first, then the thread ends, once each.
        let mut c = open_page();
        c.state = "speaking".into();
        c.menu_row(3, 30.0);
        assert_eq!(c.take_posts(), ["card_dismiss", "stop", "thread_end"]);
        c.menu_row(3, 31.0);
        assert!(c.take_posts().is_empty());
        println!("exit shuts the bar to the pill and sends no app exit: ok");
    }
}
