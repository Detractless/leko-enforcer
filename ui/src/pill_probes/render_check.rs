//! `--render-probe`: draws the real pill and card layers offscreen into an sRGB RGBA
//! bitmap and reports painted pixels, pixels whose red, green and blue differ, and the
//! most common opaque gray levels. Also the anchor probe behind the debug snapshot: where
//! the window, capsule and card really are on screen, and which layers are animating.

use super::png_writer::{straight_alpha, write_png};
use crate::native::rest_pill::pill_sizes::{PILL_H, PILL_W};
use crate::corner_column::{open_in_place, placement};
use crate::move_mode::panel_window;
use crate::native::card_layers::CardLayers;
use crate::native::controller::Controller;
use crate::native::palette::palette;
use crate::native::pill_layers::{canvas, rect, PillLayers};
use crate::native::model_strip::strip_lists::{ModelChoice, Open};
use crate::native::thread::corner_menu::Hot;
use objc2::rc::{autoreleasepool, Retained};
use objc2_app_kit::NSPanel;
use objc2_core_foundation::{CGPoint, CGRect};
use objc2_core_graphics::{kCGColorSpaceSRGB, CGBitmapContextCreate, CGColorSpace, CGContext};
use objc2_quartz_core::{CALayer, CATransaction};
use serde_json::{json, Value};
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::io::BufRead;

const SCALE: f64 = 2.0;
const PREMULTIPLIED_LAST: u32 = 1;

/// Draws `root` into an sRGB RGBA bitmap (row 0 is the top) and returns the bytes and pixel size.
pub fn draw(root: &CALayer, w: f64, h: f64) -> Option<(Vec<u8>, usize, usize)> {
    let (pw, ph) = ((w * SCALE).ceil() as usize, (h * SCALE).ceil() as usize);
    let mut buf = vec![0u8; pw * ph * 4];
    let space = CGColorSpace::with_name(Some(unsafe { kCGColorSpaceSRGB }))?;
    let ctx = unsafe { CGBitmapContextCreate(buf.as_mut_ptr().cast(), pw, ph, 8, pw * 4, Some(&space), PREMULTIPLIED_LAST) }?;
    CGContext::set_should_smooth_fonts(Some(&ctx), false);
    CGContext::scale_ctm(Some(&ctx), SCALE, SCALE);
    root.renderInContext(&ctx);
    drop(ctx);
    Some((buf, pw, ph))
}

thread_local! { static MOVING: RefCell<BTreeSet<String>> = const { RefCell::new(BTreeSet::new()) }; }

/// Remembers every animation now attached under `layer` as "name:key", until the next
/// anchor report. Unnamed layers count under their nearest named parent as "parent/*".
pub fn note_moving(layer: &CALayer, parent: &str) {
    let name = layer.name().map(|n| n.to_string());
    let shown = name.clone().unwrap_or_else(|| format!("{parent}/*"));
    if let Some(keys) = layer.animationKeys() {
        MOVING.with(|m| m.borrow_mut().extend(keys.iter().map(|key| format!("{shown}:{key}"))));
    }
    let Some(subs) = (unsafe { layer.sublayers() }) else { return };
    for sub in subs.iter() { note_moving(&sub, name.as_deref().unwrap_or(parent)); }
}

fn find(layer: &CALayer, wanted: &str) -> Option<Retained<CALayer>> {
    for sub in unsafe { layer.sublayers() }?.iter() {
        if sub.name().is_some_and(|n| n.to_string() == wanted) { return Some(sub); }
        if let Some(hit) = find(&sub, wanted) { return Some(hit); }
    }
    None
}

/// A layer's rect in the layer named "root" (window points, y up), one parent at a time.
fn in_root(layer: Retained<CALayer>) -> CGRect {
    let (mut r, mut at) = (layer.bounds(), layer);
    while at.name().map_or(true, |n| n.to_string() != "root") {
        let Some(up) = at.superlayer() else { break };
        r = at.convertRect_toLayer(r, Some(&up));
        at = up;
    }
    r
}

/// The window, capsule, card and the grow's shape in global top-left points. `model` is where a
/// layer rests; `live` is where it is drawn right now, part way through any animation.
/// `inside` names the capsule's own sublayers and `moving` lists the noted animations.
pub fn anchor_report(window: &NSPanel, root: &CALayer, primary_h: f64) -> Value {
    let f = window.frame();
    let global = |r: CGRect| json!([f.origin.x + r.origin.x, primary_h - (f.origin.y + r.origin.y + r.size.height), r.size.width, r.size.height]);
    let place = |name: &str| find(root, name).filter(|l| !l.isHidden()).map(|l| {
        let live = unsafe { l.presentationLayer() }.unwrap_or_else(|| l.clone());
        json!({ "model": global(in_root(l)), "live": global(in_root(live)) })
    });
    let inside: Vec<String> = find(root, "capsule").and_then(|c| unsafe { c.sublayers() })
        .map(|subs| subs.iter().filter_map(|s| s.name().map(|n| n.to_string())).collect()).unwrap_or_default();
    let moving: Vec<String> = MOVING.with(|m| std::mem::take(&mut *m.borrow_mut())).into_iter().collect();
    json!({ "window": [f.origin.x, primary_h - (f.origin.y + f.size.height), f.size.width, f.size.height],
        "capsule": place("capsule"), "card": place("card"), "shape": place("grow-shape"), "inside": inside, "moving": moving })
}

fn summarize(buf: &[u8]) -> Value {
    let (mut painted, mut non_gray, mut max_diff) = (0u64, 0u64, 0u8);
    let mut opaque: BTreeMap<u8, u64> = BTreeMap::new();
    for px in buf.chunks_exact(4) {
        if px[3] == 0 { continue; }
        painted += 1;
        let diff = px[0].abs_diff(px[1]).max(px[1].abs_diff(px[2])).max(px[0].abs_diff(px[2]));
        if diff > 0 { non_gray += 1; max_diff = max_diff.max(diff); }
        if px[3] == 255 { *opaque.entry(px[0]).or_default() += 1; }
    }
    let mut levels: Vec<(u8, u64)> = opaque.into_iter().collect();
    levels.sort_by(|a, b| b.1.cmp(&a.1));
    levels.truncate(8);
    let levels: Vec<Value> = levels.iter().map(|(l, n)| json!([format!("#{l:02X}{l:02X}{l:02X}"), n])).collect();
    json!({ "painted": painted, "non_gray": non_gray, "max_diff": max_diff, "levels": levels })
}

/// How many drawn pixels inside `r` (window points, top-left origin) are not a neutral gray.
/// The pill is gray like the column, so the column is counted apart from it.
pub(super) fn tinted_in(buf: &[u8], pw: usize, scale: f64, r: (f64, f64, f64, f64)) -> u64 {
    let px = |v: f64| (v * scale).round().max(0.0) as usize;
    let (x1, y0, y1) = (px(r.0 + r.2).min(pw), px(r.1), px(r.1 + r.3));
    let x0 = px(r.0).min(x1);
    let rows = buf.chunks_exact(pw.max(1) * 4).take(y1).skip(y0);
    rows.flat_map(|row| row[x0 * 4..x1 * 4].chunks_exact(4)).filter(|p| p[3] != 0 && (p[0] != p[1] || p[1] != p[2])).count() as u64
}

/// When the scene line has a `png` key, writes the drawn picture there and reports the name
/// under `png`, or the reason under `png_error`. A failed write never stops the probe.
fn report_png(v: &Value, s: &mut Value, buf: &mut [u8], pw: usize, ph: usize) {
    let Some(file) = v.get("png").and_then(Value::as_str) else { return };
    straight_alpha(buf);
    match write_png(std::path::Path::new(file), buf, pw, ph) { Ok(()) => s["png"] = json!(file), Err(e) => s["png_error"] = json!(e) }
}

/// The bar's scene keys: `model` (one of the four names; its tool counts as set up unless
/// `tools` lists the set-up ones) and `list` (`models`, `menu`, or none). The older `menu: true`
/// still opens the menu.
fn apply_bar(ctrl: &mut Controller, v: &Value) {
    if let Some(name) = v.get("model").and_then(Value::as_str) {
        let tools = v.get("tools").cloned().unwrap_or_else(|| json!([name]));
        ctrl.thread.menu.lists.follow(ModelChoice::from_value(&json!({ "chosenModel": name, "modelTools": tools })));
    }
    let list = v.get("list").and_then(Value::as_str).or_else(|| v.get("menu").and_then(Value::as_bool).filter(|on| *on).map(|_| "menu"));
    // "added" and "nine" draw the bar's list over a written list with an added model, or with 9 rows.
    if let Some(kind) = list.filter(|k| super::local_pick::is_added_list(k)) { super::local_pick::fill(&mut ctrl.thread.menu.lists, kind); }
    ctrl.thread.menu.lists.open = match list { Some("models" | "added" | "nine") => Open::Models, Some("menu") => Open::Menu, _ => Open::Folded };
    ctrl.thread.menu.lists.page = Default::default();
    // "models": "none", "mixed" or "nine" draws the Models page over that written list, "page_scroll" moves its rows.
    if let Some(state) = v.get("models").and_then(Value::as_str) {
        let e = |id: &str, group: &str, st: &str| json!({ "id": id, "name": format!("{}{}", id[..1].to_uppercase(), &id[1..]), "group": group, "state": st });
        let list: Vec<Value> = match state {
            "none" => vec![e("instant", "device", "missing"), e("claude", "tool", "connect"), e("gemini", "tool", "connect"), e("codex", "tool", "connect")],
            "nine" => ["instant", "tiny", "small"].iter().map(|n| e(n, "device", "ready")).chain(["claude", "gemini", "codex", "tool-7", "tool-8", "tool-9"].iter().map(|n| e(n, "tool", "ready"))).collect(),
            "ring" => vec![e("instant", "device", "loading"), e("tiny", "device", "missing"), e("claude", "tool", "ready"), e("gemini", "tool", "connect")],
            _ => vec![e("instant", "device", "missing"), e("claude", "tool", "ready"), e("gemini", "tool", "connect"), e("codex", "tool", "ready")],
        };
        ctrl.thread.menu.lists.follow(ModelChoice::from_value(&json!({ "modelList": list })));
        // "ring": Instant is at 40 percent and Tiny failed with the hint "Offline".
        if state == "ring" { for ev in [json!({ "id": "instant", "percent": 40 }), json!({ "id": "tiny", "status": "offline" })] { ctrl.thread.menu.lists.progress(&ev); } }
        ctrl.thread.menu.lists.show_models_page();
        if let Some(dy) = v.get("page_scroll").and_then(Value::as_f64) { ctrl.thread.menu.lists.scroll_by(dy); }
    }
    // "add": true draws the Add model page over a list with two models to add.
    if v.get("add").and_then(Value::as_bool) == Some(true) {
        let e = |id: &str, size: &str| json!({ "id": id, "name": id, "size": size });
        ctrl.thread.menu.lists.follow(ModelChoice::from_value(&json!({ "modelList": [{ "id": "instant", "name": "Instant", "group": "device", "state": "ready" }], "addModels": [e("tiny", "850 MB"), e("small", "1.5 GB")] })));
        ctrl.thread.menu.lists.show_models_page();
        ctrl.thread.menu.lists.show_add_page();
    }
    // "one_model": true draws Claude's own page; "one_model": "hub", "long", "file", "instant", "candidate" or "big" draws that kind of page.
    match v.get("one_model") {
        Some(Value::Bool(true)) => crate::native::settings_pages::one_model::scene(&mut ctrl.thread.menu.lists),
        Some(Value::String(kind)) => crate::native::settings_pages::one_model::scene_kind(&mut ctrl.thread.menu.lists, kind),
        _ => {}
    }
    // "browse": "popular", "search", "searching", "empty", "offline", "busy", "long" (12 models) or "five" draws the Browse models page; "page_scroll" moves its rows.
    if let Some(kind) = v.get("browse").and_then(Value::as_str) { crate::native::settings_pages::browse_models::browse_rows::scene(&mut ctrl.thread.menu.lists, kind); if let Some(dy) = v.get("page_scroll").and_then(Value::as_f64) { ctrl.thread.menu.lists.scroll_by(dy); } }
    // "form", "form_filled", "armed" and "add_empty" draw the add forms, "Sure?" and the short Add model page.
    super::add_form_scenes::apply(&mut ctrl.thread.menu.lists, v);
    // "muted": true draws the Settings page with its switch on.
    if let Some(muted) = v.get("muted").and_then(Value::as_bool) { ctrl.thread.menu.muted = muted; }
    // "list_ms": [0, 64] draws the list as it stands 64 ms into opening or folding.
    for at in v.get("list_ms").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_f64) { ctrl.thread.menu.step(at); }
}

/// The probe's layer tree and pill, kept between scenes.
pub(super) struct Scene { pub(super) root: Retained<CALayer>, top: Retained<CALayer>, pill: PillLayers, pub(super) card: CardLayers, ctrl: Controller }

/// One JSON scene per line: {"theme", "t", "msgs": [...], "model", "tools", "list", "hot",
/// "hold_ms", "max_h", "scroll", "corner", "pill": [x, y], "footer", "pointer_in", "png": "<file>"}.
/// Scenes build on each other, like one pill receiving messages over time.
pub fn run() {
    let mut scene = Scene::new();
    for line in std::io::stdin().lock().lines() {
        let Ok(line) = line else { break };
        let Ok(v) = serde_json::from_str::<Value>(&line) else { continue };
        println!("{}", scene.play(&v));
    }
}

impl Scene {
    pub(super) fn new() -> Scene {
        // Same tree as the panel: a plain root holding the flipped top-left canvas.
        let root = CALayer::new();
        let top = canvas(&root, 1.0, 1.0);
        let mut pill = PillLayers::new(&top);
        let mut card = CardLayers::new(&top);
        pill.set_scale(SCALE);
        card.set_scale(SCALE);
        Scene { root, top, pill, card, ctrl: Controller::new(false) }
    }

    /// Draws one scene and returns its report line.
    pub(super) fn play(&mut self, v: &Value) -> Value {
        let Scene { root, top, pill, card, ctrl } = self;
        autoreleasepool(|_| {
            let t = v.get("t").and_then(Value::as_f64).unwrap_or(0.0);
            let p = palette(v.get("theme").and_then(Value::as_str).unwrap_or("dark"));
            for m in v.get("msgs").and_then(Value::as_array).into_iter().flatten() { ctrl.handle_message(m, t); }
            ctrl.advance(t);
            apply_bar(ctrl, v);
            // "hold_ms": 525 draws the bar as it stands 525 ms into a hold; without it nothing is held.
            ctrl.thread.menu.hold = Default::default();
            if let Some(ms) = v.get("hold_ms").and_then(Value::as_f64) { ctrl.thread.menu.hold.press(t - ms, (0.0, 0.0)); }
            ctrl.thread.menu.hot = match v.get("hot").and_then(Value::as_str) { Some(r) if r.starts_with("row") => Hot::Row(r[3..].parse().unwrap_or(0)), _ => Hot::None };
            // "names_open": true taps the count of the picked rule, so its list of every name is drawn.
            if v.get("names_open").and_then(Value::as_bool) == Some(true) { ctrl.thread.rules.click(crate::native::inline_rules::Hit::Count); }
            // "details_ms": 100 taps the chevron and draws the slide 100 ms in; 400 draws the details at rest.
            if let Some(ms) = v.get("details_ms").and_then(Value::as_f64) { ctrl.thread.rules.slide_probe(t, ms); }
            let visible = ctrl.card.visible();
            // A pill low on a large screen, unless the scene places it; the bar opens on its spot.
            let spot = |i: usize, or: f64| v.get("pill").and_then(|a| a.get(i)).and_then(Value::as_f64).unwrap_or(or);
            let (screen, slot) = ((0.0, 0.0, 1600.0, 1200.0), (spot(0, 720.0), spot(1, 1000.0), PILL_W, PILL_H));
            let room = open_in_place::tallest(screen);
            let max_h = v.get("max_h").and_then(Value::as_f64).map_or(room, |h| h.min(room));
            let footer = v.get("footer").and_then(Value::as_bool).unwrap_or(false);
            ctrl.fit_bar();
            if ctrl.card.active { card.footer_h = if footer { ctrl.footer.height() } else { 0.0 }; card.layout(&ctrl.card, &ctrl.thread, p, max_h); }
            if let Some(dy) = v.get("scroll").and_then(Value::as_f64) { card.scroll_by(dy); }
            card.fit_page(&mut ctrl.thread.menu, slot, screen);
            let at = visible.then(|| open_in_place::bar_rect(slot, screen, card.card_h));
            let win = placement::window(panel_window(slot), at.map(|_| card.wide_room(slot, screen, 0.0)));
            ctrl.thread.menu.pointer_in = v.get("pointer_in").and_then(Value::as_bool).unwrap_or(ctrl.thread.menu.hot != Hot::None);
            let (w, h) = (win.2, win.3);
            CATransaction::begin();
            CATransaction::setDisableActions(true);
            root.setBounds(rect(0.0, 0.0, w, h));
            root.setPosition(CGPoint::new(w / 2.0, h / 2.0));
            top.setFrame(rect(0.0, 0.0, w, h));
            pill.render(ctrl, p, (slot.0 - win.0, slot.1 - win.1, slot.2, slot.3), t);
            match at { Some(c) => card.render(&ctrl.card, &ctrl.thread, p, c.0 - win.0, c.1 - win.1, t), None => card.clear() }
            CATransaction::commit();
            if footer && visible { card.render_footer(&ctrl.footer, &ctrl.thread.menu, p, false, t); }
            let _ = ctrl.take_posts();
            let out = match draw(root, w, h) {
                Some((mut buf, pw, ph)) => {
                    let mut s = summarize(&buf);
                    (s["width"], s["height"]) = (json!(pw), json!(ph));
                    if let Some(c) = at { s["column_non_gray"] = json!(tinted_in(&buf, pw, pw as f64 / w, (c.0 - win.0, c.1 - win.1, c.2, c.3))); }
                    report_png(v, &mut s, &mut buf, pw, ph);
                    s
                }
                None => json!({ "error": "no bitmap" }),
            };
            let menu = &ctrl.thread.menu;
            let bar = json!({ "model": menu.lists.shown_name(), "list": format!("{:?}", menu.lists.open), "rows": menu.rows_open(), "top": menu.top_h() });
            let layout = json!({ "layers": card.report(), "card_h": card.card_h, "content_h": card.content_h, "scroll": card.scroll, "column": at, "window": win, "bar": bar });
            json!({ "state": ctrl.visual_state(), "card": visible, "layout": layout, "render": out })
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scene_keys_model_and_list_draw_the_four_states_of_the_bar() {
        let dir = std::env::temp_dir().join(format!("leko-scene-bar-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let mut scene = Scene::new();
        let thread = [json!({ "type": "state", "state": "thinking", "query": "What is on my list?" }), json!({ "type": "reply_card", "text": "Two items." })];
        scene.play(&json!({ "t": 0.0, "msgs": thread, "footer": true }));
        let mut shots = Vec::new();
        for (model, list) in [("instant", None), ("instant", Some("models")), ("claude", None), ("claude", Some("models")), ("claude", Some("menu"))] {
            let file = dir.join(format!("{model}-{}.png", list.unwrap_or("closed")));
            let mut s = json!({ "t": 400.0, "footer": true, "model": model, "tools": ["claude"], "png": file.to_str().unwrap() });
            if let Some(l) = list { s["list"] = json!(l); }
            let out = scene.play(&s);
            let bar = &out["layout"]["bar"];
            assert_eq!(bar["model"], json!(if model == "claude" { "Claude" } else { "Instant" }));
            assert_eq!(bar["rows"], json!(match list { Some("models") => Some(3), Some(_) => Some(4), None => None }));
            assert_eq!(out["render"]["png"], json!(file.to_str().unwrap()), "{out}");
            shots.push((out["layout"]["card_h"].as_f64().unwrap(), std::fs::read(&file).unwrap()));
        }
        // An open list of tools makes the column 105 pt taller, Claude in use adds the 9 pt line band to its list (114), and the Settings page adds 107 pt; closing it again gives the height back.
        assert_eq!((shots[1].0 - shots[0].0, shots[3].0 - shots[2].0, shots[4].0 - shots[2].0), (105.0, 114.0, 107.0));
        assert_eq!(shots[0].0, shots[2].0);
        for i in 0..shots.len() { for j in i + 1..shots.len() { assert_ne!(shots[i].1, shots[j].1, "states {i} and {j} look the same"); } }
        let back = scene.play(&json!({ "t": 500.0, "footer": true }));
        assert_eq!((back["layout"]["card_h"].as_f64().unwrap(), &back["layout"]["bar"]["rows"]), (shots[0].0, &json!(null)), "a scene with no list folds it");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_scene_with_hold_ms_draws_the_hold_shade_and_a_scene_without_it_draws_none() {
        let mut scene = Scene::new();
        scene.play(&json!({ "t": 0.0, "msgs": [{ "type": "reply_card", "text": "Two items.", "query": "What is on my list?" }], "footer": true }));
        let mut shade = |s: Value| scene.play(&s)["layout"]["layers"]["shade"].clone();
        assert_eq!(shade(json!({ "t": 1000.0, "footer": true, "hold_ms": 200.0 })), json!([0.0, 76.0]), "a click of a fifth of a second has no width of shade yet");
        assert_eq!(shade(json!({ "t": 1000.0, "footer": true, "hold_ms": 525.0 })), json!([174.0, 76.0]), "half way across the closed bar");
        assert_eq!(shade(json!({ "t": 1000.0, "footer": true, "hold_ms": 800.0, "list": "menu" })), json!([348.0, 183.0]), "all the way across the Settings page");
        assert_eq!(shade(json!({ "t": 1000.0, "footer": true, "hold_ms": 800.0, "list": "models" })), json!([348.0, 181.0]), "and across the open model list");
        assert_eq!(shade(json!({ "t": 1000.0, "footer": true })), json!(null), "no hold, no shade");
    }

    #[test]
    fn a_scene_with_a_png_key_writes_the_picture_and_a_failed_write_is_reported() {
        let dir = std::env::temp_dir().join(format!("leko-scene-png-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let (w, h) = (24.0, 10.0);
        let scene = |png: Option<&std::path::Path>| {
            let v = png.map_or(json!({ "t": 0.0 }), |p| json!({ "png": p.to_str().unwrap() }));
            let (mut buf, pw, ph) = autoreleasepool(|_| {
                let root = CALayer::new();
                root.setBounds(rect(0.0, 0.0, w, h));
                root.setPosition(CGPoint::new(w / 2.0, h / 2.0));
                draw(&root, w, h).expect("a bitmap")
            });
            let mut s = summarize(&buf);
            report_png(&v, &mut s, &mut buf, pw, ph);
            s
        };
        let good = dir.join("scene.png");
        let first = scene(Some(&good));
        assert_eq!(first["png"], json!(good.to_str().unwrap()));
        assert!(first.get("png_error").is_none());
        let bytes = std::fs::read(&good).unwrap();
        assert_eq!(bytes[..8], [0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]);
        // A folder that is not there: the scene reports the error and the next scene still runs.
        let bad = dir.join("no-such-folder").join("scene.png");
        let failed = scene(Some(&bad));
        assert!(failed.get("png").is_none() && failed["png_error"].as_str().is_some_and(|e| !e.is_empty()), "{failed}");
        assert!(!bad.exists());
        let later = scene(Some(&good));
        assert_eq!(later["png"], json!(good.to_str().unwrap()));
        // No png key: nothing is written or reported.
        let plain = scene(None);
        assert!(plain.get("png").is_none() && plain.get("png_error").is_none());
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
