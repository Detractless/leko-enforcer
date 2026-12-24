//! Drawn checks of the Settings page: every pixel is neutral gray except the red "Exit" row, in
//! the dark and the light theme, and the scene key `menu` draws the page with each row lit. The
//! Models page has the same checks, with the Claude and Gemini icons as the only colors.

use super::render_check::{draw, tinted_in, Scene};
use crate::corner_column::SIDE;
use crate::native::model_strip::strip_sizes::BAR_W;
use crate::native::model_strip::strip_lists::ModelChoice;
use crate::native::model_strip::strip_sizes::{BUTTON_PAD, ICON_W, ROW_H};
use crate::native::settings_pages::model_rows;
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
        for hot in [None, Some("row0"), Some("row1"), Some("row2")] {
            let out = scene.play(&scene_line(theme, hot, "menu"));
            let (bx, by, bw, bh) = bar_in_window(&out, &scene);
            let win = &out["layout"]["window"];
            let (buf, pw, _) = autoreleasepool(|_| draw(&scene.root, win[2].as_f64().unwrap(), win[3].as_f64().unwrap())).expect("a bitmap");
            let exit = row_rect(2);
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
    for hot in [None, Some("row0"), Some("row1"), Some("row2")] {
        let file = dir.join(format!("page-{}.png", hot.unwrap_or("none")));
        let mut s = scene_line("dark", hot, "menu");
        s["png"] = json!(file.to_str().unwrap());
        let out = scene.play(&s);
        assert_eq!(out["layout"]["bar"]["rows"], json!(3), "the page has three tappable rows: {out}");
        assert_eq!(out["layout"]["bar"]["list"], json!("Menu"));
        assert_eq!(out["render"]["png"], json!(file.to_str().unwrap()), "{out}");
        let grow = out["layout"]["card_h"].as_f64().unwrap() - closed["layout"]["card_h"].as_f64().unwrap();
        assert_eq!(grow, 75.0, "the card grows 75 pt over the closed bar");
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
    for (state, scroll, items) in [("none", 0.0, 4), ("mixed", 0.0, 4), ("nine", 0.0, 9), ("nine", 64.0, 9)] {
        let file = dir.join(format!("models-{state}-{scroll}.png"));
        let (out, _, _) = models_scene(&mut scene, "dark", state, None, json!({ "page_scroll": scroll, "png": file.to_str().unwrap() }));
        assert_eq!(out["layout"]["bar"]["list"], json!("Menu"), "{out}");
        assert_eq!(out["layout"]["bar"]["rows"], json!(items), "{state}: one row per model: {out}");
        assert_eq!(out["render"]["png"], json!(file.to_str().unwrap()), "{out}");
        shots.push((out["layout"]["card_h"].as_f64().unwrap(), std::fs::read(&file).unwrap()));
    }
    assert_eq!(shots[0].0, shots[1].0, "four rows are as tall in either state");
    assert!(shots[2].0 > shots[1].0 && shots[2].0 == shots[3].0, "nine rows stay eight rows tall, scrolled or not");
    for i in 0..shots.len() { for j in i + 1..shots.len() { assert_ne!(shots[i].1, shots[j].1, "states {i} and {j} look the same"); } }
    std::fs::remove_dir_all(&dir).unwrap();
}
