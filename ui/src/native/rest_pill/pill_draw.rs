//! The resting pill's picture: a 75 by 30 pill with round ends and a 1 pt edge, carrying the word
//! "Leko" in 15 pt semibold. It wears the bar's fill, edge and word colors, in dark and in light,
//! and turns solid (fill and word swap) only while it listens through the shortcut, bar shut.

use super::pill_sizes::{CORNER, EDGE, PILL_H, PILL_W, WORD, WORD_PT, WORD_WEIGHT};
use crate::native::controller::Controller;
use crate::native::palette::{Gray, Palette};
use crate::native::pill_layers::{cg, line_text, measure, named, rect, set_text};
use objc2::rc::Retained;
use objc2_app_kit::NSFont;
use objc2_quartz_core::{CALayer, CATextLayer};

/// The three colors of one look.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Look { pub fill: Gray, pub edge: Gray, pub word: Gray }

/// The look for a palette: the bar's fill, edge and word; solid swaps fill and word.
pub fn look(p: &Palette, solid: bool) -> Look {
    if solid { Look { fill: p.ink, edge: p.border, word: p.fill } } else { Look { fill: p.fill, edge: p.border, word: p.ink } }
}

/// True while the pill listens through the shortcut with the bar shut.
pub fn is_solid(ctrl: &Controller) -> bool {
    !ctrl.card.active && matches!(ctrl.state.as_str(), "held" | "listening")
}

pub fn word_font() -> Retained<NSFont> { NSFont::systemFontOfSize_weight(WORD_PT, WORD_WEIGHT) }

/// The pill's layers: the body (named "capsule") and the word in the middle of it.
pub struct PillView { pub(super) body: Retained<CALayer>, pub(super) word: Retained<CATextLayer> }

impl PillView {
    pub fn new(parent: &CALayer, scale: f64) -> PillView {
        let body = CALayer::new();
        named(&body, "capsule");
        body.setBounds(rect(0.0, 0.0, PILL_W, PILL_H));
        body.setCornerRadius(CORNER);
        body.setBorderWidth(EDGE);
        body.setContentsScale(scale);
        parent.addSublayer(&body);
        let font = word_font();
        let word = line_text(&body, &font, scale, false);
        named(&word, "word");
        set_text(&word, WORD);
        let (w, h) = measure(WORD, &font, PILL_W);
        word.setFrame(rect((PILL_W - w) / 2.0, (PILL_H - h) / 2.0, w, h));
        PillView { body, word }
    }

    pub fn set_scale(&self, scale: f64) {
        self.body.setContentsScale(scale);
        self.word.setContentsScale(scale);
    }

    /// The pill is drawn at rest and not at all while the bar is open.
    pub fn show(&self, shown: bool) { self.body.setHidden(!shown); }

    /// Puts the pill with its top-left corner at `at`, in `look`'s colors.
    pub fn apply(&self, look: Look, at: (f64, f64)) {
        self.body.setFrame(rect(at.0, at.1, PILL_W, PILL_H));
        self.body.setBackgroundColor(Some(&cg(look.fill)));
        self.body.setBorderColor(Some(&cg(look.edge)));
        self.word.setForegroundColor(Some(&cg(look.word)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native::controller::Source;
    use crate::native::palette::{DARK, LIGHT};
    use crate::native::pill_layers::canvas;
    use crate::pill_probes::render_check::draw;
    use objc2::rc::autoreleasepool;
    use objc2_core_foundation::CGPoint;
    use objc2_foundation::NSString;

    const PX: f64 = 2.0;

    /// A pill alone in an offscreen layer tree, drawn the way the panel draws it.
    struct Rig { root: Retained<CALayer>, view: PillView }

    impl Rig {
        fn new() -> Rig {
            let root = CALayer::new();
            root.setBounds(rect(0.0, 0.0, PILL_W, PILL_H));
            root.setPosition(CGPoint::new(PILL_W / 2.0, PILL_H / 2.0));
            let top = canvas(&root, PILL_W, PILL_H);
            Rig { view: PillView::new(&top, PX), root }
        }

        /// Draws the pill in `look`: gray levels row by row (row 0 on top) and the alpha beside each.
        fn shoot(&self, look: Look) -> Shot {
            autoreleasepool(|_| {
                self.view.apply(look, (0.0, 0.0));
                let (buf, w, h) = draw(&self.root, PILL_W, PILL_H).expect("a bitmap");
                Shot { buf, w, h }
            })
        }
    }

    struct Shot { buf: Vec<u8>, w: usize, h: usize }

    impl Shot {
        fn at(&self, x: usize, y: usize) -> [u8; 4] { let i = (y * self.w + x) * 4; [self.buf[i], self.buf[i + 1], self.buf[i + 2], self.buf[i + 3]] }
        fn level(&self, x: usize, y: usize) -> i32 { self.at(x, y)[0] as i32 }
        /// The painted area's box in pixels: left, top, right, bottom (edges exclusive).
        fn painted(&self) -> (usize, usize, usize, usize) {
            let on = |x: usize, y: usize| self.at(x, y)[3] > 8;
            let xs: Vec<usize> = (0..self.w).filter(|&x| (0..self.h).any(|y| on(x, y))).collect();
            let ys: Vec<usize> = (0..self.h).filter(|&y| (0..self.w).any(|x| on(x, y))).collect();
            (xs[0], ys[0], xs[xs.len() - 1] + 1, ys[ys.len() - 1] + 1)
        }
        /// The box of the pixels in the pill's inner area that differ from `fill`: where the word is.
        fn word_box(&self, fill: i32) -> Option<(usize, usize, usize, usize)> {
            let hits: Vec<(usize, usize)> = (8..self.h - 8).flat_map(|y| (30..self.w - 30).map(move |x| (x, y)))
                .filter(|&(x, y)| (self.level(x, y) - fill).abs() > 12).collect();
            let (x0, x1) = (hits.iter().map(|h| h.0).min()?, hits.iter().map(|h| h.0).max()?);
            let (y0, y1) = (hits.iter().map(|h| h.1).min()?, hits.iter().map(|h| h.1).max()?);
            Some((x0, y0, x1 + 1, y1 + 1))
        }
        /// The pixel in the inner area farthest from `fill`: the word's own color at its fullest.
        fn strongest(&self, fill: i32) -> i32 {
            (8..self.h - 8).flat_map(|y| (30..self.w - 30).map(move |x| (x, y))).map(|(x, y)| self.level(x, y)).max_by_key(|v| (v - fill).abs()).unwrap()
        }
    }

    fn byte(g: Gray) -> i32 { (g.level * 255.0).round() as i32 }

    #[test]
    fn the_pill_is_seventy_five_by_thirty_with_round_ends_and_the_word_leko() {
        let rig = Rig::new();
        let shot = rig.shoot(look(&DARK, false));
        let (l, t, r, b) = shot.painted();
        assert_eq!(((r - l) as f64 / PX, (b - t) as f64 / PX), (75.0, 30.0), "the pill is 75 by 30");
        assert_eq!((rig.view.body.cornerRadius(), rig.view.body.borderWidth()), (15.0, 1.0), "round ends and a 1 pt edge");
        assert_eq!(shot.at(0, 0)[3], 0, "the corner is cut away by the round end");
        assert!(shot.at(0, 30)[3] > 200 && shot.at(149, 30)[3] > 200, "the middle of each end is painted");
        let (fill, edge) = (byte(DARK.fill), byte(DARK.border));
        assert_eq!((shot.level(75, 0), shot.level(75, 1), shot.level(75, 2)), (edge, edge, fill), "the edge is 1 pt thick");
        let word = rig.view.word.string().and_then(|s| s.downcast::<NSString>().ok()).map(|s| s.to_string());
        assert_eq!(word.as_deref(), Some("Leko"), "the word is Leko");
        assert_eq!(rig.view.word.fontSize(), 15.0);
        let face = word_font().fontName().to_string();
        assert!(face.contains("Semibold") || face.contains("Demi"), "15 pt semibold: {face}");
        let (x0, y0, x1, y1) = shot.word_box(fill).expect("the word is drawn");
        let (left, right) = (x0 as f64 / PX, 75.0 - x1 as f64 / PX);
        assert!(left >= 8.0 && right >= 8.0, "at least 8 pt each side: {left} and {right}");
        assert!((left - right).abs() <= 2.0, "centred across: {left} and {right}");
        assert!(((y0 + y1) as f64 / PX / 2.0 - 15.0).abs() <= 3.0, "centred down: rows {y0} to {y1}");
        assert!((y1 - y0) as f64 / PX >= 9.0, "the word is big: rows {y0} to {y1}");
        // Nothing else: the ends beside the word hold the plain fill and nothing is drawn above or below it.
        for x in (20..24).chain(126..130) { for y in 22..38 { assert_eq!(shot.level(x, y), fill, "pixel {x},{y}"); } }
        for x in 40..110 { for y in (2..6).chain(54..58) { assert_eq!(shot.level(x, y), fill, "pixel {x},{y}"); } }
        println!("the pill is seventy five by thirty with round ends and the word leko: ok");
    }

    #[test]
    fn the_pill_wears_the_bars_fill_edge_and_word_colors_in_dark_and_light() {
        let rig = Rig::new();
        let pins = [(&DARK, (0x11, 0x44, 0xF2)), (&LIGHT, (0xF0, 0xB0, 0x14))];
        let mut seen = Vec::new();
        // One pill is drawn dark, then light, then dark again: a theme change repaints it each time.
        for (p, (fill, edge, word)) in [pins[0], pins[1], pins[0]] {
            let look = look(p, false);
            assert_eq!((byte(look.fill), byte(look.edge), byte(look.word)), (fill, edge, word));
            let shot = rig.shoot(look);
            assert_eq!(shot.level(14, 30), fill, "the fill");
            assert_eq!(shot.level(75, 1), edge, "the edge");
            assert!((shot.strongest(fill) - word).abs() <= 2, "the word: {} against {word}", shot.strongest(fill));
            seen.push(shot.buf.clone());
        }
        assert_ne!(seen[0], seen[1], "light looks different from dark");
        assert_eq!(seen[0], seen[2], "back to dark repaints exactly the first picture");
        println!("the pill wears the bars fill edge and word colors in dark and light: ok");
    }

    #[test]
    fn the_pill_turns_solid_only_while_it_listens_and_keeps_its_size_and_word() {
        let on = |state: &str, card: bool| {
            let mut c = Controller::new(false);
            c.state = state.to_string();
            if card { c.click_down(1000.0); c.state = state.to_string(); }
            is_solid(&c)
        };
        for state in ["idle", "timer", "thinking", "speaking", "stopped", "blocked", "error"] {
            assert!(!on(state, false), "{state} is not solid");
        }
        assert!(on("listening", false) && on("held", false), "listening through the shortcut is solid");
        assert!(!on("listening", true) && !on("held", true), "with the bar open it is not solid");
        let mut c = Controller::new(false);
        c.pointer_down(Source::Hotkey, 100.0);
        assert!(is_solid(&c), "the shortcut held down turns it solid");
        c.global_up(110.0);
        assert!(!is_solid(&c), "a quick tap lets go and it is plain again");
        for p in [&DARK, &LIGHT] {
            let (plain, solid) = (look(p, false), look(p, true));
            assert_eq!((solid.fill, solid.word, solid.edge), (plain.word, plain.fill, plain.edge), "fill and word swap, the edge stays");
        }
        let rig = Rig::new();
        let (plain, solid) = (rig.shoot(look(&DARK, false)), rig.shoot(look(&DARK, true)));
        assert_eq!(plain.painted(), solid.painted(), "the same size");
        assert_eq!((plain.level(14, 30), solid.level(14, 30)), (byte(DARK.fill), byte(DARK.ink)), "the fill swapped");
        assert!((solid.strongest(byte(DARK.ink)) - byte(DARK.fill)).abs() <= 2, "the word swapped");
        let word = rig.view.word.string().and_then(|s| s.downcast::<NSString>().ok()).map(|s| s.to_string());
        assert_eq!(word.as_deref(), Some("Leko"), "the same word");
        println!("the pill turns solid only while it listens and keeps its size and word: ok");
    }
}
