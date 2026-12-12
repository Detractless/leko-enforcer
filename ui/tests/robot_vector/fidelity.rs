//! How closely the native robot matches the WebKit reference, how it survives a broken svg,
//! how it scales, and how fast it starts.

use crate::{decode_png, ok, render_layer, render_robot, serial, ui_dir, SLOT_H, SLOT_W};
use leko_pill::native::controller::Controller;
use leko_pill::native::palette::palette;
use leko_pill::native::pill_layers::{canvas, rect, PillLayers};
use leko_pill::native::robot_art::gradient_defs::Overrides;
use leko_pill::native::robot_art::{draw_count, embedded_svg, parse_count, RobotArt};
use objc2_core_graphics::CGImage;
use objc2_quartz_core::CALayer;
use std::time::Instant;

/// (alpha overlap, mean color difference per channel out of 255) between two same-size bitmaps.
fn compare(a: &[u8], b: &[u8]) -> (f64, f64) {
    let (mut inter, mut union, mut sum, mut n) = (0usize, 0usize, 0.0f64, 0usize);
    for (p, q) in a.chunks_exact(4).zip(b.chunks_exact(4)) {
        let (ia, ib) = (p[3] > 127, q[3] > 127);
        if ia && ib { inter += 1; }
        if ia || ib { union += 1; }
        if ia && ib {
            for c in 0..3 {
                let up = |px: &[u8]| (px[c] as f64 * 255.0 / px[3] as f64).min(255.0);
                sum += (up(p) - up(q)).abs();
            }
            n += 3;
        }
    }
    (inter as f64 / union.max(1) as f64, sum / n.max(1) as f64)
}

#[test]
fn the_native_robot_matches_the_webkit_reference_render() {
    let _g = serial();
    let name = "the native robot matches the webkit reference render";
    let (w, h, reference) = decode_png(&ui_dir().join("tests/robot_vector/reference@2x.png"));
    assert_eq!((w, h), (148, 194));
    let art = RobotArt::new(SLOT_W, SLOT_H, 2.0);
    assert!(!art.is_fallback(), "{:?}", art.warnings());
    let native = render_robot(&art, 2.0);
    let (iou, diff) = compare(&native, &reference);
    println!("AC-002 alpha overlap {iou:.4}, mean color difference {diff:.2} of 255");
    assert!(iou >= 0.98, "alpha overlap {iou:.4} is below 0.98");
    assert!(diff <= 4.0, "mean color difference {diff:.2} is above 4");
    ok(name);
}

fn first_fallback(svg: &str) -> RobotArt { RobotArt::from_svg(svg, Overrides::new(), SLOT_W, SLOT_H, 2.0) }

fn names_below(layer: &CALayer, out: &mut Vec<String>) {
    if let Some(n) = layer.name() { out.push(n.to_string()); }
    if let Some(subs) = unsafe { layer.sublayers() } { for s in subs.iter() { names_below(&s, out); } }
}

#[test]
fn a_broken_svg_falls_back_to_a_plain_shape_without_crashing() {
    let _g = serial();
    let name = "a broken svg falls back to a plain shape without crashing";
    let good = embedded_svg();
    let cases: Vec<(&str, String)> = vec![
        ("bad path data", good.replacen("<path id=\"smile\" d=\"M", "<path id=\"smile\" d=\"M 1 x ", 1)),
        ("bad number", good.replacen("opacity=\".41\"", "opacity=\"lots\"", 1)),
        ("missing part", good.replacen("<g id=\"mouth\"", "<g id=\"mouthless\"", 1)),
        ("not xml", "<svg><g".to_string()),
        ("empty", String::new()),
    ];
    for (what, svg) in cases {
        let art = first_fallback(&svg);
        assert!(art.is_fallback(), "{what}: expected the plain shape");
        assert!(!art.warnings().is_empty(), "{what}: the reason must be logged");
        let mut names = Vec::new();
        names_below(art.root(), &mut names);
        assert!(names.iter().any(|n| n == "robot-fallback"), "{what}: no fallback layer in {names:?}");
        let pixels = render_robot(&art, 2.0);
        let visible = pixels.chunks_exact(4).filter(|p| p[3] > 127).count();
        assert!(visible > 1000, "{what}: the pill is blank ({visible} visible pixels)");
    }
    let unknown_element = good.replacen("</defs>", "</defs><blink/>", 1);
    let art = first_fallback(&unknown_element);
    assert!(!art.is_fallback(), "an unknown element is skipped, not fatal");
    assert_eq!(art.warnings().iter().filter(|w| w.contains("blink")).count(), 1, "{:?}", art.warnings());
    let unknown_attr = good.replacen("<g id=\"mouth\"", "<g data-wobble=\"1\" id=\"mouth\"", 1);
    let art = first_fallback(&unknown_attr);
    assert!(!art.is_fallback());
    assert_eq!(art.warnings().iter().filter(|w| w.contains("data-wobble")).count(), 1, "{:?}", art.warnings());
    ok(name);
}

fn contents_width(layer: &CALayer) -> usize {
    let any = unsafe { layer.contents() }.expect("a part layer has a picture");
    let image: &CGImage = unsafe { &*(objc2::rc::Retained::as_ptr(&any) as *const CGImage) };
    CGImage::width(Some(image))
}

/// The silhouette of a render, nearest-sampled onto a 6x grid so different scales line up.
fn silhouette(pixels: &[u8], scale: usize) -> Vec<bool> {
    let (w, h) = (SLOT_W as usize * scale, SLOT_H as usize * scale);
    let k = 6 / scale;
    (0..(SLOT_H as usize * 6)).flat_map(|y| (0..(SLOT_W as usize * 6)).map(move |x| (x, y))).map(|(x, y)| pixels[((y / k).min(h - 1) * w + (x / k).min(w - 1)) * 4 + 3] > 127).collect()
}

#[test]
fn the_robot_is_drawn_sharp_at_every_screen_scale() {
    let _g = serial();
    let name = "the robot is drawn sharp at every screen scale";
    let mut art = RobotArt::new(SLOT_W, SLOT_H, 1.0);
    let mut shapes = Vec::new();
    for scale in [1.0, 2.0, 3.0] {
        let before = draw_count();
        art.set_scale(scale);
        let drew = draw_count() - before;
        assert_eq!(drew, usize::from(scale != 1.0), "scale {scale}: redraws {drew}");
        let cap = art.part_layer("body").expect("body layer");
        assert_eq!(contents_width(cap), (SLOT_W * scale).round() as usize, "the body picture is drawn at {scale}x pixels");
        assert!((cap.contentsScale() - scale).abs() < 1e-9);
        let pixels = render_layer(art.root(), SLOT_W, SLOT_H, scale);
        let _ = &pixels;
        shapes.push((scale as usize, render_robot(&art, scale)));
    }
    let base = silhouette(&shapes[1].1, 2);
    for (scale, px) in &shapes {
        let s = silhouette(px, *scale);
        let inter = s.iter().zip(&base).filter(|(a, b)| **a && **b).count();
        let union = s.iter().zip(&base).filter(|(a, b)| **a || **b).count();
        let iou = inter as f64 / union as f64;
        println!("AC-007 silhouette overlap {scale}x vs 2x: {iou:.4}");
        assert!(iou >= 0.97, "the {scale}x silhouette differs from 2x ({iou:.4})");
        let pixels = (SLOT_W as usize * scale) * (SLOT_H as usize * scale);
        assert_eq!(px.len(), pixels * 4, "the {scale}x render has the wrong size");
    }
    // A picture stretched from 2x would keep a 148 pixel wide bitmap at 3x.
    art.set_scale(3.0);
    assert_eq!(contents_width(art.part_layer("head-shell").unwrap()), 222);
    ok(name);
}

#[test]
fn parsing_and_drawing_the_robot_fits_the_start_time_budget() {
    let _g = serial();
    let name = "parsing and drawing the robot fits the start time budget";
    let mut best = f64::MAX;
    for _ in 0..3 {
        let (parses, draws) = (parse_count(), draw_count());
        let t = Instant::now();
        let art = RobotArt::new(SLOT_W, SLOT_H, 2.0);
        let ms = t.elapsed().as_secs_f64() * 1000.0;
        assert!(!art.is_fallback());
        assert_eq!((parse_count() - parses, draw_count() - draws), (1, 1), "one parse and one draw per start");
        println!("AC-010 start took {ms:.2} ms");
        best = best.min(ms);
    }
    println!("AC-010 best start {best:.2} ms (budget 30 ms)");
    assert!(best <= 30.0, "starting the robot took {best:.2} ms");

    let root = CALayer::new();
    root.setFrame(rect(0.0, 0.0, 300.0, 200.0));
    let flipped = canvas(&root, 300.0, 200.0);
    let mut layers = PillLayers::new(&flipped);
    let mut ctrl = Controller::new(false);
    let (parses, draws) = (parse_count(), draw_count());
    for frame in 0..60 {
        layers.set_scale(2.0);
        layers.render(&mut ctrl, palette("dark"), (100.0, 50.0, SLOT_W, SLOT_H), 16.0 * frame as f64);
    }
    assert_eq!((parse_count(), draw_count()), (parses, draws), "an idle robot is neither reparsed nor redrawn");
    layers.set_scale(1.0);
    assert_eq!((parse_count(), draw_count()), (parses, draws + 1), "a scale change redraws once and never reparses");
    ok(name);
}
