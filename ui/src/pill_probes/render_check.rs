//! `--render-probe`: draws the real pill and card layers offscreen into an sRGB RGBA
//! bitmap and reports painted pixels, pixels whose red, green and blue differ, and the
//! most common opaque gray levels.

use crate::card::{CAPSULE_INSET, COMPACT_H, COMPACT_W, SLOT_H};
use crate::native::card_layers::{CardLayers, WIN_EXTRA, WIN_W};
use crate::native::controller::Controller;
use crate::native::palette::palette;
use crate::native::pill_layers::{rect, PillLayers};
use objc2::rc::autoreleasepool;
use objc2_core_foundation::CGPoint;
use objc2_core_graphics::{kCGColorSpaceSRGB, CGBitmapContextCreate, CGColorSpace, CGContext};
use objc2_quartz_core::{CALayer, CATransaction};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::io::BufRead;

const SCALE: f64 = 2.0;
const PREMULTIPLIED_LAST: u32 = 1;

/// Draws `root` into an sRGB RGBA bitmap and returns the bytes and pixel size.
fn draw(root: &CALayer, w: f64, h: f64) -> Option<(Vec<u8>, usize, usize)> {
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
    let root = CALayer::new();
    let mut pill = PillLayers::new(&root);
    let mut card = CardLayers::new(&root);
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
            let visible = ctrl.card.visible();
            let max_h = v.get("max_h").and_then(Value::as_f64).unwrap_or(600.0);
            if ctrl.card.active { card.layout(&ctrl.card, p, max_h); }
            if let Some(dy) = v.get("scroll").and_then(Value::as_f64) { card.scroll_by(dy); }
            let (w, h, slot) = if visible {
                (WIN_W, card.card_h + WIN_EXTRA, ((WIN_W - COMPACT_W) / 2.0, CAPSULE_INSET, COMPACT_W, SLOT_H))
            } else {
                (COMPACT_W, COMPACT_H, (0.0, CAPSULE_INSET, COMPACT_W, SLOT_H))
            };
            CATransaction::begin();
            CATransaction::setDisableActions(true);
            root.setBounds(rect(0.0, 0.0, w, h));
            root.setPosition(CGPoint::new(w / 2.0, h / 2.0));
            pill.render(&mut ctrl, p, slot, t);
            if visible { card.render(&ctrl.card, p, WIN_EXTRA, t) } else { card.clear() }
            CATransaction::commit();
            let _ = ctrl.take_posts();
            let out = match draw(&root, w, h) {
                Some((buf, pw, ph)) => { let mut s = summarize(&buf); s["width"] = json!(pw); s["height"] = json!(ph); s }
                None => json!({ "error": "no bitmap" }),
            };
            let layout = json!({ "card_h": card.card_h, "content_h": card.content_h, "scroll": card.scroll });
            println!("{}", json!({ "state": ctrl.visual_state(), "card": visible, "layout": layout, "render": out }));
        });
    }
}
