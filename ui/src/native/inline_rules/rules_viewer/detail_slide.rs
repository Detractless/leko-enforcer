//! A rule's page on the Rules Viewer card, and the slide that brings it in. A tap on a rule's row
//! wants its page; the screen's picture tick steps the move once per picture for `SLIDE_MS` and the
//! redraws stop when it lands. With Reduce Motion on, the views change at once and nothing is left
//! running. The page takes the whole card: a back arrow, the rule's name and its switch, the
//! rule's own sentence, its rows, then Edit and Delete.

use super::viewer_layout::{toggle, ROW_H};
use super::Viewer;
use crate::native::inline_rules::card_shell::names_list::{count_line, value_h, Names, HEAD_H};
use crate::native::inline_rules::card_shell::shell_layout::{IconKind, Measure, Paint, Piece, Scene, BODY_PT, CARD_W, PAD_L, SMALL_PT};
use crate::native::inline_rules::{Hit, RuleViews, View};

/// How long the list takes to slide out and the page to slide in, as the bar's moves do.
pub const SLIDE_MS: f64 = 200.0;
/// The page's rows start where the list's names do, and their values end under the arrows.
const ROW_X: f64 = 18.0;
const ROW_END: f64 = CARD_W - 24.0;
const LABEL_W: f64 = 64.0;

/// Whether the Mac asks for less motion (System Settings, Accessibility, Display).
#[cfg(all(not(test), target_os = "macos"))]
pub fn reduce_motion() -> bool {
    // NSWorkspace.accessibilityDisplayShouldReduceMotion, sent by name: the crate feature for it is off.
    let workspace = objc2_app_kit::NSWorkspace::sharedWorkspace();
    let on: objc2::runtime::Bool = unsafe { objc2::msg_send![&*workspace, accessibilityDisplayShouldReduceMotion] };
    on.as_bool()
}

#[cfg(all(not(test), not(target_os = "macos")))]
pub fn reduce_motion() -> bool { false }

#[cfg(test)]
thread_local! { static PRETEND: std::cell::Cell<bool> = const { std::cell::Cell::new(false) }; }

/// Test only: what the Mac says about Reduce Motion on this thread.
#[cfg(test)]
pub fn pretend_reduce(on: bool) { PRETEND.with(|p| p.set(on)); }

#[cfg(test)]
pub fn reduce_motion() -> bool { PRETEND.with(|p| p.get()) }

/// Which view the card wants and how far across the move is drawn: 0 is the list, 1 the page.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Slide {
    to_page: bool,
    from: f64,
    at: f64,
    start: Option<f64>,
    moving: bool,
}

impl Slide {
    /// A row or the back arrow: the other view is wanted. With `reduce` it is shown at once.
    pub fn flip(&mut self, reduce: bool) {
        self.to_page = !self.to_page;
        let goal = if self.to_page { 1.0 } else { 0.0 };
        if reduce { (self.at, self.moving, self.start) = (goal, false, None); } else { (self.from, self.moving, self.start) = (self.at, true, None); }
    }

    /// Steps the move to `now`. True when the picture changed. The first step after a flip is its start.
    pub fn step(&mut self, now: f64) -> bool {
        if !self.moving { return false; }
        let start = *self.start.get_or_insert(now);
        let t = ((now - start) / SLIDE_MS).clamp(0.0, 1.0);
        let goal = if self.to_page { 1.0 } else { 0.0 };
        self.at = self.from + (goal - self.from) * (1.0 - (1.0 - t).powi(3));
        if t >= 1.0 { (self.at, self.moving) = (goal, false); }
        true
    }

    /// True while the move runs, so the screen keeps asking for pictures.
    pub fn moving(&self) -> bool { self.moving }

    /// How far across the card is drawn, from 0 (the list) to 1 (the page).
    pub fn progress(&self) -> f64 { self.at }

    /// True when the page is the view wanted, however far the move has come.
    pub fn wants_page(&self) -> bool { self.to_page }

    /// True when the page stands still and whole: the "+20" count can be tapped.
    pub fn at_page(&self) -> bool { !self.moving && self.at >= 1.0 }
}

/// `name` in semibold inside `w`: whole when it fits, else cut with three dots.
fn fitted(m: Measure, name: &str, w: f64) -> String {
    let wide = |s: &str| m(s, BODY_PT, 1.0e4).0 * 1.08;
    if wide(name) <= w { return name.to_string(); }
    let chars: Vec<char> = name.chars().collect();
    let cut = |n: usize| format!("{}\u{2026}", chars[..n].iter().collect::<String>().trim_end());
    (1..chars.len()).rev().map(cut).find(|s| wide(s) <= w).unwrap_or_else(|| cut(1))
}

/// One row of the page at `y`: the label on the left, the value in gray on the right, where the
/// "+20" of a long target list stays a tap area. A long value wraps and is never cut. Returns the
/// row's height.
fn page_row(m: Measure, out: &mut Scene, y: f64, label: &str, value: &str, names: &Names) -> f64 {
    let (vx, vw) = (ROW_X + LABEL_W + 12.0, ROW_END - ROW_X - LABEL_W - 12.0);
    let (lh, vh) = (m(label, BODY_PT, 1.0e4).1, value_h(m, value, names, vw));
    let h = ROW_H.max(vh + 16.0);
    out.text((ROW_X, y + (ROW_H - lh) / 2.0, LABEL_W, lh), label, BODY_PT, Paint::Ink, 1.0, false, false);
    let first = out.pieces.len();
    if count_line(m, out, (vx, y + (h - vh) / 2.0, vw), value, names, true) {
        if let Some(Piece::Text { paint, .. }) = out.pieces.get_mut(first) { *paint = Paint::Muted; }
    } else {
        out.text((vx, y + (h - vh) / 2.0, vw, vh), value, BODY_PT, Paint::Muted, 1.0, true, true);
    }
    h
}

/// A row that acts on the rule: a mark and a word, tapped anywhere along it.
fn act_row(m: Measure, out: &mut Scene, y: f64, (kind, word, paint, opacity, hit): (IconKind, &str, Paint, f32, Hit)) {
    let th = m(word, BODY_PT, 1.0e4).1;
    out.icon(kind, (ROW_X, y + 9.0, 14.0, 14.0), paint, opacity);
    out.text((ROW_X + 21.0, y + (ROW_H - th) / 2.0, 120.0, th), word, BODY_PT, paint, opacity, false, false);
    out.hits.push(((8.0, y, CARD_W - 16.0, ROW_H), hit));
}

/// The page of rule `i` from the card's top edge: the back arrow, the name and the switch, the
/// note about a damaged descriptions file when there is one, the rows that are set, a thin line,
/// then Edit and a red Delete that is dimmed for a sealed rule. The rule's sentence is not shown:
/// the rows under it say the same.
pub fn page(m: Measure, viewer: &Viewer, i: usize) -> Scene {
    let (row, mut out) = (&viewer.rows[i], Scene::default());
    let tx = CARD_W - 16.0 - 30.0;
    let name_w = tx - 8.0 - PAD_L - 22.0 - if row.sealed { 17.0 } else { 0.0 };
    let name = fitted(m, &row.name, name_w);
    let th = m(&name, BODY_PT, 1.0e4).1;
    out.icon(IconKind::Back, (PAD_L - 2.0, (HEAD_H - 16.0) / 2.0, 16.0, 16.0), Paint::Ink, 1.0);
    out.pieces.push(Piece::Strong { r: (PAD_L + 22.0, (HEAD_H - th) / 2.0, name_w, th), text: name, pt: BODY_PT, paint: Paint::Ink });
    if row.sealed { out.icon(IconKind::Padlock, (tx - 17.0, (HEAD_H - 11.0) / 2.0, 11.0, 11.0), Paint::Muted, 1.0); }
    toggle(row.enabled, row.sealed, tx, (HEAD_H - 17.0) / 2.0, &mut out.pieces);
    // The switch comes first: the first area under a click wins, and the rest of the strip goes back.
    out.hits.push(((tx - 4.0, 0.0, 38.0, HEAD_H), Hit::Toggle(i)));
    out.hits.push(((0.0, 0.0, CARD_W, HEAD_H), Hit::Chevron(i)));
    out.line((0.0, HEAD_H, CARD_W, 1.0), Paint::Hairline);
    let mut cy = HEAD_H + 1.0 + 8.0;
    if !viewer.note.is_empty() {
        let h = m(&viewer.note, SMALL_PT, ROW_END - ROW_X).1;
        out.text((ROW_X, cy + 4.0, ROW_END - ROW_X, h), &viewer.note, SMALL_PT, Paint::Muted, 1.0, false, true);
        cy += 4.0 + h + 6.0;
    }
    let none = Names::default();
    let rows = [("Target", &row.target, &row.names, true), ("Schedule", &row.schedule, &none, true), ("Penalty", &row.penalty, &none, true), ("Seal", &row.seal, &none, false), ("Pass", &row.pass, &none, false)];
    for (label, value, names, always) in rows {
        if always || value != "None" { cy += page_row(m, &mut out, cy, label, value, names); }
    }
    out.line((10.0, cy + 4.0, CARD_W - 20.0, 1.0), Paint::Hairline);
    cy += 9.0;
    act_row(m, &mut out, cy, (IconKind::Pencil, "Edit", Paint::Ink, 1.0, Hit::Pencil(i)));
    act_row(m, &mut out, cy + ROW_H, (IconKind::Trash, "Delete", Paint::Danger, if row.sealed { 0.45 } else { 1.0 }, Hit::Trash(i)));
    out.h = cy + 2.0 * ROW_H + 8.0;
    out
}

impl RuleViews {
    /// One step of the slide for the picture shown at `now`; the card redraws when it changed.
    pub fn step_slide(&mut self, now: f64) {
        if let View::Viewer(v) = &mut self.view {
            if v.slide.step(now) { self.rev += 1; }
        }
    }

    /// Picture probes only: the slide as it stands `ms` after a tap on the first rule (or the one
    /// last opened), however often it is drawn.
    pub fn slide_probe(&mut self, now: f64, ms: f64) {
        if let View::Viewer(v) = &mut self.view {
            if v.selected.is_none() { v.selected = v.rows.first().map(|r| r.id.clone()); }
            v.slide = Slide::default();
            v.slide.flip(false);
            v.slide.step(now);
            v.slide.step(now + ms);
            self.rev += 1;
        }
    }

    /// The arrow keys while no search is typing and no list of names is open: right opens the rule
    /// last opened (the first one before any was), left goes back to the list. True when the key
    /// was used.
    pub fn chevron_key(&mut self, right: bool) -> bool {
        if self.searching || self.names_open.is_some() { return false; }
        let View::Viewer(v) = &self.view else { return false };
        let Some(i) = v.current(&self.query).filter(|_| v.slide.wants_page() != right) else { return false };
        self.click(if right { Hit::Row(i) } else { Hit::Chevron(i) });
        true
    }

    /// True while the slide runs.
    pub fn slide_moving(&self) -> bool { matches!(&self.view, View::Viewer(v) if v.slide.moving()) }

    /// True while a rule's page shows or slides: the card's own first line is then the layout's to
    /// draw (it leaves with the list), not the thread's.
    pub fn prompt_hidden(&self) -> bool { matches!(&self.view, View::Viewer(v) if v.page().is_some()) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native::inline_rules::card_shell::shell_layout::fake;
    use crate::native::inline_rules::rules_viewer::{parse, Row};
    use crate::native::inline_rules::Act;
    use serde_json::json;

    fn table() -> serde_json::Value {
        let words = "Keeps me off video during work hours, so I can finish what I started before dinner.";
        json!({ "text": "You have 2 rules.", "rules_table": { "rows": [
            { "id": "rule-001", "name": "Video", "target": "youtube.com +20", "targets": (0..21).map(|n| format!("site{n}.com")).collect::<Vec<_>>(), "noun": "websites", "schedule": "Weekdays, 9:00 AM to 5:00 PM", "penalty": "Force Close", "seal": "None", "pass": "None", "enabled": true, "description": words, "own": true },
            { "id": "rule-002", "name": "Night", "target": "news.com", "schedule": "Always On", "seal": "Until Friday", "pass": "2 a day", "enabled": true, "sealed": true, "description": "Closes news.com all the time." } ] } })
    }

    /// Where `word` starts on the card, in its own pieces or in the area that slides.
    fn x_of(scene: &Scene, word: &str) -> f64 {
        let moving = scene.moving.iter().flat_map(|area| area.pieces.iter());
        scene.pieces.iter().chain(moving).find_map(|p| match p { Piece::Text { r, text, .. } | Piece::Strong { r, text, .. } if text.starts_with(word) => Some(r.0), _ => None }).unwrap_or(f64::NAN)
    }

    /// The page: a way back, the bold name and the switch; the rule's sentence; the rows that are
    /// set, their values in gray on the right; a thin line; Edit, and a red Delete.
    #[test]
    fn the_page_lists_what_is_set_then_edit_and_a_red_delete() {
        let mut viewer = parse(&table()).unwrap();
        viewer.note = "The descriptions file was damaged and was left alone.".into();
        let open = page(&fake, &viewer, 0);
        let words = |s: &Scene| s.pieces.iter().filter_map(|p| match p { Piece::Text { text, .. } => Some(text.clone()), _ => None }).collect::<Vec<_>>();
        let has = |s: &Scene, word: &str| words(s).iter().any(|t| t == word);
        let find = |s: &Scene, word: &str| s.pieces.iter().find_map(|p| match p { Piece::Text { r, text, pt, paint, opacity, right, .. } if text.starts_with(word) => Some((*r, *pt, *paint, *opacity, *right)), _ => None }).unwrap_or_else(|| panic!("no {word}"));
        assert!(matches!(open.pieces[0], Piece::Icon { kind: IconKind::Back, .. }) && matches!(&open.pieces[1], Piece::Strong { text, .. } if text == "Video"));
        assert_eq!(open.hits[..2].iter().map(|(_, h)| *h).collect::<Vec<_>>(), vec![Hit::Toggle(0), Hit::Chevron(0)], "the switch, then the strip that goes back");
        assert!(open.pieces.iter().any(|p| matches!(p, Piece::Box { name: "toggle-track", .. })));
        let note = find(&open, "The descriptions file");
        assert!(note.0.1 > HEAD_H && note.0.1 < find(&open, "Target").0.1 && (note.1, note.2) == (SMALL_PT, Paint::Muted), "the small gray note, above the rows");
        assert!(!words(&open).iter().any(|t| t.starts_with("Keeps me")), "the rule's sentence is not on the page");
        assert!(!has(&open, "Seal") && !has(&open, "Pass") && !has(&open, "None"), "rows that are not set are left out");
        let (key, value) = (find(&open, "Schedule"), find(&open, "Weekdays"));
        assert_eq!((key.0.0, key.2, key.4), (ROW_X, Paint::Ink, false));
        assert!(value.2 == Paint::Muted && value.4 && value.0.0 + value.0.2 == ROW_END, "values are gray and end on one edge");
        assert_eq!(find(&open, "youtube.com").2, Paint::Muted, "the first target name is gray too");
        assert!(open.hits.iter().any(|(_, h)| *h == Hit::Count), "its count is a tap area");
        let (edit, delete) = (find(&open, "Edit"), find(&open, "Delete"));
        let line = open.pieces.iter().rev().find_map(|p| match p { Piece::Line { r, paint: Paint::Hairline } => Some(*r), _ => None }).unwrap();
        assert!(line.1 > find(&open, "Penalty").0.1 && line.1 < edit.0.1 && line.0 > 0.0, "a thin line, short of the edges, before the two actions");
        assert_eq!((edit.2, delete.2, delete.3, delete.0.1 - edit.0.1), (Paint::Ink, Paint::Danger, 1.0, ROW_H));
        assert!(open.pieces.iter().any(|p| matches!(p, Piece::Icon { kind: IconKind::Trash, paint: Paint::Danger, .. })), "the bin is red too");
        let area = |hit: Hit| open.hits.iter().find(|(_, h)| *h == hit).map(|(r, _)| (r.2, r.3));
        assert_eq!((area(Hit::Pencil(0)), area(Hit::Trash(0))), (Some((CARD_W - 16.0, ROW_H)), Some((CARD_W - 16.0, ROW_H))), "the whole row is tapped");
        assert!((open.h - (delete.0.1 - (ROW_H - delete.0.3) / 2.0 + ROW_H + 8.0)).abs() < 0.01, "the card ends 8 under Delete");
        let sealed = page(&fake, &viewer, 1);
        assert!(has(&sealed, "Seal") && has(&sealed, "Until Friday") && has(&sealed, "Pass") && has(&sealed, "2 a day"));
        assert_eq!(find(&sealed, "Delete").3, 0.45, "Delete is dimmed for a sealed rule");
        assert!(sealed.pieces.iter().any(|p| matches!(p, Piece::Icon { kind: IconKind::Padlock, .. })));
        let long = Viewer { rows: vec![Row { name: "Work hours focus for the whole design team on weekdays".into(), ..viewer.rows[0].clone() }], ..viewer.clone() };
        assert!(matches!(&page(&fake, &long, 0).pieces[1], Piece::Strong { r, text, .. } if text.ends_with('\u{2026}') && r.0 + r.2 <= CARD_W - 54.0), "a long name is cut with three dots before the switch");
    }

    /// Right arrow opens the rule opened last (the first one before any was) and left goes back,
    /// only on the rules card with no search typing; any other time the key is left alone.
    #[test]
    fn the_arrow_keys_open_a_page_and_go_back() {
        pretend_reduce(true);
        let mut v = RuleViews::default();
        assert!(!v.chevron_key(true), "no card, no key");
        v.from_reply(&table());
        assert!(!v.chevron_key(false), "left does nothing on the list");
        let rev = v.rev;
        assert!(v.chevron_key(true) && v.rev > rev);
        assert_eq!(x_of(&v.scene(&fake, 14.0).unwrap(), "Video"), PAD_L + 22.0, "the first rule's page");
        assert!(!v.chevron_key(true), "right does nothing on a page");
        assert!(v.chevron_key(false) && x_of(&v.scene(&fake, 14.0).unwrap(), "Schedule").is_nan(), "back to the list");
        v.click(Hit::Row(1));
        v.click(Hit::Chevron(1));
        assert!(v.chevron_key(true));
        assert_eq!(x_of(&v.scene(&fake, 14.0).unwrap(), "Night"), PAD_L + 22.0, "the rule opened last");
        assert!(v.chevron_key(false));
        v.click(Hit::Search);
        assert!(!v.chevron_key(true), "while a search types the arrows stay with the box");
        pretend_reduce(false);
    }

    /// A row slides its rule's page in over the list and the first line, and the top strip slides
    /// it out again; the card draws its own first line while that leaves.
    #[test]
    fn a_row_slides_its_page_in_and_the_way_back_slides_it_out() {
        pretend_reduce(false);
        let mut v = RuleViews::default();
        v.from_reply(&table());
        let first = v.scene(&fake, 14.0).unwrap();
        assert!(first.moving.is_none() && x_of(&first, "Schedule").is_nan() && !v.prompt_hidden(), "the list shows first");
        assert!(!v.slide_moving());
        assert_eq!(v.click(Hit::Row(0)), Act::Leave);
        assert!(v.slide_moving(), "the move needs pictures");
        v.step_slide(1000.0);
        v.step_slide(1100.0);
        let mid = v.scene(&fake, 14.0).unwrap();
        assert!(v.prompt_hidden(), "the card draws its own first line while that leaves");
        assert!(x_of(&mid, "You have 2 rules.") < PAD_L, "the list and its line leave to the left");
        assert!(x_of(&mid, "Schedule") > ROW_X && x_of(&mid, "Schedule") < CARD_W, "the page comes in from the right");
        assert!(mid.hits.is_empty() && mid.h == first.h.max(page(&fake, parse(&table()).as_ref().unwrap(), 0).h), "nothing is tapped mid move");
        v.step_slide(1300.0);
        assert!(!v.slide_moving(), "the pictures stop when it lands");
        let open = v.scene(&fake, 14.0).unwrap();
        assert_eq!((x_of(&open, "Schedule"), x_of(&open, "Video")), (ROW_X, PAD_L + 22.0));
        assert!(open.moving.is_none() && x_of(&open, "You have").is_nan() && v.prompt_hidden(), "the page has the whole card");
        assert!(open.hits.iter().any(|(_, h)| *h == Hit::Count), "the count works on the page");
        assert_eq!(v.click(Hit::Chevron(0)), Act::Redraw);
        v.step_slide(2000.0);
        v.step_slide(2100.0);
        assert!(x_of(&v.scene(&fake, 14.0).unwrap(), "Schedule") > ROW_X, "back: the page leaves to the right");
        v.step_slide(2400.0);
        assert!(!v.slide_moving() && !v.prompt_hidden());
        assert_eq!(format!("{:?}", v.scene(&fake, 14.0).unwrap()), format!("{first:?}"), "back where it started");
    }

    /// With Reduce Motion the views change at once. Going to a page and back, the list keeps its
    /// place; only a tap out of a search starts it at the top.
    #[test]
    fn with_reduce_motion_the_views_change_at_once() {
        pretend_reduce(true);
        let mut v = RuleViews::default();
        v.from_reply(&table());
        let first = v.scene(&fake, 14.0).unwrap();
        v.list_offset = 40.0;
        v.click(Hit::Row(0));
        assert!(!v.slide_moving() && v.list_offset == 40.0, "nothing to animate, and the list keeps its place");
        let open = v.scene(&fake, 14.0).unwrap();
        assert!(open.moving.is_none() && x_of(&open, "Schedule") == ROW_X && open.h != first.h, "the card is as tall as the page");
        v.click(Hit::Chevron(0));
        assert!(!v.slide_moving() && v.list_offset == 40.0);
        assert_eq!(format!("{:?}", v.scene(&fake, 14.0).unwrap()), format!("{first:?}"));
        v.click(Hit::Search);
        v.set_query("vid");
        v.list_offset = 40.0;
        v.click(Hit::Row(0));
        assert_eq!((v.query.as_str(), v.searching, v.list_offset), ("", false, 0.0), "a tap out of a search ends it");
        pretend_reduce(false);
    }
}
