//! The robot as named parts: layer order, colors from the svg and from code, and the antenna state.

use crate::{ok, render_layer, serial, SLOT_H, SLOT_W};
use leko_pill::native::controller::Controller;
use leko_pill::native::palette::palette;
use leko_pill::native::pill_layers::{canvas, rect, PillLayers};
use leko_pill::native::robot_art::antenna_glow::{is_pulsing, CapMode};
use leko_pill::native::robot_art::gradient_defs::Overrides;
use leko_pill::native::robot_art::part_layers::PART_NAMES;
use leko_pill::native::robot_art::{embedded_svg, RobotArt};
use objc2_quartz_core::CALayer;

fn art_with(svg: &str, overrides: Overrides) -> RobotArt {
    let art = RobotArt::from_svg(svg, overrides, SLOT_W, SLOT_H, 2.0);
    assert!(!art.is_fallback(), "{:?}", art.warnings());
    art
}

fn part_pixels(art: &RobotArt, part: &str) -> Vec<u8> { render_layer(art.part_layer(part).unwrap(), SLOT_W, SLOT_H, 2.0) }

fn layer_names(layer: &CALayer, out: &mut Vec<String>) {
    if let Some(n) = layer.name() { out.push(n.to_string()); }
    if let Some(subs) = unsafe { layer.sublayers() } { for s in subs.iter() { layer_names(&s, out); } }
}

/// Center of the visible pixels as (x, y) in points, and the first and last visible row.
fn footprint(px: &[u8]) -> (f64, f64, usize, usize) {
    let w = (SLOT_W * 2.0) as usize;
    let (mut sx, mut sy, mut n, mut top, mut bottom) = (0.0, 0.0, 0.0, usize::MAX, 0);
    for (i, p) in px.chunks_exact(4).enumerate() {
        if p[3] > 127 {
            let (x, y) = (i % w, i / w);
            (sx, sy, n) = (sx + x as f64, sy + y as f64, n + 1.0);
            (top, bottom) = (top.min(y), bottom.max(y));
        }
    }
    assert!(n > 0.0, "a part drew nothing");
    (sx / n / 2.0, sy / n / 2.0, top, bottom)
}

#[test]
fn every_named_svg_part_is_its_own_layer_in_paint_order() {
    let _g = serial();
    let name = "every named svg part is its own layer in paint order";
    let art = art_with(embedded_svg(), Overrides::new());
    let svg = embedded_svg();
    let mut in_svg: Vec<(usize, &str)> = PART_NAMES.iter().map(|n| (svg.find(&format!("<g id=\"{n}\"")).unwrap_or_else(|| panic!("{n} missing in svg")), *n)).collect();
    in_svg.sort();
    let svg_order: Vec<&str> = in_svg.iter().map(|p| p.1).collect();
    assert_eq!(svg_order.len(), 20);
    assert_eq!(art.part_names(), svg_order, "the parts are built in svg order");

    let mut all = Vec::new();
    layer_names(art.root(), &mut all);
    let stacked: Vec<&str> = all.iter().map(String::as_str).filter(|n| svg_order.contains(n)).collect();
    assert_eq!(stacked, svg_order, "the layer stack is in svg paint order");
    let index = |n: &str| stacked.iter().position(|x| *x == n).unwrap();
    assert!(index("body") > index("arm-right") && index("head-shell") > index("body") && index("antenna-cap") > index("antenna-base"));

    for part in svg_order.iter() {
        let layer = art.part_layer(part).unwrap();
        let (b, p) = (layer.bounds(), layer.position());
        assert_eq!((b.size.width, b.size.height, p.x, p.y), (SLOT_W, SLOT_H, SLOT_W / 2.0, SLOT_H / 2.0), "{part} sits at its svg position");
        let parent = art.part_parent(part);
        let above = layer.superlayer().and_then(|s| s.name()).map(|n| n.to_string());
        match part {
            &"emblem-mark" => assert_eq!(parent.as_deref(), Some("emblem")),
            &"emblem-left" | &"emblem-right" => assert_eq!(parent.as_deref(), Some("emblem-mark")),
            _ => assert_eq!(parent.as_deref(), Some("robot"), "{part}"),
        }
        if let Some(p) = parent { assert_eq!(above.as_deref(), Some(p.as_str()), "{part} hangs under {p}"); }
    }
    for part in svg_order.iter() { footprint(&part_pixels(&art, part)); }
    let (cap_x, cap_y, cap_top, cap_bottom) = footprint(&part_pixels(&art, "antenna-cap"));
    let (_, foot_y, _, _) = footprint(&part_pixels(&art, "foot-left"));
    let (left_x, ..) = footprint(&part_pixels(&art, "eye-left"));
    let (right_x, ..) = footprint(&part_pixels(&art, "eye-right"));
    assert!(cap_top < 4 && cap_bottom < 16 && cap_y < 8.0, "the cap is at the top of the robot");
    assert!(foot_y > 85.0, "the feet are at the bottom");
    assert!(left_x < cap_x && cap_x < right_x, "the eyes sit on each side of the antenna");
    ok(name);
}

#[test]
fn a_code_color_override_recolors_only_the_parts_that_use_it() {
    let _g = serial();
    let name = "a code color override recolors only the parts that use it";
    let base = art_with(embedded_svg(), Overrides::new());
    let users: Vec<&str> = PART_NAMES.iter().copied().filter(|n| base.part_color_name(n).as_deref() == Some("antenna-cap")).collect();
    assert_eq!(users, ["antenna-cap"], "only the cap uses the antenna-cap color");

    let mut red = Overrides::new();
    red.insert("antenna-cap".to_string(), [1.0, 0.0, 0.0]);
    let tinted = art_with(embedded_svg(), red);
    for part in PART_NAMES {
        let (a, b) = (part_pixels(&base, part), part_pixels(&tinted, part));
        if users.contains(&part) {
            let mean = |px: &[u8], c: usize| px.chunks_exact(4).filter(|p| p[3] > 200).map(|p| p[c] as f64).sum::<f64>() / px.chunks_exact(4).filter(|p| p[3] > 200).count() as f64;
            assert!(mean(&b, 0) > mean(&a, 0) + 3.0 && mean(&b, 1) < mean(&a, 1) - 20.0, "{part} did not turn red");
        } else {
            assert!(a == b, "{part} changed although it does not use antenna-cap");
        }
    }
    let mut unused = Overrides::new();
    unused.insert("no-such-color".to_string(), [1.0, 0.0, 0.0]);
    let same = art_with(embedded_svg(), unused);
    for part in PART_NAMES { assert!(part_pixels(&base, part) == part_pixels(&same, part), "{part} changed for an unused color name"); }
    ok(name);
}

#[test]
fn with_no_override_the_svg_color_names_set_the_colors() {
    let _g = serial();
    let name = "with no override the svg color names set the colors";
    assert!(leko_pill::native::palette::ROBOT_COLORS.is_empty(), "no color is copied into code");
    let svg = embedded_svg();
    let base = art_with(svg, Overrides::new());
    let mut rules = 0;
    for line in svg.lines().filter(|l| l.contains("#robot #") && l.contains("var(--")) {
        let part = line.split("#robot #").nth(1).unwrap().split_whitespace().next().unwrap();
        let color = line.split("var(--").nth(1).unwrap().split(')').next().unwrap();
        assert_eq!(base.part_color_name(part).as_deref(), Some(color), "{part} takes its color from --{color}");
        rules += 1;
    }
    assert_eq!(rules, 17, "17 parts are colored by name");

    let edited = svg.replacen("--eye-left: #fefdb1;", "--eye-left: #ff0000;", 1);
    assert_ne!(edited, svg, "the svg has an eye-left color");
    let changed = art_with(&edited, Overrides::new());
    for part in PART_NAMES {
        let same = part_pixels(&base, part) == part_pixels(&changed, part);
        assert_eq!(same, part != "eye-left", "{part}: editing only the svg color list must recolor eye-left alone");
    }
    ok(name);
}

#[test]
fn the_antenna_cap_shows_listening_thinking_and_speaking() {
    let _g = serial();
    let name = "the antenna cap shows listening thinking and speaking";
    let mut art = art_with(embedded_svg(), Overrides::new());
    let cap = |a: &RobotArt| (a.part_layer("antenna-cap").unwrap().shadowOpacity(), is_pulsing(a.part_layer("antenna-cap").unwrap()));
    assert_eq!(cap(&art), (0.0, false), "idle at the start");
    for state in ["listening", "held"] {
        art.set_state(state);
        assert_eq!(art.cap_mode(), CapMode::Glow);
        let (glow, pulsing) = cap(&art);
        assert!(glow > 0.5 && !pulsing, "{state} glows steadily");
    }
    for state in ["thinking", "speaking"] {
        art.set_state(state);
        art.set_state(state);
        assert_eq!(art.cap_mode(), CapMode::Pulse);
        assert!(cap(&art).1, "{state} pulses");
    }
    art.set_state("idle");
    assert_eq!(cap(&art), (0.0, false), "the pulse stops and the glow goes when idle");
    for other in PART_NAMES.iter().filter(|n| **n != "antenna-cap") {
        assert_eq!(art.part_layer(other).unwrap().shadowOpacity(), 0.0, "{other} never glows");
    }

    let root = CALayer::new();
    root.setFrame(rect(0.0, 0.0, 300.0, 200.0));
    let flipped = canvas(&root, 300.0, 200.0);
    let mut layers = PillLayers::new(&flipped);
    let mut ctrl = Controller::new(false);
    let slot = (100.0, 50.0, SLOT_W, SLOT_H);
    ctrl.state = "thinking".to_string();
    layers.render(&mut ctrl, palette("dark"), slot, 0.0);
    assert_eq!(layers.robot().cap_mode(), CapMode::Pulse);
    ctrl.move_mode = true;
    layers.render(&mut ctrl, palette("dark"), slot, 16.0);
    assert_eq!(layers.robot().cap_mode(), CapMode::Idle, "move mode rests the cap");
    assert!(!is_pulsing(layers.robot().part_layer("antenna-cap").unwrap()));
    ctrl.move_mode = false;
    ctrl.state = "idle".to_string();
    layers.render(&mut ctrl, palette("dark"), slot, 32.0);
    assert_eq!(layers.robot().cap_mode(), CapMode::Idle);
    ok(name);
}
