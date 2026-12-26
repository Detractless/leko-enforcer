//! The Rules Viewer card: a list of 32 px rows (a name, a lock when sealed, a switch and a small
//! arrow), with a search box over it from seven rules up, and the slide that swaps the list for
//! one rule's page. The list scrolls inside its own clipped viewport; its pieces and hits are
//! list-local. The card ends where its content ends.

use super::detail_slide::page;
use super::Viewer;
use crate::native::inline_rules::card_shell::inner_scroll::ListSpec;
use crate::native::inline_rules::card_shell::names_list::{self, Names};
use crate::native::inline_rules::card_shell::search_box::{self, SEARCH_H};
use crate::native::inline_rules::card_shell::shell_layout::{compose, IconKind, Measure, Paint, Piece, Scene, BODY_PT, CARD_RADII, CARD_W, PAD_L, PAD_R, PAD_T, PROMPT_PT};
use crate::native::inline_rules::Hit;

pub const ROW_H: f64 = 32.0;
/// Five and a half rows show; the half row says there is more to scroll to.
pub const LIST_MAX_H: f64 = 176.0;
/// The search box shows from this many rules up: with fewer, every rule is in sight.
pub const SEARCH_FROM: usize = 7;
/// What the empty search box says.
pub const SEARCH_WORDS: &str = "Search rules";

/// The toggle switch of one row at (x, y): a 30x17 track and a round knob.
pub fn toggle(on: bool, sealed: bool, x: f64, y: f64, pieces: &mut Vec<Piece>) {
    let opacity = if sealed { 0.6 } else { 1.0 };
    let (track, stroke) = if on { (Paint::Ink, Paint::Ink) } else { (Paint::Hover, Paint::CloseBorder) };
    pieces.push(Piece::Box { r: (x, y, 30.0, 17.0), radii: [8.5; 4], fill: track, stroke, opacity, name: "toggle-track" });
    let (kx, knob) = if on { (x + 15.5, Paint::Fill) } else { (x + 1.5, Paint::Muted) };
    pieces.push(Piece::Box { r: (kx, y + 2.0, 13.0, 13.0), radii: [6.5; 4], fill: knob, stroke: Paint::Clear, opacity, name: "toggle-knob" });
}

/// The rows of the rules in `shown`: flat, none of them boxed. The whole row opens its rule's
/// page; only the switch on it does something else. A long name is cut to its row.
fn list(m: Measure, viewer: &Viewer, shown: &[usize]) -> ListSpec {
    let n = shown.len();
    let view_h = (n as f64 * ROW_H).min(LIST_MAX_H);
    let mut spec = ListSpec { view: (8.0, 0.0, CARD_W - 16.0, view_h), content_h: n as f64 * ROW_H, ..ListSpec::default() };
    let w = spec.view.2;
    for (k, &i) in shown.iter().enumerate() {
        let (row, y) = (&viewer.rows[i], k as f64 * ROW_H);
        let tx = w - 56.0;
        let name_w = tx - 8.0 - 10.0 - if row.sealed { 17.0 } else { 0.0 };
        let th = m(&row.name, BODY_PT, 1.0e4).1;
        spec.pieces.push(Piece::Text { r: (10.0, y + (ROW_H - th) / 2.0, name_w, th), text: row.name.clone(), pt: BODY_PT, paint: Paint::Ink, opacity: 1.0, right: false, wrap: false });
        if row.sealed { spec.pieces.push(Piece::Icon { kind: IconKind::Padlock, r: (tx - 17.0, y + 10.5, 11.0, 11.0), paint: Paint::Muted, opacity: 1.0 }); }
        toggle(row.enabled, row.sealed, tx, y + (ROW_H - 17.0) / 2.0, &mut spec.pieces);
        spec.pieces.push(Piece::Icon { kind: IconKind::Forward, r: (w - 20.0, y + 10.0, 12.0, 12.0), paint: Paint::Muted, opacity: 1.0 });
        // The switch comes first: the first area under a click wins.
        spec.hits.push(((tx - 4.0, y, 38.0, ROW_H), Hit::Toggle(i)));
        spec.hits.push(((0.0, y, w, ROW_H), Hit::Row(i)));
    }
    spec
}

/// The list under the card's first line, filtered by `query`. The search box and its hairline
/// are there from seven rules up, and while a search is typed.
pub fn body(m: Measure, viewer: &Viewer, query: &str, searching: bool) -> Scene {
    let (mut out, mut top) = (Scene::default(), 0.0);
    if viewer.rows.len() >= SEARCH_FROM || searching || !query.is_empty() {
        search_box::draw(m, &mut out, (PAD_L, PAD_T, CARD_W - PAD_L - PAD_R), query, SEARCH_WORDS, searching);
        out.line((0.0, PAD_T + SEARCH_H + PAD_T, CARD_W, 1.0), Paint::Hairline);
        top = PAD_T + SEARCH_H + PAD_T + 1.0;
    }
    let shown = viewer.visible(query);
    let mut spec = list(m, viewer, &shown);
    spec.view.1 = top + 8.0;
    // With no rule in the list, the empty state takes one row's place.
    out.h = top + 8.0 + if shown.is_empty() { ROW_H } else { spec.view.3 } + 8.0;
    if shown.is_empty() {
        let th = m("No rules match", BODY_PT, 1.0e4).1;
        out.text((18.0, top + 8.0 + (ROW_H - th) / 2.0, CARD_W - 36.0, th), "No rules match", BODY_PT, Paint::Muted, 1.0, false, false);
    } else {
        out.list = Some(spec);
    }
    out
}

/// `spec` moved `dx` sideways and cut at the card's edges, with nothing on it to tap.
fn slid(mut spec: ListSpec, dx: f64) -> ListSpec {
    let (from, to) = ((spec.view.0 + dx).max(0.0), (spec.view.0 + dx + spec.view.2).min(CARD_W));
    let inner = spec.view.0 + dx - from;
    spec.pieces = spec.pieces.iter().map(|piece| piece.shifted(inner, 0.0)).collect();
    (spec.view.0, spec.view.2, spec.hits) = (from, (to - from).max(0.0), Vec::new());
    spec
}

/// The whole card. At rest it is the list under the card's first line, or one rule's page from
/// the card's top edge (`names` in its place while the list of its target names is open). Between
/// the two, the list leaves to the left with the first line as the page comes in from the right,
/// in one area clipped at the card's edge: the card is then as tall as the taller of the two and
/// nothing on it can be tapped.
pub fn card(m: Measure, viewer: &Viewer, (query, searching): (&str, bool), prompt_h: f64, names: Option<&Names>) -> Scene {
    let rest = compose(prompt_h, body(m, viewer, query, searching));
    let Some(i) = viewer.page() else { return rest };
    let (p, mut sheet) = (viewer.slide.progress(), page(m, viewer, i));
    if let Some(names) = names { sheet = names_list::body(m, names, sheet.h); }
    let h = if p < 1.0 { rest.h.max(sheet.h) } else { sheet.h };
    let mut out = Scene { h, ..Scene::default() };
    out.boxed((0.0, 0.0, CARD_W, h), CARD_RADII, Paint::BotBubble, Paint::BotBorder, 1.0, "rule-card");
    if p >= 1.0 {
        out.pieces.extend(sheet.pieces);
        (out.hits, out.list) = (sheet.hits, sheet.list);
        return out;
    }
    let shift = (p * CARD_W).round();
    let mut clip = ListSpec { view: (0.0, 0.0, CARD_W, h), content_h: h, ..ListSpec::default() };
    let said = rest.prompt;
    clip.pieces.push(Piece::Text { r: (said.0 - shift, said.1, said.2, said.3), text: viewer.said.clone(), pt: PROMPT_PT, paint: Paint::Ink, opacity: 1.0, right: false, wrap: true });
    // The list card's own box stays put: only what is on it moves.
    clip.pieces.extend(rest.pieces.iter().skip(1).map(|piece| piece.shifted(-shift, 0.0)));
    clip.pieces.extend(sheet.pieces.iter().map(|piece| piece.shifted(CARD_W - shift, 0.0)));
    out.list = rest.list.map(|spec| slid(spec, -shift));
    out.moving = Some(clip);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native::inline_rules::card_shell::shell_layout::{fake, R};
    use crate::native::inline_rules::rules_viewer::Row;

    fn row(i: usize, name: &str, sealed: bool, on: bool) -> Row {
        Row { id: format!("rule-{i:03}"), name: name.into(), target: "Websites: youtube.com".into(), schedule: "Always On".into(), penalty: "Force Close".into(), seal: "None".into(), pass: "None".into(), description: "Keeps me off video during work hours.".into(), enabled: on, sealed, actions: vec![], names: Default::default() }
    }

    /// `n` rules, three at least: the second one sealed, off and with a name too long for its row.
    fn viewer(n: usize) -> Viewer {
        let mut rows = vec![row(1, "News", false, true), row(2, "A very long rule name that cannot fit in the list pane at all", true, false), row(3, "Video", false, true)];
        rows.extend((4..=n).map(|i| row(i, &format!("Rule {i}"), false, true)));
        Viewer { rows, selected: None, slide: Default::default(), note: String::new(), said: "You have 3 rules.".into() }
    }

    /// A tap on a row: the list and the first line leave to the left as the page comes in from
    /// the right, clipped at the card's edge, at the taller of the two heights.
    #[test]
    fn the_list_leaves_left_as_the_page_comes_in_at_the_taller_height() {
        let mut v = viewer(3);
        let list = card(&fake, &v, ("", false), 14.0, None);
        v.selected = Some("rule-003".into());
        v.slide.flip(false);
        assert_eq!(format!("{:?}", card(&fake, &v, ("", false), 14.0, None)), format!("{list:?}"), "nothing moves before the first picture");
        v.slide.step(0.0);
        v.slide.step(80.0);
        let mid = card(&fake, &v, ("", false), 14.0, None);
        v.slide.step(400.0);
        let last = card(&fake, &v, ("", false), 14.0, None);
        let area = mid.moving.as_ref().expect("an area that clips");
        assert_eq!(area.view, (0.0, 0.0, CARD_W, mid.h));
        assert_eq!(mid.h, list.h.max(last.h), "the taller of the two while it moves");
        let x_of = |word: &str| area.pieces.iter().find_map(|p| match p { Piece::Text { r, text, .. } | Piece::Strong { r, text, .. } if text.starts_with(word) => Some(r.0), _ => None }).unwrap_or(f64::NAN);
        assert!(x_of("You have 3 rules.") < PAD_L, "the first line leaves with the list");
        assert!(x_of("Video") > PAD_L + 22.0 && x_of("Schedule") < CARD_W, "the page comes in from the right");
        assert_eq!(mid.pieces.len(), 1, "only the card's box stays put");
        let rows = mid.list.as_ref().expect("the rows, still clipped");
        assert!(mid.hits.is_empty() && rows.hits.is_empty(), "nothing is tapped mid move");
        assert!(rows.view.0 == 0.0 && rows.view.2 < CARD_W - 16.0, "the rows are cut at the card's left edge");
        assert!(last.moving.is_none() && last.list.is_none() && last.prompt.3 == 0.0, "the page has the whole card");
        assert!(!last.pieces.iter().any(|p| matches!(p, Piece::Text { text, .. } if text == "You have 3 rules.")));
        assert!(matches!(last.pieces.first(), Some(Piece::Box { r, name: "rule-card", .. }) if r.3 == last.h));
    }

    /// The card ends where its content ends, and the list shows five and a half rows at most.
    #[test]
    fn the_card_ends_with_its_content_and_a_long_list_scrolls_inside() {
        let card_of = |n: usize| card(&fake, &viewer(n), ("", false), 14.0, None);
        let three = card_of(3);
        assert_eq!(three.h, 11.0 + 14.0 + 11.0 + 1.0 + 8.0 + 3.0 * ROW_H + 8.0, "three rules: no room left over");
        assert!(matches!(three.pieces.first(), Some(Piece::Box { name: "rule-card", .. })) && three.moving.is_none());
        let twelve = card_of(12);
        let spec = twelve.list.as_ref().unwrap();
        assert_eq!((spec.view.3, spec.content_h), (LIST_MAX_H, 12.0 * ROW_H));
        assert!(spec.max_offset() > 0.0 && twelve.h == card_of(40).h, "more rules scroll inside the same card");
        assert_eq!(spec.view.1 + spec.view.3 + 8.0, twelve.h, "the card ends 8 under the list");
        let inside = |r: R| r.0 >= -0.01 && r.0 + r.2 <= CARD_W + 0.01 && r.1 + r.3 <= twelve.h + 0.01;
        for piece in &twelve.pieces {
            if let Piece::Box { r, .. } | Piece::Line { r, .. } | Piece::Text { r, .. } | Piece::Icon { r, .. } = piece { assert!(inside(*r), "{r:?} leaves the card"); }
        }
        assert!(spec.hits.iter().all(|(r, _)| r.0 >= 0.0 && r.0 + r.2 <= spec.view.2), "rows and switches are inside the list");
    }

    /// The search box is there from seven rules up, and reads "Search rules".
    #[test]
    fn the_search_box_shows_only_from_seven_rules() {
        let search = |s: &Scene| s.pieces.iter().find_map(|p| match p { Piece::Box { r, radii, fill, name: "search-box", .. } => Some((r.2, r.3, radii[0], *fill)), _ => None });
        let words = |s: &Scene| s.pieces.iter().filter_map(|p| match p { Piece::Text { text, .. } => Some(text.clone()), _ => None }).collect::<Vec<_>>();
        let few = body(&fake, &viewer(6), "", false);
        assert!(search(&few).is_none() && words(&few).is_empty(), "six rules: only the list");
        assert_eq!(few.list.as_ref().unwrap().view.1, 8.0, "the list starts at the top");
        let many = body(&fake, &viewer(7), "", false);
        assert_eq!(search(&many), Some((320.0, 30.0, 8.0, Paint::SearchFill)));
        assert!(words(&many).contains(&"Search rules".to_string()), "{:?}", words(&many));
        assert_eq!(many.list.as_ref().unwrap().view.1, 53.0 + 8.0, "the list sits under the box and its line");
        let none = body(&fake, &viewer(7), "zzz", true);
        assert!(none.list.is_none() && words(&none).contains(&"No rules match".to_string()), "{:?}", words(&none));
        assert!(none.pieces.iter().any(|p| matches!(p, Piece::Icon { kind: IconKind::Caret, .. })), "the caret shows while searching");
        assert_eq!(none.h, 53.0 + 8.0 + ROW_H + 8.0, "the empty state takes one row");
    }

    /// The list: flat 32 px rows, each with its name, a lock when sealed, a switch and an arrow.
    #[test]
    fn rows_are_flat_32px_with_a_switch_and_an_arrow_and_none_is_boxed() {
        let scene = body(&fake, &viewer(3), "", false);
        let spec = scene.list.as_ref().expect("a list");
        assert_eq!((spec.view.2 + 16.0, spec.content_h), (348.0, 96.0));
        assert!(spec.hits.iter().filter(|(_, h)| matches!(h, Hit::Row(_))).all(|(r, _)| (r.0, r.2, r.3) == (0.0, spec.view.2, 32.0)), "the whole row opens the rule");
        assert!(!spec.pieces.iter().any(|p| matches!(p, Piece::Box { name, .. } if !name.starts_with("toggle"))), "no row is boxed");
        let icons = |which: IconKind| spec.pieces.iter().filter_map(|p| match p { Piece::Icon { kind, r, paint, .. } if *kind == which => Some((*r, *paint)), _ => None }).collect::<Vec<_>>();
        let (locks, arrows) = (icons(IconKind::Padlock), icons(IconKind::Forward));
        assert_eq!(locks.len(), 1, "only the sealed row shows a lock");
        let tracks: Vec<R> = spec.pieces.iter().filter_map(|p| match p { Piece::Box { r, name: "toggle-track", .. } => Some(*r), _ => None }).collect();
        assert!(tracks.len() == 3 && tracks.iter().all(|r| (r.2, r.3) == (30.0, 17.0)));
        assert_eq!(arrows.len(), 3, "every row has its arrow");
        assert!(arrows.iter().zip(&tracks).all(|((a, paint), t)| *paint == Paint::Muted && a.0 >= t.0 + t.2 + 4.0 && a.0 + a.2 <= spec.view.2), "a small gray arrow at the right end");
        let long = spec.pieces.iter().find_map(|p| match p { Piece::Text { r, text, wrap: false, .. } if text.starts_with("A very long") => Some(r.0 + r.2), _ => None }).expect("the long name, on one line");
        assert!(long <= locks[0].0.0, "a long name is cut before the lock");
        for (k, pair) in spec.hits.chunks(2).enumerate() {
            assert!(matches!(pair, [(t, Hit::Toggle(i)), (_, Hit::Row(j))] if *i == k && *j == k && t.0 <= tracks[k].0 && t.0 + t.2 >= tracks[k].0 + 30.0), "the switch is tapped before its row");
        }
    }
}
