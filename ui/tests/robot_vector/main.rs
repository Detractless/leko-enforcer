//! Robot vector mascot checks. Every evidence test prints `<exact test name>: ok` when it passes.
//! Shared helpers (bitmaps, rendering, PNG reading) live here; the fidelity and parts files use them.

mod fidelity;
mod parts;

use leko_pill::move_mode;
use leko_pill::native::controller::Controller;
use leko_pill::native::palette::palette;
use leko_pill::native::pill_layers::{canvas, rect, PillLayers};
use leko_pill::native::robot_art::{embedded_svg, RobotArt};
use objc2_core_foundation::{CFRetained, CGPoint};
use objc2_core_graphics::{
    kCGColorSpaceSRGB, CGBitmapContextGetData, CGColorRenderingIntent, CGColorSpace, CGContext, CGDataProvider, CGImage, CGImageAlphaInfo,
};
use objc2_quartz_core::CALayer;
use std::ffi::c_void;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::ptr::{null, null_mut, NonNull};
use std::sync::{Mutex, MutexGuard};

pub const SLOT_W: f64 = 74.0;
pub const SLOT_H: f64 = 97.0;

extern "C-unwind" {
    fn CGBitmapContextCreate(data: *mut c_void, w: usize, h: usize, bpc: usize, bpr: usize, space: Option<&CGColorSpace>, info: u32) -> Option<NonNull<CGContext>>;
}

static SERIAL: Mutex<()> = Mutex::new(());

/// Tests share process-wide draw counters and timing, so they take turns.
pub fn serial() -> MutexGuard<'static, ()> { SERIAL.lock().unwrap_or_else(|e| e.into_inner()) }

pub fn ok(name: &str) { println!("{name}: ok"); }

pub fn ui_dir() -> PathBuf { PathBuf::from(env!("CARGO_MANIFEST_DIR")) }

pub fn repo_dir() -> PathBuf { ui_dir().parent().unwrap().to_path_buf() }

/// A premultiplied RGBA sRGB bitmap, row 0 at the top.
pub fn bitmap(w: usize, h: usize) -> CFRetained<CGContext> {
    let space = CGColorSpace::with_name(Some(unsafe { kCGColorSpaceSRGB })).unwrap();
    let ctx = unsafe { CGBitmapContextCreate(null_mut(), w, h, 8, w * 4, Some(&space), CGImageAlphaInfo::PremultipliedLast.0) }.unwrap();
    unsafe { CFRetained::from_raw(ctx) }
}

pub fn pixels(ctx: &CGContext, w: usize, h: usize) -> Vec<u8> {
    let data = CGBitmapContextGetData(Some(ctx)) as *const u8;
    assert!(!data.is_null());
    unsafe { std::slice::from_raw_parts(data, w * h * 4) }.to_vec()
}

/// One layer drawn alone (with its sublayers) at `scale`, as `w` x `h` points of premultiplied RGBA.
pub fn render_layer(layer: &CALayer, w: f64, h: f64, scale: f64) -> Vec<u8> {
    let (pw, ph) = ((w * scale).round() as usize, (h * scale).round() as usize);
    let ctx = bitmap(pw, ph);
    CGContext::scale_ctm(Some(&ctx), scale, scale);
    layer.renderInContext(&ctx);
    pixels(&ctx, pw, ph)
}

/// The robot the way the pill shows it: inside the flipped canvas.
pub fn render_robot(art: &RobotArt, scale: f64) -> Vec<u8> {
    let root = CALayer::new();
    root.setFrame(rect(0.0, 0.0, SLOT_W, SLOT_H));
    let flipped = canvas(&root, SLOT_W, SLOT_H);
    art.root().setBounds(rect(0.0, 0.0, SLOT_W, SLOT_H));
    art.root().setPosition(CGPoint::new(SLOT_W / 2.0, SLOT_H / 2.0));
    flipped.addSublayer(art.root());
    let out = render_layer(&root, SLOT_W, SLOT_H, scale);
    art.root().removeFromSuperlayer();
    out
}

/// Reads a PNG through Core Graphics (no new crate) into a premultiplied sRGB bitmap.
pub fn decode_png(path: &Path) -> (usize, usize, Vec<u8>) {
    let bytes = std::fs::read(path).expect("the reference png is readable");
    let provider = unsafe { CGDataProvider::with_data(null_mut(), bytes.as_ptr() as *const c_void, bytes.len(), None) }.expect("data provider");
    let image = unsafe { CGImage::with_png_data_provider(Some(&provider), null(), false, CGColorRenderingIntent::RenderingIntentDefault) }.expect("png decodes");
    let (w, h) = (CGImage::width(Some(&image)), CGImage::height(Some(&image)));
    let ctx = bitmap(w, h);
    CGContext::draw_image(Some(&ctx), rect(0.0, 0.0, w as f64, h as f64), Some(&image));
    (w, h, pixels(&ctx, w, h))
}

fn files_in(dir: &Path, ext: &str) -> Vec<PathBuf> {
    let mut found: Vec<PathBuf> = std::fs::read_dir(dir)
        .map(|rd| rd.filter_map(|e| e.ok().map(|e| e.path())).filter(|p| p.extension().is_some_and(|x| x == ext)).collect())
        .unwrap_or_default();
    found.sort();
    found
}

fn all_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    for entry in rd.filter_map(Result::ok) {
        let p = entry.path();
        if p.is_dir() { all_files(&p, out) } else { out.push(p) }
    }
}

#[test]
fn the_robot_is_drawn_from_the_svg_and_no_robot_picture_ships() {
    let _g = serial();
    let name = "the robot is drawn from the svg and no robot picture ships";
    let on_disk = std::fs::read_to_string(ui_dir().join("assets/robot.svg")).expect("robot.svg exists");
    assert_eq!(embedded_svg(), on_disk, "the program must carry ui/assets/robot.svg itself");
    let art = RobotArt::new(SLOT_W, SLOT_H, 2.0);
    assert!(!art.is_fallback(), "the shipped svg must draw: {:?}", art.warnings());
    assert_eq!(art.part_names().len(), 20);
    let mut shipped = Vec::new();
    for dir in ["assets", "src"] { all_files(&ui_dir().join(dir), &mut shipped); }
    let pictures: Vec<_> = shipped.iter().filter(|p| p.extension().is_some_and(|e| e == "png" || e == "rgba")).collect();
    assert!(pictures.is_empty(), "robot pictures still ship: {pictures:?}");
    let layers = std::fs::read_to_string(ui_dir().join("src/native/pill_layers.rs")).unwrap();
    assert!(layers.contains("RobotArt::new") && !layers.contains("include_bytes"), "the pill must build the robot from the svg");
    ok(name);
}

#[test]
fn left_click_opens_the_card_and_a_drag_moves_the_robot() {
    let _g = serial();
    let name = "left click opens the card and a drag moves the robot";
    let mut ctrl = Controller::new(false);
    ctrl.click_down(10.0);
    assert!(ctrl.card.active, "a left click opens the card");
    let posts = ctrl.take_posts();
    assert!(!posts.iter().any(|p| p == "ptt_start"), "a click must not start dictation: {posts:?}");
    ctrl.click_down(900.0);
    assert!(!ctrl.card.active, "a second left click closes the card");
    assert!(!ctrl.take_posts().iter().any(|p| p == "ptt_start"));

    // A press that moves past the drag distance moves the robot and never opens the card.
    let screens = [(0.0, 0.0, 1440.0, 900.0)];
    let slot = (100.0, 50.0, SLOT_W, SLOT_H);
    let mut press = move_mode::PressDrag::default();
    press.press((120.0, 70.0), slot);
    let moved = press.moved((220.0, 170.0), &screens).expect("a long move drags the robot");
    assert_eq!((moved.0, moved.1), (200.0, 150.0), "the robot follows the pointer");
    assert_eq!(press.release(), move_mode::Release::Dragged);
    assert!(!ctrl.card.active, "a drag never toggles the card");
    press.press((120.0, 70.0), slot);
    assert_eq!(press.release(), move_mode::Release::Click, "a press without a move is a click");

    // The pill draws only the robot now: no ring or glow layers.
    let root = CALayer::new();
    root.setFrame(rect(0.0, 0.0, 300.0, 200.0));
    let flipped = canvas(&root, 300.0, 200.0);
    let mut layers = PillLayers::new(&flipped);
    layers.render(&mut ctrl, palette("dark"), slot, 1000.0);
    let subs = unsafe { flipped.sublayers() }.expect("the canvas has layers");
    let named = |what: &str| subs.iter().any(|l| l.name().is_some_and(|n| n.to_string() == what));
    assert!(!named("ring") && !named("halo"), "the move mode glow layers are gone");
    ok(name);
}

fn line_count(p: &Path) -> usize { std::fs::read_to_string(p).map(|s| s.lines().count()).unwrap_or(0) }

#[test]
fn layout_lock_file_and_repo_rules_hold_for_the_robot_work() {
    let _g = serial();
    let name = "layout lock file and repo rules hold for the robot work";
    let art_dir = ui_dir().join("src/native/robot_art");
    let mut mine = files_in(&art_dir, "rs");
    mine.extend(files_in(&ui_dir().join("tests/robot_vector"), "rs"));
    mine.push(ui_dir().join("src/native/pill_layers.rs"));
    for f in &mine {
        assert!(line_count(f) <= 350, "{} has {} lines", f.display(), line_count(f));
    }
    let code_files = files_in(&art_dir, "rs").iter().filter(|p| !p.file_name().unwrap().to_string_lossy().starts_with("index")).count();
    assert!(code_files <= 8, "robot_art holds {code_files} code files");
    assert!(files_in(&ui_dir().join("tests/robot_vector"), "rs").len() <= 8);

    let head = Command::new("git").args(["show", "HEAD:Cargo.lock"]).current_dir(repo_dir()).output().expect("git runs");
    assert!(head.status.success(), "git show failed");
    assert_eq!(std::fs::read(repo_dir().join("Cargo.lock")).unwrap(), head.stdout, "Cargo.lock must match HEAD: no new crate");

    let join = |parts: &[&str]| parts.concat();
    let mut banned = vec![join(&["Block", "Spec"]), join(&["outside", "Hours"]), join(&["every", "Open"]), join(&["blocked", "_hours"])];
    banned.extend([join(&["Block", "Draft"]), join(&["Offer", "Block"]), join(&["confirm", "_block"]), join(&["offer", "_block"])]);
    banned.extend([join(&["focus", "_block"]), join(&["apply", "_block"]), join(&["block", "_draft"]), join(&["block", "_gone"])]);
    banned.extend([join(&["\"Policy", " pack\""]), join(&["\"Custom", " rule\""])]);
    let dashes = [char::from_u32(0x2014).unwrap(), char::from_u32(0x2013).unwrap()];
    for f in &mine {
        let text = std::fs::read_to_string(f).unwrap();
        for word in &banned { assert!(!text.contains(word.as_str()), "{} holds a banned word", f.display()); }
        assert!(!text.contains(dashes), "{} holds an em or en dash", f.display());
    }
    assert!(leko_pill::native::palette::ROBOT_COLORS.is_empty(), "colors come from the svg unless code overrides them");
    ok(name);
}
