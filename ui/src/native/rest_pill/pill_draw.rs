//! The resting pill's picture: a 55 by 55 box with soft corners and a 1 pt edge, carrying one
//! mark and no word: a closed eye in the middle and a short slash across each corner. It wears
//! the bar's fill and edge colors, in dark and in light, with the mark in the ink color. It
//! turns solid (the fill takes the ink color and the mark takes the fill's) only while it
//! listens through the shortcut, bar shut.

use super::pill_sizes::{slash_ends, CORNER, EDGE, EYE_LINE, EYE_W, PILL_H, PILL_W, SLASH_LINE};
use crate::native::controller::Controller;
use crate::native::palette::{Gray, Palette};
use crate::native::pill_layers::{as_path, cg, lines, named, rect, round_stroke};
use objc2::rc::Retained;
use objc2_core_foundation::CFRetained;
use objc2_core_graphics::{CGColor, CGMutablePath};
use objc2_quartz_core::{CALayer, CAShapeLayer};

/// The colors of one look: the box's fill and edge, and the mark drawn on the fill.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Look { pub fill: Gray, pub edge: Gray, pub mark: Gray }

/// The look for a palette: the bar's fill and edge with the mark in the ink color; solid swaps
/// the fill and the mark.
pub fn look(p: &Palette, solid: bool) -> Look {
    let (fill, mark) = if solid { (p.ink, p.fill) } else { (p.fill, p.ink) };
    Look { fill, edge: p.border, mark }
}

/// True while the pill listens through the shortcut with the bar shut.
pub fn is_solid(ctrl: &Controller) -> bool {
    !ctrl.card.active && matches!(ctrl.state.as_str(), "held" | "listening")
}

type Point = (f64, f64);

/// One path of bent lines: each run starts at a point, and every piece bends toward its first
/// point on the way to its second. `shut` joins each run's end back to its start.
fn bent(runs: &[(Point, Vec<(Point, Point)>)], shut: bool) -> CFRetained<CGMutablePath> {
    let path = CGMutablePath::new();
    let none = std::ptr::null();
    for (start, pieces) in runs {
        unsafe {
            CGMutablePath::move_to_point(Some(&path), none, start.0, start.1);
            for (pull, end) in pieces { CGMutablePath::add_quad_curve_to_point(Some(&path), none, pull.0, pull.1, end.0, end.1); }
            if shut { CGMutablePath::close_subpath(Some(&path)); }
        }
    }
    path
}

/// The closed eye's three paths, around a point a little above the box's middle: the lid's fold
/// arching over it, the lash line sagging from corner to corner (thick in the middle, thin at
/// its ends), and five lashes hanging from that line, fanned outward and curling.
fn eye() -> [CFRetained<CGMutablePath>; 3] {
    let (a, t) = (EYE_W / 2.0, EYE_LINE);
    let (x, y, sag) = (PILL_W / 2.0, PILL_H / 2.0 - 0.16 * a, 0.36 * a);
    let fold = ((x - 0.8 * a, y - 0.14 * a), vec![((x, y - 0.82 * a), (x + 0.8 * a, y - 0.14 * a))]);
    let lid = ((x - a, y), vec![((x, y + 2.0 * sag - t), (x + a, y)), ((x, y + 2.0 * sag + t), (x - a, y))]);
    let lashes: Vec<(Point, Vec<(Point, Point)>)> = (0..5).map(|i| {
        let u = -0.72 + 0.36 * i as f64;
        let (from, long) = ((x + a * u, y + sag * (1.0 - u * u)), 0.42 * a * (1.0 - 0.3 * u.abs()));
        let out = |turn: f64, far: f64| (from.0 + turn.sin() * far, from.1 + turn.cos() * far);
        (from, vec![(out(u * 0.5, long * 0.55), out(u * 1.15, long))])
    }).collect();
    [bent(&[fold], false), bent(&[lid], true), bent(&lashes, false)]
}

/// The pill's layers: the body (named "capsule") and, on its one child (named "mark"), the lines.
pub struct PillView {
    pub(super) body: Retained<CALayer>,
    /// The mark's lines: the lid's fold, the lash line, the lashes and the four corner slashes.
    strokes: [Retained<CAShapeLayer>; 4],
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
        let mark = CALayer::new();
        named(&mark, "mark");
        mark.setFrame(rect(0.0, 0.0, PILL_W, PILL_H));
        body.addSublayer(&mark);
        let [fold, lid, lashes] = eye();
        let corners: Vec<[Point; 2]> = [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)].iter().map(|&(sx, sy)| slash_ends(sx, sy)).collect();
        let slashes = lines(&corners.iter().map(|ends| &ends[..]).collect::<Vec<_>>());
        let drawn = [(fold, EYE_LINE * 0.45), (lid, EYE_LINE * 0.3), (lashes, EYE_LINE * 0.55), (slashes, SLASH_LINE)];
        let strokes = drawn.map(|(path, width)| {
            let line = round_stroke(&mark, width);
            line.setPath(Some(as_path(&path)));
            line
        });
        // The fold is the soft line of the picture.
        strokes[0].setOpacity(0.55);
        PillView { body, strokes }
    }

    pub fn set_scale(&self, scale: f64) { self.body.setContentsScale(scale); }

    /// The pill is drawn at rest and not at all while the bar is open.
    pub fn show(&self, shown: bool) { self.body.setHidden(!shown); }

    /// The gray level the mark is drawn in, read back from its lines: `None` before the first draw.
    pub fn mark_level(&self) -> Option<f64> {
        let color = self.strokes[3].strokeColor()?;
        Some(unsafe { *CGColor::components(Some(&color)) })
    }

    /// Puts the pill with its top-left corner at `at`, in `look`'s colors and with its mark.
    pub fn apply(&self, look: Look, at: (f64, f64)) {
        self.body.setFrame(rect(at.0, at.1, PILL_W, PILL_H));
        self.body.setBackgroundColor(Some(&cg(look.fill)));
        self.body.setBorderColor(Some(&cg(look.edge)));
        let ink = cg(look.mark);
        for line in &self.strokes { line.setStrokeColor(Some(&ink)); }
        // The lash line is a filled shape; its thin stroke only rounds its two pointed ends.
        self.strokes[1].setFillColor(Some(&ink));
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
        /// The pixels inside the edge that differ from `fill`: the eye's ink. The four corner
        /// squares of 16 pt are left out, where the soft corner cuts the fill away and the
        /// slashes are.
        fn ink(&self, fill: i32) -> Vec<(usize, usize)> {
            let (w, h) = (self.w, self.h);
            let corner = move |x: usize, y: usize| (x < 32 || x >= w - 32) && (y < 32 || y >= h - 32);
            (4..h - 4).flat_map(|y| (4..w - 4).map(move |x| (x, y))).filter(|&(x, y)| !corner(x, y) && (self.level(x, y) - fill).abs() > 12).collect()
        }
        /// The box around the eye's ink: left, top, right, bottom (edges exclusive).
        fn ink_box(&self, fill: i32) -> Option<(usize, usize, usize, usize)> {
            let hits = self.ink(fill);
            let (x0, x1) = (hits.iter().map(|h| h.0).min()?, hits.iter().map(|h| h.0).max()?);
            let (y0, y1) = (hits.iter().map(|h| h.1).min()?, hits.iter().map(|h| h.1).max()?);
            Some((x0, y0, x1 + 1, y1 + 1))
        }
        /// The pixel inside the edge farthest from `fill`: the mark's own color at its fullest.
        fn strongest(&self, fill: i32) -> i32 {
            self.ink(fill).into_iter().map(|(x, y)| self.level(x, y)).max_by_key(|v| (v - fill).abs()).unwrap_or(fill)
        }
    }

    fn byte(g: Gray) -> i32 { (g.level * 255.0).round() as i32 }

    #[test]
    fn the_pill_is_a_fifty_five_box_with_soft_corners_and_the_eye_mark_alone() {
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
        // The mark is the one thing on the box: no word.
        let on_it: Vec<String> = unsafe { rig.view.body.sublayers() }.map(|all| all.iter().filter_map(|l| l.name()).map(|n| n.to_string()).collect()).unwrap_or_default();
        assert_eq!(on_it, ["mark"], "the mark alone, no word");
        let ink = byte(DARK.ink);
        // The eye: 26 pt wide and in the middle from side to side, a little above the middle.
        let (x0, y0, x1, y1) = shot.ink_box(fill).expect("the eye is drawn");
        assert!(((x1 - x0) as f64 / PX - 26.75).abs() <= 1.0 && (x0 + x1).abs_diff(110) <= 1, "26 pt wide, centered: {x0} to {x1}");
        assert!((36..=38).contains(&y0) && (72..=74).contains(&y1), "from the fold's top to the longest lash's tip: {y0} to {y1}");
        // Shut and upright: the lash line sags and the lashes hang under it. The middle lash is
        // ink below the line, and the same spot mirrored above the line is plain fill.
        assert_eq!((shot.level(55, 60), shot.level(55, 68), shot.level(55, 41)), (ink, ink, fill), "the lash line, the middle lash, nothing above");
        assert!((shot.level(55, 38) - fill).abs() > 40 && shot.level(55, 38) < ink - 40, "the fold is a softer line: {}", shot.level(55, 38));
        // A slash across each corner, 11 pt in: ink along it, fill on the other diagonal.
        for (cx, sx) in [(22i32, -1i32), (87, 1)] {
            for (cy, sy) in [(22i32, -1i32), (87, 1)] {
                let at = |dx: i32, dy: i32| shot.level((cx + dx) as usize, (cy + dy) as usize);
                assert_eq!((at(0, 0), at(-6 * sx, 6 * sy), at(6 * sx, -6 * sy)), (ink, ink, ink), "the slash at {cx},{cy}");
                assert_eq!((at(6 * sx, 6 * sy), at(-6 * sx, -6 * sy)), (fill, fill), "nothing on the other diagonal at {cx},{cy}");
            }
        }
        // Nothing else: the bands between the edge and the mark hold the plain fill.
        for x in 32..78 { for y in (2..12).chain(98..108) { assert_eq!(shot.level(x, y), fill, "pixel {x},{y}"); } }
        for y in 32..78 { for x in (2..12).chain(98..108) { assert_eq!(shot.level(x, y), fill, "pixel {x},{y}"); } }
        println!("the pill is a fifty five box with soft corners and the eye mark alone: ok");
    }

    #[test]
    fn the_pill_wears_the_bars_fill_and_edge_and_the_mark_in_the_ink_color_in_dark_and_light() {
        let rig = Rig::new();
        assert_eq!(rig.view.mark_level(), None, "no color before the first draw");
        let pins = [(&DARK, (0x11, 0x44, 0xF2)), (&LIGHT, (0xF0, 0xB0, byte(LIGHT.ink)))];
        let mut seen = Vec::new();
        // One pill is drawn dark, then light, then dark again: a theme change repaints it each time.
        for (p, (fill, edge, ink)) in [pins[0], pins[1], pins[0]] {
            let look = look(p, false);
            assert_eq!((byte(look.fill), byte(look.edge), byte(look.mark)), (fill, edge, ink));
            let shot = rig.shoot(look);
            assert_eq!(shot.level(5, 55), fill, "the fill");
            assert_eq!(shot.level(55, 1), edge, "the edge");
            assert_eq!(rig.view.mark_level().map(|l| (l * 255.0).round() as i32), Some(ink), "the mark's lines carry the ink color");
            assert_eq!((shot.strongest(fill), shot.level(22, 22)), (ink, ink), "the eye and the slashes are drawn in it");
            assert!((ink - fill).abs() >= 0xA0, "the mark stands out from the fill: {ink} on {fill}");
            assert!(shot.ink(fill).len() > 250, "the eye is a good deal of ink: {}", shot.ink(fill).len());
            seen.push(shot.buf.clone());
        }
        assert_ne!(seen[0], seen[1], "light looks different from dark");
        assert_eq!(seen[0], seen[2], "back to dark repaints exactly the first picture");
        println!("the pill wears the bars fill and edge and the mark in the ink color in dark and light: ok");
    }

    #[test]
    fn the_pill_turns_solid_only_while_it_listens_and_keeps_its_size_and_mark() {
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
            assert_eq!((plain.mark, solid.mark), (p.ink, p.fill), "the mark changes over with the fill");
        }
        let rig = Rig::new();
        let plain = rig.shoot(look(&DARK, false));
        assert_eq!(rig.view.mark_level(), Some(DARK.ink.level), "plain dark: the light mark");
        let solid = rig.shoot(look(&DARK, true));
        assert_eq!(rig.view.mark_level(), Some(DARK.fill.level), "solid dark: the dark mark on the light fill");
        assert_eq!(plain.painted(), solid.painted(), "the same size");
        assert_eq!((plain.level(5, 55), solid.level(5, 55)), (byte(DARK.fill), byte(DARK.ink)), "the fill swapped");
        assert_eq!(solid.strongest(byte(DARK.ink)), byte(DARK.fill), "the mark is dark on the light fill");
        assert_eq!(plain.ink_box(byte(DARK.fill)), solid.ink_box(byte(DARK.ink)), "the same mark in the same place");
        println!("the pill turns solid only while it listens and keeps its size and mark: ok");
    }
}
