//! The resting pill's picture: a 55 by 55 box with soft corners and a 1 pt edge, carrying the
//! logo at 45 pt and no word. It wears the bar's fill and edge colors, in dark and in light, with
//! the light logo on a dark fill and the dark logo on a light fill. It turns solid (the fill
//! takes the ink color, so the logo changes over too) only while it listens through the
//! shortcut, bar shut.

use super::pill_sizes::{logo_box, CORNER, EDGE, PILL_H, PILL_W};
use crate::native::controller::Controller;
use crate::native::palette::{Gray, Palette};
use crate::native::pill_layers::{cg, named, rect};
use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2_core_foundation::CFRetained;
use objc2_core_graphics::{CGColorRenderingIntent, CGDataProvider, CGImage};
use objc2_quartz_core::{kCAFilterTrilinear, CALayer};

/// The logo, drawn once from `assets/logo/logo-steel.svg` at 180 px (4 px to the point) as it
/// is and in its light version. macOS's own SVG drawing leaves its cut edges jagged, so the app
/// carries the finished pictures.
const DARK_LOGO: &[u8] = include_bytes!("../../../assets/logo/logo-dark-ink.png");
const LIGHT_LOGO: &[u8] = include_bytes!("../../../assets/logo/logo-light-ink.png");

/// The two colors of one look.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Look { pub fill: Gray, pub edge: Gray }

impl Look {
    /// A dark fill carries the light logo; a light fill carries the dark one.
    pub fn light_logo(&self) -> bool { self.fill.level < 0.5 }
}

/// The look for a palette: the bar's fill and edge; solid fills it with the ink color.
pub fn look(p: &Palette, solid: bool) -> Look { Look { fill: if solid { p.ink } else { p.fill }, edge: p.border } }

/// True while the pill listens through the shortcut with the bar shut.
pub fn is_solid(ctrl: &Controller) -> bool {
    !ctrl.card.active && matches!(ctrl.state.as_str(), "held" | "listening")
}

/// Reads one of the app's own PNG pictures.
fn picture(png: &'static [u8]) -> Option<CFRetained<CGImage>> {
    // The bytes are part of the program and never go away, so nothing has to free them.
    let data = unsafe { CGDataProvider::with_data(std::ptr::null_mut(), png.as_ptr().cast(), png.len(), None) }?;
    unsafe { CGImage::with_png_data_provider(Some(&data), std::ptr::null(), true, CGColorRenderingIntent::RenderingIntentDefault) }
}

/// The pill's layers: the body (named "capsule") and the logo on it.
pub struct PillView {
    pub(super) body: Retained<CALayer>,
    pub(super) logo: Retained<CALayer>,
    dark: Option<CFRetained<CGImage>>,
    light: Option<CFRetained<CGImage>>,
}

impl PillView {
    pub fn new(parent: &CALayer, scale: f64) -> PillView {
        let body = CALayer::new();
        named(&body, "capsule");
        body.setBounds(rect(0.0, 0.0, PILL_W, PILL_H));
        body.setCornerRadius(CORNER);
        body.setBorderWidth(EDGE);
        body.setContentsScale(scale);
        parent.addSublayer(&body);
        let logo = CALayer::new();
        named(&logo, "logo");
        let (x, y, w, h) = logo_box();
        logo.setFrame(rect(x, y, w, h));
        logo.setMinificationFilter(unsafe { kCAFilterTrilinear });
        body.addSublayer(&logo);
        PillView { body, logo, dark: picture(DARK_LOGO), light: picture(LIGHT_LOGO) }
    }

    pub fn set_scale(&self, scale: f64) { self.body.setContentsScale(scale); }

    /// The pill is drawn at rest and not at all while the bar is open.
    pub fn show(&self, shown: bool) { self.body.setHidden(!shown); }

    /// True when the logo's light picture is the one shown.
    pub fn shows_light_logo(&self) -> bool { self.shown_is(&self.light) }

    fn shown_is(&self, picture: &Option<CFRetained<CGImage>>) -> bool {
        let shown = unsafe { self.logo.contents() }.map(|c| Retained::as_ptr(&c) as usize);
        shown.is_some() && shown == picture.as_ref().map(|p| CFRetained::as_ptr(p).as_ptr() as usize)
    }

    /// Puts the pill with its top-left corner at `at`, in `look`'s colors and with its logo.
    pub fn apply(&self, look: Look, at: (f64, f64)) {
        self.body.setFrame(rect(at.0, at.1, PILL_W, PILL_H));
        self.body.setBackgroundColor(Some(&cg(look.fill)));
        self.body.setBorderColor(Some(&cg(look.edge)));
        let picture = if look.light_logo() { &self.light } else { &self.dark };
        if !self.shown_is(picture) {
            let image = picture.as_ref().map(|p| -> &AnyObject { (**p).as_ref() });
            unsafe { self.logo.setContents(image) };
        }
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
        /// The pixels inside the edge that differ from `fill`: the logo's ink. The four corner
        /// squares are left out, where the soft corner cuts the fill away.
        fn ink(&self, fill: i32) -> Vec<(usize, usize)> {
            let (w, h) = (self.w, self.h);
            let corner = move |x: usize, y: usize| (x < 24 || x >= w - 24) && (y < 24 || y >= h - 24);
            (4..h - 4).flat_map(|y| (4..w - 4).map(move |x| (x, y))).filter(|&(x, y)| !corner(x, y) && (self.level(x, y) - fill).abs() > 12).collect()
        }
        /// The box around the logo's ink: left, top, right, bottom (edges exclusive).
        fn ink_box(&self, fill: i32) -> Option<(usize, usize, usize, usize)> {
            let hits = self.ink(fill);
            let (x0, x1) = (hits.iter().map(|h| h.0).min()?, hits.iter().map(|h| h.0).max()?);
            let (y0, y1) = (hits.iter().map(|h| h.1).min()?, hits.iter().map(|h| h.1).max()?);
            Some((x0, y0, x1 + 1, y1 + 1))
        }
        /// The pixel inside the edge farthest from `fill`: the logo's own color at its fullest.
        fn strongest(&self, fill: i32) -> i32 {
            self.ink(fill).into_iter().map(|(x, y)| self.level(x, y)).max_by_key(|v| (v - fill).abs()).unwrap_or(fill)
        }
    }

    fn byte(g: Gray) -> i32 { (g.level * 255.0).round() as i32 }

    #[test]
    fn the_pill_is_a_fifty_five_box_with_soft_corners_and_the_logo_alone() {
        let rig = Rig::new();
        let shot = rig.shoot(look(&DARK, false));
        let (l, t, r, b) = shot.painted();
        assert_eq!(((r - l) as f64 / PX, (b - t) as f64 / PX), (55.0, 55.0), "the pill is 55 by 55");
        assert_eq!((rig.view.body.cornerRadius(), rig.view.body.borderWidth()), (11.0, 1.0), "soft corners and a 1 pt edge");
        assert_eq!(shot.at(0, 0)[3], 0, "the very corner is cut away");
        assert!(shot.at(8, 8)[3] > 200 && shot.at(101, 101)[3] > 200, "a soft corner: round ends would cut this spot away");
        assert!(shot.at(0, 55)[3] > 200 && shot.at(109, 55)[3] > 200, "the middle of each side is painted");
        let (fill, edge) = (byte(DARK.fill), byte(DARK.border));
        assert_eq!((shot.level(55, 0), shot.level(55, 1), shot.level(55, 2)), (edge, edge, fill), "the edge is 1 pt thick");
        // The logo is the one thing on the box: no word.
        let on_it: Vec<String> = unsafe { rig.view.body.sublayers() }.map(|all| all.iter().filter_map(|l| l.name()).map(|n| n.to_string()).collect()).unwrap_or_default();
        assert_eq!(on_it, ["logo"], "the logo alone, no word");
        let f = rig.view.logo.frame();
        assert_eq!((f.origin.x, f.origin.y, f.size.width, f.size.height), (4.0, 6.0, 45.0, 45.0), "45 pt, 1 pt left of the middle and 1 pt below it");
        let (x0, y0, x1, y1) = shot.ink_box(fill).expect("the logo is drawn");
        assert!(x0 >= 8 && y0 >= 12 && x1 <= 98 && y1 <= 102, "the ink stays inside the logo's 45 pt box: {x0},{y0} to {x1},{y1}");
        assert!((x1 - x0) as f64 / PX >= 28.0 && (y1 - y0) as f64 / PX >= 28.0, "the logo is big: {x0},{y0} to {x1},{y1}");
        // Upright: the filled shapes are in the upper half, the thin outline in the lower half.
        let ink = shot.ink(fill);
        let upper = ink.iter().filter(|p| p.1 < 57).count();
        assert!(upper * 10 > ink.len() * 6, "the heavy part is on top: {upper} of {}", ink.len());
        // Nothing else: the bands between the edge and the logo's box hold the plain fill.
        for x in 24..86 { for y in (2..10).chain(104..108) { assert_eq!(shot.level(x, y), fill, "pixel {x},{y}"); } }
        for y in 24..86 { for x in (2..8).chain(100..108) { assert_eq!(shot.level(x, y), fill, "pixel {x},{y}"); } }
        println!("the pill is a fifty five box with soft corners and the logo alone: ok");
    }

    #[test]
    fn the_pill_wears_the_bars_fill_and_edge_and_the_logo_that_shows_on_them_in_dark_and_light() {
        let rig = Rig::new();
        let pins = [(&DARK, (0x11, 0x44, true)), (&LIGHT, (0xF0, 0xB0, false))];
        let mut seen = Vec::new();
        // One pill is drawn dark, then light, then dark again: a theme change repaints it each time.
        for (p, (fill, edge, light_logo)) in [pins[0], pins[1], pins[0]] {
            let look = look(p, false);
            assert_eq!((byte(look.fill), byte(look.edge), look.light_logo()), (fill, edge, light_logo));
            let shot = rig.shoot(look);
            assert_eq!(shot.level(5, 55), fill, "the fill");
            assert_eq!(shot.level(55, 1), edge, "the edge");
            assert_eq!(rig.view.shows_light_logo(), light_logo, "the light logo on the dark fill, the dark logo on the light fill");
            let strongest = shot.strongest(fill);
            assert!(if light_logo { strongest >= 0xD0 } else { strongest <= 0x50 }, "the logo stands out from the fill: {strongest} on {fill}");
            assert!(shot.ink(fill).len() > 1200, "a good part of the logo differs from the fill: {}", shot.ink(fill).len());
            seen.push(shot.buf.clone());
        }
        assert_ne!(seen[0], seen[1], "light looks different from dark");
        assert_eq!(seen[0], seen[2], "back to dark repaints exactly the first picture");
        println!("the pill wears the bars fill and edge and the logo that shows on them in dark and light: ok");
    }

    #[test]
    fn the_pill_turns_solid_only_while_it_listens_and_keeps_its_size_and_logo() {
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
            assert_eq!((plain.fill, solid.fill, solid.edge), (p.fill, p.ink, plain.edge), "the fill takes the ink color, the edge stays");
            assert_ne!(plain.light_logo(), solid.light_logo(), "the logo changes over with the fill");
        }
        let rig = Rig::new();
        let plain = rig.shoot(look(&DARK, false));
        assert!(rig.view.shows_light_logo(), "plain dark: the light logo");
        let solid = rig.shoot(look(&DARK, true));
        assert!(!rig.view.shows_light_logo(), "solid dark: the dark logo on the light fill");
        assert_eq!(plain.painted(), solid.painted(), "the same size");
        assert_eq!((plain.level(5, 55), solid.level(5, 55)), (byte(DARK.fill), byte(DARK.ink)), "the fill swapped");
        assert!(solid.strongest(byte(DARK.ink)) <= 0x50, "the logo is dark on the light fill: {}", solid.strongest(byte(DARK.ink)));
        assert_eq!(plain.ink_box(byte(DARK.fill)), solid.ink_box(byte(DARK.ink)), "the same logo in the same place");
        println!("the pill turns solid only while it listens and keeps its size and logo: ok");
    }
}
