//! The 30 px inline search box of the viewer and the picker. It is drawn, not typed into: the one
//! composer field takes the keys and its text is mirrored here, with a drawn caret while the
//! search is live and an x clear button once there is text.

use super::shell_layout::{IconKind, Measure, Paint, Scene, BODY_PT, R};
use crate::native::inline_rules::Hit;

pub const SEARCH_H: f64 = 30.0;

/// True when `name` holds every word of `query`, ignoring case. An empty query matches all.
pub fn matches(query: &str, name: &str) -> bool {
    let name = name.to_lowercase();
    query.to_lowercase().split_whitespace().all(|word| name.contains(word))
}

/// Draws the box at (x, y) with width `w`. Returns its rect.
pub fn draw(m: Measure, out: &mut Scene, (x, y, w): (f64, f64, f64), query: &str, placeholder: &str, searching: bool) -> R {
    let r = (x, y, w, SEARCH_H);
    out.boxed(r, [8.0; 4], Paint::SearchFill, if searching { Paint::ListenBorder } else { Paint::Border }, 1.0, "search-box");
    out.icon(IconKind::Search, (x + 10.0, y + 8.0, 14.0, 14.0), Paint::Muted, 1.0);
    let text_x = x + 32.0;
    let room = w - 32.0 - 30.0;
    let (shown, ink, pt) = if query.is_empty() { (placeholder, Paint::Muted, BODY_PT) } else { (query, Paint::Ink, BODY_PT) };
    let (tw, th) = m(shown, pt, 1.0e4);
    out.text((text_x, y + (SEARCH_H - th) / 2.0, room, th), shown, pt, ink, 1.0, false, false);
    if searching {
        let cx = if query.is_empty() { text_x } else { text_x + tw.min(room) + 1.0 };
        out.icon(IconKind::Caret, (cx, y + 8.0, 1.0, 14.0), Paint::Ink, 1.0);
    }
    if !query.is_empty() {
        let clear = (x + w - 28.0, y + 3.0, 24.0, 24.0);
        out.icon(IconKind::X, (clear.0 + 5.0, clear.1 + 5.0, 14.0, 14.0), Paint::Muted, 1.0);
        out.hits.push((clear, Hit::Clear));
    }
    out.hits.push((r, Hit::Search));
    r
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native::inline_rules::card_shell::shell_layout::fake;

    #[test]
    fn words_match_in_any_order_and_case() {
        assert!(matches("", "News"));
        assert!(matches("tube you", "YouTube Music"));
        assert!(!matches("tik", "News"));
    }

    #[test]
    fn clear_button_shows_only_with_text() {
        let mut s = Scene::default();
        draw(&fake, &mut s, (14.0, 11.0, 512.0), "", "Search 3 rules...", true);
        assert!(s.hits.iter().all(|(_, h)| *h != Hit::Clear));
        let mut t = Scene::default();
        draw(&fake, &mut t, (14.0, 11.0, 512.0), "you", "Search 3 rules...", true);
        assert_eq!(t.hits[0].1, Hit::Clear, "the clear button wins over the box");
        assert_eq!(t.hits[1], ((14.0, 11.0, 512.0, 30.0), Hit::Search));
    }
}
