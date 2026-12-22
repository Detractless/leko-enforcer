//! `--render-probe`: draws the real pill and card layers offscreen into an sRGB RGBA
//! bitmap and reports painted pixels, pixels whose red, green and blue differ, and the
//! most common opaque gray levels. Also the anchor probe behind the debug snapshot: where
//! the window, capsule and card really are on screen, and which layers are animating.

use crate::card::{COMPACT_W, SLOT_H};
use crate::corner_column::{placement, Corner};
use crate::move_mode::panel_window;
use crate::native::card_layers::CardLayers;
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

/// How many drawn pixels inside `r` (window points, top-left origin) are not a neutral gray.
/// The robot is colored on purpose, so the column is counted apart from it.
fn tinted_in(buf: &[u8], pw: usize, scale: f64, r: (f64, f64, f64, f64)) -> u64 {
    let px = |v: f64| (v * scale).round().max(0.0) as usize;
    let (x1, y0, y1) = (px(r.0 + r.2).min(pw), px(r.1), px(r.1 + r.3));
    let x0 = px(r.0).min(x1);
    let rows = buf.chunks_exact(pw.max(1) * 4).take(y1).skip(y0);
    rows.flat_map(|row| row[x0 * 4..x1 * 4].chunks_exact(4)).filter(|p| p[3] != 0 && (p[0] != p[1] || p[1] != p[2])).count() as u64
}

/// Turns the drawn bytes (color already scaled by alpha) into plain RGBA, as a PNG holds it.
pub fn straight_alpha(rgba: &mut [u8]) {
    for px in rgba.chunks_exact_mut(4) {
        let a = px[3] as u32;
        if a == 0 || a == 255 { continue; }
        for c in &mut px[..3] { *c = ((*c as u32 * 255 + a / 2) / a).min(255) as u8; }
    }
}

fn crc32(parts: &[&[u8]]) -> u32 {
    let mut c = !0u32;
    for b in parts.iter().flat_map(|p| p.iter()) {
        c ^= *b as u32;
        for _ in 0..8 { c = if c & 1 != 0 { 0xEDB8_8320 ^ (c >> 1) } else { c >> 1 }; }
    }
    !c
}

fn adler32(data: &[u8]) -> u32 {
    let (mut a, mut b) = (1u32, 0u32);
    for piece in data.chunks(5552) {
        for &x in piece { a += x as u32; b += a; }
        (a, b) = (a % 65521, b % 65521);
    }
    (b << 16) | a
}

/// A PNG file for `width` x `height` RGBA pixels, row 0 on top. The pixels are stored as
/// they are, not packed, so no package is needed and the file holds exactly these bytes.
pub fn encode(rgba: &[u8], width: usize, height: usize) -> Result<Vec<u8>, String> {
    if width == 0 || height == 0 || width > 1 << 20 || height > 1 << 20 || rgba.len() != width * height * 4 {
        return Err(format!("{} bytes are not a {width} x {height} picture", rgba.len()));
    }
    // Every row starts with a 0, which says the row is stored plain.
    let mut raw = Vec::with_capacity((width * 4 + 1) * height);
    for row in rgba.chunks_exact(width * 4) { raw.push(0); raw.extend_from_slice(row); }
    let mut packed = vec![0x78, 0x01];
    let mut pieces = raw.chunks(65535).peekable();
    while let Some(piece) = pieces.next() {
        packed.push(pieces.peek().is_none() as u8);
        packed.extend_from_slice(&(piece.len() as u16).to_le_bytes());
        packed.extend_from_slice(&(!(piece.len() as u16)).to_le_bytes());
        packed.extend_from_slice(piece);
    }
    packed.extend_from_slice(&adler32(&raw).to_be_bytes());
    let mut head = [(width as u32).to_be_bytes(), (height as u32).to_be_bytes()].concat();
    head.extend_from_slice(&[8, 6, 0, 0, 0]);
    let mut out = vec![0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];
    for (kind, body) in [(b"IHDR", &head[..]), (b"IDAT", &packed[..]), (b"IEND", &[][..])] {
        out.extend_from_slice(&(body.len() as u32).to_be_bytes());
        out.extend_from_slice(kind);
        out.extend_from_slice(body);
        out.extend_from_slice(&crc32(&[kind, body]).to_be_bytes());
    }
    Ok(out)
}

/// Writes the picture beside its final name first, so a half-written file is never left there.
pub fn write_png(path: &std::path::Path, rgba: &[u8], width: usize, height: usize) -> Result<(), String> {
    let bytes = encode(rgba, width, height)?;
    let part = path.with_extension("png.part");
    std::fs::write(&part, bytes).and_then(|()| std::fs::rename(&part, path)).map_err(|e| format!("{}: {e}", path.display()))
}

/// One JSON scene per line: {"theme", "t", "msgs": [...], "hover", "menu", "hot", "max_h",
/// "scroll", "corner", "pill": [x, y], "footer", "pointer_in", "png": "<file>"}.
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
            ctrl.advance(t);
            if v.get("menu").and_then(Value::as_bool).is_some_and(|open| open != ctrl.thread.menu.open) { ctrl.menu_toggle(); }
            ctrl.thread.menu.hot = match v.get("hot").and_then(Value::as_str) { Some("menu") => Hot::Menu, Some("close") => Hot::Close, Some(r) if r.starts_with("row") => Hot::Row(r[3..].parse().unwrap_or(0)), _ => Hot::None };
            let visible = ctrl.card.visible();
            // A pill low on a large screen, unless the scene places it; the column stands in its corner.
            let corner = Corner::parse(v.get("corner").and_then(Value::as_str));
            let spot = |i: usize, or: f64| v.get("pill").and_then(|a| a.get(i)).and_then(Value::as_f64).unwrap_or(or);
            let (screen, slot) = ((0.0, 0.0, 1600.0, 1200.0), (spot(0, 720.0), spot(1, 1000.0), COMPACT_W, SLOT_H));
            let room = placement::tallest(corner, slot, screen);
            let max_h = v.get("max_h").and_then(Value::as_f64).map_or(room, |h| h.min(room));
            let footer = v.get("footer").and_then(Value::as_bool).unwrap_or(false);
            if ctrl.card.active { card.footer_h = if footer { ctrl.footer.height() } else { 0.0 }; card.layout(&ctrl.card, &ctrl.thread, p, max_h); }
            if let Some(dy) = v.get("scroll").and_then(Value::as_f64) { card.scroll_by(dy); }
            let at = visible.then(|| placement::column_rect(corner, slot, screen, card.card_h));
            let win = placement::window(panel_window(slot), at);
            ctrl.thread.menu.pointer_in = v.get("pointer_in").and_then(Value::as_bool).unwrap_or(ctrl.thread.menu.hot != Hot::None);
            let (w, h) = (win.2, win.3);
            CATransaction::begin();
            CATransaction::setDisableActions(true);
            root.setBounds(rect(0.0, 0.0, w, h));
            root.setPosition(CGPoint::new(w / 2.0, h / 2.0));
            top.setFrame(rect(0.0, 0.0, w, h));
            pill.render(&mut ctrl, p, (slot.0 - win.0, slot.1 - win.1, slot.2, slot.3), t);
            match at { Some(c) => card.render(&ctrl.card, &ctrl.thread, p, c.0 - win.0, c.1 - win.1, slot.1 - win.1, t), None => card.clear() }
            CATransaction::commit();
            if footer && visible { card.render_footer(&ctrl.footer, p, false, t); }
            let _ = ctrl.take_posts();
            let out = match draw(&root, w, h) {
                Some((mut buf, pw, ph)) => {
                    let mut s = summarize(&buf);
                    (s["width"], s["height"]) = (json!(pw), json!(ph));
                    if let Some(c) = at { s["column_non_gray"] = json!(tinted_in(&buf, pw, pw as f64 / w, (c.0 - win.0, c.1 - win.1, c.2, c.3))); }
                    if let Some(file) = v.get("png").and_then(Value::as_str) {
                        straight_alpha(&mut buf);
                        match write_png(std::path::Path::new(file), &buf, pw, ph) { Ok(()) => s["png"] = json!(file), Err(e) => s["png_error"] = json!(e) }
                    }
                    s
                }
                None => json!({ "error": "no bitmap" }),
            };
            let layout = json!({ "layers": card.report(), "card_h": card.card_h, "content_h": card.content_h, "scroll": card.scroll, "column": at, "window": win });
            println!("{}", json!({ "state": ctrl.visual_state(), "card": visible, "layout": layout, "render": out }));
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native::pill_layers::cg;

    /// Reads a PNG made of plain stored pieces back by hand: (width, height, RGBA bytes).
    fn decode(png: &[u8]) -> (usize, usize, Vec<u8>) {
        assert_eq!(png[..8], [0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]);
        let word = |at: usize| u32::from_be_bytes([png[at], png[at + 1], png[at + 2], png[at + 3]]);
        let (mut at, mut size, mut packed, mut kinds) = (8, (0, 0), Vec::new(), Vec::new());
        while at < png.len() {
            let len = word(at) as usize;
            let (kind, body) = (&png[at + 4..at + 8], &png[at + 8..at + 8 + len]);
            assert_eq!(word(at + 8 + len), crc32(&[kind, body]), "a chunk's check sum is wrong");
            if kind == b"IHDR" { size = (word(at + 8) as usize, word(at + 12) as usize); assert_eq!(body[8..], [8, 6, 0, 0, 0], "8 bit RGBA"); }
            if kind == b"IDAT" { packed.extend_from_slice(body); }
            kinds.push(String::from_utf8_lossy(kind).to_string());
            at += 12 + len;
        }
        assert_eq!(kinds, ["IHDR", "IDAT", "IEND"]);
        let (mut raw, mut i) = (Vec::new(), 2);
        loop {
            let n = u16::from_le_bytes([packed[i + 1], packed[i + 2]]);
            assert_eq!(!n, u16::from_le_bytes([packed[i + 3], packed[i + 4]]));
            raw.extend_from_slice(&packed[i + 5..i + 5 + n as usize]);
            let last = packed[i] == 1;
            i += 5 + n as usize;
            if last { break; }
        }
        assert_eq!(packed[i..], adler32(&raw).to_be_bytes());
        let rows = raw.chunks_exact(size.0 * 4 + 1);
        (size.0, size.1, rows.flat_map(|row| { assert_eq!(row[0], 0); row[1..].to_vec() }).collect())
    }

    #[test]
    fn a_written_png_has_the_drawn_size_and_holds_the_same_pixels() {
        // The two check sums against their published values.
        assert_eq!((crc32(&[b"IEND"]), adler32(b"Wikipedia")), (0xAE42_6082, 0x11E6_0398));
        // A small odd-sized picture with every kind of byte.
        let tiny: Vec<u8> = (0..7 * 5 * 4).map(|i| (i * 37 % 256) as u8).collect();
        assert_eq!(decode(&encode(&tiny, 7, 5).unwrap()), (7, 5, tiny.clone()));
        for (w, h) in [(0, 5), (7, 0), (6, 5), (7, 6)] { assert!(encode(&tiny, w, h).is_err(), "{w} x {h} is not this picture"); }
        let mut half = [128, 64, 0, 128, 9, 9, 9, 255, 0, 0, 0, 0];
        straight_alpha(&mut half);
        assert_eq!(half, [255, 128, 0, 128, 9, 9, 9, 255, 0, 0, 0, 0]);
        // A real drawing, 340 x 100 pt: a solid gray box and a see-through one on a clear ground.
        let (mut buf, pw, ph) = autoreleasepool(|_| {
            let root = CALayer::new();
            root.setBounds(rect(0.0, 0.0, 340.0, 100.0));
            root.setPosition(CGPoint::new(170.0, 50.0));
            for (x, alpha) in [(12.0, 1.0), (180.0, 0.5)] {
                let part = CALayer::new();
                part.setFrame(rect(x, 20.0, 140.0, 60.0));
                part.setBackgroundColor(Some(&cg(crate::native::palette::Gray { level: 0.6, alpha })));
                root.addSublayer(&part);
            }
            draw(&root, 340.0, 100.0).expect("a bitmap")
        });
        assert_eq!((pw, ph, buf.len()), (680, 200, 680 * 200 * 4), "twice the point size");
        straight_alpha(&mut buf);
        assert!(buf.chunks_exact(4).any(|px| px[3] == 255) && buf.chunks_exact(4).any(|px| px[3] == 0) && buf.chunks_exact(4).any(|px| px[3] > 0 && px[3] < 255));
        let file = std::env::temp_dir().join(format!("leko-render-probe-{}.png", std::process::id()));
        write_png(&file, &buf, pw, ph).unwrap();
        let (w, h, pixels) = decode(&std::fs::read(&file).unwrap());
        assert_eq!((w, h), (680, 200));
        assert!(pixels == buf, "the file holds other pixels than the ones drawn");
        assert!(!file.with_extension("png.part").exists(), "no half-written file is left");
        // macOS reads the file as a picture of that size.
        let seen = std::process::Command::new("/usr/bin/sips").args(["-g", "pixelWidth", "-g", "pixelHeight"]).arg(&file).output().unwrap();
        let seen = String::from_utf8_lossy(&seen.stdout).to_string();
        assert!(seen.contains("pixelWidth: 680") && seen.contains("pixelHeight: 200"), "{seen}");
        std::fs::remove_file(&file).unwrap();
        assert!(write_png(std::path::Path::new("/no-such-folder-here/x.png"), &buf, pw, ph).is_err());
    }
}
