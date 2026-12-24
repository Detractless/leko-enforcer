//! The bar growing out of the pill and shrinking back into it, as plain math with no screen: the
//! shape's rect, corner and contents for any moment, and a small state that follows the bar's
//! open or shut and says what is drawn and when the one end-of-shrink wake is due. Times are
//! seconds on the grow's own clock (0 to `SECS`) unless a name ends in `_ms`.

use super::pill_sizes::CORNER;
use crate::corner_column::placement::Rect;

/// How long the grow takes, and the shrink.
pub const SECS: f64 = 0.24;
const MS: f64 = SECS * 1000.0;
/// The bar's corner at the end of the grow (the pill's is `CORNER`).
pub const BAR_CORNER: f64 = 22.0;
/// The contents fade in over `FADE_SECS` starting `FADE_DELAY` into the grow.
pub const FADE_DELAY: f64 = 0.10;
pub const FADE_SECS: f64 = 0.12;
/// The curve (x1, y1, x2, y2) of the grow, the same one the bar's old rise used.
pub const CURVE: [f64; 4] = [0.22, 1.0, 0.36, 1.0];
/// The shrink is the grow played backward, so its curve is this one turned around.
pub const BACK_CURVE: [f64; 4] = [1.0 - CURVE[2], 1.0 - CURVE[3], 1.0 - CURVE[0], 1.0 - CURVE[1]];

/// The y of a cubic bezier from (0,0) to (1,1) with controls `c`, at `x` in 0..1.
pub fn curve(c: [f64; 4], x: f64) -> f64 {
    let at = |s: f64, a: f64, b: f64| 3.0 * (1.0 - s).powi(2) * s * a + 3.0 * (1.0 - s) * s * s * b + s.powi(3);
    if x <= 0.0 { return 0.0; }
    if x >= 1.0 { return 1.0; }
    let (mut lo, mut hi) = (0.0, 1.0);
    for _ in 0..48 {
        let mid = (lo + hi) / 2.0;
        if at(mid, c[0], c[2]) < x { lo = mid } else { hi = mid }
    }
    at((lo + hi) / 2.0, c[1], c[3])
}

fn lerp(a: f64, b: f64, k: f64) -> f64 { a + (b - a) * k }

/// What the shape looks like at one moment.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Frame { pub rect: Rect, pub corner: f64, pub contents: f64 }

/// How much of the contents shows `g` seconds into the grow.
pub fn contents_at(g: f64) -> f64 { ((g - FADE_DELAY) / FADE_SECS).clamp(0.0, 1.0) }

/// The shape `g` seconds into the grow, from the pill's rect to `bar`: the bar as drawn
/// (`CardLayers::bar_box`), never the unseen column it stands in.
pub fn grow_at(pill: Rect, bar: Rect, g: f64) -> Frame {
    let k = curve(CURVE, (g / SECS).clamp(0.0, 1.0));
    Frame { rect: (lerp(pill.0, bar.0, k), lerp(pill.1, bar.1, k), lerp(pill.2, bar.2, k), lerp(pill.3, bar.3, k)), corner: lerp(CORNER, BAR_CORNER, k), contents: contents_at(g) }
}

/// The shape `t` seconds into the shrink: the grow played backward, with no contents.
pub fn shrink_at(pill: Rect, bar: Rect, t: f64) -> Frame { Frame { contents: 0.0, ..grow_at(pill, bar, SECS - t) } }

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Phase { Rest, Growing, Open, Shrinking }

/// What changed at a sync, so the layers can start or stop their animations.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Event { None, Grow { at: f64 }, Opened, Shrink { from: f64 }, Rested }

/// Follows the bar's open or shut. `from` and `t0_ms` place the run on the grow's clock: a grow
/// at `now` is `(now - t0_ms) / 1000` seconds in, a shrink is `from - (now - t0_ms) / 1000`.
#[derive(Clone, Copy, Debug)]
pub struct Grow { phase: Phase, t0_ms: f64, from: f64 }

impl Default for Grow { fn default() -> Grow { Grow { phase: Phase::Rest, t0_ms: 0.0, from: 0.0 } } }

impl Grow {
    pub fn phase(&self) -> Phase { self.phase }

    fn end_ms(&self) -> f64 { self.t0_ms + if self.phase == Phase::Shrinking { self.from * 1000.0 } else { MS } }

    /// Seconds on the grow's clock at `now_ms`.
    pub fn at(&self, now_ms: f64) -> f64 {
        let run = (now_ms - self.t0_ms) / 1000.0;
        match self.phase { Phase::Rest => 0.0, Phase::Growing => run.clamp(0.0, SECS), Phase::Open => SECS, Phase::Shrinking => (self.from - run).clamp(0.0, SECS) }
    }

    /// Follows `open` (the controller's card is active) at `now_ms`.
    pub fn sync(&mut self, open: bool, now_ms: f64) -> Event {
        let ended = now_ms >= self.end_ms();
        match (self.phase, ended) {
            // Said once, at the first sync after the grow's end: its animations can go.
            (Phase::Growing, true) => { self.phase = Phase::Open; if open { return Event::Opened; } }
            (Phase::Shrinking, true) if !open => { *self = Grow::default(); return Event::Rested; }
            _ => {}
        }
        let g = self.at(now_ms);
        match (open, self.phase) {
            (true, Phase::Rest | Phase::Shrinking) => { *self = Grow { phase: Phase::Growing, t0_ms: now_ms - g * 1000.0, from: 0.0 }; Event::Grow { at: g } }
            (false, Phase::Open | Phase::Growing) => { *self = Grow { phase: Phase::Shrinking, t0_ms: now_ms, from: g }; Event::Shrink { from: g } }
            _ => Event::None,
        }
    }

    /// The pill is drawn only at rest, and the word "Leko" with it.
    pub fn pill_drawn(&self) -> bool { self.phase == Phase::Rest }

    /// The bar's contents are drawn while it opens and is open, never while it shrinks.
    pub fn contents_drawn(&self) -> bool { matches!(self.phase, Phase::Growing | Phase::Open) }

    /// The window keeps the bar's size until the shrink has ended.
    pub fn window_is_bar(&self) -> bool { self.phase != Phase::Rest }

    /// The one wake to book: the end of a shrink. A grow, an open bar and a rest need none.
    pub fn wake(&self) -> Option<f64> { (self.phase == Phase::Shrinking).then(|| self.end_ms()) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::corner_column::open_in_place::bar_rect;
    use crate::native::controller::Controller;
    use crate::native::next_wake;
    use crate::native::rest_pill::pill_sizes::pill_at;

    const SCREEN: Rect = (0.0, 25.0, 1440.0, 805.0);

    /// A drawn bar `h` tall at the foot of the pill's column, without the unseen room at each side.
    fn bar_for(pill: Rect, h: f64) -> Rect {
        let (c, side) = (bar_rect(pill, SCREEN, h), crate::corner_column::SIDE);
        (c.0 + side, c.1, c.2 - 2.0 * side, c.3)
    }
    fn drive(g: &mut Grow, c: &Controller, now: f64) -> Event { g.sync(c.card.active, now) }
    fn settle(g: &mut Grow, c: &Controller, now: f64) { drive(g, c, now); }

    #[test]
    fn the_grow_runs_from_the_pill_rect_to_the_bar_rect_in_a_quarter_second() {
        assert_eq!(SECS, 0.24);
        assert_eq!((curve(CURVE, 0.0), curve(CURVE, 1.0)), (0.0, 1.0));
        assert!(curve(CURVE, 0.1) > 0.3 && curve(CURVE, 0.5) > 0.8, "fast at first, slow at the end");
        for (x, y) in [(690.0, 500.0), (400.0, 700.0), (1374.0, 400.0), (0.0, 25.0), (690.0, 820.0)] {
            let (pill, bar) = (pill_at(x, y), bar_for(pill_at(x, y), 300.0));
            let (first, last) = (grow_at(pill, bar, 0.0), grow_at(pill, bar, SECS));
            assert_eq!((first.rect, first.corner), (pill, 12.0), "starts as the pill {pill:?}");
            assert_eq!((last.rect, last.corner), (bar, 22.0), "ends as the bar {pill:?}");
            let moved = (pill.0 + pill.2 / 2.0 - (bar.0 + bar.2 / 2.0)).abs() > 1e-9 || pill.1 + pill.3 != bar.1 + bar.3;
            let mut before = first;
            for i in 1..=48 {
                let f = grow_at(pill, bar, SECS * i as f64 / 48.0);
                assert!(f.rect.2 >= before.rect.2 && f.rect.3 >= before.rect.3 && f.corner >= before.corner, "only larger {pill:?} step {i}");
                if !moved {
                    assert!((f.rect.0 + f.rect.2 / 2.0 - (pill.0 + pill.2 / 2.0)).abs() < 1e-9 && (f.rect.1 + f.rect.3 - (pill.1 + pill.3)).abs() < 1e-9, "the lower edge's middle stays {pill:?} step {i}");
                }
                before = f;
            }
        }
        let (near, low) = (pill_at(1374.0, 400.0), pill_at(690.0, 820.0));
        assert!(bar_for(near, 200.0).0 + 174.0 != near.0 + 30.0, "a pill at the edge makes the bar shift sideways");
        assert!(bar_for(low, 200.0).1 + 200.0 != low.1 + 24.0, "a pill at the foot makes the bar lift");
        println!("the grow runs from the pill rect to the bar rect in a quarter second: ok");
    }

    #[test]
    fn the_shrink_is_the_grow_played_backward_from_any_bar_height() {
        let pill = pill_at(690.0, 700.0);
        for h in [76.0, 300.0, 640.0] {
            let bar = bar_for(pill, h);
            let (first, last) = (shrink_at(pill, bar, 0.0), shrink_at(pill, bar, SECS));
            assert_eq!((first.rect, first.corner), (bar, 22.0), "starts as the bar at {h} tall");
            assert_eq!(first.rect.3, h, "not cut to 76");
            assert_eq!((last.rect, last.corner), (pill, 12.0), "ends as the pill");
            for i in 0..=24 {
                let t = SECS * i as f64 / 24.0;
                let (s, g) = (shrink_at(pill, bar, t), grow_at(pill, bar, SECS - t));
                assert_eq!((s.rect, s.corner), (g.rect, g.corner), "the same shape as the grow at the mirrored time");
            }
        }
        // The curve turned around is the same curve read backward.
        for x in [0.1, 0.3, 0.5, 0.9] { assert!((curve(BACK_CURVE, x) - (1.0 - curve(CURVE, 1.0 - x))).abs() < 1e-6); }
        // Shut from a tall chat: the state says the shrink starts from the whole grow.
        let mut g = Grow::default();
        let mut c = Controller::new(false);
        c.click_down(0.0);
        drive(&mut g, &c, 0.0);
        settle(&mut g, &c, 500.0);
        c.escape(600.0);
        assert_eq!(drive(&mut g, &c, 600.0), Event::Shrink { from: SECS });
        println!("the shrink is the grow played backward from any bar height: ok");
    }

    #[test]
    fn a_grow_or_a_shrink_is_never_larger_than_the_bar_as_drawn() {
        // The plain bar, the Settings page and a long list, from a pill in the middle, at an edge and at the foot.
        for (x, y) in [(690.0, 700.0), (1374.0, 400.0), (690.0, 820.0)] {
            for h in [76.0, 151.0, 300.0] {
                let (pill, bar) = (pill_at(x, y), bar_for(pill_at(x, y), h));
                for i in 0..=48 {
                    let t = SECS * i as f64 / 48.0;
                    for f in [grow_at(pill, bar, t), shrink_at(pill, bar, t)] {
                        assert!(f.rect.2 <= bar.2 && f.rect.3 <= bar.3, "never wider or taller than the {h} bar at step {i}: {:?}", f.rect);
                        assert!(f.rect.1 >= bar.1.min(pill.1) - 1e-9, "never above the bar's top at step {i}: {:?}", f.rect);
                    }
                }
            }
        }
        println!("a grow or a shrink is never larger than the bar as drawn: ok");
    }

    #[test]
    fn the_contents_fade_in_late_and_the_word_swaps_at_the_ends() {
        assert_eq!((contents_at(0.0), contents_at(0.10), contents_at(0.16), contents_at(0.22), contents_at(0.24)), (0.0, 0.0, 0.5, 1.0, 1.0));
        assert!((contents_at(0.13) - 0.25).abs() < 1e-9);
        let (pill, bar) = (pill_at(690.0, 700.0), bar_for(pill_at(690.0, 700.0), 300.0));
        assert!((0..=24).all(|i| shrink_at(pill, bar, SECS * i as f64 / 24.0).contents == 0.0), "gone at the first step of the shrink and after");
        let (mut g, mut c) = (Grow::default(), Controller::new(false));
        assert!(g.pill_drawn() && !g.contents_drawn() && !g.window_is_bar(), "at rest the word is drawn");
        c.click_down(0.0);
        drive(&mut g, &c, 0.0);
        assert!(!g.pill_drawn() && g.contents_drawn(), "the word is gone at the first step of the grow");
        settle(&mut g, &c, 300.0);
        c.escape(400.0);
        drive(&mut g, &c, 400.0);
        assert!(!g.contents_drawn() && !g.pill_drawn(), "the contents are gone at the first step of the shrink");
        drive(&mut g, &c, 639.0);
        assert!(!g.pill_drawn(), "no word before the shrink ends");
        assert_eq!(drive(&mut g, &c, 640.0), Event::Rested);
        assert!(g.pill_drawn(), "the word is back when the shrink ends");
        println!("the contents fade in late and the word swaps at the ends: ok");
    }

    #[test]
    fn shutting_sends_its_words_at_once_and_not_after_the_shrink() {
        let (mut g, mut c) = (Grow::default(), Controller::new(false));
        c.click_down(0.0);
        drive(&mut g, &c, 0.0);
        c.state = "speaking".into();
        c.take_posts();
        c.escape(1000.0);
        assert_eq!(c.take_posts(), ["card_dismiss", "stop", "thread_end"], "all three go out in the call that shuts the bar");
        assert!(matches!(drive(&mut g, &c, 1000.0), Event::Shrink { .. }) && g.phase() == Phase::Shrinking, "and the shrink has only begun");
        for t in [1050.0, 1200.0, 1239.0, 1240.0, 1500.0] {
            c.advance(t);
            drive(&mut g, &c, t);
            assert!(c.take_posts().iter().all(|p| p != "stop" && p != "thread_end"), "nothing more is said at {t}");
        }
        // The Exit row sends its word in the call too.
        let mut c = Controller::new(false);
        c.click_down(0.0);
        c.take_posts();
        c.open_menu();
        c.menu_row(2, 100.0);
        assert!(c.take_posts().contains(&"thread_end".to_string()) && !c.card.active);
        println!("shutting sends its words at once and not after the shrink: ok");
    }

    #[test]
    fn clicks_and_keys_during_a_grow_or_shrink_end_in_the_right_state() {
        let (mut g, mut c) = (Grow::default(), Controller::new(false));
        c.click_down(0.0);
        drive(&mut g, &c, 0.0);
        settle(&mut g, &c, 300.0);
        c.escape(300.0);
        drive(&mut g, &c, 300.0);
        // A click on the shape 100 ms into the shrink opens again from where the shape is.
        c.click_down(400.0);
        let Event::Grow { at } = drive(&mut g, &c, 400.0) else { panic!("a grow begins") };
        assert!((at - (SECS - 0.1)).abs() < 1e-9, "from the shape's own place, not the pill: {at}");
        settle(&mut g, &c, 900.0);
        assert!(c.card.active && g.phase() == Phase::Open && g.contents_drawn() && !g.pill_drawn(), "ends open, one bar");
        // Esc while it grows ends shut.
        let (mut g, mut c) = (Grow::default(), Controller::new(false));
        c.click_down(0.0);
        drive(&mut g, &c, 0.0);
        c.key("cancel", 100.0);
        assert_eq!(drive(&mut g, &c, 100.0), Event::Shrink { from: 0.1 });
        settle(&mut g, &c, 205.0);
        assert!(g.pill_drawn() && !c.card.active, "ends shut with one pill");
        // Open, shut and open inside 0.3 s ends open; open and shut ends shut.
        let (mut g, mut c) = (Grow::default(), Controller::new(false));
        for (t, open) in [(0.0, true), (100.0, false), (200.0, true)] {
            if open { c.click_down(t) } else { c.escape(t) }
            drive(&mut g, &c, t);
        }
        settle(&mut g, &c, 1000.0);
        assert!(c.card.active && g.phase() == Phase::Open, "open, shut, open ends open");
        // Every click lands: n clicks 50 ms apart end open when n is odd, shut when even; never both.
        for n in 1..=9 {
            let (mut g, mut c) = (Grow::default(), Controller::new(false));
            for i in 0..n {
                let t = 50.0 * i as f64;
                c.click_down(t);
                drive(&mut g, &c, t);
                assert!(!(g.pill_drawn() && g.contents_drawn()), "never a pill with a bar");
                assert!(!(g.pill_drawn() && g.window_is_bar()), "never a pill with the bar's window");
            }
            settle(&mut g, &c, 2000.0);
            assert_eq!((c.card.active, g.phase()), (n % 2 == 1, if n % 2 == 1 { Phase::Open } else { Phase::Rest }), "{n} clicks");
        }
        println!("clicks and keys during a grow or shrink end in the right state: ok");
    }

    #[test]
    #[cfg(target_os = "macos")]
    fn a_spoken_message_grows_the_bar_from_the_listening_pill() {
        use crate::native::rest_pill::pill_draw::is_solid;
        let (mut g, mut c) = (Grow::default(), Controller::new(false));
        c.state = "listening".into();
        assert!(is_solid(&c) && g.pill_drawn(), "the pill is solid for listening");
        c.handle_message(&serde_json::json!({"type": "reply_card", "text": "Hello there."}), 1000.0);
        assert!(c.card.active, "the message opens the bar");
        assert_eq!(drive(&mut g, &c, 1000.0), Event::Grow { at: 0.0 }, "it grows from the pill, as a click does");
        assert!(!g.pill_drawn() && !is_solid(&c), "the solid pill is not left drawn under the bar");
        println!("a spoken message grows the bar from the listening pill: ok");
    }

    #[test]
    fn nothing_is_scheduled_once_a_grow_or_shrink_has_ended() {
        let (mut g, mut c) = (Grow::default(), Controller::new(false));
        assert_eq!((g.wake(), next_wake(&c, 0.0)), (None, None), "at rest nothing is booked");
        c.click_down(0.0);
        let idle = next_wake(&c, 0.0);
        drive(&mut g, &c, 0.0);
        assert_eq!(g.wake(), None, "a grow books nothing: the screen runs it");
        assert_eq!((drive(&mut g, &c, 300.0), drive(&mut g, &c, 301.0)), (Event::Opened, Event::None), "the first redraw after the grow says it ended, once");
        assert_eq!((g.wake(), next_wake(&c, 300.0)), (None, idle), "an open idle bar books no more than before");
        c.escape(400.0);
        drive(&mut g, &c, 400.0);
        assert_eq!(g.wake(), Some(640.0), "the shrink books its one end");
        settle(&mut g, &c, 640.0);
        c.advance(640.0);
        assert_eq!(g.wake(), None, "after the end nothing is booked");
        assert_eq!(next_wake(&c, 640.0), None, "the controller has no wake and no frame timer");
        // No timer of the grow's own: no timer, queue or repeating call in this file or its layers.
        for (name, text) in [("grow_steps.rs", include_str!("grow_steps.rs")), ("grow_layers.rs", include_str!("grow_layers.rs"))] {
            for word in [["NS", "Timer"].concat(), ["Dispatch", "Queue"].concat(), [".af", "ter("].concat(), ["Display", "Link"].concat()] {
                assert!(!text.contains(&word), "{name} has {word}");
            }
        }
        let app = include_str!("../app.rs");
        assert_eq!(app.matches([".af", "ter("].concat().as_str()).count(), 1,"the app books wakes in one place");
        assert!(app.contains("self.grow.wake()"), "and that place knows the end of the shrink");
        println!("nothing is scheduled once a grow or shrink has ended: ok");
    }
}
