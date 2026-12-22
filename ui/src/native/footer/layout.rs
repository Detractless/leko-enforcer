//! Footer geometry: how tall the footer is, where each cell and hairline sits at a given
//! width, and how the card's height is split between the thread and the footer.
//! Pure numbers, so every rule here runs in a fast headless test.

/// Height of the footer strip when it has any option.
pub const FOOTER_H: f64 = 31.0;
/// Width of one chevron cell (and of the Apply cell).
pub const CHEVRON_W: f64 = 32.0;
/// Width of a divider hairline.
pub const HAIRLINE: f64 = 1.0;
/// The card's body font size in points: bubbles and footer labels both use it.
pub const BODY_FONT_PT: f64 = 12.0;

/// What a cell of the footer is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Cell { Prev, Next, Label, Option(usize), Back, Input, Apply }

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Placed { pub cell: Cell, pub x: f64, pub w: f64 }

#[derive(Clone, Debug, PartialEq, Default)]
pub struct Layout {
    pub cells: Vec<Placed>,
    /// Left edge of each 1 px divider.
    pub dividers: Vec<f64>,
}

impl Layout {
    /// The cell under local x, if any.
    pub fn cell_at(&self, x: f64) -> Option<Cell> {
        self.cells.iter().find(|c| x >= c.x && x < c.x + c.w).map(|c| c.cell)
    }
}

/// Footer height: nothing without options, 31 points with one or more.
pub fn footer_height(options: usize) -> f64 { if options == 0 { 0.0 } else { FOOTER_H } }

/// The select footer: equal cells for one or two options, `[ ‹ | label n/N | › ]` for three or more.
pub fn select_layout(options: usize, width: f64) -> Layout {
    match options {
        0 => Layout::default(),
        1 => Layout { cells: vec![Placed { cell: Cell::Option(0), x: 0.0, w: width }], dividers: Vec::new() },
        2 => {
            let w = (width - HAIRLINE) / 2.0;
            Layout {
                cells: vec![Placed { cell: Cell::Option(0), x: 0.0, w }, Placed { cell: Cell::Option(1), x: w + HAIRLINE, w }],
                dividers: vec![w],
            }
        }
        _ => chevron_row(width, Cell::Prev, Cell::Label, Cell::Next),
    }
}

/// The type footer: `[ ‹ | text input | Apply ↵ ]`.
pub fn type_layout(width: f64) -> Layout { chevron_row(width, Cell::Back, Cell::Input, Cell::Apply) }

fn chevron_row(width: f64, left: Cell, mid: Cell, right: Cell) -> Layout {
    let edge = CHEVRON_W + HAIRLINE;
    Layout {
        cells: vec![
            Placed { cell: left, x: 0.0, w: CHEVRON_W },
            Placed { cell: mid, x: edge, w: width - 2.0 * edge },
            Placed { cell: right, x: width - CHEVRON_W, w: CHEVRON_W },
        ],
        dividers: vec![CHEVRON_W, width - edge],
    }
}

/// Rough count of body characters that fit in a cell `width` points wide, with 8 pt of padding each side.
pub fn char_budget(width: f64) -> usize { ((width - 16.0).max(0.0) / (BODY_FONT_PT * 0.56)).floor() as usize }

/// `Label n/N`, with the label cut to end in an ellipsis so the whole text stays within `max_chars`.
/// The counter is never cut.
pub fn label_with_counter(label: &str, index: usize, count: usize, max_chars: usize) -> String {
    let counter = format!("{}/{}", index + 1, count);
    let room = max_chars.saturating_sub(counter.chars().count() + 1);
    format!("{} {counter}", cut(label, room))
}

/// `text` cut to at most `max` characters, ending in an ellipsis when something was removed.
pub fn cut(text: &str, max: usize) -> String {
    if text.chars().count() <= max { return text.to_string(); }
    let kept: String = text.chars().take(max.saturating_sub(1)).collect();
    format!("{}\u{2026}", kept.trim_end())
}

/// The card's height: strip, thread and footer, capped at `max_h`, never under `floor` plus the footer.
pub fn card_height(strip: f64, content_h: f64, footer_h: f64, max_h: f64, floor: f64) -> f64 {
    (strip + content_h + footer_h).min(max_h).max(floor + footer_h)
}

/// The thread viewport's height: what the card leaves after the strip and the footer.
pub fn view_height(card_h: f64, strip: f64, footer_h: f64) -> f64 { (card_h - strip - footer_h).max(0.0) }

/// The one-line message bar's height.
pub const COMPOSER_H: f64 = 40.0;
pub const CHIPS_H: f64 = 34.0;
pub const BTN_SIZE: f64 = 28.0;
/// Gap from the bar's bottom and right edges to the buttons, and between the two buttons.
const BTN_GAP: f64 = 6.0;
/// Gap from the bar's left edge to the text, and from the text to the mic.
const TEXT_LEFT: f64 = 15.0;
const TEXT_RIGHT: f64 = 8.0;
/// How far the text moves right while dictating, to make room for the waves at the line's start.
pub const WAVE_INDENT: f64 = 30.0;
/// The text row's height with one line; each further line adds one line height.
pub const ROW_H: f64 = 40.0;
/// The box grows up to this many lines; past it the text scrolls inside the box.
pub const MAX_LINES: usize = 5;

/// True once the text is past the box's last line: only then the scroll bar exists.
pub fn needs_scroll(lines: usize) -> bool { lines > MAX_LINES }

/// How much taller than one line the text row is for `lines` lines of `line_h` points.
pub fn text_grow(lines: usize, line_h: f64) -> f64 { (lines.clamp(1, MAX_LINES) - 1) as f64 * line_h.max(0.0) }

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ComposerHit { Chip(usize), Prev, Next, Input, Mic, Send, None }

#[derive(Clone, Debug, PartialEq)]
pub struct ComposerLayout {
    pub box_rect: (f64, f64, f64, f64),
    pub input_rect: (f64, f64, f64, f64),
    pub mic_rect: (f64, f64, f64, f64),
    pub send_rect: (f64, f64, f64, f64),
    pub wave_rect: (f64, f64, f64, f64),
    pub chips: Vec<(usize, (f64, f64, f64, f64))>,
    /// The `‹` and `›` cells of the chevron row, when it replaces the separate chips.
    pub arrows: Option<((f64, f64, f64, f64), (f64, f64, f64, f64))>,
}

/// Height of the always-on composer (taller by `grow` for extra text lines) plus the
/// quick-reply chip row when options exist.
pub fn composer_height(options: usize, grow: f64) -> f64 {
    COMPOSER_H + grow + if options > 0 { CHIPS_H } else { 0.0 }
}

fn contains(r: (f64, f64, f64, f64), x: f64, y: f64) -> bool {
    x >= r.0 && x < r.0 + r.2 && y >= r.1 && y < r.1 + r.3
}

impl ComposerLayout {
    pub fn hit(&self, x: f64, y: f64) -> ComposerHit {
        if let Some((i, _)) = self.chips.iter().find(|(_, r)| contains(*r, x, y)) { return ComposerHit::Chip(*i); }
        if let Some((p, n)) = self.arrows { if contains(p, x, y) { return ComposerHit::Prev; } if contains(n, x, y) { return ComposerHit::Next; } }
        if contains(self.send_rect, x, y) { return ComposerHit::Send; }
        if contains(self.mic_rect, x, y) { return ComposerHit::Mic; }
        if contains(self.input_rect, x, y) || contains(self.box_rect, x, y) { return ComposerHit::Input; }
        ComposerHit::None
    }

    /// The text field's row: the whole input row, or past the waves while dictating.
    pub fn field_rect(&self, dictating: bool) -> (f64, f64, f64, f64) {
        let indent = if dictating { WAVE_INDENT } else { 0.0 };
        let r = self.input_rect;
        (r.0 + indent, r.1, (r.2 - indent).max(1.0), r.3)
    }

    /// True when a press lands on the text field itself (its lines, inset from the row's top and
    /// bottom as one line sits in `ROW_H`), so it goes straight to the field and macOS places the
    /// caret, selects and drags.
    pub fn on_field(&self, x: f64, y: f64, line_h: f64, dictating: bool) -> bool {
        contains(field_frame(self.field_rect(dictating), line_h), x, y)
    }
}

/// The text field inside its row: the row less a margin top and bottom, so one line sits
/// centered in a one-line row and more lines fill a grown row.
pub fn field_frame(row: (f64, f64, f64, f64), line_h: f64) -> (f64, f64, f64, f64) {
    let pad = if line_h > 0.0 { ((ROW_H - line_h) / 2.0).max(0.0) } else { 0.0 };
    (row.0, row.1 + pad, row.2, (row.3 - 2.0 * pad).max(1.0))
}

/// True when the pointer over `hit` shows the hand: only the chips, send and mic are buttons.
pub fn wants_hand(hit: &ComposerHit) -> bool {
    matches!(hit, ComposerHit::Chip(_) | ComposerHit::Prev | ComposerHit::Next | ComposerHit::Send | ComposerHit::Mic)
}

/// How far the input box starts from its resting place in the window's y-up space, so it
/// slides with the card. The card layers are y-down, so the sign is the negated card rise.
/// None when the card is not entering: a box opened on a card already showing never slides.
pub fn field_rise(entering: bool, card_above: bool, rise: f64) -> Option<f64> {
    entering.then(|| if card_above { -rise } else { rise })
}

/// Geometry for the T3-style always-on composer card and optional quick-reply chips. `grow` is
/// the extra height for text lines past the first (`text_grow`): the box and text row get taller
/// and the buttons move down with the box's bottom.
pub fn composer_layout(width: f64, labels: &[&str], grow: f64) -> ComposerLayout { composer_layout_for(width, labels, grow, 0) }

/// `composer_layout` for a footer whose current option is `current`: a long list shows only that
/// option, as one chip with its counter (see `app_discovery`).
pub fn composer_layout_for(width: f64, labels: &[&str], grow: f64, current: usize) -> ComposerLayout {
    let chips_h = if labels.is_empty() { 0.0 } else { CHIPS_H };
    let mut chips = Vec::new();
    let side = crate::corner_column::SIDE;
    let mut cx = side;
    let mut arrows = None;
    if super::app_discovery::chevron_row::wanted(labels, width) {
        let row = super::app_discovery::chevron_row::row(width, current.min(labels.len() - 1));
        chips.push(row.chip);
        arrows = Some((row.prev, row.next));
    } else { for (i, label) in labels.iter().enumerate() {
        let w = super::app_discovery::chevron_row::chip_w(label);
        if cx + w > width - side { break; }
        chips.push((i, (cx, 2.0, w, 24.0)));
        cx += w + 6.0;
    } }
    let box_rect = (side, chips_h, (width - 2.0 * side).max(40.0), COMPOSER_H + grow);
    let bar_y = chips_h + box_rect.3 - BTN_GAP - BTN_SIZE;
    let send_x = box_rect.0 + box_rect.2 - BTN_GAP - BTN_SIZE;
    let mic_x = send_x - BTN_GAP - BTN_SIZE;
    let text_x = box_rect.0 + TEXT_LEFT;
    let input_rect = (text_x, chips_h, (mic_x - TEXT_RIGHT - text_x).max(20.0), ROW_H + grow);
    let send_rect = (send_x, bar_y, BTN_SIZE, BTN_SIZE);
    let mic_rect = (mic_x, bar_y, BTN_SIZE, BTN_SIZE);
    // The dictation waves sit at the start of the text line, top left, where "Listening..." shows.
    let wave_rect = (input_rect.0, input_rect.1 + (ROW_H - 16.0) / 2.0, WAVE_INDENT - 6.0, 16.0);
    ComposerLayout { box_rect, input_rect, mic_rect, send_rect, wave_rect, chips, arrows }
}

#[cfg(test)]
mod tests {
    use super::*;

    const W: f64 = 348.0;
    const STRIP: f64 = 30.0;

    /// AC-001: "footer height is zero with no options and 31 with any"
    #[test]
    fn footer_height_is_zero_with_no_options_and_31_with_any() {
        assert_eq!(footer_height(0), 0.0);
        for n in [1, 2, 3, 12] { assert_eq!(footer_height(n), 31.0, "{n} options"); }
        let (plain, with) = (card_height(STRIP, 100.0, 0.0, 600.0, 60.0), card_height(STRIP, 100.0, 31.0, 600.0, 60.0));
        assert_eq!(with, plain + 31.0, "the card grows by the footer");
        assert_eq!(view_height(with, STRIP, 31.0), view_height(plain, STRIP, 0.0), "the thread keeps its room");
        assert_eq!(STRIP + view_height(with, STRIP, 31.0), with - 31.0, "the viewport ends where the footer starts");
        println!("footer height is zero with no options and 31 with any: ok");
    }

    /// AC-002: "one or two options split the width evenly with a hairline"
    #[test]
    fn one_or_two_options_split_the_width_evenly_with_a_hairline() {
        let one = select_layout(1, W);
        assert_eq!(one.cells, vec![Placed { cell: Cell::Option(0), x: 0.0, w: W }]);
        assert!(one.dividers.is_empty());
        let two = select_layout(2, W);
        assert_eq!(two.cells[0].w, two.cells[1].w, "equal cells");
        assert_eq!(two.dividers.len(), 1);
        assert_eq!(two.cells[0].x + two.cells[0].w, two.dividers[0], "the hairline follows the first cell");
        assert_eq!(two.dividers[0] + HAIRLINE, two.cells[1].x, "the hairline is 1 px wide");
        assert_eq!(two.cells[1].x + two.cells[1].w, W, "the cells fill the width");
        println!("one or two options split the width evenly with a hairline: ok");
    }

    /// AC-003: "three or more options show chevrons a label and a counter"
    #[test]
    fn three_or_more_options_show_chevrons_a_label_and_a_counter() {
        for n in [3, 4, 12] {
            let l = select_layout(n, W);
            let cells: Vec<Cell> = l.cells.iter().map(|c| c.cell).collect();
            assert_eq!(cells, vec![Cell::Prev, Cell::Label, Cell::Next]);
            assert_eq!((l.cells[0].w, l.cells[2].w), (32.0, 32.0), "chevron cells are 32 px");
            assert_eq!(l.dividers, vec![32.0, W - 33.0], "dividers are 1 px");
            assert_eq!(l.cells[1].x, 33.0);
            assert_eq!(l.cells[1].x + l.cells[1].w, W - 33.0);
            assert_eq!(l.cell_at(10.0), Some(Cell::Prev));
            assert_eq!(l.cell_at(W - 1.0), Some(Cell::Next));
        }
        // The counter is always visible: the label gives way to it, ending in an ellipsis.
        let long = "A very long label that cannot fit in the middle cell at all";
        let shown = label_with_counter(long, 1, 4, 20);
        assert!(shown.ends_with("2/4"), "{shown}");
        assert!(shown.contains('\u{2026}') && shown.chars().count() <= 20, "{shown}");
        assert_eq!(label_with_counter("Short", 0, 3, 40), "Short 1/3");
        let typing = type_layout(W);
        assert_eq!(typing.cells.iter().map(|c| c.cell).collect::<Vec<_>>(), vec![Cell::Back, Cell::Input, Cell::Apply]);
        println!("three or more options show chevrons a label and a counter: ok");
    }

    /// Only the mic, send and chip buttons ask for the hand cursor, not the text box.
    #[test]
    fn only_the_buttons_ask_for_the_hand_cursor() {
        let l = composer_layout(W, &["Yes", "No"], 0.0);
        let at = |r: (f64, f64, f64, f64)| l.hit(r.0 + r.2 / 2.0, r.1 + r.3 / 2.0);
        assert!(wants_hand(&at(l.send_rect)) && wants_hand(&at(l.mic_rect)));
        assert!(wants_hand(&at(l.chips[0].1)));
        assert!(!wants_hand(&at(l.input_rect)), "the text box shows the I-beam");
        assert!(!wants_hand(&l.hit(1.0, 1000.0)));
    }

    /// While dictating, the waves sit top left on the text line and the field moves past them.
    #[test]
    fn the_waves_sit_top_left_and_the_field_moves_past_them() {
        let l = composer_layout(W, &[], 0.0);
        assert_eq!(l.field_rect(false), l.input_rect, "at rest the field fills its row");
        let (w, f) = (l.wave_rect, l.field_rect(true));
        assert!(w.1 >= l.input_rect.1 && w.1 + w.3 <= l.input_rect.1 + l.input_rect.3, "the waves are on the text line");
        assert!(w.0 + w.2 <= l.mic_rect.0, "the waves stay left of the buttons");
        assert!(w.0 + w.2 <= f.0 && f.0 + f.2 == l.input_rect.0 + l.input_rect.2, "the field starts past the waves");
    }

    /// Only a press on the text line itself goes to the field; the rest of the box is ours.
    #[test]
    fn a_press_on_the_text_line_goes_to_the_field() {
        let l = composer_layout(W, &[], 0.0);
        let r = l.input_rect;
        let mid = r.1 + r.3 / 2.0;
        assert!(l.on_field(r.0 + 40.0, mid, 17.0, false));
        assert!(!l.on_field(r.0 + 40.0, r.1 + 1.0, 17.0, false), "the row's top margin is not the field");
        assert!(!l.on_field(r.0 + 10.0, mid, 17.0, true), "the waves are not the field");
        assert!(!l.on_field(l.box_rect.0 + 14.0, l.mic_rect.1 + 10.0, 17.0, false), "the box's bottom left is not the field");
        assert!(!l.on_field(l.mic_rect.0 + 16.0, l.mic_rect.1 + 16.0, 17.0, false));
    }

    /// The box slides only with an entering card, and the opposite way to the y-down card.
    #[test]
    fn the_box_slides_only_with_an_entering_card() {
        assert_eq!(field_rise(false, true, 32.0), None, "a first open on a showing card adds no slide");
        assert_eq!(field_rise(true, true, 32.0), Some(-32.0), "card above: card starts 32 low, so the box starts 32 low in y-up");
        assert_eq!(field_rise(true, false, 32.0), Some(32.0));
    }

    /// AC-018: "the footer stays visible at the smallest and largest card"
    #[test]
    fn the_footer_stays_visible_at_the_smallest_and_largest_card() {
        // Smallest: an empty thread still leaves the footer inside the card.
        let small = card_height(STRIP, 0.0, FOOTER_H, 600.0, 60.0);
        assert!(small >= 60.0 + FOOTER_H, "{small}");
        assert!(small - FOOTER_H >= STRIP, "the footer never overlaps the strip");
        assert!(view_height(small, STRIP, FOOTER_H) >= 60.0 - STRIP);
        // Largest: a huge thread is cut to the cap, and the footer still has its 31 points.
        for cap in [120.0, 300.0, 900.0] {
            let big = card_height(STRIP, 50_000.0, FOOTER_H, cap, 60.0);
            assert_eq!(big, cap.max(60.0 + FOOTER_H));
            assert!(big - FOOTER_H >= STRIP, "{cap}: the footer sits under the strip");
            assert!(view_height(big, STRIP, FOOTER_H) > 0.0, "{cap}: the thread keeps a viewport");
        }
        // The labels use the card's body font size.
        assert_eq!(BODY_FONT_PT, 12.0);
        println!("the footer stays visible at the smallest and largest card: ok");
    }
}
