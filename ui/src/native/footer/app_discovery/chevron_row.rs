//! The chevron row in the real composer layout: `‹`, the counted chip, `›`, and when it shows.

use super::CHIP_ROWS;
use crate::native::footer::layout::ComposerHit;
use crate::native::footer::mode::FooterState;

type Rect = (f64, f64, f64, f64);

/// Width of one chevron cell.
pub const ARROW_W: f64 = 28.0;
use crate::corner_column::SIDE;
const GAP: f64 = 6.0;

/// Width of the separate chip for `label`.
pub fn chip_w(label: &str) -> f64 { (label.chars().count() as f64 * 6.8 + 22.0).clamp(56.0, 180.0) }

/// True when every chip fits in one row at `width`.
pub fn all_fit(labels: &[&str], width: f64) -> bool {
    let total: f64 = labels.iter().map(|l| chip_w(l) + GAP).sum();
    SIDE + total - GAP <= width - SIDE
}

/// True when the chevron row replaces the separate chips: a long list, or 3 or 4 options that do not fit.
pub fn wanted(labels: &[&str], width: f64) -> bool {
    labels.len() > CHIP_ROWS || (labels.len() >= 3 && !all_fit(labels, width))
}

/// The three cells at `width`: the chip for option `current` comes first, and both chevrons sit
/// side by side at the right end.
pub struct Row { pub prev: Rect, pub chip: (usize, Rect), pub next: Rect }

pub fn row(width: f64, current: usize) -> Row {
    let inner = (width - 2.0 * SIDE).max(2.0 * ARROW_W + 56.0);
    Row {
        chip: (current, (SIDE, 2.0, inner - 2.0 * ARROW_W - GAP, 24.0)),
        prev: (SIDE + inner - 2.0 * ARROW_W, 2.0, ARROW_W, 24.0),
        next: (SIDE + inner - ARROW_W, 2.0, ARROW_W, 24.0),
    }
}

/// A click on a chevron cell: steps the footer's counter back or on, wrapping at both ends.
/// False when `hit` is not a chevron or the footer cannot move (one option, or the type box is open).
pub fn on_hit(state: &mut FooterState, hit: &ComposerHit) -> bool {
    match hit {
        ComposerHit::Prev => state.cycle(-1),
        ComposerHit::Next => state.cycle(1),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native::footer::app_discovery::{chip_text, route_key};
    use crate::native::footer::layout::{composer_layout_for, wants_hand, ComposerLayout};
    use crate::native::footer::mode::Action;
    use serde_json::json;

    fn footer(labels: &[&str]) -> FooterState {
        let options: Vec<_> = labels.iter().enumerate().map(|(i, l)| json!({"id": format!("o{i}"), "label": l, "mode": "select"})).collect();
        let mut s = FooterState::default();
        s.on_reply(&json!({"footer": {"node": "ask_term", "options": options}}));
        s
    }

    fn lay(s: &FooterState, width: f64) -> ComposerLayout {
        let labels: Vec<&str> = s.options().iter().map(|o| o.label.as_str()).collect();
        composer_layout_for(width, &labels, 0.0, s.index)
    }

    fn mid(r: Rect) -> (f64, f64) { (r.0 + r.2 / 2.0, r.1 + r.3 / 2.0) }

    /// The press at the middle of `r`, as `footer_click` handles it.
    fn press(s: &mut FooterState, width: f64, r: Rect) -> Option<String> {
        let hit = lay(s, width).hit(mid(r).0, mid(r).1);
        if on_hit(s, &hit) { return None; }
        match hit { ComposerHit::Chip(i) => match s.activate(i) { Action::Send(line) => Some(line), _ => None }, _ => None }
    }

    const TERMS: [&str; 6] = ["Rule", "Target", "Schedule", "Seal", "Pack", "Pass"];

    /// AC-010: "a long list shows clickable chevrons around the current chip"
    #[test]
    fn a_long_list_shows_clickable_chevrons_around_the_current_chip() {
        for width in [280.0, 348.0, 600.0] {
            let mut s = footer(&TERMS);
            let l = lay(&s, width);
            let (prev, next) = l.arrows.expect("a long list draws its chevrons");
            assert_eq!(l.chips.len(), 1, "{width}: one chip between the chevrons");
            let chip = l.chips[0].1;
            assert!(chip.0 + chip.2 <= prev.0 && prev.0 + prev.2 <= next.0 && next.0 + next.2 <= width, "{width}: chip ‹ › in order inside the card");
            let labels: Vec<&str> = TERMS.to_vec();
            assert_eq!(chip_text(&labels, 0, width), "Rule 1/6");
            assert!(wants_hand(&l.hit(mid(prev).0, mid(prev).1)) && wants_hand(&l.hit(mid(next).0, mid(next).1)), "the chevrons show the hand");
            // Back from 1/6 goes to 6/6; on goes to 1/6 again.
            assert_eq!(press(&mut s, width, prev), None);
            assert_eq!(s.index, 5, "{width}: 1/6 back goes to 6/6");
            assert_eq!(chip_text(&labels, s.index, width), "Pass 6/6");
            assert_eq!(press(&mut s, width, next), None);
            assert_eq!(s.index, 0);
            assert_eq!(press(&mut s, width, next), None);
            // The chip shows Target 2/6 and picks it.
            assert_eq!((s.index, chip_text(&labels, s.index, width).as_str()), (1, "Target 2/6"));
            let chip = lay(&s, width).chips[0].1;
            let line = press(&mut s, width, chip).expect("the chip picks the option it shows");
            assert_eq!(line, r#"{"action":"footer_pick","node":"ask_term","id":"o1"}"#);
        }
        // Exactly 5 is the smallest long list; 122 wraps both ways.
        assert!(lay(&footer(&["a", "b", "c", "d", "e"]), 348.0).arrows.is_some());
        let names: Vec<String> = (1..=122).map(|n| format!("App {n}")).collect();
        let mut big = footer(&names.iter().map(String::as_str).collect::<Vec<_>>());
        big.index = 121;
        assert!(on_hit(&mut big, &ComposerHit::Next) && big.index == 0, "122/122 forward is 1/122");
        assert!(on_hit(&mut big, &ComposerHit::Prev) && big.index == 121, "1/122 back is 122/122");
        println!("a long list shows clickable chevrons around the current chip: ok");
    }

    /// AC-008: the answer comes first and both arrows sit together at the right end.
    #[test]
    fn both_arrows_sit_together_at_the_right_end() {
        for width in [280.0, 348.0, 600.0] {
            let r = row(width, 2);
            let chip = r.chip.1;
            assert_eq!(chip.0, SIDE, "{width}: the chip starts at the left edge of the row");
            assert_eq!(r.prev.0 + r.prev.2, r.next.0, "{width}: the arrows touch");
            assert_eq!(r.next.0 + r.next.2, width - SIDE, "{width}: the arrows end at the right end");
            assert!(chip.0 + chip.2 + GAP <= r.prev.0 && chip.0 + chip.2 < r.prev.0, "{width}: the chip leaves a gap before the arrows");
            assert_eq!(chip.2, width - 2.0 * SIDE - 2.0 * ARROW_W - GAP, "{width}: the chip takes the rest");
        }
    }

    /// AC-011: "chips that do not fit switch to chevrons and none are dropped"
    #[test]
    fn chips_that_do_not_fit_switch_to_chevrons_and_none_are_dropped() {
        let long = ["Show me what a target is", "Explain how a schedule works", "What is a seal and why", "Tell me about packs"];
        for width in [280.0, 600.0] {
            for count in [3, 4] {
                let mut s = footer(&long[..count]);
                let l = lay(&s, width);
                let mut reached = vec![false; count];
                if l.arrows.is_none() {
                    assert_eq!(l.chips.len(), count, "{width}/{count}: separate chips show every option");
                    l.chips.iter().for_each(|(i, _)| reached[*i] = true);
                } else {
                    for _ in 0..count {
                        let chip = lay(&s, width).chips[0].0;
                        reached[chip] = true;
                        assert!(on_hit(&mut s, &ComposerHit::Next));
                    }
                }
                assert!(reached.iter().all(|r| *r), "{width}/{count}: an option cannot be reached: {reached:?}");
            }
        }
        // The long labels cannot sit as chips at 280; short ones do, and one or two options stay plain.
        assert!(lay(&footer(&long[..3]), 280.0).arrows.is_some());
        assert!(lay(&footer(&["Yes", "No", "Maybe"]), 600.0).arrows.is_none());
        assert_eq!(lay(&footer(&["Yes", "No", "Maybe"]), 600.0).chips.len(), 3);
        for count in [1, 2] {
            let l = lay(&footer(&long[..count]), 600.0);
            assert!(l.arrows.is_none() && l.chips.len() == count, "{count} options stay plain chips");
        }
        println!("chips that do not fit switch to chevrons and none are dropped: ok");
    }

    /// AC-012: "keys wheel and chevrons move the same counter"
    #[test]
    fn keys_wheel_and_chevrons_move_the_same_counter() {
        let mut s = footer(&TERMS);
        let shown = |s: &FooterState| lay(s, 348.0).chips[0].0;
        assert!(route_key(&mut s, 124, None, true) && s.index == 1, "the right arrow steps on");
        assert_eq!(shown(&s), 1);
        assert!(on_hit(&mut s, &ComposerHit::Next) && s.index == 2, "the chevron continues from the key's place");
        assert!(s.wheel(-30.0, false) && s.index == 3, "a wheel notch moves the same counter");
        assert!(on_hit(&mut s, &ComposerHit::Prev) && s.index == 2);
        assert!(route_key(&mut s, 35, Some('p'), true) && s.index == 4, "a letter jumps to the first P after the current one");
        assert!(route_key(&mut s, 123, None, true) && s.index == 3);
        // Two quick clicks before a frame is drawn move two steps.
        assert!(on_hit(&mut s, &ComposerHit::Next) && on_hit(&mut s, &ComposerHit::Next) && s.index == 5);
        // A click on the chip picks the option the last key left showing.
        assert!(route_key(&mut s, 124, None, true) && s.index == 0);
        let l = lay(&s, 348.0);
        assert_eq!(l.hit(mid(l.chips[0].1).0, mid(l.chips[0].1).1), ComposerHit::Chip(0));
        let line = press(&mut s, 348.0, l.chips[0].1).unwrap();
        assert!(line.contains(r#""id":"o0""#), "{line}");
        // The chevrons do nothing while the type box is open, like the keys.
        let mut typing = footer(&TERMS);
        typing.typing = Some(0);
        assert!(!on_hit(&mut typing, &ComposerHit::Next) && typing.index == 0);
        println!("keys wheel and chevrons move the same counter: ok");
    }
}
