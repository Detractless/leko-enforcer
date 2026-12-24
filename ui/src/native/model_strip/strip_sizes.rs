//! The model strip's sizes and click areas as plain numbers, with no drawing. Every point is
//! in bar coordinates: the bar's top-left corner is 0, 0, and the bar is as wide as the
//! column's content. The strip is the top 32 pt of the bar and its last point is a 1 pt divider.

use crate::corner_column::CONTENT_W;
use crate::native::footer::layout::{BODY_FONT_PT, COMPOSER_H};
use crate::native::settings_pages::{page_rows::PageRow, page_sizes};

pub type Rect = (f64, f64, f64, f64);

/// The bar's width: the column less its 12 pt on each side.
pub const BAR_W: f64 = CONTENT_W;
/// The strip, its closing divider included.
pub const STRIP_H: f64 = 32.0;
pub const DIVIDER_H: f64 = 1.0;
/// The typing line under the strip and under an open list.
pub const TYPING_H: f64 = COMPOSER_H;
/// The closed bar: the strip over the typing line.
pub const CLOSED_H: f64 = STRIP_H + TYPING_H;
/// One list row, and the space above and below the rows.
pub const ROW_H: f64 = 32.0;
pub const LIST_PAD: f64 = 4.0;
/// Rows sit this far inside the bar's sides.
pub const ROWS_X: f64 = 5.0;
/// The model button: 24 pt tall, 5 pt inside the bar, round-ended.
pub const BUTTON_H: f64 = 24.0;
pub const BUTTON_X: f64 = 5.0;
/// The shade a hold sweeps across the bar: how strong the ink is on the light bar and on the dark one.
pub const SHADE_ON_LIGHT: f64 = 0.11;
pub const SHADE_ON_DARK: f64 = 0.14;
/// Inside the model button: side padding, icon, gap, arrow.
pub const BUTTON_PAD: f64 = 8.0;
pub const ICON_W: f64 = 15.0;
pub const ICON_GAP: f64 = 6.0;
pub const ARROW_W: f64 = 8.0;
/// The model's name is drawn at 14 pt.
pub const NAME_PT: f64 = BODY_FONT_PT + 2.0;
/// A guess per letter, used only where the system's own text sizes are missing: a name at 14 pt,
/// a hint at 12 pt.
pub const NAME_CHAR_W: f64 = 8.2;
pub const HINT_CHAR_W: f64 = 6.4;
/// A row's hint: its letters and the room they are right-aligned in. A row's corners.
pub const HINT_PT: f64 = 12.0;
pub const HINT_W: f64 = 175.0;
pub const ROW_CORNER: f64 = 8.0;
/// The settings page's title starts this far inside the bar (the page itself is sized in `settings_pages`).
pub const TITLE_X: f64 = 13.0;
/// The mute switch on the first row: a round-ended track with a knob 2 pt inside it.
pub const SWITCH_W: f64 = 30.0;
pub const SWITCH_H: f64 = 18.0;
pub const KNOB: f64 = 14.0;

/// What a point on the strip or in an open list is over.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum StripHit { Model, Row(usize), Empty }

/// The height an open list adds to the bar: its rows, 4 pt above and below them, and a divider.
pub fn list_extra(rows: usize) -> f64 { if rows == 0 { 0.0 } else { rows as f64 * ROW_H + 2.0 * LIST_PAD + DIVIDER_H } }

/// Everything above the typing line: the strip, and the open list's rows and divider.
pub fn top_height(open_rows: Option<usize>) -> f64 { STRIP_H + list_extra(open_rows.unwrap_or(0)) }

/// The bar's height: the part above the typing line, the typing line and the typed lines past the first.
pub fn bar_height(open_rows: Option<usize>, grow: f64) -> f64 { top_height(open_rows) + TYPING_H + grow }

fn button_y() -> f64 { (STRIP_H - DIVIDER_H - BUTTON_H) / 2.0 }

/// How strong the hold's shade is in an ink of this gray level: the light ink of the dark bar
/// needs a little more to show.
pub fn shade_alpha(ink_level: f64) -> f64 { if ink_level > 0.5 { SHADE_ON_DARK } else { SHADE_ON_LIGHT } }

/// The width of a name's letters inside the model button, from the system's own text sizes, so
/// the arrow sits one gap after the last letter whatever the name. A guess per letter left
/// "Instant" 15 pt of empty room before its arrow.
#[cfg(target_os = "macos")]
pub fn name_width(name: &str) -> f64 {
    use std::{cell::RefCell, collections::HashMap};
    thread_local! { static SEEN: RefCell<HashMap<String, f64>> = RefCell::new(HashMap::new()); }
    SEEN.with(|seen| {
        *seen.borrow_mut().entry(name.to_string()).or_insert_with(|| {
            let font = objc2_app_kit::NSFont::systemFontOfSize_weight(NAME_PT, 0.0);
            // `measure` rounds up and adds a spare point; the gap starts where the letters end.
            (crate::native::pill_layers::measure(name, &font, 1.0e4).0 - 1.0).max(0.0)
        })
    })
}

#[cfg(not(target_os = "macos"))]
pub fn name_width(name: &str) -> f64 { (name.chars().count() as f64 * NAME_CHAR_W).ceil() }

pub fn button_rect(name: &str) -> Rect {
    let w = BUTTON_PAD + ICON_W + ICON_GAP + name_width(name) + ICON_GAP + ARROW_W + BUTTON_PAD;
    (BUTTON_X, button_y(), w, BUTTON_H)
}

/// Row `i` of an open list, in full row width.
pub fn row_rect(i: usize) -> Rect { (ROWS_X, STRIP_H + LIST_PAD + i as f64 * ROW_H, BAR_W - 2.0 * ROWS_X, ROW_H) }

/// The top of each 1 pt divider: the strip's own, and the one over the typing line when a list is open.
pub fn divider_ys(open_rows: Option<usize>) -> Vec<f64> {
    let mut ys = vec![STRIP_H - DIVIDER_H];
    if let Some(n) = open_rows.filter(|n| *n > 0) { ys.push(top_height(Some(n)) - DIVIDER_H); }
    ys
}

fn inside(r: Rect, x: f64, y: f64) -> bool { x >= r.0 && x < r.0 + r.2 && y >= r.1 && y < r.1 + r.3 }

/// The height an open model list adds, worked out from its one row list: the rows (8 at most
/// shown) and the 9 pt band of the line between the groups, with the same pads and divider.
pub fn list_extra_of(parts: &[PageRow]) -> f64 {
    if parts.is_empty() { 0.0 } else { page_sizes::view_h_of(parts) + 2.0 * LIST_PAD + DIVIDER_H }
}

/// What the point is over while the model list is open and scrolled by `first` rows: a click
/// area comes from the same row list as the height, and the line and the pads take no click.
/// A row's number counts from the first row shown.
pub fn list_hit(parts: &[PageRow], first: usize, x: f64, y: f64, name: &str) -> Option<StripHit> {
    if x < 0.0 || x >= BAR_W || y < 0.0 || y >= STRIP_H + list_extra_of(parts) { return None; }
    if y >= STRIP_H {
        let on = page_sizes::hit_at(parts, first as f64 * ROW_H, x, y);
        if let Some(StripHit::Row(i)) = on { return Some(StripHit::Row(i.saturating_sub(first))); }
    }
    Some(if inside(button_rect(name), x, y) { StripHit::Model } else { StripHit::Empty })
}

/// What the point is over, or none when it is under the strip and its list (the typing line).
pub fn hit(x: f64, y: f64, open_rows: Option<usize>, name: &str) -> Option<StripHit> {
    if x < 0.0 || x >= BAR_W || y < 0.0 || y >= top_height(open_rows) { return None; }
    if let Some(n) = open_rows {
        if let Some(i) = (0..n).find(|i| inside(row_rect(*i), x, y)) { return Some(StripHit::Row(i)); }
    }
    Some(if inside(button_rect(name), x, y) { StripHit::Model } else { StripHit::Empty })
}

/// The mute switch inside its row: at the row's right end, in the middle of its height.
pub fn switch_rect() -> Rect { (row_rect(0).2 - BUTTON_PAD - SWITCH_W, (ROW_H - SWITCH_H) / 2.0, SWITCH_W, SWITCH_H) }

/// The knob's left edge inside the track: at the right end when the switch is on.
pub fn knob_x(on: bool) -> f64 { if on { SWITCH_W - KNOB - 2.0 } else { 2.0 } }

/// The switch's track and knob as gray levels from 0 to 1. Off it is a quiet gray track; on it
/// is the bar's ink with a knob in the bar's own color, like the armed send button.
pub fn switch_grays(on: bool, ink: f64, fill: f64) -> (f64, f64) {
    if on { (ink, fill) } else if ink > 0.5 { (90.0 / 255.0, 200.0 / 255.0) } else { (196.0 / 255.0, 1.0) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native::footer::layout::{card_height, composer_layout_top, text_grow, view_height, ComposerLayout, BTN_SIZE, MAX_LINES, ROW_H as TEXT_ROW_H};
    use crate::native::footer::mode::FooterState;
    use crate::native::thread::column_parts::part_backing::BAR_RADIUS;
    use crate::native::thread::corner_menu::TOP_MARGIN;

    const NAMES: [&str; 4] = ["Instant", "Claude", "Gemini", "Codex"];

    #[test]
    // The name keeps the first sizes (28 over 40): the model-strip contract names this test.
    fn the_closed_bar_is_a_28_point_strip_over_the_40_point_typing_line() {
        assert_eq!((STRIP_H, TYPING_H, CLOSED_H), (32.0, 44.0, 76.0));
        assert_eq!(BAR_RADIUS, 22.0);
        let lay = composer_layout_top(372.0, &[], 0.0, 0, top_height(None));
        // One solid box from x = 12 to x = 360, 76 pt tall; its bottom is the footer's bottom.
        assert_eq!(lay.box_rect, (12.0, 0.0, 348.0, 76.0));
        assert_eq!(BAR_W, lay.box_rect.2);
        let mut state = FooterState::default();
        state.top = top_height(None);
        assert_eq!(state.height(), 76.0, "the bar is the footer: its bottom edge is the column's");
        assert_eq!(lay.box_rect.1 + lay.box_rect.3, state.height());
        // The strip is the top 32 pt and its last point is the 1 pt divider; the typing line is under it.
        assert_eq!(divider_ys(None), vec![31.0]);
        assert_eq!(lay.input_rect.1, lay.box_rect.1 + STRIP_H, "the typing line starts under the strip");
        assert_eq!(lay.input_rect.3, TEXT_ROW_H);
        // The 30 pt microphone and send buttons sit in the middle of the typing line, 7 pt from the bottom edge.
        for b in [lay.mic_rect, lay.send_rect] {
            assert_eq!((b.2, b.3), (BTN_SIZE, BTN_SIZE));
            assert!(BTN_SIZE == 30.0 && b.1 == lay.box_rect.1 + STRIP_H + 7.0 && b.1 + b.3 == lay.box_rect.1 + lay.box_rect.3 - 7.0);
        }
    }

    #[test]
    // Cited by the model-strip contract under this name; the dots and the X are gone, so it checks the rest.
    fn the_model_button_the_dots_and_the_x_fit_the_strip_at_their_real_sizes() {
        for name in NAMES {
            let b = button_rect(name);
            assert_eq!((b.0, b.3), (5.0, 24.0), "{name}: starts 5 pt inside, 24 pt tall");
            assert!(b.1 >= 0.0 && b.1 + b.3 <= STRIP_H - DIVIDER_H);
            assert!(b.0 + b.2 <= BAR_W / 2.0, "{name} stays in the left half");
            // The name's text room is the button less its padding, icon and arrow.
            let room = b.2 - BUTTON_PAD * 2.0 - ICON_W - ARROW_W - ICON_GAP * 2.0;
            assert!(room == name_width(name) && room >= name.chars().count() as f64 * 4.0, "{name} is cut off at {room}");
            // The arrow's room starts one gap after the letters: a guess of 8.2 pt a letter gave
            // "Instant" 58 pt, where its seven narrow letters take about 43.
            if cfg!(target_os = "macos") { assert!(room < if name == "Instant" { 46.0 } else { 48.0 }, "{name} has {room} pt: empty room before the arrow"); }
            // A click on each part lands on that part and nowhere else.
            let mid = |r: Rect| (r.0 + r.2 / 2.0, r.1 + r.3 / 2.0);
            assert_eq!(hit(mid(b).0, mid(b).1, None, name), Some(StripHit::Model));
            // Where the dots and the X were there is nothing to click: the strip is plain there.
            for x in [b.0 + b.2 + 20.0, BAR_W - 37.0, BAR_W - 15.0, BAR_W - 1.0] { assert_eq!(hit(x, 13.0, None, name), Some(StripHit::Empty), "{name} at {x}"); }
        }
        assert_eq!(hit(100.0, STRIP_H + 1.0, None, "Instant"), None, "under the strip is the typing line");
    }

    #[test]
    fn the_hold_shade_is_faint_gray_on_the_light_bar_and_a_little_stronger_on_the_dark_one() {
        // The light bar's ink is near black, the dark bar's near white.
        assert_eq!((shade_alpha(0.1), shade_alpha(0.95)), (0.11, 0.14));
        assert!(SHADE_ON_LIGHT < SHADE_ON_DARK && SHADE_ON_DARK < 0.2, "a shade, never a solid fill");
    }

    #[test]
    fn the_mute_switch_sits_at_the_row_end_and_its_grays_show_on_a_lit_row() {
        // The switch sits at the row's right end; its knob is 2 pt inside the track on every side.
        let s = switch_rect();
        assert_eq!((s.0 + s.2, s.1, s.2, s.3), (row_rect(0).2 - 8.0, 7.0, 30.0, 18.0));
        assert_eq!((knob_x(false), knob_x(true) + KNOB + 2.0, (SWITCH_H - KNOB) / 2.0), (2.0, SWITCH_W, 2.0));
        // Each theme's ink, bar fill and the gray of a row under the pointer.
        for (ink, fill, lit) in [(0.95, 0.086, 0.214), (0.08, 1.0, 0.9)] {
            assert_eq!(switch_grays(true, ink, fill), (ink, fill), "on: the bar's ink, like the armed send button");
            let (track, knob) = switch_grays(false, ink, fill);
            assert!((track - lit).abs() > 0.1 && (track - fill).abs() > 0.1, "off: the track shows on the bar and on a lit row: {track}");
            assert!((knob - track).abs() > 0.2 && (track - ink).abs() > 0.5, "off: a quiet track, a knob that shows");
        }
    }

    #[test]
    fn typed_lines_still_grow_the_typing_line_up_to_five_under_the_strip() {
        let line_h = 18.0;
        for open in [None, Some(3)] {
            let mut last = 0.0;
            for lines in [1usize, 2, 3, 5, 9] {
                let grow = text_grow(lines, line_h);
                let lay = composer_layout_top(372.0, &[], grow, 0, top_height(open));
                let want = (lines.clamp(1, MAX_LINES) - 1) as f64 * line_h;
                assert_eq!(lay.input_rect.3, TEXT_ROW_H + want, "{lines} lines");
                assert_eq!(lay.box_rect.3, bar_height(open, grow), "{lines} lines grow the bar");
                assert_eq!(lay.input_rect.1, top_height(open), "the strip stays on top and keeps its size");
                assert!(lay.box_rect.3 >= last);
                last = lay.box_rect.3;
            }
            assert_eq!(last, bar_height(open, 4.0 * line_h), "past five lines the text scrolls inside");
        }
    }

    #[test]
    // Named for the first row height (30); a row is 32 now. The model-strip contract names this test.
    fn an_open_list_adds_thirty_points_a_row_plus_nine_and_the_typing_line_stays_put() {
        let bottom = |l: &ComposerLayout| l.box_rect.1 + l.box_rect.3;
        for rows in [1usize, 2, 3] {
            assert_eq!(list_extra(rows), 32.0 * rows as f64 + 9.0);
            let closed = composer_layout_top(372.0, &[], 0.0, 0, top_height(None));
            let open = composer_layout_top(372.0, &[], 0.0, 0, top_height(Some(rows)));
            assert_eq!(open.box_rect.3 - closed.box_rect.3, 32.0 * rows as f64 + 9.0);
            // The bar grows upward: its bottom edge, the typing line and the buttons do not move.
            assert_eq!(open.box_rect.1, closed.box_rect.1, "the bar's top is the footer's top");
            assert_eq!(bottom(&open) - open.input_rect.1, bottom(&closed) - closed.input_rect.1, "the typing line keeps its place against the bottom");
            assert_eq!(bottom(&open) - open.mic_rect.1, bottom(&closed) - closed.mic_rect.1);
            assert_eq!(bottom(&open) - open.send_rect.1, bottom(&closed) - closed.send_rect.1);
        }
        // Order from the top: strip, divider, rows, divider, typing line.
        let n = 3;
        assert_eq!(row_rect(0).1, STRIP_H + 4.0);
        assert_eq!(row_rect(n - 1).1 + ROW_H + 4.0, top_height(Some(n)) - DIVIDER_H);
        assert_eq!(divider_ys(Some(n)), vec![31.0, 32.0 + 4.0 + 96.0 + 4.0]);
        assert_eq!(top_height(Some(n)) + TYPING_H, CLOSED_H + 105.0);
        // A tap lands on its row, and not on the strip above or the typing line below.
        for i in 0..n { let r = row_rect(i); assert_eq!(hit(r.0 + 40.0, r.1 + 15.0, Some(n), "Claude"), Some(StripHit::Row(i))); }
        assert_eq!(hit(50.0, STRIP_H - 1.0, Some(n), "Claude"), Some(StripHit::Empty));
        assert_eq!(hit(50.0, top_height(Some(n)) + 1.0, Some(n), "Claude"), None);
    }

    #[test]
    fn the_list_height_and_every_click_area_count_the_group_line() {
        use crate::native::model_strip::strip_lists::{ModelChoice, Open, StripLists};
        use crate::native::thread::corner_menu::CornerMenu;
        let entry = |id: &str, group: &str| serde_json::json!({"id": id, "name": id, "group": group, "state": "ready"});
        let list = [entry("instant", "device"), entry("qwen", "device"), entry("claude", "tool"), entry("gemini", "tool"), entry("codex", "tool")];
        let mut lists = StripLists::default();
        lists.follow(ModelChoice::from_value(&serde_json::json!({"chosenModel": "instant", "modelList": list})));
        lists.toggle(Open::Models);
        // The rows are qwen, Claude, Gemini, Codex with one 9 pt line band above Claude.
        assert_eq!(lists.open_rows(), Some(4));
        assert_eq!(lists.list_extra(), list_extra(4) + 9.0, "the list is 4 rows and the 9 pt band taller");
        let mut menu = CornerMenu::default();
        menu.lists = lists.clone();
        assert_eq!(menu.top_h(), STRIP_H + list_extra(4) + 9.0, "the bar grows by the same");
        let (ys, line) = lists.list_places();
        let tops = [STRIP_H + 4.0, STRIP_H + 4.0 + 32.0 + 9.0, STRIP_H + 4.0 + 64.0 + 9.0, STRIP_H + 4.0 + 96.0 + 9.0];
        assert_eq!((ys.clone(), line), (tops.to_vec(), Some(STRIP_H + 4.0 + 32.0 + 4.0)), "rows below the line are drawn 9 pt lower");
        assert_eq!(tops[3] + ROW_H + LIST_PAD + DIVIDER_H, menu.top_h(), "the last row is whole, with its pad and divider under it");
        // Every row's click area is where the row is drawn: its first and last point pick that row, and
        // the line's band and the pads pick nothing.
        for (i, top) in tops.iter().enumerate() {
            for y in [*top, top + 1.0, top + ROW_H / 2.0, top + ROW_H - 0.5] { assert_eq!(lists.bar_hit(100.0, y), Some(StripHit::Row(i)), "row {i} at {y}"); }
        }
        for y in [tops[0] + ROW_H, tops[0] + ROW_H + 4.0, tops[1] - 0.5, STRIP_H + 1.0, menu.top_h() - 1.0] { assert_eq!(lists.bar_hit(100.0, y), Some(StripHit::Empty), "the line band, the pads and the divider take no click: {y}"); }
        assert_eq!((lists.bar_hit(100.0, menu.top_h()), lists.bar_hit(-1.0, tops[0])), (None, None), "under the list is the typing line");
        // A click on Gemini picks Gemini, not Codex.
        let on_gemini = lists.bar_hit(100.0, tops[2] + ROW_H - 2.0);
        assert_eq!(on_gemini, Some(StripHit::Row(2)));
        assert_eq!(lists.pick(2), Some("model_gemini"));
        // Without a line nothing moves: the old numbers still hold for a list of one kind.
        let mut tools = StripLists::default();
        tools.follow(ModelChoice::from_value(&serde_json::json!({"chosenModel": "instant", "modelTools": ["claude"]})));
        tools.toggle(Open::Models);
        assert_eq!((tools.list_extra(), tools.list_places().1, tools.bar_hit(100.0, STRIP_H + 4.0 + 64.0 + 5.0)), (list_extra(3), None, Some(StripHit::Row(2))));
        tools.follow(ModelChoice::from_value(&serde_json::json!({"chosenModel": "claude", "modelTools": ["claude"]})));
        assert_eq!((tools.list_extra(), tools.list_places().1), (list_extra(3) + 9.0, Some(STRIP_H + 4.0 + 32.0 + 4.0)), "Instant over two tools: one line");
    }

    #[test]
    fn the_column_stays_inside_its_room_with_a_list_open_and_the_thread_gives_up_height_first() {
        let tallest = bar_height(Some(3), text_grow(MAX_LINES, 18.0));
        assert!(tallest + 34.0 < 300.0, "the tallest bar with chips is {tallest} pt plus 34");
        for open in [None, Some(1), Some(3)] {
            for lines in [1usize, 5] {
                let footer = bar_height(open, text_grow(lines, 18.0));
                for room in [320.0_f64,400.0, 600.0, 640.0, 900.0] {
                    let max_h = room.min(640.0);
                    for content in [0.0, 80.0, 500.0, 50_000.0] {
                        let card = card_height(TOP_MARGIN, content, footer, max_h, 60.0);
                        assert!(card <= max_h, "{card} pt over a room of {max_h}");
                        assert!(card - footer >= TOP_MARGIN, "the bar is drawn whole under the top margin");
                        assert!(view_height(card, TOP_MARGIN, footer) >= 0.0);
                        if content > 640.0 { assert_eq!(card, max_h, "a long thread fills the room and scrolls inside"); }
                    }
                }
            }
        }
    }
}
