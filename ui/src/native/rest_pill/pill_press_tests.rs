//! What the pill does under the pointer and the mouse: it never changes size or word, it ignores
//! the pointer resting on it, it never listens to a press, a click opens or shuts the bar, and the
//! window around it takes clicks only on the pill itself.

use super::pill_sizes::{pill_at, PILL_H, PILL_W, WORD};
use crate::corner_column::placement::takes_point;
use crate::move_mode::{panel_window, PressDrag, Release};
use crate::native::card_layers::CardHit;
use crate::native::controller::{Controller, Source};
use crate::native::palette::{Palette, DARK};
use crate::native::pill_layers::{canvas, rect, PillLayers};
use crate::native::{inside, takes_clicks};
use crate::pill_probes::render_check::draw;
use objc2::rc::{autoreleasepool, Retained};
use objc2_core_foundation::CGPoint;
use objc2_foundation::NSString;
use objc2_quartz_core::CALayer;

const STATES: [&str; 9] = ["idle", "timer", "held", "listening", "thinking", "speaking", "stopped", "blocked", "error"];
const PTT: [&str; 3] = ["ptt_start", "ptt_end", "ptt_cancel"];

/// The pill drawn on its own, as the panel draws it.
struct Rig { root: Retained<CALayer>, layers: PillLayers }

impl Rig {
    fn new() -> Rig {
        let root = CALayer::new();
        root.setBounds(rect(0.0, 0.0, PILL_W, PILL_H));
        root.setPosition(CGPoint::new(PILL_W / 2.0, PILL_H / 2.0));
        let top = canvas(&root, PILL_W, PILL_H);
        Rig { layers: PillLayers::new(&top), root }
    }

    /// Draws the pill for `ctrl`: its pixels and the word its layer carries.
    fn show(&mut self, ctrl: &mut Controller, p: &Palette) -> (Vec<u8>, Option<String>) {
        autoreleasepool(|_| {
            self.layers.render(ctrl, p, (0.0, 0.0, PILL_W, PILL_H), 0.0);
            let (buf, _, _) = draw(&self.root, PILL_W, PILL_H).expect("a bitmap");
            let word = self.layers.view().word.string().and_then(|s| s.downcast::<NSString>().ok()).map(|s| s.to_string());
            (buf, word)
        })
    }

    fn size(&self) -> (f64, f64) {
        let b = self.layers.view().body.bounds();
        (b.size.width, b.size.height)
    }
}

fn painted_box(buf: &[u8], w: usize) -> (usize, usize, usize, usize) {
    let h = buf.len() / 4 / w;
    let on = |x: usize, y: usize| buf[(y * w + x) * 4 + 3] > 8;
    let xs: Vec<usize> = (0..w).filter(|&x| (0..h).any(|y| on(x, y))).collect();
    let ys: Vec<usize> = (0..h).filter(|&y| (0..w).any(|x| on(x, y))).collect();
    (xs[0], ys[0], xs[xs.len() - 1] + 1, ys[ys.len() - 1] + 1)
}

fn in_state(state: &str) -> Controller {
    let mut c = Controller::new(false);
    c.state = state.to_string();
    c.timer_text = "12:00".into();
    c.rule_label = "Study is on".into();
    c
}

fn no_dictation(posts: &[String]) -> bool { !posts.iter().any(|p| PTT.contains(&p.as_str())) }

/// The sources that draw and drive the resting pill, without their tests.
fn sources() -> [(&'static str, &'static str); 6] {
    [
        ("controller.rs", include_str!("../controller.rs")),
        ("state.rs", include_str!("../../state.rs")),
        ("pill_layers.rs", include_str!("../pill_layers.rs")),
        ("app.rs", include_str!("../app.rs")),
        ("palette.rs", include_str!("../palette.rs")),
        ("controller_replay.rs", include_str!("../../pill_probes/controller_replay.rs")),
    ]
}

#[test]
fn the_pill_is_the_same_size_with_the_same_word_in_every_state() {
    let mut rig = Rig::new();
    let mut boxes = Vec::new();
    for state in STATES {
        let mut c = in_state(state);
        let (buf, word) = rig.show(&mut c, &DARK);
        assert_eq!(rig.size(), (60.0, 24.0), "{state}: 60 by 24");
        assert_eq!(word.as_deref(), Some(WORD), "{state}: the word is Leko");
        let b = painted_box(&buf, 120);
        assert_eq!((b.2 - b.0, b.3 - b.1), (120, 48), "{state}: the painted shape is 60 by 24 points");
        boxes.push(b);
    }
    assert!(boxes.windows(2).all(|w| w[0] == w[1]), "every state paints the same box");
    // The old sizes, the dash, the bars and the labels are gone from the code.
    let old = ["(54.0, 16.0)", "(72.0, 24.0)", "(68.0, 24.0)", "(92.0, 28.0)", "(112.0, 30.0)", "(82.0, 28.0)", "fn pill_size", "fn bar_count", "fn dash(", "fn label(", "pill_size("];
    for (name, text) in sources() {
        for needle in old { assert!(!text.contains(needle), "{name} still has {needle}"); }
    }
    println!("the pill is the same size with the same word in every state: ok");
}

#[test]
fn the_pointer_over_the_pill_changes_nothing_and_sends_no_word() {
    let mut rig = Rig::new();
    let mut c = Controller::new(false);
    let (before, word) = rig.show(&mut c, &DARK);
    let size = rig.size();
    // The pointer rests on the pill for a second: the controller has nothing to hear, and the
    // picture and the size stay exactly as they were.
    for t in [100.0, 400.0, 1000.0] { c.advance(t); }
    let (after, word_after) = rig.show(&mut c, &DARK);
    assert_eq!((rig.size(), word_after), (size, word), "no growth, same word");
    assert_eq!(before, after, "no color change");
    assert!(c.take_posts().is_empty(), "no word is sent");
    // The cursor stays the plain arrow: over the pill nothing is hit, and only hit parts of the
    // card show a hand.
    assert!(!CardHit::Outside.points(), "the pill is not a hand target");
    let app = include_str!("../app.rs");
    assert!(app.contains("else { CardHit::Outside }"), "a shut bar hits nothing");
    assert!(app.contains("h => h.points()"), "the hand follows the card's own parts");
    for (name, text) in sources() {
        for needle in ["\"hover_on\"", "\"hover_off\"", "ctrl.set_hover(", "pill_hovered", "hover: bool"] {
            assert!(!text.contains(needle), "{name} still has {needle}");
        }
    }
    println!("the pointer over the pill changes nothing and sends no word: ok");
}

#[test]
fn holding_the_pill_never_listens_and_letting_go_is_one_click() {
    let mut rig = Rig::new();
    let slot = pill_at(100.0, 100.0);
    for hold_ms in [50.0, 250.0, 1000.0, 10_000.0] {
        let mut c = Controller::new(false);
        let (before, _) = rig.show(&mut c, &DARK);
        let mut press = PressDrag::default();
        press.press((130.0, 112.0), slot);
        assert!(press.pressed() && !press.dragging());
        for step in 1..=10 {
            c.advance(1000.0 + hold_ms * step as f64 / 10.0);
            c.watchdog_check(true, false, 1000.0 + hold_ms * step as f64 / 10.0);
            assert!(press.moved((130.0, 112.0), &[(0.0, 0.0, 1000.0, 900.0)]).is_none(), "a still hand is not a drag");
        }
        assert!(c.take_posts().is_empty(), "a hold of {hold_ms} ms sends no word");
        assert!(!c.hold_active() && c.state == "idle", "{hold_ms} ms: nothing listens");
        let (held, _) = rig.show(&mut c, &DARK);
        assert_eq!(before, held, "{hold_ms} ms: the pill does not change");
        assert_eq!(press.release(), Release::Click, "{hold_ms} ms: letting go is one click");
        c.click_down(1000.0 + hold_ms);
        assert!(c.card.active, "{hold_ms} ms: the click opened the bar");
        assert!(no_dictation(&c.take_posts()), "{hold_ms} ms: no ptt word");
    }
    // Only the shortcut listens: the mouse side of the app never calls pointer_down.
    let app = include_str!("../app.rs");
    assert!(!app.contains("Source::Mouse"), "the mouse is no source of a hold");
    assert_eq!(app.matches("pointer_down(").count(), 1);
    assert!(app.contains("pointer_down(Source::Hotkey"), "the hold belongs to the shortcut");
    let mut c = Controller::new(false);
    c.pointer_down(Source::Hotkey, 100.0);
    assert_eq!(c.state, "held", "the shortcut still listens");
    println!("holding the pill never listens and letting go is one click: ok");
}

#[test]
fn a_click_on_the_pill_opens_the_bar_and_never_listens() {
    let mut c = Controller::new(false);
    c.click_down(1000.0);
    assert!(c.card.active && c.card.visible(), "the click opens the bar");
    assert!(!c.hold_active() && c.state == "idle", "it does not listen");
    assert!(no_dictation(&c.take_posts()), "and sends no ptt word");
    c.click_down(2000.0);
    assert!(!c.card.active, "a second click shuts the bar");
    assert!(no_dictation(&c.take_posts()), "still no ptt word");
    let mut press = PressDrag::default();
    press.press((10.0, 10.0), pill_at(0.0, 0.0));
    assert_eq!(press.release(), Release::Click, "a press and a release is a click");
    println!("a click on the pill opens the bar and never listens: ok");
}

#[test]
fn a_click_just_outside_the_pill_goes_to_what_is_under_it() {
    let slot = pill_at(500.0, 400.0);
    assert_eq!(panel_window(slot), slot, "the resting window covers only the pill");
    assert_eq!((slot.2, slot.3), (60.0, 24.0));
    let takes = |p: (f64, f64)| takes_clicks(inside(slot, p), false, false, takes_point(slot, None, p));
    for inside_pt in [(500.0, 400.0), (530.0, 412.0), (559.0, 423.0)] { assert!(takes(inside_pt), "{inside_pt:?} is on the pill"); }
    for outside in [(499.0, 412.0), (560.0, 412.0), (530.0, 399.0), (530.0, 424.0), (440.0, 412.0), (530.0, 500.0)] {
        assert!(!takes(outside), "{outside:?} passes through");
    }
    println!("a click just outside the pill goes to what is under it: ok");
}
