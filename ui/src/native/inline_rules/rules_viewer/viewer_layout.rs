//! The Rules Viewer body: a full-width 30 px search, a hairline, a 212 px list with 32 px rows and
//! toggles, a 1 px vertical hairline and a 327 px inspector (at least 192 tall). The list scrolls
//! inside its own clipped viewport; its pieces and hits are list-local.

use super::Viewer;
use crate::native::inline_rules::card_shell::inner_scroll::ListSpec;
use crate::native::inline_rules::card_shell::search_box::{self, SEARCH_H};
use crate::native::inline_rules::card_shell::shell_layout::{kv_row, IconKind, Measure, Paint, Piece, Scene, BODY_PT, CARD_W, PAD_L, PAD_R, PAD_T};
use crate::native::inline_rules::Hit;

pub const LIST_W: f64 = 212.0;
pub const INSPECTOR_W: f64 = 327.0;
pub const ROW_H: f64 = 32.0;
pub const LIST_MAX_H: f64 = 176.0;
pub const PANE_MIN_H: f64 = 192.0;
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

/// The inspector of `row` at (x, y), card coordinates relative to the body. Returns its bottom.
fn inspector(m: Measure, out: &mut Scene, viewer: &Viewer, i: usize, (x, y): (f64, f64)) -> f64 {
    let row = &viewer.rows[i];
    let w = INSPECTOR_W - 2.0 * PAD_L;
    let head = format!("{} \u{b7} {}", row.name, state_word(row.enabled, row.sealed));
    let th = m(&head, BODY_PT, 1.0e4).1;
    out.text((x, y + (BTN - th) / 2.0, w - 2.0 * BTN - 14.0, th), &head, BODY_PT, Paint::Ink, 1.0, false, false);
    let buttons = [(IconKind::Pencil, x + w - 2.0 * BTN - 6.0, 1.0, Hit::Pencil(i)), (IconKind::Trash, x + w - BTN, if row.sealed { 0.45 } else { 1.0 }, Hit::Trash(i))];
    for (kind, bx, opacity, hit) in buttons {
        out.boxed((bx, y, BTN, BTN), [7.0; 4], Paint::Clear, Paint::CloseBorder, opacity, "inspector-button");
        out.icon(kind, (bx + 6.0, y + 6.0, 14.0, 14.0), Paint::Ink, opacity);
        out.hits.push(((bx, y, BTN, BTN), hit));
    }
    let mut cy = y + BTN + 12.0;
    for (label, value) in [("Target", &row.target), ("Schedule", &row.schedule), ("Penalty", &row.penalty), ("Seal", &row.seal), ("Pass", &row.pass)] {
        cy += kv_row(m, out, (x, cy, w), 64.0, label, value) + 8.0;
    }
    cy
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
    let mut bottom = pane_y + PANE_MIN_H;
    if let Some(i) = current { bottom = bottom.max(inspector(m, &mut out, viewer, i, (LIST_W + 1.0 + PAD_L, pane_y + PAD_L)) + PAD_L - 8.0); }
    let pane_h = (bottom - pane_y).max(spec.view.3 + 16.0).max(PANE_MIN_H);
    out.line((LIST_W, pane_y, 1.0, pane_h), Paint::Hairline);
    if shown.is_empty() {
        let th = m("No rules match", BODY_PT, 1.0e4).1;
        out.text((8.0, pane_y + 14.0, LIST_W - 16.0, th), "No rules match", BODY_PT, Paint::Muted, 1.0, false, false);
    } else {
        out.list = Some(spec);
    }
    out.h = pane_y + pane_h;
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native::inline_rules::card_shell::shell_layout::fake;
    use crate::native::inline_rules::rules_viewer::Row;

    fn row(i: usize, name: &str, sealed: bool, on: bool) -> Row {
        Row { id: format!("rule-{i:03}"), name: name.into(), target: "Websites: youtube.com".into(), schedule: "Always On".into(), penalty: "Force Close".into(), seal: "None".into(), pass: "None".into(), enabled: on, sealed, actions: vec![] }
    }

    fn viewer() -> Viewer {
        Viewer { rows: vec![row(1, "News", false, true), row(2, "A very long rule name that cannot fit in the list pane at all", true, false), row(3, "Video", false, true)], selected: None }
    }

    /// AC-003: 212 and 327 panes, 32 px rows, an empty state.
    #[test]
    fn panes_are_212_and_327_with_32px_rows_and_empty_state() {
        let v = viewer();
        let scene = body(&fake, &v, "", false);
        let vline = scene.pieces.iter().find_map(|p| match p { Piece::Line { r, .. } if r.2 == 1.0 && r.3 > 100.0 => Some(*r), _ => None }).expect("the vertical hairline");
        assert_eq!((vline.0, vline.3 >= 192.0), (212.0, true));
        assert_eq!(CARD_W - vline.0 - 1.0, INSPECTOR_W, "the inspector takes the rest of the 540");
        let spec = scene.list.as_ref().expect("a list");
        assert_eq!((spec.view.2 + 16.0, spec.content_h), (212.0, 96.0));
        assert!(spec.hits.iter().filter(|(_, h)| matches!(h, Hit::Row(_))).all(|(r, _)| r.3 == 32.0));
        let sel = spec.pieces.iter().find_map(|p| match p { Piece::Box { radii, fill, stroke, name: "row-selected", .. } => Some((*radii, *fill, *stroke)), _ => None }).unwrap();
        assert_eq!(sel, ([7.0; 4], Paint::UserBubble, Paint::ListenBorder));
        let locks = spec.pieces.iter().filter(|p| matches!(p, Piece::Icon { kind: IconKind::Padlock, r, .. } if r.2 == 11.0)).count();
        assert_eq!(locks, 1, "only the sealed row shows a lock");
        let track = spec.pieces.iter().find_map(|p| match p { Piece::Box { r, name: "toggle-track", .. } => Some((r.2, r.3)), _ => None }).unwrap();
        assert_eq!(track, (30.0, 17.0));
        let search = scene.pieces.iter().find_map(|p| match p { Piece::Box { r, radii, fill, name: "search-box", .. } => Some((r.2, r.3, radii[0], *fill)), _ => None }).unwrap();
        assert_eq!(search, (512.0, 30.0, 8.0, Paint::SearchFill));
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
