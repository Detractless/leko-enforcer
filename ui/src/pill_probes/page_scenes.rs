//! Drawn checks of the Settings page: every pixel is neutral gray except the red "Exit" row, in
//! the dark and the light theme, and the scene key `menu` draws the page with each row lit. The
//! Models page has the same checks, with the Claude and Gemini icons as the only colors.

use super::render_check::{draw, tinted_in, Scene};
use crate::corner_column::SIDE;
use crate::native::model_strip::strip_sizes::BAR_W;
use crate::native::model_strip::strip_lists::ModelChoice;
use crate::native::model_strip::strip_sizes::{BUTTON_PAD, DIVIDER_H, ICON_W, ROW_H, STRIP_H, TITLE_X};
use crate::native::settings_pages::model_rows;
use crate::native::settings_pages::state_icons::Glyph;
use crate::native::settings_pages::page_rows::PageRow;
use crate::native::settings_pages::page_sizes::{page_h, page_h_of, row_rect, row_rect_of};
use objc2::rc::autoreleasepool;
use serde_json::{json, Value};

const SCALE: f64 = 2.0;

/// The bar's rect in window points: the column's corner, the side margin and the footer's top.
fn bar_in_window(out: &Value, scene: &Scene) -> (f64, f64, f64, f64) {
    let layout = &out["layout"];
    let (win, col) = (&layout["window"], &layout["column"]);
    let n = |v: &Value, i: usize| v[i].as_f64().unwrap_or_else(|| panic!("{out}"));
    let card = &scene.card;
    let (x, y) = (n(col, 0) - n(win, 0) + SIDE, n(col, 1) - n(win, 1) + card.card_h - card.footer_h + card.chips_h);
    (x, y, BAR_W, page_h())
}

fn scene_line(theme: &str, hot: Option<&str>, list: &str) -> Value {
    let mut s = json!({ "t": 400.0, "footer": true, "theme": theme, "model": "instant", "list": list });
    if let Some(h) = hot { s["hot"] = json!(h); }
    s
}

fn started() -> Scene {
    let mut scene = Scene::new();
    scene.play(&json!({ "t": 0.0, "msgs": [{ "type": "reply_card", "text": "Two items.", "query": "What is on my list?" }], "footer": true }));
    scene
}

/// The back arrow's box on a page whose bar starts at (`bx`, `by`): the same place on every page.
fn arrow_box(bx: f64, by: f64) -> (f64, f64, f64, f64) {
    let (w, h) = Glyph::Back.size();
    (bx + TITLE_X, by + (STRIP_H - DIVIDER_H - h) / 2.0, w, h)
}

/// Each drawn pixel in `r` (window points) as [r, g, b], alpha not zero.
fn painted(buf: &[u8], pw: usize, r: (f64, f64, f64, f64)) -> Vec<[u8; 3]> {
    let px = |v: f64| (v * SCALE).round().max(0.0) as usize;
    let (x0, x1) = (px(r.0), px(r.0 + r.2).min(pw));
    buf.chunks_exact(pw * 4).take(px(r.1 + r.3)).skip(px(r.1))
        .flat_map(|row| row[x0 * 4..x1 * 4].chunks_exact(4).filter(|p| p[3] != 0).map(|p| [p[0], p[1], p[2]]).collect::<Vec<_>>()).collect()
}

#[test]
fn the_settings_page_is_gray_except_the_red_exit_row_in_dark_and_light() {
    let mut scene = started();
    for (theme, red) in [("dark", [0xFF, 0x62, 0x59]), ("light", [0xC4, 0x26, 0x1D])] {
        for hot in [None, Some("row0"), Some("row1"), Some("row2"), Some("row3")] {
            let out = scene.play(&scene_line(theme, hot, "menu"));
            let (bx, by, bw, bh) = bar_in_window(&out, &scene);
            let win = &out["layout"]["window"];
            let (buf, pw, _) = autoreleasepool(|_| draw(&scene.root, win[2].as_f64().unwrap(), win[3].as_f64().unwrap())).expect("a bitmap");
            let exit = row_rect(3);
            let exit_rect = (bx + exit.0, by + exit.1, exit.2, exit.3);
            // Everything above the Exit row (title, Mute voice, switch, line) and below it is gray.
            let (above, below) = ((bx, by, bw, exit.1), (bx, by + exit.1 + exit.3, bw, bh - exit.1 - exit.3));
            for (name, r) in [("above", above), ("below", below)] {
                assert_eq!(tinted_in(&buf, pw, SCALE, r), 0, "{theme} {hot:?}: {name} the Exit row is neutral gray");
            }
            let tinted: Vec<[u8; 3]> = painted(&buf, pw, exit_rect).into_iter().filter(|p| p[0] != p[1] || p[1] != p[2]).collect();
            assert!(tinted.len() > 20, "{theme} {hot:?}: the Exit word and icon are drawn in color, got {}", tinted.len());
            assert!(tinted.iter().all(|p| p[0] > p[1] && p[0] > p[2]), "{theme} {hot:?}: every colored pixel leans red");
            let near = |p: &[u8; 3]| p.iter().zip(red).all(|(a, b)| a.abs_diff(b) <= 24);
            assert!(tinted.iter().any(near), "{theme} {hot:?}: some pixel is the red {red:?}");
            // The back arrow is drawn in the top row, and it is neutral gray, never the red of Exit.
            let arrow = arrow_box(bx, by);
            assert!(painted(&buf, pw, arrow).len() > 5, "{theme} {hot:?}: the back arrow is drawn");
            assert_eq!(tinted_in(&buf, pw, SCALE, arrow), 0, "{theme} {hot:?}: the arrow is neutral gray");
        }
    }
}

#[test]
fn scene_key_menu_draws_the_settings_page_with_each_row_lit() {
    let dir = std::env::temp_dir().join(format!("leko-page-scenes-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let mut scene = started();
    let closed = scene.play(&scene_line("dark", None, "closed"));
    let mut shots = Vec::new();
    for hot in [None, Some("row0"), Some("row1"), Some("row2"), Some("row3")] {
        let file = dir.join(format!("page-{}.png", hot.unwrap_or("none")));
        let mut s = scene_line("dark", hot, "menu");
        s["png"] = json!(file.to_str().unwrap());
        let out = scene.play(&s);
        assert_eq!(out["layout"]["bar"]["rows"], json!(4), "the page has four tappable rows: {out}");
        assert_eq!(out["layout"]["bar"]["list"], json!("Menu"));
        assert_eq!(out["render"]["png"], json!(file.to_str().unwrap()), "{out}");
        let grow = out["layout"]["card_h"].as_f64().unwrap() - closed["layout"]["card_h"].as_f64().unwrap();
        assert_eq!(grow, 107.0, "the card grows 107 pt over the closed bar");
        // The picture shows the back arrow before the title word, as the Models page does.
        let (bx, by, _, _) = bar_in_window(&out, &scene);
        let win = &out["layout"]["window"];
        let (buf, pw, _) = autoreleasepool(|_| draw(&scene.root, win[2].as_f64().unwrap(), win[3].as_f64().unwrap())).expect("a bitmap");
        assert!(painted(&buf, pw, arrow_box(bx, by)).len() > 5, "the menu scene draws the back arrow, hot {hot:?}");
        shots.push(std::fs::read(&file).unwrap());
    }
    for i in 0..shots.len() { for j in i + 1..shots.len() { assert_ne!(shots[i], shots[j], "rows {i} and {j} look the same"); } }
    std::fs::remove_dir_all(&dir).unwrap();
}

/// The Models page as the probe draws it for `state`: the answer, the bar's rect (window points)
/// and the page's rows. The list is the one the probe writes for "mixed", so the height follows
/// from the page's own row rule.
fn models_scene(scene: &mut Scene, theme: &str, state: &str, hot: Option<&str>, extra: Value) -> (Value, (f64, f64, f64, f64), Vec<PageRow>) {
    let mut s = scene_line(theme, hot, "menu");
    s["models"] = json!(state);
    if let (Some(to), Some(from)) = (s.as_object_mut(), extra.as_object()) { to.extend(from.clone()); }
    let out = scene.play(&s);
    let (x, y, w, _) = bar_in_window(&out, scene);
    let e = |id: &str, name: &str, group: &str, st: &str| json!({ "id": id, "name": name, "group": group, "state": st });
    let list = json!({ "modelList": [e("instant", "Instant", "device", "missing"), e("claude", "Claude", "tool", "ready"), e("gemini", "Gemini", "tool", "connect"), e("codex", "Codex", "tool", "ready")] });
    let rows = model_rows::rows(&ModelChoice::from_value(&list));
    (out, (x, y, w, page_h_of(&rows)), rows)
}

#[test]
fn the_models_page_is_gray_except_the_two_colored_model_icons_in_dark_and_light() {
    let mut scene = started();
    for theme in ["dark", "light"] {
        for hot in [None, Some("row0"), Some("row1"), Some("row2")] {
            let (out, (bx, by, bw, bh), rows) = models_scene(&mut scene, theme, "mixed", hot, json!({}));
            let win = &out["layout"]["window"];
            let (buf, pw, _) = autoreleasepool(|_| draw(&scene.root, win[2].as_f64().unwrap(), win[3].as_f64().unwrap())).expect("a bitmap");
            // Items in order: Instant (0), Claude (1), Gemini (2), Codex (3).
            let icon_box = |i: usize| { let r = row_rect_of(&rows, i).unwrap(); (bx + r.0 + BUTTON_PAD, by + r.1 + (ROW_H - ICON_W) / 2.0, ICON_W, ICON_W) };
            let (claude, gemini) = (icon_box(1), icon_box(2));
            let (all, c, g) = (tinted_in(&buf, pw, SCALE, (bx, by, bw, bh)), tinted_in(&buf, pw, SCALE, claude), tinted_in(&buf, pw, SCALE, gemini));
            assert!(c > 20 && g > 20, "{theme} {hot:?}: the Claude and Gemini icons keep their colors ({c}, {g})");
            assert_eq!(all, c + g, "{theme} {hot:?}: every other pixel of the page is neutral gray, no red");
        }
    }
}

#[test]
fn scene_key_models_draws_the_models_page_in_each_state() {
    let dir = std::env::temp_dir().join(format!("leko-models-scenes-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let mut scene = started();
    let mut shots = Vec::new();
    for (state, scroll, items) in [("none", 0.0, 5), ("mixed", 0.0, 5), ("nine", 0.0, 10), ("nine", 64.0, 10)] {
        let file = dir.join(format!("models-{state}-{scroll}.png"));
        let (out, _, _) = models_scene(&mut scene, "dark", state, None, json!({ "page_scroll": scroll, "png": file.to_str().unwrap() }));
        assert_eq!(out["layout"]["bar"]["list"], json!("Menu"), "{out}");
        assert_eq!(out["layout"]["bar"]["rows"], json!(items), "{state}: one row per model: {out}");
        assert_eq!(out["render"]["png"], json!(file.to_str().unwrap()), "{out}");
        shots.push((out["layout"]["card_h"].as_f64().unwrap(), std::fs::read(&file).unwrap()));
    }
    assert_eq!(shots[0].0, shots[1].0, "the same rows are as tall in either state");
    assert!(shots[2].0 > shots[1].0 && shots[2].0 == shots[3].0, "nine rows stay eight rows tall, scrolled or not");
    for i in 0..shots.len() { for j in i + 1..shots.len() { assert_ne!(shots[i].1, shots[j].1, "states {i} and {j} look the same"); } }
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn the_ring_the_hints_and_the_add_model_page_are_gray_in_dark_and_light() {
    use crate::native::settings_pages::page_rows::Action;
    use crate::native::settings_pages::state_icons::ICON_BOX;
    use std::collections::HashSet;
    let mut scene = started();
    for theme in ["dark", "light"] {
        // The Models page with a ring at 40 percent, a hint and the plus icon: Instant (0), Tiny (1), Claude (2), Gemini (3), Add model (4).
        let (out, (bx, by, _, _), rows) = {
            let mut s = scene_line(theme, None, "menu");
            s["models"] = json!("ring");
            let out = scene.play(&s);
            let (x, y, w, _) = bar_in_window(&out, &scene);
            let e = |id: &str, name: &str, group: &str, st: &str| json!({ "id": id, "name": name, "group": group, "state": st });
            let list = json!({ "modelList": [e("instant", "Instant", "device", "loading"), e("tiny", "Tiny", "device", "missing"), e("claude", "Claude", "tool", "ready"), e("gemini", "Gemini", "tool", "connect")] });
            let rows = model_rows::rows(&ModelChoice::from_value(&list));
            (out, (x, y, w, page_h_of(&rows)), rows)
        };
        assert_eq!(out["layout"]["bar"]["rows"], json!(5), "{theme}: {out}");
        let win = &out["layout"]["window"];
        let (buf, pw, _) = autoreleasepool(|_| draw(&scene.root, win[2].as_f64().unwrap(), win[3].as_f64().unwrap())).expect("a bitmap");
        let row = |i: usize| { let r = row_rect_of(&rows, i).unwrap(); (bx + r.0, by + r.1, r.2, r.3) };
        for i in [0, 1, 4] { assert_eq!(tinted_in(&buf, pw, SCALE, row(i)), 0, "{theme}: row {i} (ring, hint, plus icon) is neutral gray"); }
        let mark = |i: usize| { let r = row(i); (r.0 + r.2 - crate::native::model_strip::strip_sizes::BUTTON_PAD - ICON_BOX, r.1 + (ROW_H - ICON_BOX) / 2.0, ICON_BOX, ICON_BOX) };
        let colors = |r| painted(&buf, pw, r).into_iter().collect::<HashSet<_>>().len();
        assert!(colors(mark(0)) > 1, "{theme}: the ring is drawn over the row");
        let hint = { let m = mark(1); (m.0 - 60.0, m.1, 56.0, ICON_BOX) };
        assert!(colors(hint) > 1, "{theme}: the hint is drawn beside the download mark");
        // The Add model page: a back arrow, the title, two rows with their sizes.
        let mut s = scene_line(theme, None, "menu");
        s["add"] = json!(true);
        let out = scene.play(&s);
        let (x, y, w, _) = bar_in_window(&out, &scene);
        let add_rows = vec![PageRow::Item(Action::AddKey), PageRow::Item(Action::AddTool), PageRow::Item(Action::AddHub), PageRow::Item(Action::AddFile), PageRow::Line, PageRow::Item(Action::AddEntry(0)), PageRow::Item(Action::AddEntry(1))];
        let win = &out["layout"]["window"];
        let (buf, pw, _) = autoreleasepool(|_| draw(&scene.root, win[2].as_f64().unwrap(), win[3].as_f64().unwrap())).expect("a bitmap");
        assert_eq!(out["layout"]["bar"]["rows"], json!(6), "{theme}: {out}");
        assert_eq!(tinted_in(&buf, pw, SCALE, (x, y, w, page_h_of(&add_rows))), 0, "{theme}: the Add model page is neutral gray");
    }
}

/// The page of one model (`key` "one_model" with `kind` true, or a kind word) or the Browse page
/// (`key` "browse"): the answer, the bar's rect (window points) and the page's rows.
fn one_model_scene(scene: &mut Scene, theme: &str, key: &str, kind: Value, hot: Option<&str>, extra: Value) -> (Value, (f64, f64, f64, f64), Vec<PageRow>) {
    use crate::native::model_strip::strip_lists::StripLists;
    use crate::native::settings_pages::{browse_models::browse_rows, one_model};
    let mut s = scene_line(theme, hot, "menu");
    s[key] = kind.clone();
    if let (Some(to), Some(from)) = (s.as_object_mut(), extra.as_object()) { to.extend(from.clone()); }
    let out = scene.play(&s);
    let (x, y, w, _) = bar_in_window(&out, scene);
    let mut lists = StripLists::default();
    match (key, &kind) {
        ("browse", Value::String(k)) => browse_rows::scene(&mut lists, k),
        (_, Value::String(k)) => one_model::scene_kind(&mut lists, k),
        _ => one_model::scene(&mut lists),
    }
    let rows = lists.page_rows();
    (out, (x, y, w, page_h_of(&rows)), rows)
}

#[test]
fn the_model_page_is_gray_except_the_red_remove_row_in_dark_and_light() {
    let mut scene = started();
    for (theme, red) in [("dark", [0xFF, 0x62, 0x59]), ("light", [0xC4, 0x26, 0x1D])] {
        for hot in [None, Some("row0")] {
            let (out, (bx, by, bw, bh), rows) = one_model_scene(&mut scene, theme, "one_model", json!(true), hot, json!({}));
            assert_eq!((out["layout"]["bar"]["rows"].as_u64(), bh), (Some(1), page_h_of(&rows)), "{theme}: {out}");
            let win = &out["layout"]["window"];
            let (buf, pw, _) = autoreleasepool(|_| draw(&scene.root, win[2].as_f64().unwrap(), win[3].as_f64().unwrap())).expect("a bitmap");
            let r = row_rect_of(&rows, 0).unwrap();
            let remove = (bx + r.0, by + r.1, r.2, r.3);
            // The model's own icon stands in front of its name and keeps its color; nothing else above "Remove" has any.
            let (ix, iw) = (bx + crate::native::settings_pages::page_sizes::title_x() - 1.0, ICON_W + 2.0);
            assert!(tinted_in(&buf, pw, SCALE, (ix, by, iw, STRIP_H)) > 20, "{theme} {hot:?}: the model's icon is drawn in its own color in front of the name");
            for (name, part) in [("left of the icon is", (bx, by, ix - bx, STRIP_H)), ("right of the icon is", (ix + iw, by, bx + bw - ix - iw, STRIP_H)), ("under the title, above the Remove row, is", (bx, by + STRIP_H, bw, r.1 - STRIP_H)), ("below the Remove row is", (bx, by + r.1 + r.3, bw, bh - r.1 - r.3))] {
                assert_eq!(tinted_in(&buf, pw, SCALE, part), 0, "{theme} {hot:?}: {name} neutral gray");
            }
            let tinted: Vec<[u8; 3]> = painted(&buf, pw, remove).into_iter().filter(|p| p[0] != p[1] || p[1] != p[2]).collect();
            assert!(tinted.len() > 20 && tinted.iter().all(|p| p[0] > p[1] && p[0] > p[2]), "{theme} {hot:?}: Remove is drawn in red, got {}", tinted.len());
            assert!(tinted.iter().any(|p| p.iter().zip(red).all(|(a, b)| a.abs_diff(b) <= 24)), "{theme} {hot:?}: some pixel is the red {red:?}");
            assert!(painted(&buf, pw, arrow_box(bx, by)).len() > 5, "{theme} {hot:?}: the back arrow is drawn");
        }
        // A page that is not added has no red: its facts and the Add button are quiet gray.
        let (out, (bx, by, bw, bh), _) = one_model_scene(&mut scene, theme, "one_model", json!("candidate"), None, json!({}));
        let win = &out["layout"]["window"];
        let (buf, pw, _) = autoreleasepool(|_| draw(&scene.root, win[2].as_f64().unwrap(), win[3].as_f64().unwrap())).expect("a bitmap");
        assert_eq!(tinted_in(&buf, pw, SCALE, (bx, by + STRIP_H, bw, bh - STRIP_H)), 0, "{theme}: a model to add is neutral gray");
    }
}

#[test]
fn scene_keys_draw_each_kind_of_model_page_and_the_browse_page() {
    let dir = std::env::temp_dir().join(format!("leko-one-model-scenes-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let mut scene = started();
    let mut shots = Vec::new();
    for (key, kind) in [("one_model", "hub"), ("one_model", "long"), ("one_model", "file"), ("one_model", "instant"), ("one_model", "candidate"), ("browse", "popular"), ("browse", "empty")] {
        let file = dir.join(format!("{key}-{kind}.png"));
        let (out, _, _) = one_model_scene(&mut scene, "dark", key, json!(kind), None, json!({ "png": file.to_str().unwrap() }));
        assert_eq!(out["layout"]["bar"]["list"], json!("Menu"), "{kind}: {out}");
        assert_eq!(out["render"]["png"], json!(file.to_str().unwrap()), "{kind}: {out}");
        shots.push(std::fs::read(&file).unwrap());
    }
    for (i, a) in shots.iter().enumerate() { for b in &shots[i + 1..] { assert_ne!(a, b, "two kinds of page look the same"); } }
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn the_bar_list_with_an_added_model_is_gray_in_dark_and_light() {
    use crate::native::settings_pages::page_rows::{Action, PageRow::{Item, Line}};
    use crate::native::settings_pages::page_sizes::line_rects_of;
    let mut scene = started();
    for theme in ["dark", "light"] {
        // "added": the added model is row 0 and Claude, with its own color, is row 1, the line between them.
        let out = scene.play(&scene_line(theme, None, "added"));
        let (bx, by, _, _) = bar_in_window(&out, &scene);
        assert_eq!((out["layout"]["bar"]["list"].as_str(), out["layout"]["bar"]["rows"].as_u64()), (Some("Models"), Some(2)), "{theme}: {out}");
        let win = &out["layout"]["window"];
        let (buf, pw, _) = autoreleasepool(|_| draw(&scene.root, win[2].as_f64().unwrap(), win[3].as_f64().unwrap())).expect("a bitmap");
        let parts = [Item(Action::Entry(0)), Line, Item(Action::Entry(1))];
        let bar_row = |i: usize| row_rect_of(&parts, i).unwrap();
        let line = line_rects_of(&parts)[0];
        let line_px = painted(&buf, pw, (bx + line.0, by + line.1, line.2, line.3));
        assert!(line_px.len() > 100, "{theme}: the line is drawn between the groups");
        assert_eq!(tinted_in(&buf, pw, SCALE, (bx + line.0, by + line.1 - 4.0, line.2, 9.0)), 0, "{theme}: the line and its band are neutral gray");
        // It is the gray of the line on the Settings page, in this theme.
        let menu = scene.play(&scene_line(theme, None, "menu"));
        let (mx, my, _, _) = bar_in_window(&menu, &scene);
        let mwin = &menu["layout"]["window"];
        let (mbuf, mpw, _) = autoreleasepool(|_| draw(&scene.root, mwin[2].as_f64().unwrap(), mwin[3].as_f64().unwrap())).expect("a bitmap");
        let page_line = crate::native::settings_pages::page_sizes::line_rects()[0];
        let page_px = painted(&mbuf, mpw, (mx + page_line.0, my + page_line.1, page_line.2, page_line.3));
        assert_eq!((line_px[0], line_px.len()), (page_px[0], page_px.len()), "{theme}: the same gray and the same length as the Settings line");
        let row = |i: usize| { let r = bar_row(i); (bx + r.0, by + r.1, r.2, r.3) };
        let cube = { let r = row(0); (r.0 + BUTTON_PAD, r.1 + (ROW_H - ICON_W) / 2.0, ICON_W, ICON_W) };
        assert!(painted(&buf, pw, cube).len() > 20, "{theme}: the cube is drawn in the added model's row");
        assert_eq!(tinted_in(&buf, pw, SCALE, row(0)), 0, "{theme}: the added model's row is neutral gray");
        assert!(tinted_in(&buf, pw, SCALE, row(1)) > 20, "{theme}: Claude keeps its color, so a colored row would show");
        // "nine": 9 rows are listed, 8 are drawn, and none of them is colored (Claude is scrolled out).
        let out = scene.play(&scene_line(theme, None, "nine"));
        let (bx, by, _, _) = bar_in_window(&out, &scene);
        assert_eq!(out["layout"]["bar"]["rows"].as_u64(), Some(8), "{theme}: the list stays 8 rows tall: {out}");
        let win = &out["layout"]["window"];
        let (buf, pw, _) = autoreleasepool(|_| draw(&scene.root, win[2].as_f64().unwrap(), win[3].as_f64().unwrap())).expect("a bitmap");
        // Eight added rows, the line under them and Claude below it (out of view).
        let nine: Vec<_> = (0..8).map(|i| Item(Action::Entry(i))).chain([Line, Item(Action::Entry(8))]).collect();
        for i in 0..8 {
            let r = row_rect_of(&nine, i).unwrap();
            assert_eq!(tinted_in(&buf, pw, SCALE, (bx + r.0, by + r.1, r.2, r.3)), 0, "{theme}: row {i} of the 9 is neutral gray");
        }
    }
}
