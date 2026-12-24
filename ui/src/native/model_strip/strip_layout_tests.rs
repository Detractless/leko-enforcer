//! The footer geometry's tests, moved here from footer/layout.rs unchanged.

use crate::native::footer::layout::*;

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

#[test]
fn a_thread_that_draws_nothing_adds_no_height_to_the_column() {
    // Nothing drawn: the column is the footer alone, whatever the floor says.
    for footer in [76.0, 151.0, 240.0] {
        assert_eq!(column_height(6.0, 0.0, footer, 640.0, 60.0), footer, "{footer}");
        assert_eq!(view_height(footer, 6.0, footer), 0.0, "the thread has no room");
    }
    assert_eq!(column_height(6.0, 0.0, 700.0, 640.0, 60.0), 640.0, "still capped");
    // Anything drawn: the height it always had, the floor included.
    for content in [1.0, 43.0, 58.0, 300.0, 50_000.0] {
        assert_eq!(column_height(6.0, content, 76.0, 640.0, 60.0), card_height(6.0, content, 76.0, 640.0, 60.0), "{content}");
    }
    assert_eq!(column_height(6.0, 1.0, 76.0, 640.0, 60.0), 136.0, "a short thread keeps the floor");
    println!("a thread that draws nothing adds no height to the column: ok");
}
