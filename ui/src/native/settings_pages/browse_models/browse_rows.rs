//! The Browse models page's rows and words: the search box, one quiet line that says what the
//! list is (or why there is none), the models found or a Try again row, and a last quiet line that
//! says where the search words go. Plain state with no drawing, so every look is checked fast.

use super::search_state::{Browse, Phase};
use crate::native::model_strip::strip_lists::{Page, StripLists};
use crate::native::settings_pages::page_rows::{Action, PageRow};

/// Said under the box for each way the list can be, one plain line each.
pub const LOADING: &str = "Looking on Hugging Face...";
pub const POPULAR: &str = "Popular and fits this Mac";
pub const RESULTS: &str = "Results";
pub const EMPTY: &str = "Nothing found. Try other words.";
pub const OFFLINE: &str = "No internet. Check your connection.";
pub const BUSY: &str = "Hugging Face is busy. Try again soon.";
pub const NOT_STARTED: &str = "The search could not start. Try again.";
pub const BAD_ANSWER: &str = "The answer from Hugging Face was not readable.";
/// The models take this much room in every state, so the page never changes height: five two-line rows.
pub const BODY_H: u16 = 230;
/// Shown in the box while it is empty.
pub const PLACEHOLDER: &str = "Search, or paste a name or link";

/// The rows, top to bottom.
pub fn rows(b: &Browse) -> Vec<PageRow> {
    let mut rows = vec![PageRow::Item(Action::Field), PageRow::Quiet(0), PageRow::Body(BODY_H)];
    match b.phase {
        Phase::Ready => rows.extend((0..b.hits.len()).map(|i| PageRow::Tall(Action::Hit(i)))),
        Phase::Loading => {}
        _ => rows.push(PageRow::Item(Action::Retry)),
    }
    rows.push(PageRow::Foot);
    rows
}

/// The one quiet line: what the list is, or the line for why there is none.
pub fn quiet(b: &Browse, _i: usize) -> String {
    match b.phase {
        Phase::Loading => LOADING,
        Phase::Ready if b.text.trim().is_empty() => POPULAR,
        Phase::Ready => RESULTS,
        Phase::Empty => EMPTY,
        Phase::Offline => OFFLINE,
        Phase::Busy => BUSY,
        Phase::NotStarted => NOT_STARTED,
        Phase::BadAnswer => BAD_ANSWER,
    }.to_string()
}

/// What the field paints itself: nothing while the real text box is open (it draws the words, the
/// hint and the blinking cursor), else the words, or the hint when empty. No bar mark is ever painted.
pub fn field_text(b: &Browse) -> String { if b.boxed { String::new() } else if b.text.is_empty() { PLACEHOLDER.to_string() } else { b.text.clone() } }

impl StripLists {
    /// "Hugging Face" on the Add model page opens Browse: an empty box and the popular list asked for.
    pub fn open_browse(&mut self, now: f64) {
        self.browse = Browse::open(now);
        (self.page, self.scroll) = (Page::Browse, 0.0);
    }
}

/// A Browse page for the probe's pictures: `popular`, `search` (words typed, list shown), `searching`
/// (still looking), `empty`, `offline` or `busy`.
pub fn scene(lists: &mut StripLists, kind: &str) {
    use super::search_state::Hit;
    let hit = |name: &str, maker: &str, size: &str, too_big: bool| Hit { repo: format!("{maker}/{name}"), name: name.into(), maker: maker.into(), author: maker.into(), size: size.into(), too_big, no_room: false, parts: false, gated: false, tested: false, since: String::new() };
    lists.show_models_page();
    lists.show_add_page();
    lists.open_browse(0.0);
    let b = &mut lists.browse;
    b.phase = match kind { "searching" => Phase::Loading, "empty" => Phase::Empty, "offline" => Phase::Offline, "busy" => Phase::Busy, _ => Phase::Ready };
    if kind == "search" { b.text = "qwen".into(); }
    // `long` is a list of twelve (a bar shows); `five` is exactly five (no bar).
    if kind == "long" { b.fill_made_up(12); }
    if b.phase == Phase::Ready && kind != "long" {
        b.hits = vec![hit("Qwen3 4B", "Qwen", "about 2.5 GB", false), hit("Llama 3.2 3B", "Meta", "about 2 GB", false), hit("Gemma 3 4B", "Google", "about 2.5 GB", false), hit("Phi 4 mini", "Microsoft", "about 2.5 GB", false), hit("Qwen3 8B", "Qwen", "about 5 GB", false)];
        // Only a search holds a model this Mac cannot take, and its second line tells it from the first.
        if kind == "search" { b.hits[4] = hit("Qwen3 235B", "Qwen", "about 140 GB", true); b.hits[1].author = "unsloth".into(); b.hits[1].name = "Qwen3 4B".into(); b.hits[1].maker = "Qwen".into(); }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native::model_strip::strip_sizes::name_width;
    use crate::native::settings_pages::one_model::info_lines::line_room;
    use crate::native::settings_pages::browse_models::search_state::{Hit, Query};

    #[test]
    fn a_row_shows_name_maker_size_and_upload_date() {
        use crate::native::settings_pages::page_sizes::{page_h_of, TALL_H};
        let hit = Hit { repo: "unsloth/Qwen3-GGUF".into(), name: "Qwen3 4B".into(), maker: "Qwen".into(), author: "Qwen".into(), size: "about 5.7 GB".into(), too_big: false, no_room: false, parts: false, gated: false, tested: false, since: "2025-04-29".into() };
        assert_eq!((hit.size_label().as_str(), hit.date_label().as_str()), ("~5.7 GB", "Apr 29, 2025"), "the size is a guess and says so with a tilde");
        assert_eq!(hit.by_line(), "Qwen");
        let none = Hit { since: String::new(), ..hit.clone() };
        assert_eq!(none.date_label(), "", "no date known: nothing is shown or guessed");
        let stuck = Hit { too_big: true, ..hit.clone() };
        assert_eq!(stuck.size_label(), "Too big");
        assert_eq!((TALL_H, BODY_H as f64), (46.0, 5.0 * 46.0), "a model row is 46 points high and five fit the room");
        let mut b = Browse::open(0.0);
        (b.phase, b.hits) = (Phase::Ready, vec![hit; 2]);
        assert!(page_h_of(&rows(&b)) > 0.0);
    }

    #[test]
    fn loading_empty_offline_and_busy_each_have_their_own_line() {
        let mut b = Browse::open(0.0);
        let mut lines = Vec::new();
        for phase in [Phase::Loading, Phase::Empty, Phase::Offline, Phase::Busy, Phase::NotStarted, Phase::BadAnswer] {
            b.phase = phase;
            lines.push(quiet(&b, 0));
            let retry = rows(&b).contains(&PageRow::Item(Action::Retry));            assert_eq!(retry, phase != Phase::Loading, "{phase:?}: it offers to try again once it has failed or found nothing");
            assert!(rows(&b).first() == Some(&PageRow::Item(Action::Field)) && rows(&b).last() == Some(&PageRow::Foot));
            assert!(!rows(&b).contains(&PageRow::Quiet(1)), "the line about what is sent is gone");
        }
        assert_eq!(lines, [LOADING, EMPTY, OFFLINE, BUSY, NOT_STARTED, BAD_ANSWER]);
        let mut all = lines.clone();
        all.dedup();
        assert_eq!(all.len(), 6, "no two ways share a line, and only a busy service reads busy");
        // Every state keeps the page one height: the models' room is fixed.
        let heights: Vec<f64> = [Phase::Loading, Phase::Empty, Phase::Offline, Phase::Busy].map(|p| { b.phase = p; crate::native::settings_pages::page_sizes::page_h_of(&rows(&b)) }).to_vec();
        assert!(heights.windows(2).all(|w| w[0] == w[1]), "{heights:?}");
        for line in lines.iter().map(String::as_str).chain([PLACEHOLDER]) {
            assert!(!line.contains("sent to Hugging Face"), "{line}");
            assert!(name_width(line) <= line_room(), "{line} fits the page");
            assert!(!line.to_lowercase().contains("nothing leaves"), "{line}");
        }
        // A list shows one row for each model, with the popular line when the box is empty and Results when it is not.
        b.phase = Phase::Ready;
        b.hits = vec![Hit { repo: "a/B".into(), name: "B".into(), maker: "A".into(), author: "A".into(), size: "about 2 GB".into(), too_big: false, no_room: false, parts: false, gated: false, tested: false, since: String::new() }; 3];
        assert_eq!(rows(&b).iter().filter(|r| matches!(r, PageRow::Tall(Action::Hit(_)))).count(), 3);
        assert!(!rows(&b).contains(&PageRow::Item(Action::Retry)));
        assert_eq!(quiet(&b, 0), POPULAR);
        b.type_text("qwen", 0.0);
        assert_eq!(quiet(&b, 0), RESULTS);
        // The exact-name way stays: a pasted name or link in the same box asks for that one model.
        b.text = "https://huggingface.co/a/B-GGUF".into();
        assert_eq!(b.query(), Query::Exact("a/B-GGUF".into()));
        assert_eq!(field_text(&Browse::default()), PLACEHOLDER);
        assert_eq!(field_text(&b), "https://huggingface.co/a/B-GGUF");
    }

    #[test]
    fn the_field_paints_no_bar_character_and_keeps_its_height() {
        use crate::native::settings_pages::page_sizes::row_rect_of;
        let mut b = Browse::open(0.0);
        // Not yet a real box: the hint shows when empty, the words when typed, and never a bar mark.
        assert_eq!(field_text(&b), PLACEHOLDER);
        b.type_text("qwen", 0.0);
        assert_eq!(field_text(&b), "qwen");
        // With the box open it draws all of that itself: the field paints nothing, so no bar mark and no second hint.
        b.boxed = true;
        assert_eq!(field_text(&b), "");
        b.text.clear();
        assert_eq!(field_text(&b), "", "an emptied box shows its own hint, not a painted one");
        assert!(![PLACEHOLDER, "qwen"].iter().any(|t| t.contains('|')));
        // The field is 36 points high, with or without the cursor in it.
        assert_eq!(row_rect_of(&rows(&b), 0).map(|r| r.3), Some(36.0));
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn the_search_row_has_no_box_only_a_magnifier_words_and_a_line_under() {
        use super::super::browse_layers::BrowseLayers;
        use super::super::search_box::FIELD_H;
        use crate::native::model_strip::strip_sizes::NAME_PT;
        use crate::native::palette::{DARK, LIGHT};
        use crate::native::thread::corner_menu::CornerMenu;
        use objc2_quartz_core::CALayer;
        for (kind, text) in [("popular", ""), ("search", "qwen")] {
            let mut menu = CornerMenu::default();
            menu.lists.toggle(crate::native::model_strip::strip_lists::Open::Menu);
            scene(&mut menu.lists, kind);
            menu.lists.browse.text = text.into();
            for p in [&DARK, &LIGHT] {
                let mut page = BrowseLayers::new(&CALayer::new(), 2.0);
                page.render(&menu, p, 300.0, true);
                let look = page.search_row_look().expect("the search row is drawn");
                assert!(!look.box_drawn, "{kind}: no rounded box, no fill and no outline");
                assert_eq!(look.marks, 2, "{kind}: the magnifier is a ring and a tail");
                assert_eq!(look.words_pt, NAME_PT, "{kind}: the words are the size of an add-form row");
                let rule = look.rule.expect("a line under the words");
                assert!(rule.3 <= 1.0 && rule.2 == look.row.2 && rule.1 + rule.3 == look.row.3, "{kind}: one thin line along the foot of the row across the card: {rule:?}");
                assert_eq!(look.row.3, FIELD_H, "{kind}: the row keeps its height");
            }
        }
    }

    #[test]
    fn the_page_keeps_its_height_and_a_new_search_starts_at_the_top() {
        use crate::native::settings_pages::page_sizes::{max_offset, page_h_of};
        let mut lists = StripLists::default();
        lists.show_models_page();
        lists.open_browse(0.0);
        // One height for every state and every count of models, up to the most a search finds.
        let mut heights = Vec::new();
        for n in [0, 1, 3, 5, 6, 20, 40] {
            lists.browse.fill_made_up(n);
            heights.push(page_h_of(&lists.page_rows()));
        }
        for phase in [Phase::Loading, Phase::Empty, Phase::Offline, Phase::Busy] {
            lists.browse.phase = phase;
            heights.push(page_h_of(&lists.page_rows()));
        }
        assert!(heights.windows(2).all(|w| w[0] == w[1]), "{heights:?}");
        // A long list scrolled to its end, then a new search: while it looks the list is empty, and when
        // the answer shows it starts at the top.
        lists.browse.fill_made_up(40);
        lists.scroll_by(1.0e6);
        assert_eq!(lists.scroll, 40.0 * 46.0 - BODY_H as f64);
        lists.browse.phase = Phase::Loading;
        lists.settle_browse(false);
        assert_eq!(lists.scroll, 0.0, "a list that is looking again is not left scrolled past its end");
        lists.scroll = 90.0;
        lists.browse.fill_made_up(40);
        lists.settle_browse(true);
        assert_eq!(lists.scroll, 0.0, "a new list starts at the top");
        // A shorter list never sits past its own end.
        lists.scroll = 40.0 * 46.0 - BODY_H as f64;
        lists.browse.fill_made_up(7);
        lists.settle_browse(false);
        assert_eq!(lists.scroll, max_offset(&lists.page_rows()));
        assert_eq!(lists.scroll, 7.0 * 46.0 - BODY_H as f64);
        lists.browse.fill_made_up(3);
        lists.settle_browse(false);
        assert_eq!(lists.scroll, 0.0, "a list that fits has nothing to scroll");
    }
}
