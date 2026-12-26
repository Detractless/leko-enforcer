//! What the pill does under the pointer and the mouse: it never changes size or mark, it ignores
//! the pointer resting on it, it never listens to a press, a click opens the bar (which hides it and
//! takes its place), and the window around it takes clicks only on the pill itself.

use super::pill_sizes::{pill_at, PILL_H, PILL_W};
use crate::corner_column::{open_in_place::bar_rect, placement::takes_point};
use crate::move_mode::{panel_window, PressDrag, Release};
use crate::native::card_layers::CardHit;
use crate::native::controller::{Controller, Source};
use crate::native::palette::{Palette, DARK};
use crate::native::pill_layers::{canvas, rect, PillLayers};
use crate::native::{inside, takes_clicks};
use crate::pill_probes::render_check::draw;
use objc2::rc::{autoreleasepool, Retained};
use objc2_core_foundation::CGPoint;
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

    /// Draws the pill for `ctrl`: its pixels, and the gray level its mark is drawn in.
    fn show(&mut self, ctrl: &mut Controller, p: &Palette) -> (Vec<u8>, Option<f64>) {
        autoreleasepool(|_| {
            self.layers.render(ctrl, p, (0.0, 0.0, PILL_W, PILL_H), 0.0);
            let (buf, _, _) = draw(&self.root, PILL_W, PILL_H).expect("a bitmap");
            (buf, self.layers.view().mark_level())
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
fn the_pill_is_the_same_size_with_the_same_mark_in_every_state() {
    let mut rig = Rig::new();
    let mut boxes = Vec::new();
    for state in STATES {
        let mut c = in_state(state);
        let (buf, mark) = rig.show(&mut c, &DARK);
        assert_eq!(rig.size(), (55.0, 55.0), "{state}: 55 by 55");
        // Only listening through the shortcut fills the box, and the mark changes over with it.
        let solid = matches!(state, "held" | "listening");
        assert_eq!(mark, Some(if solid { DARK.fill.level } else { DARK.ink.level }), "{state}: the mark that shows on the fill");
        // The mark is drawn: the middle of the lash line and the middle of a corner slash.
        let level = |x: usize, y: usize| buf[(y * 110 + x) * 4] as f64 / 255.0;
        assert_eq!((Some(level(55, 60)), Some(level(22, 22))), (mark, mark), "{state}: the eye and the slashes are on it");
        let b = painted_box(&buf, 110);
        assert_eq!((b.2 - b.0, b.3 - b.1), (110, 110), "{state}: the painted shape is 55 by 55 points");
        boxes.push(b);
    }
    assert!(boxes.windows(2).all(|w| w[0] == w[1]), "every state paints the same box");
    // The old sizes, the dash, the bars and the labels are gone from the code.
    let old = ["(54.0, 16.0)", "(72.0, 24.0)", "(68.0, 24.0)", "(92.0, 28.0)", "(112.0, 30.0)", "(82.0, 28.0)", "fn pill_size", "fn bar_count", "fn dash(", "fn label(", "pill_size("];
    for (name, text) in sources() {
        for needle in old { assert!(!text.contains(needle), "{name} still has {needle}"); }
    }
    println!("the pill is the same size with the same mark in every state: ok");
}

#[test]
fn the_pointer_over_the_pill_changes_nothing_and_sends_no_word() {
    let mut rig = Rig::new();
    let mut c = Controller::new(false);
    let (before, mark) = rig.show(&mut c, &DARK);
    let size = rig.size();
    // The pointer rests on the pill for a second: the controller has nothing to hear, and the
    // picture and the size stay exactly as they were.
    for t in [100.0, 400.0, 1000.0] { c.advance(t); }
    let (after, mark_after) = rig.show(&mut c, &DARK);
    assert_eq!((rig.size(), mark_after), (size, mark), "no growth, same mark");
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
    c.escape(2000.0);
    assert!(!c.card.active, "Esc shuts the bar: the pill is hidden while it is open, so it is no click target");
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
    assert_eq!((slot.2, slot.3), (55.0, 55.0));
    let takes = |p: (f64, f64)| takes_clicks(inside(slot, p), false, false, takes_point(slot, None, p));
    for inside_pt in [(500.0, 400.0), (527.0, 427.0), (554.0, 454.0)] { assert!(takes(inside_pt), "{inside_pt:?} is on the pill"); }
    for outside in [(499.0, 412.0), (555.0, 412.0), (530.0, 399.0), (530.0, 455.0), (440.0, 412.0), (530.0, 500.0)] {
        assert!(!takes(outside), "{outside:?} passes through");
    }
    println!("a click just outside the pill goes to what is under it: ok");
}

fn open_bar() -> Controller {
    let mut c = Controller::new(false);
    c.click_down(1000.0);
    c.take_posts();
    c
}

#[test]
fn the_pill_is_hidden_while_the_bar_is_open_and_comes_back_to_the_same_spot() {
    let mut rig = Rig::new();
    let mut c = Controller::new(false);
    let (rest, _) = rig.show(&mut c, &DARK);
    assert!(!rig.layers.view().body.isHidden(), "drawn at rest");
    c.click_down(1000.0);
    rig.show(&mut c, &DARK);
    assert!(rig.layers.view().body.isHidden(), "not drawn while the bar is open");
    let slot = pill_at(0.0, 300.0);
    let bar = bar_rect(slot, (0.0, 25.0, 1440.0, 805.0), 200.0);
    assert!(!takes_point(slot, Some(bar), (1.0, 312.0)), "the pill takes no click while the bar is open");
    c.escape(2000.0);
    let (back, _) = rig.show(&mut c, &DARK);
    assert!(!rig.layers.view().body.isHidden() && back == rest, "the same pill is back");
    assert!(takes_point(slot, None, (1.0, 312.0)), "and takes its click again");
    // Opening and shutting never move or save the spot: only a drag does.
    let app = include_str!("../app.rs");
    assert_eq!(app.matches("self.save()").count(), 1, "one save, on a drag");
    assert!(app.contains("Release::Dragged => self.save()") && app.contains("!self.ctrl.card.visible() && inside(self.slot, p)"));
    println!("the pill is hidden while the bar is open and comes back to the same spot: ok");
}

#[test]
fn a_click_on_the_pill_asks_for_the_caret_and_a_spoken_message_does_not() {
    let mut c = Controller::new(false);
    assert!(!c.caret_asked);
    c.click_down(1000.0);
    assert!(c.card.active && c.caret_asked, "a click asks for the caret");
    c.escape(1500.0);
    assert!(!c.caret_asked, "shutting clears it");
    c.handle_message(&serde_json::json!({"type": "reply_card", "text": "Hello there."}), 3000.0);
    assert!(c.card.active && !c.caret_asked, "a spoken message opens the bar without asking for the keys");
    let window = include_str!("../footer/footer_window.rs");
    assert!(window.contains("take(&mut self.ctrl.caret_asked)") && window.contains("BODY_FONT_PT + 2.5, caret, rise"), "the typing line reads the fact");
    println!("a click on the pill asks for the caret and a spoken message does not: ok");
}

#[test]
fn esc_and_a_quick_shortcut_tap_each_shut_the_bar_to_the_pill() {
    let mut c = open_bar();
    c.open_menu();
    c.models_needed();
    assert_eq!(c.thread.menu.lists.page, crate::native::model_strip::strip_lists::Page::Models);
    c.take_posts();
    c.key("cancel", 2000.0);
    assert!(c.card.active && c.thread.menu.lists.settings() && c.thread.menu.lists.page != crate::native::model_strip::strip_lists::Page::Models, "first the Models page");
    c.key("cancel", 2100.0);
    assert!(c.card.active && !c.thread.menu.is_open(), "then the Settings page");
    assert!(c.take_posts().is_empty(), "nothing is sent yet");
    c.key("cancel", 2200.0);
    assert!(!c.card.visible(), "then the bar: the pill shows");
    assert_eq!(c.take_posts(), ["card_dismiss", "thread_end"], "card_dismiss stays inside the app; the voice hears thread_end once");
    c.key("cancel", 2300.0);
    assert!(c.take_posts().is_empty(), "Esc on the pill does nothing");
    // A tap of the shortcut of 200 ms or less shuts the bar, once.
    let mut c = open_bar();
    c.pointer_down(Source::Hotkey, 5000.0);
    c.global_up(5150.0);
    let posts = c.take_posts();
    assert!(!c.card.visible(), "the tap shut the bar");
    assert_eq!(posts.iter().filter(|p| *p == "thread_end").count(), 1, "{posts:?}");
    println!("esc and a quick shortcut tap each shut the bar to the pill: ok");
}

#[test]
fn a_click_elsewhere_folds_a_list_and_leaves_the_bar_open() {
    // Settings stays open on a click in another app and is not watched.
    let mut c = open_bar();
    c.open_menu();
    assert!(c.thread.menu.is_open() && !c.watches_outside());
    c.outside_click(1900.0);
    assert!(c.thread.menu.is_open() && c.card.active, "Settings stays open");
    c.close_menu();
    // The small model list folds.
    let list = serde_json::json!({"chosenModel": "instant", "modelTools": ["claude", "codex"]});
    c.thread.menu.lists.follow(crate::native::model_strip::strip_lists::ModelChoice::from_value(&list));
    c.model_toggle();
    assert!(c.thread.menu.is_open() && c.watches_outside());
    c.outside_click(2000.0);
    assert!(!c.thread.menu.is_open() && c.card.active, "the list folds and the bar stays");
    c.outside_click(2100.0);
    c.handle_message(&serde_json::json!({"state": "outside_click"}), 2200.0);
    assert!(c.card.active && c.take_posts().is_empty(), "more clicks elsewhere close nothing and send nothing");
    println!("a click elsewhere folds a list and leaves the bar open: ok");
}

#[test]
fn after_exit_a_click_or_a_spoken_message_opens_the_bar_again() {
    let exit = |c: &mut Controller| { c.open_menu(); c.menu_row(3, 3000.0); c.take_posts(); };
    let mut c = open_bar();
    exit(&mut c);
    assert!(!c.card.visible());
    c.click_down(4000.0);
    assert!(c.card.active && c.card.body().is_empty() && c.thread.turns.is_empty(), "a click opens an empty bar");
    exit(&mut c);
    c.handle_message(&serde_json::json!({"type": "reply_card", "text": "Hello there."}), 5000.0);
    let shown: String = c.card.tokens.iter().map(|t| t.text.as_str()).collect();
    assert!(c.card.active && shown.contains("Hello there."), "a spoken message opens it with that message: {shown:?}");
    println!("after exit a click or a spoken message opens the bar again: ok");
}
