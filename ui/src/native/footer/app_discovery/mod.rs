//! full-app-discovery: how the real footer shows and steps through a long option list (up to 512).
//! Up to `CHIP_ROWS` options sit as chips. Past that the chip row is one chip holding the current
//! option and its counter ("Slack 12/84"), the label gives way to the counter, and keys move the
//! current option: a letter jumps to the first option starting with it, arrows step by one.
//! `layout::composer_layout_for`, `footer_layers` and `footer_window::footer_code` call this.

use super::layout::{char_budget, label_with_counter};
use super::mode::FooterState;

/// The smallest and largest card width the footer is laid out for.
pub const SMALLEST_CARD_W: f64 = 240.0;
pub const LARGEST_CARD_W: f64 = 600.0;
/// How many options show as separate chips; more than this is a long list.
pub const CHIP_ROWS: usize = 4;
const SIDE: f64 = 16.0;

/// True when `count` options are too many for separate chips.
pub fn is_long(count: usize) -> bool { count > CHIP_ROWS }

/// The one chip of a long list: option `current`, the full card width less the side margins.
pub fn long_chip(width: f64, current: usize) -> (usize, (f64, f64, f64, f64)) {
    (current, (SIDE, 2.0, (width - 2.0 * SIDE).max(56.0), 24.0))
}

/// The chip's text, `Label n/N`: only the label is cut, so the counter is never cut.
pub fn chip_text(labels: &[&str], current: usize, width: f64) -> String {
    let label = labels.get(current).copied().unwrap_or("");
    label_with_counter(label, current, labels.len(), char_budget(long_chip(width, current).1 .2))
}

/// What a key press does to a long list. True when the footer used the key, so it never reaches
/// the text box. Nothing happens for a short list, while the type box is open (`typing`), or
/// once the box holds text. A letter jumps; left and up step back, right and down step on.
pub fn route_key(state: &mut FooterState, code: u16, letter: Option<char>, box_empty: bool) -> bool {
    if !is_long(state.count()) || state.is_typing() || !box_empty { return false; }
    match code {
        123 | 126 => state.cycle(-1),
        124 | 125 => state.cycle(1),
        _ => letter.is_some_and(|c| jump(state, c)),
    }
}

/// Jumps to the first option starting with `letter` (any case) after the current one, wrapping.
/// Does nothing, and returns false, while the type box is open or nothing matches.
pub fn jump(state: &mut FooterState, letter: char) -> bool {
    if state.typing.is_some() || !letter.is_alphanumeric() { return false; }
    let want = letter.to_lowercase().next().unwrap_or(letter);
    let hits: Vec<usize> = state
        .options()
        .iter()
        .enumerate()
        .filter(|(_, o)| o.label.chars().next().is_some_and(|c| c.to_lowercase().next() == Some(want)))
        .map(|(i, _)| i)
        .collect();
    let Some(&next) = hits.iter().find(|&&i| i > state.index).or(hits.first()) else { return false };
    state.index = next;
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native::footer::layout::{composer_layout_for, ComposerHit};
    use serde_json::json;

    fn footer(labels: &[String]) -> FooterState {
        let options: Vec<_> = labels.iter().enumerate().map(|(i, l)| json!({"id": format!("o{i}"), "label": l, "mode": "select"})).collect();
        let mut s = FooterState::default();
        s.on_reply(&json!({"footer": {"node": "pick_app", "options": options}}));
        s
    }

    fn names(list: &[&str]) -> Vec<String> { list.iter().map(|s| s.to_string()).collect() }

    /// AC-014: "a three digit option count keeps its counter at the smallest and largest card"
    #[test]
    fn a_three_digit_option_count_keeps_its_counter_at_the_smallest_and_largest_card() {
        let long = "An extraordinarily long application name that cannot possibly fit in one chip";
        let labels: Vec<String> = (0..84).map(|n| format!("{long} {n}")).collect();
        let state = footer(&labels);
        let shown: Vec<&str> = state.options().iter().map(|o| o.label.as_str()).collect();
        for width in [SMALLEST_CARD_W, LARGEST_CARD_W] {
            for index in [0, 11, 83] {
                // The real layout puts one chip, for the current option, inside the card.
                let lay = composer_layout_for(width, &shown, 0.0, index);
                assert_eq!(lay.chips.len(), 1, "{width}: one chip for a long list");
                let (at, r) = lay.chips[0];
                assert_eq!(at, index);
                assert!(r.0 >= 0.0 && r.0 + r.2 <= width, "{width}: the chip is inside the card");
                let (cx, cy) = (r.0 + r.2 / 2.0, r.1 + r.3 / 2.0);
                assert_eq!(lay.hit(cx, cy), ComposerHit::Chip(index));
                // The real chip text keeps the counter whole and cuts the label for it.
                let text = chip_text(&shown, index, width);
                assert!(text.ends_with(&format!("{}/84", index + 1)), "{width}: {text}");
                assert!(text.contains('\u{2026}'), "{width}: the label gave way: {text}");
                assert!(text.chars().count() <= char_budget(r.2), "{width}: {text}");
            }
        }
        // Four options or fewer keep their separate chips.
        assert_eq!(composer_layout_for(LARGEST_CARD_W, &["Yes", "No"], 0.0, 0).chips.len(), 2);
        println!("a three digit option count keeps its counter at the smallest and largest card: ok");
    }

    /// AC-015: "typing a letter jumps to the first option that starts with it"
    #[test]
    fn typing_a_letter_jumps_to_the_first_option_that_starts_with_it() {
        let mut s = footer(&names(&["Arc", "Books", "Bear", "Slack", "Spotify", "Type app name\u{2026}"]));
        let shown = |s: &FooterState| {
            let labels: Vec<&str> = s.options().iter().map(|o| o.label.as_str()).collect();
            composer_layout_for(348.0, &labels, 0.0, s.index).chips[0].0
        };
        // Key codes as the pill sees them: b is 11, s is 1, right arrow 124, left arrow 123.
        assert!(route_key(&mut s, 11, Some('b'), true));
        assert_eq!((s.index, shown(&s)), (1, 1), "the first B, and the chip follows");
        assert!(route_key(&mut s, 11, Some('B'), true));
        assert_eq!(s.index, 2, "the same letter again goes to the next B");
        assert!(route_key(&mut s, 11, Some('b'), true));
        assert_eq!(s.index, 1, "and wraps");
        // Arrows still move one option at a time.
        assert!(route_key(&mut s, 124, None, true) && s.index == 2);
        assert!(route_key(&mut s, 125, None, true) && s.index == 3);
        assert!(route_key(&mut s, 123, None, true) && s.index == 2);
        assert!(route_key(&mut s, 126, None, true) && s.index == 1);
        // A letter nothing starts with, or text already in the box, goes to the box.
        assert!(!route_key(&mut s, 6, Some('z'), true) && s.index == 1);
        assert!(!route_key(&mut s, 11, Some('b'), false) && s.index == 1, "the box has text");
        // While the type box is open nothing moves.
        s.typing = Some(5);
        for (code, letter) in [(11, Some('b')), (124, None), (123, None)] {
            assert!(!route_key(&mut s, code, letter, true));
        }
        assert_eq!(s.index, 1);
        // A short list is not a long list: its keys are the text box's.
        let mut short = footer(&names(&["Arc", "Books", "Bear"]));
        assert!(!route_key(&mut short, 11, Some('b'), true) && short.index == 0);
        println!("typing a letter jumps to the first option that starts with it: ok");
    }
}
