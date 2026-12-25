//! The Rules Viewer body: a full-width 30 px search, a hairline, a list with 32 px rows and
//! toggles, then a hairline and the inspector of the picked rule under it, all the card's width.
//! The list scrolls inside its own clipped viewport; its pieces and hits are list-local.

use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};

use super::{Row, Viewer};
use crate::native::inline_rules::card_shell::inner_scroll::ListSpec;
use crate::native::inline_rules::card_shell::search_box::{self, SEARCH_H};
use crate::native::inline_rules::card_shell::shell_layout::{kv_row, IconKind, Measure, Paint, Piece, Scene, BODY_PT, CARD_W, PAD_L, PAD_R, PAD_T, SMALL_PT};
use crate::native::inline_rules::card_shell::names_list::target_row;
use crate::native::inline_rules::Hit;

/// The list and the details under it are each as wide as the card.
pub const LIST_W: f64 = CARD_W;
pub const INSPECTOR_W: f64 = CARD_W;
pub const ROW_H: f64 = 32.0;
pub const LIST_MAX_H: f64 = 176.0;
const BTN: f64 = 26.0;

/// The toggle switch of one row at (x, y): a 30x17 track and a round knob.
fn toggle(on: bool, sealed: bool, x: f64, y: f64, pieces: &mut Vec<Piece>) {
    let opacity = if sealed { 0.6 } else { 1.0 };
    let (track, stroke) = if on { (Paint::Ink, Paint::Ink) } else { (Paint::Hover, Paint::CloseBorder) };
    pieces.push(Piece::Box { r: (x, y, 30.0, 17.0), radii: [8.5; 4], fill: track, stroke, opacity, name: "toggle-track" });
    let (kx, knob) = if on { (x + 15.5, Paint::Fill) } else { (x + 1.5, Paint::Muted) };
    pieces.push(Piece::Box { r: (kx, y + 2.0, 13.0, 13.0), radii: [6.5; 4], fill: knob, stroke: Paint::Clear, opacity, name: "toggle-knob" });
}

/// The state word of the inspector header.
pub fn state_word(enabled: bool, sealed: bool) -> &'static str {
    if sealed { "Sealed" } else if enabled { "On" } else { "Off" }
}

fn list(m: Measure, viewer: &Viewer, shown: &[usize], current: Option<usize>) -> ListSpec {
    let n = shown.len();
    let view_h = (n as f64 * ROW_H).min(LIST_MAX_H);
    let mut spec = ListSpec { view: (8.0, 0.0, LIST_W - 16.0, view_h), content_h: n as f64 * ROW_H, ..ListSpec::default() };
    let w = spec.view.2;
    for (k, &i) in shown.iter().enumerate() {
        let row = &viewer.rows[i];
        let y = k as f64 * ROW_H;
        if current == Some(i) { spec.pieces.push(Piece::Box { r: (0.0, y, w, ROW_H), radii: [7.0; 4], fill: Paint::UserBubble, stroke: Paint::ListenBorder, opacity: 1.0, name: "row-selected" }); }
        let tx = w - 30.0 - 8.0;
        let name_w = if row.sealed { tx - 6.0 - 11.0 - 6.0 - 10.0 } else { tx - 6.0 - 10.0 };
        let th = m(&row.name, BODY_PT, 1.0e4).1;
        spec.pieces.push(Piece::Text { r: (10.0, y + (ROW_H - th) / 2.0, name_w, th), text: row.name.clone(), pt: BODY_PT, paint: Paint::Ink, opacity: 1.0, right: false, wrap: false });
        if row.sealed { spec.pieces.push(Piece::Icon { kind: IconKind::Padlock, r: (tx - 6.0 - 11.0, y + 10.5, 11.0, 11.0), paint: Paint::Muted, opacity: 1.0 }); }
        toggle(row.enabled, row.sealed, tx, y + (ROW_H - 17.0) / 2.0, &mut spec.pieces);
        spec.hits.push(((tx - 4.0, y, 38.0, ROW_H), Hit::Toggle(i)));
        spec.hits.push(((0.0, y, w, ROW_H), Hit::Row(i)));
    }
    spec
}

/// The description view of `row` at the origin, and its height: the words wrap and are never cut.
/// A note about a damaged descriptions file is one small muted line under them.
fn description_view(m: Measure, row: &Row, note: &str, w: f64) -> (Scene, f64) {
    let (mut scene, mut h) = (Scene::default(), m(&row.description, BODY_PT, w).1);
    scene.text((0.0, 0.0, w, h), &row.description, BODY_PT, Paint::Ink, 1.0, false, true);
    if !note.is_empty() {
        let nh = m(note, SMALL_PT, w).1;
        scene.text((0.0, h + 6.0, w, nh), note, SMALL_PT, Paint::Muted, 1.0, false, true);
        h += 6.0 + nh;
    }
    (scene, h)
}

/// The height of the area under the header: the tallest view of any rule, at least four lines.
/// It is measured once for the words and width it was measured for, so a slide does not measure
/// every row of every rule again on each picture.
fn tallest(m: Measure, viewer: &Viewer, w: f64) -> f64 {
    let mut hasher = DefaultHasher::new();
    (w.to_bits(), &viewer.note).hash(&mut hasher);
    for r in &viewer.rows { (&r.description, &r.target, &r.schedule, &r.penalty, &r.seal, &r.pass, &r.names.list, &r.names.noun).hash(&mut hasher); }
    let key = hasher.finish();
    if let Some((_, tall)) = viewer.tall.get().filter(|(seen, _)| *seen == key) { return tall; }
    let floor = 4.0 * m("A", BODY_PT, 1.0e4).1;
    let tall = viewer.rows.iter().map(|r| description_view(m, r, &viewer.note, w).1.max(details_view(m, r, w).1)).fold(floor, f64::max);
    viewer.tall.set(Some((key, tall)));
    tall
}

/// The details view of `row` at the origin (the Target row with its count first), and its height.
fn details_view(m: Measure, row: &Row, w: f64) -> (Scene, f64) {
    let (mut scene, mut cy) = (Scene::default(), 0.0);
    cy += target_row(m, &mut scene, (0.0, cy, w), 64.0, &row.target, &row.names) + 8.0;
    for (label, value) in [("Schedule", &row.schedule), ("Penalty", &row.penalty), ("Seal", &row.seal), ("Pass", &row.pass)] {
        cy += kv_row(m, &mut scene, (0.0, cy, w), 64.0, label, value) + 8.0;
    }
    (scene, cy - 8.0)
}

/// The inspector of `row` at (x, y), card coordinates relative to the body: the header with its
/// three buttons, a hairline, then the description and the details side by side, slid by the
/// chevron. The area under the header is as tall as the tallest view of any rule (at least four
/// lines for the 200 characters of a description), so the card keeps one height. Returns its bottom.
fn inspector(m: Measure, out: &mut Scene, viewer: &Viewer, i: usize, (x, y): (f64, f64)) -> f64 {
    let row = &viewer.rows[i];
    let w = INSPECTOR_W - 2.0 * PAD_L;
    let head_w = w - 3.0 * BTN - 20.0;
    let head = format!("{} \u{b7} {}", row.name, state_word(row.enabled, row.sealed));
    let th = m(&head, BODY_PT, 1.0e4).1;
    out.text((x, y + (BTN - th) / 2.0, head_w, th), &head, BODY_PT, Paint::Ink, 1.0, false, false);
    let p = viewer.slide.progress();
    let chevron = if p >= 0.5 { IconKind::Back } else { IconKind::Forward };
    let buttons = [(chevron, x + w - 3.0 * BTN - 12.0, 1.0, Hit::Chevron(i)), (IconKind::Pencil, x + w - 2.0 * BTN - 6.0, 1.0, Hit::Pencil(i)), (IconKind::Trash, x + w - BTN, if row.sealed { 0.45 } else { 1.0 }, Hit::Trash(i))];
    for (kind, bx, opacity, hit) in buttons {
        out.boxed((bx, y, BTN, BTN), [7.0; 4], Paint::Clear, Paint::CloseBorder, opacity, "inspector-button");
        out.icon(kind, (bx + 6.0, y + 6.0, 14.0, 14.0), Paint::Ink, opacity);
        out.hits.push(((bx, y, BTN, BTN), hit));
    }
    out.line((0.0, y + BTN + 8.0, CARD_W, 1.0), Paint::Hairline);
    let top = y + BTN + 8.0 + 1.0 + 12.0;
    let tall = tallest(m, viewer, w);
    // The description leaves to the right as the details come in from the left. While they
    // move, both live in one clipped area as wide as the card, so nothing shows past its edge.
    let shift = (p * CARD_W).round();
    let moving = p > 0.0 && p < 1.0;
    let mut clip = ListSpec { view: (0.0, top, CARD_W, tall), content_h: tall, ..ListSpec::default() };
    let mut place = |scene: Scene, dx: f64, taps: bool| {
        let (ox, oy) = if moving { (x + dx, 0.0) } else { (x + dx, top) };
        let into = if moving { &mut clip.pieces } else { &mut out.pieces };
        into.extend(scene.pieces.iter().map(|piece| piece.shifted(ox, oy)));
        if taps { out.hits.extend(scene.hits.iter().map(|(r, hit)| ((r.0 + x + dx, r.1 + top, r.2, r.3), *hit))); }
    };
    if p < 1.0 { place(description_view(m, row, &viewer.note, w).0, shift, false); }
    if p > 0.0 { place(details_view(m, row, w).0, shift - CARD_W, viewer.slide.at_details()); }
    if moving { out.moving = Some(clip); }
    top + tall
}

/// The viewer body for `viewer` filtered by `query`.
pub fn body(m: Measure, viewer: &Viewer, query: &str, searching: bool) -> Scene {
    let mut out = Scene::default();
    let w = CARD_W - PAD_L - PAD_R;
    let placeholder = format!("Search {} rules...", viewer.rows.len());
    search_box::draw(m, &mut out, (PAD_L, PAD_T, w), query, &placeholder, searching);
    let top = PAD_T + SEARCH_H + PAD_T;
    out.line((0.0, top, CARD_W, 1.0), Paint::Hairline);
    let pane_y = top + 1.0;
    let shown = viewer.visible(query);
    let current = viewer.current(query);
    let mut spec = list(m, viewer, &shown, current);
    spec.view.1 = pane_y + 8.0;
    // The list takes the top of the card; with no rule in it, the empty state takes its place.
    let list_h = if shown.is_empty() { ROW_H } else { spec.view.3 };
    let list_bottom = pane_y + 8.0 + list_h + 8.0;
    if shown.is_empty() {
        let th = m("No rules match", BODY_PT, 1.0e4).1;
        out.text((8.0, pane_y + 8.0 + (ROW_H - th) / 2.0, LIST_W - 16.0, th), "No rules match", BODY_PT, Paint::Muted, 1.0, false, false);
    } else {
        out.list = Some(spec);
    }
    out.h = list_bottom;
    // The picked rule's details sit under the list, behind a hairline.
    if let Some(i) = current {
        out.line((0.0, list_bottom, CARD_W, 1.0), Paint::Hairline);
        out.h = inspector(m, &mut out, viewer, i, (PAD_L, list_bottom + 1.0 + PAD_L)) + PAD_L;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native::inline_rules::card_shell::shell_layout::fake;
    use crate::native::inline_rules::rules_viewer::Row;

    fn row(i: usize, name: &str, sealed: bool, on: bool) -> Row {
        Row { id: format!("rule-{i:03}"), name: name.into(), target: "Websites: youtube.com".into(), schedule: "Always On".into(), penalty: "Force Close".into(), seal: "None".into(), pass: "None".into(), description: "Keeps me off video during work hours.".into(), enabled: on, sealed, actions: vec![], names: Default::default() }
    }

    fn viewer() -> Viewer {
        Viewer { rows: vec![row(1, "News", false, true), row(2, "A very long rule name that cannot fit in the list pane at all", true, false), row(3, "Video", false, true)], selected: None, slide: Default::default(), note: String::new(), tall: Default::default() }
    }

    /// AC-001: the description is the first view, and the three buttons stay where they are.
    #[test]
    fn the_description_shows_first_and_edit_and_delete_never_move() {
        use crate::native::inline_rules::rules_viewer::detail_slide::pretend_reduce;
        pretend_reduce(false);
        let mut v = viewer();
        v.selected = Some("rule-003".into());
        v.rows[2].description = "x ".repeat(100);
        let words = |s: &Scene| s.pieces.iter().chain(s.moving.iter().flat_map(|a| a.pieces.iter())).filter_map(|p| match p { Piece::Text { text, .. } => Some(text.clone()), _ => None }).collect::<Vec<_>>();
        let buttons = |s: &Scene| s.hits.iter().filter(|(_, h)| matches!(h, Hit::Chevron(_) | Hit::Pencil(_) | Hit::Trash(_))).map(|(r, h)| (*r, *h)).collect::<Vec<_>>();
        let first = body(&fake, &v, "", false);
        assert!(words(&first).iter().any(|t| t.starts_with("x x")) && !words(&first).contains(&"Schedule".to_string()), "the description shows first");
        assert!(first.pieces.iter().any(|p| matches!(p, Piece::Icon { kind: IconKind::Forward, .. })), "the chevron points on to the details");
        let home = buttons(&first);
        assert_eq!(home.len(), 3);
        assert!(home.windows(2).all(|w| (w[1].0.0 - w[0].0.0 - 32.0).abs() < 0.01), "chevron, edit and delete are 32 apart");
        v.slide.flip(false);
        v.slide.step(0.0);
        v.slide.step(80.0);
        let mid = body(&fake, &v, "", false);
        v.slide.step(400.0);
        let last = body(&fake, &v, "", false);
        assert!(words(&last).contains(&"Schedule".to_string()) && last.pieces.iter().any(|p| matches!(p, Piece::Icon { kind: IconKind::Back, .. })));
        for scene in [&mid, &last] {
            assert_eq!(buttons(scene).iter().map(|b| (b.0, b.1)).collect::<Vec<_>>(), home, "the buttons never move");
            assert_eq!(scene.h, first.h, "one height");
        }
        v.selected = Some("rule-001".into());
        assert_eq!(body(&fake, &v, "", false).h, first.h, "one height for another rule");
        assert_eq!(buttons(&body(&fake, &v, "", false)).len(), 3);
    }

    fn texts(s: &Scene) -> Vec<(String, f64, crate::native::inline_rules::card_shell::shell_layout::R)> {
        s.pieces.iter().filter_map(|p| match p { Piece::Text { text, pt, r, .. } => Some((text.clone(), *pt, *r)), _ => None }).collect()
    }

    /// Review 3: a damaged-file note is one small muted line under the description, inside the same height.
    #[test]
    fn a_damaged_file_note_is_a_small_line_under_the_description_inside_the_same_height() {
        use crate::native::inline_rules::rules_viewer::detail_slide::pretend_reduce;
        pretend_reduce(false);
        let mut v = viewer();
        v.selected = Some("rule-003".into());
        let plain = body(&fake, &v, "", false);
        v.note = "The descriptions file was damaged and was left alone.".into();
        let noted = body(&fake, &v, "", false);
        let line = texts(&noted).into_iter().find(|(t, ..)| t.starts_with("The descriptions file")).expect("the note is drawn");
        let words = texts(&noted).into_iter().find(|(t, ..)| t.starts_with("Keeps me")).unwrap();
        assert!(line.1 < BODY_PT && line.2 .1 > words.2 .1 + words.2 .3, "smaller, and under the description");
        assert!(noted.pieces.iter().any(|p| matches!(p, Piece::Text { text, paint: Paint::Muted, .. } if text.starts_with("The descriptions file"))));
        assert_eq!(noted.h, plain.h, "the card is not taller");
        assert!(!texts(&plain).iter().any(|(t, ..)| t.starts_with("The descriptions file")));
    }

    /// Review 9: under the Pass row the card keeps as much room as at its sides.
    #[test]
    fn the_pass_row_keeps_the_side_padding_below_it() {
        use crate::native::inline_rules::rules_viewer::detail_slide::pretend_reduce;
        pretend_reduce(true);
        let mut v = viewer();
        v.selected = Some("rule-003".into());
        v.slide.flip(true);
        let scene = body(&fake, &v, "", false);
        let pass = scene.pieces.iter().filter_map(|p| match p { Piece::Text { r, text, .. } if text == "None" || text == "Pass" => Some(r.1 + r.3), _ => None }).fold(0.0, f64::max);
        // The measured text box is a point taller than the glyphs, so the gap may be a point more.
        assert!(scene.h - pass >= PAD_L && scene.h - pass < PAD_L + 2.0,"{} under the Pass row, not {}", scene.h - pass, PAD_L);
        pretend_reduce(false);
    }

    /// Review 11: with 50 rules the slide measures their text once, not again on each picture.
    #[test]
    fn fifty_rules_are_measured_once_and_not_on_every_slide_picture() {
        use crate::native::inline_rules::rules_viewer::detail_slide::pretend_reduce;
        use std::cell::Cell;
        pretend_reduce(false);
        let mut v = viewer();
        v.rows = (0..50).map(|i| row(i, &format!("Rule {i}"), false, true)).collect();
        v.selected = Some("rule-001".into());
        let calls = Cell::new(0usize);
        let counted = |t: &str, pt: f64, w: f64| { calls.set(calls.get() + 1); fake(t, pt, w) };
        body(&counted, &v, "", false);
        let first = calls.replace(0);
        v.slide.flip(false);
        for at in [0.0, 50.0, 100.0, 150.0, 200.0] {
            v.slide.step(at);
            body(&counted, &v, "", false);
        }
        let later = calls.get();
        assert!(first > 200, "the first picture measures every rule: {first}");
        assert!(later < first, "five more pictures cost less than the first one: {later} against {first}");
        v.rows[3].description = "Another".repeat(40);
        calls.set(0);
        body(&counted, &v, "", false);
        assert!(calls.get() > 100, "changed words are measured again");
    }

    /// AC-021: the list on top, the details of the picked rule under it, all inside 316.
    #[test]
    fn the_viewer_stacks_its_list_over_its_details_at_316_points() {
        use crate::corner_column::CONTENT_W;
        let mut v = viewer();
        v.selected = Some("rule-003".into());
        let scene = body(&fake, &v, "", false);
        let spec = scene.list.as_ref().expect("a list");
        let list_bottom = spec.view.1 + spec.view.3;
        let inside = |r: (f64, f64, f64, f64)| r.0 >= -0.01 && r.0 + r.2 <= CONTENT_W + 0.01;
        assert!(inside(spec.view) && spec.view.2 + 16.0 == CONTENT_W, "the list is as wide as the card");
        let rule = scene.pieces.iter().find_map(|p| match p { Piece::Line { r, .. } if r.1 >= list_bottom => Some(*r), _ => None }).expect("a hairline under the list");
        assert_eq!((rule.0, rule.2), (0.0, CONTENT_W));
        let head = scene.pieces.iter().find_map(|p| match p { Piece::Text { r, text, .. } if text.starts_with("Video") => Some(*r), _ => None }).expect("the picked rule's header");
        assert!(head.1 > rule.1, "the details sit under the list, not beside it");
        for piece in &scene.pieces {
            if let Piece::Box { r, .. } | Piece::Line { r, .. } | Piece::Text { r, .. } | Piece::Icon { r, .. } = piece { assert!(inside(*r), "{r:?} leaves the card"); }
        }
        assert!(scene.hits.iter().all(|(r, _)| inside(*r)), "every hit is inside");
        assert!(scene.hits.iter().filter(|(_, h)| matches!(h, Hit::Pencil(_) | Hit::Trash(_))).all(|(r, _)| r.1 > rule.1), "the pencil and trash are under the list");
        assert!(scene.hits.iter().any(|(_, h)| matches!(h, Hit::Pencil(_))) && scene.hits.iter().any(|(_, h)| matches!(h, Hit::Trash(_))));
        assert!(spec.hits.iter().all(|(r, _)| inside((r.0 + spec.view.0, r.1, r.2, r.3))), "list rows and toggles are inside");
        let search = scene.pieces.iter().find_map(|p| match p { Piece::Box { r, name: "search-box", .. } => Some(*r), _ => None }).unwrap();
        assert!(inside(search));
        let empty = body(&fake, &v, "zzz", true);
        assert!(empty.list.is_none() && empty.h > 0.0 && empty.pieces.iter().all(|p| !matches!(p, Piece::Text { r, .. } if !inside(*r))));
    }

    /// AC-003: 32 px rows, an empty state.
    #[test]
    fn rows_are_32px_with_toggles_and_an_empty_state() {
        let v = viewer();
        let scene = body(&fake, &v, "", false);
        let spec = scene.list.as_ref().expect("a list");
        assert_eq!((spec.view.2 + 16.0, spec.content_h), (348.0, 96.0));
        assert!(spec.hits.iter().filter(|(_, h)| matches!(h, Hit::Row(_))).all(|(r, _)| r.3 == 32.0));
        let sel = spec.pieces.iter().find_map(|p| match p { Piece::Box { radii, fill, stroke, name: "row-selected", .. } => Some((*radii, *fill, *stroke)), _ => None }).unwrap();
        assert_eq!(sel, ([7.0; 4], Paint::UserBubble, Paint::ListenBorder));
        let locks = spec.pieces.iter().filter(|p| matches!(p, Piece::Icon { kind: IconKind::Padlock, r, .. } if r.2 == 11.0)).count();
        assert_eq!(locks, 1, "only the sealed row shows a lock");
        let track = spec.pieces.iter().find_map(|p| match p { Piece::Box { r, name: "toggle-track", .. } => Some((r.2, r.3)), _ => None }).unwrap();
        assert_eq!(track, (30.0, 17.0));
        let search = scene.pieces.iter().find_map(|p| match p { Piece::Box { r, radii, fill, name: "search-box", .. } => Some((r.2, r.3, radii[0], *fill)), _ => None }).unwrap();
        assert_eq!(search, (320.0, 30.0, 8.0, Paint::SearchFill));
        let ph = scene.pieces.iter().any(|p| matches!(p, Piece::Text { text, .. } if text == "Search 3 rules..."));
        assert!(ph, "the placeholder counts the rules");
        let names: Vec<&str> = scene.pieces.iter().filter_map(|p| match p { Piece::Text { text, .. } => Some(text.as_str()), _ => None }).collect();
        assert!(names.contains(&"News \u{b7} On"), "{names:?}");
        let none = body(&fake, &v, "zzz", true);
        assert!(none.list.is_none());
        let words: Vec<&str> = none.pieces.iter().filter_map(|p| match p { Piece::Text { text, .. } => Some(text.as_str()), _ => None }).collect();
        assert!(words.contains(&"No rules match"), "{words:?}");
        assert!(none.pieces.iter().any(|p| matches!(p, Piece::Icon { kind: IconKind::Caret, .. })), "the caret shows while searching");
    }
}
