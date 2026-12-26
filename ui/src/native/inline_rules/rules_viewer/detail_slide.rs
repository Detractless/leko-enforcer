//! The page of one rule, which is the whole of that rule's own card: a back arrow, the rule's name
//! and its switch, its rows, then Edit and Delete. A tap on a rule's row in the list asks for this
//! card as a message, so nothing slides: the list folds away and the card comes as a new reply.

use super::viewer_layout::{toggle, ROW_H};
use super::Viewer;
use crate::native::inline_rules::card_shell::names_list::{count_line, value_h, Names, HEAD_H};
use crate::native::inline_rules::card_shell::shell_layout::{IconKind, Measure, Paint, Piece, Scene, BODY_PT, CARD_W, PAD_L, SMALL_PT};
use crate::native::inline_rules::{Hit, RuleViews, View};

/// The page's rows start where the list's names do, and their values end under the arrows.
const ROW_X: f64 = 18.0;
const ROW_END: f64 = CARD_W - 24.0;
const LABEL_W: f64 = 64.0;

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
    /// True on a rule's own card: the page takes the whole card, so the reply's sentence is spoken
    /// but not drawn.
    pub fn prompt_hidden(&self) -> bool { matches!(&self.view, View::Viewer(v) if v.single) }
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

    /// The card of the rule in row `i` of the table, as the voice sends it.
    fn rule_card(i: usize, on: bool) -> serde_json::Value {
        let mut view = table()["rules_table"]["rows"][i].clone();
        view["enabled"] = json!(on);
        json!({ "text": "Here is Video.", "settle": { "icon": "list", "text": "Showed Video." }, "rule_form": { "rule_id": view["id"], "editing": false, "fields": [], "view": view } })
    }

    /// Where `word` starts on the card.
    fn x_of(scene: &Scene, word: &str) -> f64 {
        scene.pieces.iter().find_map(|p| match p { Piece::Text { r, text, .. } | Piece::Strong { r, text, .. } if text.starts_with(word) => Some(r.0), _ => None }).unwrap_or(f64::NAN)
    }

    /// The page: a way back, the bold name and the switch; the rows that are set, their values in
    /// gray on the right; a thin line; Edit, and a red Delete.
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

    /// A tap on a row is a message: the list stays as it is until the reply comes, and nothing on
    /// it changes by itself.
    #[test]
    fn a_row_asks_for_its_rules_card_and_the_list_stays_put() {
        let mut v = RuleViews::default();
        v.from_reply(&table());
        let first = v.scene(&fake, 14.0).unwrap();
        assert!(x_of(&first, "Schedule").is_nan() && !v.prompt_hidden() && v.is_searchable(), "the list shows first");
        let rev = v.rev;
        assert_eq!(v.click(Hit::Row(1)), Act::Send(r#"{"action":"footer_pick","id":"show:rule-002","node":"rules_table"}"#.into()));
        assert_eq!((v.rev, format!("{:?}", v.scene(&fake, 14.0).unwrap())), (rev, format!("{first:?}")), "the list waits for the reply");
    }

    /// The card of one rule: its page from the card's top edge, with no first line and no search.
    /// Its switch is answered in place; a table sent in place is not this card's.
    #[test]
    fn the_card_of_one_rule_is_its_page_and_its_switch_flips_in_place() {
        let mut v = RuleViews::default();
        v.from_reply(&rule_card(0, true));
        assert!(v.prompt_hidden() && !v.is_searchable() && v.report()["kind"] == "viewer");
        assert_eq!(v.settle.as_ref().map(|s| s.text.as_str()), Some("Showed Video."), "it folds to its own line later");
        let open = v.scene(&fake, 14.0).unwrap();
        assert!(matches!(open.pieces.first(), Some(Piece::Box { r, name: "rule-card", .. }) if r.3 == open.h), "one box, as tall as the page");
        assert_eq!((x_of(&open, "Video"), x_of(&open, "Schedule")), (PAD_L + 22.0, ROW_X));
        assert!(x_of(&open, "Here is").is_nan() && open.prompt.3 == 0.0 && open.list.is_none(), "the sentence is spoken, not drawn");
        assert_eq!(open.h, v.scene(&fake, 60.0).unwrap().h, "a longer sentence changes nothing");
        assert!(open.hits.iter().any(|(_, h)| *h == Hit::Count), "the count works on the card");
        let track = |s: &Scene| s.pieces.iter().find_map(|p| match p { Piece::Box { fill, name: "toggle-track", .. } => Some(*fill), _ => None });
        assert_eq!(track(&open), Some(Paint::Ink));
        assert_eq!(v.click(Hit::Toggle(0)), Act::Send(r#"{"action":"footer_pick","id":"toggle:rule-001","node":"rule_card"}"#.into()));
        assert_eq!(v.click(Hit::Chevron(0)), Act::Send(r#"{"action":"footer_pick","id":"list","node":"rule_card"}"#.into()));
        let mut flipped = rule_card(0, false);
        assert!(!v.in_place(&flipped), "no in_place flag means a new turn");
        flipped["in_place"] = json!(true);
        assert!(v.in_place(&flipped) && v.prompt_hidden());
        assert_eq!(track(&v.scene(&fake, 14.0).unwrap()), Some(Paint::Hover), "the switch is off, on the same card");
        let mut list = table();
        list["in_place"] = json!(true);
        assert!(!v.in_place(&list), "the list is a card of its own");
        v.from_reply(&table());
        assert!(!v.in_place(&flipped) && !v.prompt_hidden(), "and a rule's card never swaps into the list");
    }
}
