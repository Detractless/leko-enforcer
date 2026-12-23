//! Drawn checks of the Settings page: every pixel is neutral gray except the red "Exit" row, in
//! the dark and the light theme, and the scene key `menu` draws the page with each row lit.

use super::render_check::{draw, tinted_in, Scene};
use crate::corner_column::SIDE;
use crate::native::model_strip::strip_sizes::BAR_W;
use crate::native::settings_pages::page_sizes::{page_h, row_rect};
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
        for hot in [None, Some("row0"), Some("row1")] {
            let out = scene.play(&scene_line(theme, hot, "menu"));
            let (bx, by, bw, bh) = bar_in_window(&out, &scene);
            let win = &out["layout"]["window"];
            let (buf, pw, _) = autoreleasepool(|_| draw(&scene.root, win[2].as_f64().unwrap(), win[3].as_f64().unwrap())).expect("a bitmap");
            let exit = row_rect(1);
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
    for hot in [None, Some("row0"), Some("row1")] {
        let file = dir.join(format!("page-{}.png", hot.unwrap_or("none")));
        let mut s = scene_line("dark", hot, "menu");
        s["png"] = json!(file.to_str().unwrap());
        let out = scene.play(&s);
        assert_eq!(out["layout"]["bar"]["rows"], json!(2), "the page has two tappable rows: {out}");
        assert_eq!(out["layout"]["bar"]["list"], json!("Menu"));
        assert_eq!(out["render"]["png"], json!(file.to_str().unwrap()), "{out}");
        let grow = out["layout"]["card_h"].as_f64().unwrap() - closed["layout"]["card_h"].as_f64().unwrap();
        assert_eq!(grow, 43.0, "the card grows 43 pt over the closed bar");
        shots.push(std::fs::read(&file).unwrap());
    }
    for i in 0..shots.len() { for j in i + 1..shots.len() { assert_ne!(shots[i], shots[j], "rows {i} and {j} look the same"); } }
    std::fs::remove_dir_all(&dir).unwrap();
}
