//! The "and N more" of a long target list as a tap area, and the card body it opens: every name in a list
//! that scrolls at the card's own height, with a row at the top that steps back. Every card that
//! shows a rule's target uses it. Pure geometry.

use crate::native::inline_rules::card_shell::inner_scroll::ListSpec;
use crate::native::inline_rules::card_shell::shell_layout::{kv_row, IconKind, Measure, Paint, Piece, Scene, BODY_PT, CARD_W, PAD_L, SMALL_PT};
use crate::native::inline_rules::{Act, Hit, RuleViews, View};
use serde_json::Value;

pub const NAME_ROW_H: f64 = 28.0;
/// The top strip with the way back; a rule's page in the viewer has the same one.
pub const HEAD_H: f64 = 36.0;
/// The space above and below the names, given up on a card too short for it.
const LIST_GAP: f64 = 8.0;
/// The space between the first name and the count's words.
const WORD_GAP: f64 = 4.0;

/// Every name a rule acts on, and what they are called together ("websites").
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Names { pub list: Vec<String>, pub noun: String }

impl Names {
    /// The `targets` and `noun` entries of a payload object; empty when it has none.
    pub fn read(v: &Value) -> Names {
        let list = v.get("targets").and_then(Value::as_array).map(|a| a.iter().filter_map(Value::as_str).map(str::to_string).collect()).unwrap_or_default();
        Names { list, noun: v.get("noun").and_then(Value::as_str).filter(|n| !n.is_empty()).unwrap_or("targets").to_string() }
    }

    /// True when there is more than the one name the card already shows.
    pub fn opens(&self) -> bool { self.list.len() >= 2 }
}

/// "youtube.com +20" as ("youtube.com", "+20"); None when it does not end in a count.
pub fn split_count(target: &str) -> Option<(&str, &str)> {
    let (head, tail) = target.rsplit_once(" +")?;
    let digits = !tail.is_empty() && tail.chars().all(|c| c.is_ascii_digit());
    digits.then(|| (head, &target[head.len() + 1..]))
}

/// `value` split into its first name and its count, when the count opens a list.
fn counted<'a>(value: &'a str, names: &Names) -> Option<(&'a str, &'a str)> { split_count(value).filter(|_| names.opens()) }

/// The height of `value` in `w`: one line with a count that opens, else as tall as it wraps.
pub fn value_h(m: Measure, value: &str, names: &Names, w: f64) -> f64 {
    m(value, BODY_PT, if counted(value, names).is_some() { 1.0e4 } else { w }).1
}

/// The count "+20" as the words the card shows: "and 20 more".
pub fn more_words(count: &str) -> String { format!("and {} more", count.trim_start_matches('+')) }

/// The first name of `value`, then its count in words as a tap area, on one line that starts at
/// `x` (or ends at `x + w` when `right`). The count reads like the name beside it, with the dotted
/// line of words that open more. A long first name is cut, never the count. False, with nothing
/// drawn, when there is no list to open. Call it before the row under it adds its own area: the
/// first area under a click wins.
pub fn count_line(m: Measure, out: &mut Scene, (x, y, w): (f64, f64, f64), value: &str, names: &Names, right: bool) -> bool {
    let Some((head, count)) = counted(value, names) else { return false };
    let more = more_words(count);
    let th = m(value, BODY_PT, 1.0e4).1;
    let cw = m(&more, BODY_PT, 1.0e4).0.ceil();
    let hw = m(head, BODY_PT, 1.0e4).0.min(w - cw - WORD_GAP).max(0.0);
    let x = if right { x + w - cw - WORD_GAP - hw } else { x };
    let cx = x + hw + WORD_GAP;
    out.text((x, y, hw, th), head, BODY_PT, Paint::Ink, 1.0, false, false);
    out.text((cx, y, cw, th), &more, BODY_PT, Paint::Ink, 1.0, false, false);
    out.pieces.push(Piece::Dots { r: (cx, y, cw, th), text: more, pt: BODY_PT, paint: Paint::Ink });
    out.hits.push(((cx - 4.0, y - 3.0, cw + 8.0, th + 6.0), Hit::Count));
    true
}

/// The Target row of a card: a plain row, or the first name with its count as a tap area.
/// Returns the row's height.
pub fn target_row(m: Measure, out: &mut Scene, (x, y, w): (f64, f64, f64), label_w: f64, value: &str, names: &Names) -> f64 {
    if !count_line(m, out, (x + label_w + 8.0, y, w - label_w - 8.0), value, names, false) {
        return kv_row(m, out, (x, y, w), label_w, "Target", value);
    }
    let lh = m("Target", SMALL_PT, label_w).1;
    out.text((x, y + 1.0, label_w, lh), "Target", SMALL_PT, Paint::Muted, 1.0, false, true);
    value_h(m, value, names, w).max(lh).max(16.0)
}

/// The names body at exactly height `h`: a back row, a hairline and the scrolling names.
pub fn body(m: Measure, names: &Names, h: f64) -> Scene {
    let mut out = Scene { h, ..Scene::default() };
    let title = format!("{} {}", names.list.len(), names.noun);
    let th = m(&title, BODY_PT, 1.0e4).1;
    out.icon(IconKind::Back, (PAD_L - 2.0, (HEAD_H - 16.0) / 2.0, 16.0, 16.0), Paint::Ink, 1.0);
    out.text((PAD_L + 22.0, (HEAD_H - th) / 2.0, CARD_W - 2.0 * PAD_L - 22.0, th), &title, BODY_PT, Paint::Ink, 1.0, false, false);
    out.hits.push(((0.0, 0.0, CARD_W, HEAD_H), Hit::NamesBack));
    out.line((0.0, HEAD_H, CARD_W, 1.0), Paint::Hairline);
    let room = (h - HEAD_H - 1.0).max(0.0);
    // A short card keeps its height: the names take what is left, with no space around them.
    let gap = if room >= 2.0 * LIST_GAP + 2.0 * NAME_ROW_H { LIST_GAP } else { 0.0 };
    let mut spec = ListSpec { view: (8.0, HEAD_H + 1.0 + gap, CARD_W - 16.0, room - 2.0 * gap), content_h: names.list.len() as f64 * NAME_ROW_H, ..ListSpec::default() };
    let w = spec.view.2;
    for (k, name) in names.list.iter().enumerate() {
        let nh = m(name, BODY_PT, 1.0e4).1;
        spec.pieces.push(Piece::Text { r: (10.0, k as f64 * NAME_ROW_H + (NAME_ROW_H - nh) / 2.0, w - 20.0, nh), text: name.clone(), pt: BODY_PT, paint: Paint::Ink, opacity: 1.0, right: false, wrap: false });
    }
    out.list = Some(spec);
    out
}

impl RuleViews {
    /// The names behind the count of the open card: those of the one rule a rule's own card, a
    /// setup, edit or delete card is about. None when the card shows them all already.
    pub fn names(&self) -> Option<&Names> {
        let names = match &self.view {
            // Only a rule's own card has the count, so the list opens from it and goes back to it.
            View::Viewer(v) if v.single => &v.rows.first()?.names,
            View::Viewer(_) => return None,
            View::Setup(s) => &s.steps.iter().find(|s| s.names.opens())?.names,
            View::Edit(e) => &e.fields.iter().find(|f| f.names.opens())?.names,
            View::Delete(d) => &d.names,
            View::None | View::Picker(_) | View::Usage(_) => return None,
        };
        names.opens().then_some(names)
    }

    /// The names body at the height of the `normal` one while the list is open, else `normal`.
    pub fn names_or(&self, m: Measure, normal: Scene) -> Scene {
        match self.names().filter(|_| self.names_open.is_some()) {
            Some(names) => body(m, names, normal.h),
            None => normal,
        }
    }

    /// A click on the count or the way back; None for every other hit. Going back puts the card's
    /// own list where it was.
    pub fn names_click(&mut self, hit: Hit) -> Option<Act> {
        match (hit, self.names_open) {
            (Hit::Count, None) if self.names().is_some() => (self.names_open, self.list_offset) = (Some(self.list_offset), 0.0),
            (Hit::NamesBack, Some(earlier)) => (self.names_open, self.list_offset) = (None, earlier),
            (Hit::Count | Hit::NamesBack, _) => return Some(Act::None),
            _ => return None,
        }
        self.rev += 1;
        Some(Act::Redraw)
    }

    /// Esc steps back out of an open list; true when it did.
    pub fn names_escape(&mut self) -> bool { self.names_click(Hit::NamesBack) == Some(Act::Redraw) }

    /// Tab opens the list from the keyboard while no search is typing; true when it did.
    pub fn names_key_open(&mut self) -> bool { !self.searching && self.names_click(Hit::Count) == Some(Act::Redraw) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native::inline_rules::card_shell::shell_layout::fake;
    use serde_json::json;

    fn names(n: usize) -> Vec<String> { (0..n).map(|i| if i == 3 { "a-very-long-website-name-that-cannot-fit-in-one-row-of-the-list.example.com".to_string() } else { format!("site{i}.com") }).collect() }

    fn table(n: usize) -> serde_json::Value {
        let target = if n > 1 { format!("site0.com +{}", n - 1) } else { "site0.com".to_string() };
        json!({ "rules_table": { "rows": [{ "id": "rule-001", "name": "Video", "target": target, "targets": names(n), "noun": "websites", "enabled": true }] } })
    }

    /// The count is on the rule's own card, which a tap on its row asks for.
    fn rule_card(n: usize) -> serde_json::Value {
        json!({ "rule_form": { "rule_id": "rule-001", "editing": false, "fields": [], "view": table(n)["rules_table"]["rows"][0] } })
    }

    #[test]
    fn the_count_opens_all_names_at_a_fixed_height_with_a_way_back() {
        let mut v = RuleViews::default();
        v.from_reply(&table(21));
        assert!(v.names().is_none() && v.click(Hit::Count) == Act::None, "the list has no count");
        v.from_reply(&rule_card(21));
        let closed = v.scene(&fake, 14.0).unwrap();
        assert!(closed.hits.iter().any(|(_, h)| *h == Hit::Count), "the count is a tap area");
        assert!(closed.pieces.iter().any(|p| matches!(p, Piece::Text { text, paint: Paint::Ink, .. } if text == "and 20 more")), "the card shows the count in words, as plain as the name");
        assert!(closed.pieces.iter().any(|p| matches!(p, Piece::Dots { text, .. } if text == "and 20 more")), "a dotted line marks the words that open the list");
        assert!(!closed.pieces.iter().any(|p| matches!(p, Piece::Strong { text, .. } if text.contains("20"))), "the count is not heavier than the name");
        assert!(!closed.pieces.iter().any(|p| matches!(p, Piece::Text { text, .. } if text == "site5.com")), "the card does not list every name");
        assert_eq!(v.click(Hit::Count), Act::Redraw);
        let open = v.scene(&fake, 14.0).unwrap();
        assert_eq!(open.h, closed.h, "the card does not grow");
        let list = open.list.as_ref().expect("a list of names");
        assert_eq!(list.content_h, 21.0 * NAME_ROW_H);
        assert!(list.max_offset() > 0.0 && list.view.3 < list.content_h, "the list scrolls inside a fixed height");
        assert!(list.view.1 + list.view.3 < open.h - 1.0, "the list stays inside the card");
        assert_eq!(list.wheel(0.0, 50.0, list.view.1 + 5.0, 60.0), Some(60.0));
        let texts = list.pieces.iter().filter(|p| matches!(p, Piece::Text { .. })).count();
        assert_eq!(texts, 21, "every name is there");
        assert!(list.pieces.iter().all(|p| matches!(p, Piece::Text { r, wrap: false, .. } if r.0 + r.2 <= list.view.2)), "a long name is cut to its row");
        assert!(open.pieces.iter().any(|p| matches!(p, Piece::Text { text, .. } if text == "21 websites")));
        assert!(open.hits.iter().any(|(_, h)| *h == Hit::NamesBack), "a way back");
        assert!(!open.hits.iter().any(|(_, h)| *h == Hit::Count));
        assert!(open.pieces.iter().any(|p| matches!(p, Piece::Icon { kind: IconKind::Back, .. })), "the way back is a drawn mark");
        assert!(v.names_escape() && v.names_open.is_none(), "Esc steps back");
        assert_eq!(v.scene(&fake, 14.0).unwrap().h, closed.h);
        assert!(v.names_key_open() && v.names_open.is_some(), "a key press opens it");
        assert_eq!(v.click(Hit::NamesBack), Act::Redraw);
        assert!(v.names_open.is_none() && v.list_offset == 0.0);
    }

    /// The setup, edit and delete cards of one rule with 21 targets.
    fn other_cards() -> [(&'static str, Value); 3] {
        let target = json!({ "field": "target", "label": "Target", "value": "site0.com +20", "targets": names(21), "noun": "websites", "chosen": true, "locked": false });
        [
            ("setup", json!({ "rule_form": { "stage": "step", "done": [target.clone()], "fields": [{ "field": "schedule", "label": "Schedule", "value": "", "chosen": false }] } })),
            ("edit", json!({ "rule_form": { "editing": true, "fields": [target] } })),
            ("delete", json!({ "delete_confirm": { "name": "Video", "target": "site0.com +20", "schedule": "Always On", "targets": names(21), "noun": "websites" } })),
        ]
    }

    #[test]
    fn the_count_opens_the_same_list_on_the_setup_edit_and_delete_cards() {
        for (card, event) in other_cards() {
            let mut v = RuleViews::default();
            v.from_reply(&event);
            assert_eq!(v.report()["kind"], card);
            let closed = v.scene(&fake, 14.0).unwrap();
            let (r, _) = *closed.hits.iter().find(|(_, h)| *h == Hit::Count).unwrap_or_else(|| panic!("{card}: the count is a tap area"));
            let (x, y) = (r.0 + r.2 / 2.0, r.1 + r.3 / 2.0);
            let first = closed.hits.iter().find(|(r, _)| x >= r.0 && x < r.0 + r.2 && y >= r.1 && y < r.1 + r.3).map(|(_, h)| *h);
            assert_eq!(first, Some(Hit::Count), "{card}: the row under the count does not take the click");
            assert_eq!(v.click(Hit::Count), Act::Redraw, "{card}");
            let open = v.scene(&fake, 14.0).unwrap();
            assert_eq!(open.h, closed.h, "{card} does not grow");
            let list = open.list.as_ref().unwrap();
            assert!(list.view.3 > 0.0 && list.view.1 + list.view.3 <= open.h, "{card}: the names stay inside");
            assert!(list.max_offset() > 0.0 && list.content_h == 21.0 * NAME_ROW_H, "{card} scrolls every name");
            assert_eq!(v.click(Hit::NamesBack), Act::Redraw, "{card}");
            assert_eq!(format!("{:?}", v.scene(&fake, 14.0).unwrap()), format!("{closed:?}"), "{card} is back as it was");
        }
    }

    #[test]
    fn going_back_restores_the_card_and_new_names_or_a_search_close_the_list() {
        let mut v = RuleViews::default();
        v.from_reply(&rule_card(21));
        v.list_offset = 40.0;
        assert_eq!(v.click(Hit::Count), Act::Redraw);
        assert_eq!(v.list_offset, 0.0, "the names start at the top");
        v.list_offset = 90.0;
        let mut same = rule_card(21);
        same["in_place"] = json!(true);
        assert!(v.in_place(&same) && v.names_open.is_some(), "the same names stay open");
        assert_eq!(v.list_offset, 90.0);
        assert_eq!(v.click(Hit::NamesBack), Act::Redraw);
        assert_eq!(v.list_offset, 40.0, "the card's own list is where it was");
        assert_eq!(v.click(Hit::Count), Act::Redraw);
        let mut changed = rule_card(9);
        changed["in_place"] = json!(true);
        assert!(v.in_place(&changed) && v.names_open.is_none(), "other names close the list");
        assert_eq!(v.click(Hit::Count), Act::Redraw);
        v.set_query("vid");
        assert!(v.names_open.is_none(), "a search closes the list");
    }

    #[test]
    fn a_long_first_name_is_cut_and_the_count_stays_whole() {
        let list = Names { list: names(21), noun: "websites".into() };
        let long = format!("{}.example.com +20", "long-name-".repeat(9));
        for right in [false, true] {
            let mut out = Scene::default();
            assert!(count_line(&fake, &mut out, (100.0, 0.0, 150.0), &long, &list, right));
            let (end, wide) = out.pieces.iter().find_map(|p| match p { Piece::Text { r, text, .. } if text == "and 20 more" => Some((r.0 + r.2, r.2)), _ => None }).unwrap();
            assert!((end - 250.0).abs() < 0.01, "the count ends on the edge: {end}");
            assert!(wide >= fake("and 20 more", BODY_PT, 1.0e4).0, "the count keeps its full width: {wide}");
            assert!(out.pieces.iter().all(|p| !matches!(p, Piece::Text { r, .. } | Piece::Dots { r, .. } if r.0 < 100.0 || r.0 + r.2 > 250.0)));
        }
    }

    #[test]
    fn one_target_shows_only_its_name_and_has_no_count() {
        let mut v = RuleViews::default();
        v.from_reply(&rule_card(1));
        let scene = v.scene(&fake, 14.0).unwrap();
        assert!(!scene.hits.iter().any(|(_, h)| *h == Hit::Count));
        assert_eq!(v.click(Hit::Count), Act::None);
        assert!(v.names_open.is_none());
    }
}
