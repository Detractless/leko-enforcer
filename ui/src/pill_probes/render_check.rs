//! `--render-probe`: draws the real pill and card layers offscreen into an sRGB RGBA
//! bitmap and reports painted pixels, pixels whose red, green and blue differ, and the
//! most common opaque gray levels. Also the anchor probe behind the debug snapshot: where
//! the window, capsule and card really are on screen, and which layers are animating.

use crate::card::{COMPACT_W, SLOT_H};
use crate::move_mode::{card_placement, panel_window};
use crate::native::card_layers::{CardLayers, CARD_GAP, CARD_W};
use crate::native::controller::Controller;
use crate::native::palette::palette;
use crate::native::pill_layers::{canvas, rect, PillLayers};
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

/// The window, capsule and card in global top-left points. `model` is where a layer
/// rests; `live` is where it is drawn right now, part way through any animation.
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
        "capsule": place("capsule"), "card": place("card"), "inside": inside, "moving": moving })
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

/// One JSON scene per line: {"theme", "t", "msgs": [...], "hover", "move", "max_h", "scroll"}.
/// Scenes build on each other, like one pill receiving messages over time.
pub fn run() {
    // Same tree as the panel: a plain root holding the flipped top-left canvas.
    let root = CALayer::new();
    let top = canvas(&root, 1.0, 1.0);
    let mut pill = PillLayers::new(&top);
    let mut card = CardLayers::new(&top);
    pill.set_scale(SCALE);
    card.set_scale(SCALE);
    let mut ctrl = Controller::new(false);
    for line in std::io::stdin().lock().lines() {
        let Ok(line) = line else { break };
        let Ok(v) = serde_json::from_str::<Value>(&line) else { continue };
        autoreleasepool(|_| {
            let t = v.get("t").and_then(Value::as_f64).unwrap_or(0.0);
            let p = palette(v.get("theme").and_then(Value::as_str).unwrap_or("dark"));
            for m in v.get("msgs").and_then(Value::as_array).into_iter().flatten() { ctrl.handle_message(m, t); }
            ctrl.advance(t);
            ctrl.set_hover(v.get("hover").and_then(Value::as_bool).unwrap_or(false));
            if v.get("move").and_then(Value::as_bool).unwrap_or(false) != ctrl.move_mode { ctrl.right_click(); }
            ctrl.advance(t);
            if v.get("menu").and_then(Value::as_bool).is_some_and(|open| open != ctrl.thread.menu.open) { ctrl.menu_toggle(); }
            ctrl.thread.menu.hot = match v.get("hot").and_then(Value::as_str) { Some("menu") => Hot::Menu, Some("close") => Hot::Close, Some(r) if r.starts_with("row") => Hot::Row(r[3..].parse().unwrap_or(0)), _ => Hot::None };
            let visible = ctrl.card.visible();
            let max_h = v.get("max_h").and_then(Value::as_f64).unwrap_or(600.0);
            if ctrl.card.active { card.layout(&ctrl.card, &ctrl.thread, p, max_h); }
            if let Some(dy) = v.get("scroll").and_then(Value::as_f64) { card.scroll_by(dy); }
            // A pill low on a large screen, so the card opens above it.
            let (screen, slot) = ((0.0, 0.0, 1600.0, 1200.0), (720.0, 1000.0, COMPACT_W, SLOT_H));
            let (win, at) = if visible {
                let (win, c, _) = card_placement(slot, (CARD_W, card.card_h), screen, CARD_GAP);
                (win, Some(c))
            } else { (panel_window(slot), None) };
            let (w, h) = (win.2, win.3);
            CATransaction::begin();
            CATransaction::setDisableActions(true);
            root.setBounds(rect(0.0, 0.0, w, h));
            root.setPosition(CGPoint::new(w / 2.0, h / 2.0));
            top.setFrame(rect(0.0, 0.0, w, h));
            pill.render(&mut ctrl, p, (slot.0 - win.0, slot.1 - win.1, slot.2, slot.3), t);
            match at { Some(c) => card.render(&ctrl.card, &ctrl.thread, p, c.0 - win.0, c.1 - win.1, slot.1 - win.1, t), None => card.clear() }
            CATransaction::commit();
            let _ = ctrl.take_posts();
            let out = match draw(&root, w, h) {
                Some((buf, pw, ph)) => { let mut s = summarize(&buf); s["width"] = json!(pw); s["height"] = json!(ph); s }
                None => json!({ "error": "no bitmap" }),
            };
            let layout = json!({ "layers": card.report(), "card_h": card.card_h, "content_h": card.content_h, "scroll": card.scroll });
            println!("{}", json!({ "state": ctrl.visual_state(), "card": visible, "layout": layout, "render": out }));
        });
    }
}
