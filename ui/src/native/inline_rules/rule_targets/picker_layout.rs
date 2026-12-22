//! The target picker body: a 30 px search, a one column checklist of 28 px rows (a 14x14 r=4
//! checkbox, the name, a faint tag) that scrolls inside at most 164 px, and a bottom bar with the
//! chosen names and a primary "Use N Apps/Websites" button.

use super::Picker;
use crate::native::inline_rules::card_shell::inner_scroll::ListSpec;
use crate::native::inline_rules::card_shell::search_box::{self, SEARCH_H};
use crate::native::inline_rules::card_shell::shell_layout::{bar, Btn, IconKind, Measure, Paint, Piece, Scene, BODY_PT, CARD_W, PAD_L, PAD_R, PAD_T};
use crate::native::inline_rules::Hit;

pub const ROW_H: f64 = 28.0;
pub const LIST_MAX_H: f64 = 164.0;
/// The one column: as wide as the card inside its side padding.
const COL_W: f64 = CARD_W - PAD_L - PAD_R;

fn list(m: Measure, picker: &Picker, shown: &[usize]) -> ListSpec {
    let rows = shown.len();
    let mut spec = ListSpec { view: (PAD_L, 0.0, COL_W, (rows as f64 * ROW_H).min(LIST_MAX_H)), content_h: rows as f64 * ROW_H, ..ListSpec::default() };
    for (k, &i) in shown.iter().enumerate() {
        let item = &picker.items[i];
        let checked = picker.is_checked(&item.id);
        let r = (0.0, k as f64 * ROW_H, COL_W, ROW_H);
        if checked { spec.pieces.push(Piece::Box { r, radii: [7.0; 4], fill: Paint::UserBubble, stroke: Paint::ListenBorder, opacity: 1.0, name: "pick-checked" }); }
        let cb = (r.0 + 8.0, r.1 + 7.0, 14.0, 14.0);
        let (fill, stroke) = if checked { (Paint::Ink, Paint::Ink) } else { (Paint::Clear, Paint::CloseBorder) };
        spec.pieces.push(Piece::Box { r: cb, radii: [4.0; 4], fill, stroke, opacity: 1.0, name: "checkbox" });
        if checked { spec.pieces.push(Piece::Icon { kind: IconKind::Check, r: (cb.0 + 2.0, cb.1 + 2.0, 10.0, 10.0), paint: Paint::Fill, opacity: 1.0 }); }
        let tag_w = if item.tag.is_empty() { 0.0 } else { m(&item.tag, 10.0, 1.0e4).0.ceil() + 6.0 };
        let th = m(&item.name, BODY_PT, 1.0e4).1;
        spec.pieces.push(Piece::Text { r: (r.0 + 30.0, r.1 + (ROW_H - th) / 2.0, COL_W - 30.0 - 8.0 - tag_w, th), text: item.name.clone(), pt: BODY_PT, paint: Paint::Ink, opacity: 1.0, right: false, wrap: false });
        if tag_w > 0.0 {
            let gh = m(&item.tag, 10.0, 1.0e4).1;
            spec.pieces.push(Piece::Text { r: (r.0 + COL_W - 8.0 - tag_w + 6.0, r.1 + (ROW_H - gh) / 2.0, tag_w - 6.0, gh), text: item.tag.clone(), pt: 10.0, paint: Paint::Muted, opacity: 0.6, right: true, wrap: false });
        }
        spec.hits.push((r, Hit::Pick(i)));
    }
    spec
}

/// The picker body for `picker` filtered by `query`.
pub fn body(m: Measure, picker: &Picker, query: &str, searching: bool) -> Scene {
    let mut out = Scene::default();
    search_box::draw(m, &mut out, (PAD_L, PAD_T, CARD_W - PAD_L - PAD_R), query, &picker.placeholder(), searching);
    let top = PAD_T + SEARCH_H + 10.0;
    let shown = picker.visible(query);
    let custom = picker.custom_site(query);
    let mut y = top;
    if let Some(site) = &custom {
        let r = (PAD_L, y, CARD_W - PAD_L - PAD_R, ROW_H);
        out.boxed(r, [7.0; 4], Paint::Hover, Paint::Hover, 1.0, "custom-row");
        let cb = (r.0 + 8.0, r.1 + 7.0, 14.0, 14.0);
        out.boxed(cb, [4.0; 4], Paint::Clear, Paint::CloseBorder, 1.0, "checkbox");
        out.icon(IconKind::Plus, (cb.0 + 2.0, cb.1 + 2.0, 10.0, 10.0), Paint::Muted, 1.0);
        let label = format!("Block {site}");
        let th = m(&label, BODY_PT, 1.0e4).1;
        out.text((r.0 + 30.0, r.1 + (ROW_H - th) / 2.0, r.2 - 38.0, th), &label, BODY_PT, Paint::Ink, 1.0, false, false);
        out.hits.push((r, Hit::Custom));
        y += ROW_H + 6.0;
    }
    if shown.is_empty() {
        if custom.is_none() {
            let th = m("No matches", BODY_PT, 1.0e4).1;
            out.text((PAD_L + 8.0, top + 4.0, COL_W - 8.0, th), "No matches", BODY_PT, Paint::Muted, 1.0, false, false);
            y += th + 8.0;
        }
    } else {
        let mut spec = list(m, picker, &shown);
        spec.view.1 = y;
        y += spec.view.3 + 4.0;
        out.list = Some(spec);
    }
    let n = picker.checked_count();
    let btn = Btn { label: picker.use_label(), primary: true, opacity: if n == 0 { 0.45 } else { 1.0 }, hit: Hit::Bar(0) };
    out.h = y + bar(m, y, &picker.chosen_names(), &[btn], &mut out);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native::inline_rules::card_shell::shell_layout::fake;
    use crate::native::inline_rules::rule_targets::Item;

    fn picker(n: usize, checked: &[&str]) -> Picker {
        let items = (0..n).map(|i| Item { id: format!("app:/A{i}"), name: format!("App {i}"), tag: if i == 0 { "Running".into() } else { String::new() } }).collect();
        Picker { apps: true, items, checked: checked.iter().map(|s| s.to_string()).collect(), node: "pick_app".into() }
    }

    #[test]
    fn one_column_of_28px_rows_with_a_capped_scrolling_list() {
        let scene = body(&fake, &picker(40, &["app:/A1"]), "", false);
        let list = scene.list.as_ref().unwrap();
        assert_eq!((list.view.3, list.content_h), (164.0, 1120.0));
        let rows: Vec<_> = list.hits.iter().map(|(r, _)| (r.0, r.1, r.3)).collect();
        assert_eq!((rows[0], rows[1]), ((0.0, 0.0, 28.0), (0.0, 28.0, 28.0)), "one row under the other");
        let boxes = list.pieces.iter().filter(|p| matches!(p, Piece::Box { r, radii, name: "checkbox", .. } if r.2 == 14.0 && r.3 == 14.0 && radii[0] == 4.0)).count();
        assert_eq!(boxes, 40);
        assert_eq!(list.pieces.iter().filter(|p| matches!(p, Piece::Box { fill: Paint::UserBubble, stroke: Paint::ListenBorder, .. })).count(), 1);
        let small = body(&fake, &picker(3, &[]), "", false);
        assert_eq!(small.list.as_ref().unwrap().view.3, 84.0, "a short list is as tall as its rows");
    }

    /// AC-019: one column inside the 316 wide card; the search box, the typed-site row, every
    /// list row, the tag and the bar all lie within 0..CONTENT_W.
    #[test]
    fn the_picker_shows_one_column_that_fits_the_316_point_card() {
        use crate::corner_column::CONTENT_W;
        let p = Picker { apps: false, items: (0..9).map(|i| Item { id: format!("site{i}.com"), name: format!("site{i}.com"), tag: if i == 0 { "Running".into() } else { String::new() } }).collect(), checked: vec!["site1.com".into()], node: "pick_site".into() };
        let scene = body(&fake, &p, "", false);
        let typed = body(&fake, &p, "zzz.com", true);
        assert!(typed.hits.iter().any(|(_, h)| *h == Hit::Custom), "the typed-site row is there");
        assert!(typed.hits.iter().all(|(r, _)| r.0 >= 0.0 && r.0 + r.2 <= CONTENT_W + 0.01), "the typed-site row is inside");
        let list = scene.list.as_ref().unwrap();
        let inside = |r: (f64, f64, f64, f64)| r.0 >= -0.01 && r.0 + r.2 <= CONTENT_W + 0.01;
        assert!(inside(list.view) && list.view.2 == CONTENT_W - PAD_L - PAD_R, "the list view is the card inside its padding");
        assert_eq!(list.hits.len(), 9);
        assert!(list.hits.iter().all(|(r, _)| r.0 == 0.0 && r.2 == list.view.2), "every row is the one column wide");
        let ys: Vec<f64> = list.hits.iter().map(|(r, _)| r.1).collect();
        assert!(ys.windows(2).all(|w| w[1] - w[0] == ROW_H), "rows stack one per line: {ys:?}");
        for piece in &list.pieces {
            if let Piece::Box { r, .. } | Piece::Icon { r, .. } | Piece::Text { r, .. } = piece { assert!(inside((r.0 + list.view.0, r.1, r.2, r.3)), "{r:?} leaves the card"); }
        }
        for piece in &scene.pieces {
            if let Piece::Box { r, .. } | Piece::Icon { r, .. } | Piece::Text { r, .. } = piece { assert!(inside(*r), "{r:?} leaves the card"); }
        }
        assert!(scene.hits.iter().all(|(r, _)| inside(*r)), "the search row and the buttons stay inside");
        assert!(scene.hits.iter().any(|(_, h)| *h == Hit::Bar(0)));
    }

    #[test]
    fn a_typed_site_row_sits_above_the_filtered_list() {
        let p = Picker { apps: false, items: vec![Item { id: "open.spotify.com".into(), name: "open.spotify.com".into(), tag: String::new() }], checked: vec![], node: "pick_site".into() };
        let scene = body(&fake, &p, "spotify.com", true);
        assert!(scene.hits.iter().any(|(_, h)| *h == Hit::Custom), "the typed-site row is clickable");
        let words = |s: &Scene| s.pieces.iter().filter_map(|p| match p { Piece::Text { text, .. } => Some(text.clone()), _ => None }).collect::<Vec<_>>();
        assert!(words(&scene).contains(&"Block spotify.com".to_string()));
        let list = scene.list.as_ref().unwrap();
        assert_eq!(list.view.1, PAD_T + SEARCH_H + 10.0 + ROW_H + 6.0, "the list starts under the row");
        assert_eq!(list.hits.len(), 1, "the matching suggestion stays listed");
        let no_match = body(&fake, &p, "zzz", true);
        assert!(words(&no_match).contains(&"No matches".to_string()), "text that is not a site shows no row");
        assert!(no_match.hits.iter().all(|(_, h)| *h != Hit::Custom));
    }

    #[test]
    fn bar_lists_chosen_names_and_dims_at_zero() {
        let words = |s: &Scene| s.pieces.iter().filter_map(|p| match p { Piece::Text { text, .. } => Some(text.clone()), _ => None }).collect::<Vec<_>>();
        let two = body(&fake, &picker(4, &["app:/A1", "app:/A2"]), "", false);
        let w = words(&two);
        assert!(w.contains(&"Use 2 Apps".to_string()) && w.contains(&"App 1, App 2".to_string()), "{w:?}");
        let none = body(&fake, &picker(4, &[]), "", false);
        assert!(none.pieces.iter().any(|p| matches!(p, Piece::Box { opacity, name: "bar-button", .. } if (*opacity - 0.45).abs() < 1e-6)));
        let empty = body(&fake, &picker(4, &[]), "zzz", true);
        assert!(empty.list.is_none() && words(&empty).contains(&"No matches".to_string()));
    }
}
