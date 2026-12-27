//! The unified Wave 1.5 card as plain rectangles. One column wide container holds Maeve's prompt, a
//! hairline and a body. Every card kind builds a `Scene` of pieces (boxes, lines, text, icons) and
//! hit rects; `compose` wraps it in the container. Nothing here touches Core Animation, so the
//! geometry runs in fast headless tests. Coordinates are card-local: (0, 0) is the container's
//! top-left corner.

use super::inner_scroll::ListSpec;
use crate::native::inline_rules::Hit;
use crate::native::palette::{Gray, Palette};

pub type R = (f64, f64, f64, f64);
/// Text size: (text, point size, max width) to (width, height).
pub type Measure<'a> = &'a dyn Fn(&str, f64, f64) -> (f64, f64);

pub const CARD_W: f64 = crate::corner_column::CONTENT_W;
pub const CARD_RADII: [f64; 4] = [10.5, 10.5, 10.5, 2.5];
pub const PAD_T: f64 = 11.0;
pub const PAD_R: f64 = 14.0;
pub const PAD_B: f64 = 12.0;
pub const PAD_L: f64 = 14.0;
pub const PROMPT_PT: f64 = 12.0;
pub const BODY_PT: f64 = 12.0;
pub const SMALL_PT: f64 = 11.0;
pub const BTN_H: f64 = 26.0;

/// A palette token. Every one resolves to a gray, so the cards stay monochrome, except `Danger`
/// (the red of the delete button, drawn by `shell_layers`). `Step(n)` is the ink at n percent over
/// the card; `Knob` is the thumb of a flat switch.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Paint { BotBubble, BotBorder, Hairline, CloseBorder, Ink, Muted, Border, Hover, ListenBorder, UserBubble, Fill, SearchFill, Clear, Track, Step(u8), Knob, Danger }

/// The gray of `paint` in palette `p`.
pub fn paint(p: &Palette, paint: Paint) -> Gray {
    let dark = p.fill.level < 0.5;
    match paint {
        Paint::BotBubble => p.bot_bubble,
        Paint::BotBorder => p.bot_border,
        Paint::Hairline => Gray { level: if dark { 1.0 } else { 0.0 }, alpha: 0.08 },
        Paint::CloseBorder => p.close_border,
        Paint::Ink => p.ink,
        Paint::Muted => p.muted,
        Paint::Border => p.border,
        Paint::Hover => p.hover,
        Paint::ListenBorder => p.listen_border,
        Paint::UserBubble => p.user_bubble,
        Paint::Fill => p.fill,
        Paint::SearchFill => crate::native::inline_rules::rule_colors::box_fill(p),
        Paint::Clear => Gray { level: 0.0, alpha: 0.0 },
        // The bar track: #151515 in dark and #FAFAFA in light.
        Paint::Track => Gray { level: if dark { 21.0 / 255.0 } else { 250.0 / 255.0 }, alpha: 1.0 },
        Paint::Step(pct) => Gray { level: p.ink.level, alpha: f64::from(pct.min(100)) / 100.0 },
        Paint::Danger => p.ink,
        Paint::Knob => if dark { Gray { level: p.ink.level, alpha: 0.18 } } else { p.fill },
    }
}

/// The outline of a ring slice from `from` to `to` (shares of a full turn, clockwise from the
/// top) between the radii `(hole, outer)`. Each straight side moves in by half of `gap`, so two
/// neighbours leave an even gap; a whole ring has none.
pub fn slice_points(c: (f64, f64), (hole, outer): (f64, f64), (from, to): (f64, f64), gap: f64) -> Vec<(f64, f64)> {
    let tau = std::f64::consts::TAU;
    let arc = |rad: f64| -> Vec<(f64, f64)> {
        let inset = if to - from >= 0.999 { 0.0 } else { (gap / 2.0 / rad).min(1.0).asin() / tau };
        let (a, b) = if to - from > 2.0 * inset { (from + inset, to - inset) } else { (from, to) };
        let steps = ((b - a) * 90.0).ceil().max(1.0) as usize;
        (0..=steps).map(|i| (a + (b - a) * i as f64 / steps as f64) * tau).map(|t| (c.0 + rad * t.sin(), c.1 - rad * t.cos())).collect()
    };
    arc(outer).into_iter().chain(arc(hole).into_iter().rev()).collect()
}

/// Where the pointer counts as over something: a rect or a ring slice.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Area { Rect(R), Ring { c: (f64, f64), radii: (f64, f64), turn: (f64, f64) } }

impl Area {
    pub fn holds(&self, x: f64, y: f64) -> bool {
        match self {
            Area::Rect(r) => x >= r.0 && x < r.0 + r.2 && y >= r.1 && y < r.1 + r.3,
            Area::Ring { c, radii, turn } => {
                let (dx, dy) = (x - c.0, y - c.1);
                let (far, at) = (dx.hypot(dy), dx.atan2(-dy).rem_euclid(std::f64::consts::TAU) / std::f64::consts::TAU);
                far >= radii.0 && far <= radii.1 && at >= turn.0 && at < turn.1
            }
        }
    }

    fn shifted(&self, dx: f64, dy: f64) -> Area {
        match self {
            Area::Rect(r) => Area::Rect((r.0 + dx, r.1 + dy, r.2, r.3)),
            Area::Ring { c, radii, turn } => Area::Ring { c: (c.0 + dx, c.1 + dy), radii: *radii, turn: *turn },
        }
    }
}

/// A place that answers the pointer: it lights the pieces marked with `key` and shows `tip`
/// (a name and the lines under it).
#[derive(Clone, Debug, PartialEq)]
pub struct Zone { pub area: Area, pub key: usize, pub tip: [String; 2] }

/// How piece number `piece` answers a hovered key: a `glow` piece shows only for its own key,
/// any other marked piece dims while another key is hovered.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mark { pub piece: usize, pub key: usize, pub glow: bool }

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum IconKind { Check, Trash, Pencil, Padlock, X, Search, Apps, Caret, List, Plus, Chart, Back, Forward }

#[derive(Clone, Debug)]
pub enum Piece {
    Box { r: R, radii: [f64; 4], fill: Paint, stroke: Paint, opacity: f32, name: &'static str },
    Line { r: R, paint: Paint },
    Text { r: R, text: String, pt: f64, paint: Paint, opacity: f32, right: bool, wrap: bool },
    Icon { kind: IconKind, r: R, paint: Paint, opacity: f32 },
    /// Right aligned monospaced digits on one line, for a column of times.
    Mono { r: R, text: String, pt: f64, paint: Paint },
    /// Semibold words on one line, for a rule's name.
    Strong { r: R, text: String, pt: f64, paint: Paint },
    /// The dotted line under `text`, drawn as a text piece in the same `r`: words that open more.
    Dots { r: R, text: String, pt: f64, paint: Paint },
    /// A filled ring slice around `c`: `radii` is (hole, outer), `turn` the shares of a full turn.
    Slice { c: (f64, f64), radii: (f64, f64), turn: (f64, f64), paint: Paint, name: &'static str },
}

impl Piece {
    /// The same piece moved by (dx, dy).
    pub fn shifted(&self, dx: f64, dy: f64) -> Piece {
        let mv = |r: &R| (r.0 + dx, r.1 + dy, r.2, r.3);
        match self {
            Piece::Box { r, radii, fill, stroke, opacity, name } => Piece::Box { r: mv(r), radii: *radii, fill: *fill, stroke: *stroke, opacity: *opacity, name },
            Piece::Line { r, paint } => Piece::Line { r: mv(r), paint: *paint },
            Piece::Text { r, text, pt, paint, opacity, right, wrap } => Piece::Text { r: mv(r), text: text.clone(), pt: *pt, paint: *paint, opacity: *opacity, right: *right, wrap: *wrap },
            Piece::Icon { kind, r, paint, opacity } => Piece::Icon { kind: *kind, r: mv(r), paint: *paint, opacity: *opacity },
            Piece::Mono { r, text, pt, paint } => Piece::Mono { r: mv(r), text: text.clone(), pt: *pt, paint: *paint },
            Piece::Strong { r, text, pt, paint } => Piece::Strong { r: mv(r), text: text.clone(), pt: *pt, paint: *paint },
            Piece::Dots { r, text, pt, paint } => Piece::Dots { r: mv(r), text: text.clone(), pt: *pt, paint: *paint },
            Piece::Slice { c, radii, turn, paint, name } => Piece::Slice { c: (c.0 + dx, c.1 + dy), radii: *radii, turn: *turn, paint: *paint, name },
        }
    }
}

/// Everything one card puts on the thread below its prompt.
#[derive(Clone, Debug, Default)]
pub struct Scene {
    pub h: f64,
    pub pieces: Vec<Piece>,
    pub hits: Vec<(R, Hit)>,
    pub list: Option<ListSpec>,
    /// The prompt's text rect, set by `compose`.
    pub prompt: R,
    /// What answers the pointer without a click, and the pieces that light or dim for it.
    pub zones: Vec<Zone>,
    pub marks: Vec<Mark>,
}

impl Scene {
    pub fn boxed(&mut self, r: R, radii: [f64; 4], fill: Paint, stroke: Paint, opacity: f32, name: &'static str) {
        self.pieces.push(Piece::Box { r, radii, fill, stroke, opacity, name });
    }

    pub fn text(&mut self, r: R, text: &str, pt: f64, paint: Paint, opacity: f32, right: bool, wrap: bool) {
        self.pieces.push(Piece::Text { r, text: text.to_string(), pt, paint, opacity, right, wrap });
    }

    pub fn icon(&mut self, kind: IconKind, r: R, paint: Paint, opacity: f32) { self.pieces.push(Piece::Icon { kind, r, paint, opacity }); }

    pub fn line(&mut self, r: R, paint: Paint) { self.pieces.push(Piece::Line { r, paint }); }
}

/// Wraps `body` (its y starts at 0 under the hairline) in the container with a `prompt_h` tall
/// prompt. The top section is padded 11 above and below, the hairline is 1 px.
pub fn compose(prompt_h: f64, body: Scene) -> Scene {
    let top = PAD_T + prompt_h + PAD_T;
    let h = top + 1.0 + body.h;
    let mut out = Scene { h, prompt: (PAD_L, PAD_T, CARD_W - PAD_L - PAD_R, prompt_h), ..Scene::default() };
    out.boxed((0.0, 0.0, CARD_W, h), CARD_RADII, Paint::BotBubble, Paint::BotBorder, 1.0, "rule-card");
    out.line((0.0, top, CARD_W, 1.0), Paint::Hairline);
    let dy = top + 1.0;
    out.pieces.extend(body.pieces.iter().map(|piece| piece.shifted(0.0, dy)));
    out.hits = body.hits.iter().map(|(r, hit)| ((r.0, r.1 + dy, r.2, r.3), *hit)).collect();
    out.list = body.list.map(|list| list.shifted(0.0, dy));
    out.zones = body.zones.iter().map(|z| Zone { area: z.area.shifted(0.0, dy), ..z.clone() }).collect();
    // The container and the hairline come first, so every body piece sits two places later.
    out.marks = body.marks.iter().map(|m| Mark { piece: m.piece + 2, ..*m }).collect();
    out
}

/// A bottom bar button.
pub struct Btn { pub label: String, pub primary: bool, pub opacity: f32, pub hit: Hit }

/// A bottom bar at `y`: an optional muted note on the left and right-aligned buttons, padded
/// 11/14/12/14. Returns the bar's height.
pub fn bar(m: Measure, y: f64, note: &str, btns: &[Btn], out: &mut Scene) -> f64 {
    let mut right = CARD_W - PAD_R;
    let mut left_limit = right;
    for btn in btns.iter().rev() {
        let w = (m(&btn.label, BODY_PT, 1.0e4).0 + 2.0 * PAD_L).ceil();
        let r = (right - w, y + PAD_T, w, BTN_H);
        let (fill, stroke, ink) = if btn.primary { (Paint::Ink, Paint::Ink, Paint::Fill) } else { (Paint::Clear, Paint::CloseBorder, Paint::Ink) };
        out.boxed(r, [BTN_H / 2.0; 4], fill, stroke, btn.opacity, "bar-button");
        let (tw, th) = m(&btn.label, BODY_PT, 1.0e4);
        out.text((r.0 + (w - tw) / 2.0, r.1 + (BTN_H - th) / 2.0, tw + 2.0, th), &btn.label, BODY_PT, ink, btn.opacity, false, false);
        out.hits.push((r, btn.hit));
        right = r.0 - 8.0;
        left_limit = r.0 - 8.0;
    }
    if !note.is_empty() {
        let th = m(note, SMALL_PT, 1.0e4).1;
        out.text((PAD_L, y + PAD_T + (BTN_H - th) / 2.0, (left_limit - PAD_L).max(0.0), th), note, SMALL_PT, Paint::Muted, 1.0, false, false);
    }
    PAD_T + BTN_H + PAD_B
}

/// A label and a wrapping value: the label is `label_w` wide, the value takes the rest of `w`.
/// Returns the row's height. Values wrap and are never cut.
pub fn kv_row(m: Measure, out: &mut Scene, (x, y, w): (f64, f64, f64), label_w: f64, label: &str, value: &str) -> f64 {
    let vw = w - label_w - 8.0;
    let (_, vh) = m(value, BODY_PT, vw);
    let (_, lh) = m(label, SMALL_PT, label_w);
    let h = vh.max(lh).max(16.0);
    out.text((x, y + 1.0, label_w, lh), label, SMALL_PT, Paint::Muted, 1.0, false, true);
    out.text((x + label_w + 8.0, y, vw, vh), value, BODY_PT, Paint::Ink, 1.0, false, true);
    h
}

/// A plain text metric for headless tests: half a point-size per character, lines of 1.25 points.
#[cfg(test)]
pub fn fake(text: &str, pt: f64, max_w: f64) -> (f64, f64) {
    let per = pt * 0.5;
    let chars = text.chars().count() as f64;
    let per_line = (max_w / per).floor().max(1.0);
    let lines = (chars / per_line).ceil().max(1.0);
    ((chars * per).min(max_w), (lines * pt * 1.25).ceil())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native::palette::{DARK, LIGHT};

    /// AC-001: one column wide container with the prompt, a hairline and a padded body.
    #[test]
    fn card_is_316_wide_with_prompt_hairline_and_body() {
        let mut body = Scene { h: 100.0, ..Scene::default() };
        body.text((14.0, 12.0, 100.0, 14.0), "body", 12.0, Paint::Ink, 1.0, false, false);
        let scene = compose(30.0, body);
        assert_eq!(scene.h, 11.0 + 30.0 + 11.0 + 1.0 + 100.0);
        assert_eq!(scene.prompt, (14.0, 11.0, 320.0, 30.0));
        match &scene.pieces[0] {
            Piece::Box { r, radii, fill, stroke, .. } => {
                assert_eq!((r.0, r.2, r.3), (0.0, 348.0, scene.h));
                assert_eq!(*radii, [10.5, 10.5, 10.5, 2.5]);
                assert_eq!((*fill, *stroke), (Paint::BotBubble, Paint::BotBorder));
            }
            other => panic!("the container comes first, not {other:?}"),
        }
        match &scene.pieces[1] {
            Piece::Line { r, paint } => assert_eq!((*r, *paint), ((0.0, 52.0, 348.0, 1.0), Paint::Hairline)),
            other => panic!("the hairline comes second, not {other:?}"),
        }
        match &scene.pieces[2] {
            Piece::Text { r, .. } => assert_eq!((r.0, r.1), (14.0, 12.0 + 53.0), "the body starts under the hairline"),
            other => panic!("{other:?}"),
        }
        let (dark, light) = (paint(&DARK, Paint::Hairline), paint(&LIGHT, Paint::Hairline));
        assert_eq!((dark.level, dark.alpha, light.level, light.alpha), (1.0, 0.08, 0.0, 0.08));
        assert_eq!(paint(&DARK, Paint::BotBubble), DARK.bot_bubble);
        let mut bar_scene = Scene::default();
        let btns = [Btn { label: "Cancel".into(), primary: false, opacity: 1.0, hit: Hit::Bar(0) }, Btn { label: "Save".into(), primary: true, opacity: 1.0, hit: Hit::Bar(1) }];
        assert_eq!(bar(&fake, 0.0, "", &btns, &mut bar_scene), 11.0 + 26.0 + 12.0);
        assert!(bar_scene.hits.iter().all(|(r, _)| r.0 + r.2 <= 348.0 - 14.0 + 0.01), "buttons stay inside the right padding");
    }

    /// AC-018: the edit card and the setup card are 316 wide, and every box, text, icon and hit
    /// rect of their bodies lies inside it, even with long values and many choices.
    #[test]
    fn the_card_is_316_wide_and_its_rows_stay_inside_it() {
        use crate::native::inline_rules::edit_cards::{edit_layout, Choice, Edit, EditField};
        use crate::native::inline_rules::rule_setup::{setup_layout, Setup, Step};
        assert_eq!(CARD_W, 348.0);
        let long = "Websites: youtube.com, reddit.com, twitch.tv, x.com, instagram.com, tiktok.com";
        let choices = ["Force Close", "Force Minimize", "Warn First", "Lock Screen"].iter().map(|l| Choice { id: format!("set:p:{l}"), choice: l.to_string(), label: l.to_string() }).collect();
        let fields = vec![EditField { field: "penalty".into(), label: "PENALTY".into(), value: long.into(), locked: false, choices, names: Default::default() }, EditField { field: "seal".into(), label: "SEAL".into(), value: long.into(), locked: true, choices: vec![], names: Default::default() }];
        let edit = Edit { fields, staged: 1, staged_picks: vec![], waiting: vec![], expanded: Some(0) };
        let step = |v: &str, chosen| Step { field: "target".into(), label: "TARGET".into(), value: v.into(), chosen, names: Default::default() };
        let setup = Setup { steps: vec![step(long, true), step("", false)], review: true };
        for body in [edit_layout::body(&fake, &edit), setup_layout::body(&fake, &setup)] {
            let scene = compose(30.0, body);
            let rects: Vec<R> = scene.pieces.iter().filter_map(|p| match p {
                Piece::Box { r, .. } | Piece::Line { r, .. } | Piece::Text { r, .. } | Piece::Icon { r, .. } => Some(*r),
                _ => None,
            }).chain(scene.hits.iter().map(|(r, _)| *r)).collect();
            assert!(!rects.is_empty());
            for r in rects { assert!(r.0 >= -0.01 && r.0 + r.2 <= 348.0 + 0.01, "{r:?} leaves the 348 wide card"); }
            assert!(scene.hits.iter().any(|(_, h)| matches!(h, Hit::Bar(1))), "the primary button is there");
            match &scene.pieces[0] {
                Piece::Box { r, .. } => assert_eq!((r.0, r.2), (0.0, 348.0)),
                other => panic!("{other:?}"),
            }
        }
    }

    /// A ring slice stays between its radii, leaves a gap to its neighbour and answers the pointer.
    #[test]
    fn a_ring_slice_keeps_its_radii_its_gap_and_its_pointer_area() {
        let (c, radii) = ((100.0, 100.0), (44.0, 62.0));
        let quarter = slice_points(c, radii, (0.0, 0.25), 2.0);
        let far = |p: &(f64, f64)| (p.0 - c.0).hypot(p.1 - c.1);
        assert!(quarter.iter().all(|p| far(p) > 43.99 && far(p) < 62.01), "every point is on a radius");
        assert!(quarter.iter().all(|p| p.0 >= 100.99 && p.1 <= 99.01), "one pixel is kept clear on each side: {quarter:?}");
        let whole = slice_points(c, radii, (0.0, 1.0), 2.0);
        assert!((whole[0].0 - 100.0).abs() < 1.0e-9 && (whole[0].1 - 38.0).abs() < 1.0e-9, "a whole ring starts at the top with no gap");
        let area = Area::Ring { c, radii, turn: (0.0, 0.25) };
        assert!(area.holds(140.0, 60.0) && !area.holds(60.0, 60.0) && !area.holds(110.0, 90.0) && !area.holds(190.0, 10.0));
        let mut body = Scene { h: 10.0, ..Scene::default() };
        body.zones.push(Zone { area, key: 3, tip: ["a".into(), "b".into()] });
        body.marks.push(Mark { piece: 0, key: 3, glow: false });
        let scene = compose(30.0, body);
        assert_eq!(scene.marks[0].piece, 2, "marks follow their pieces past the container and hairline");
        assert!(scene.zones[0].area.holds(140.0, 60.0 + 53.0) && !scene.zones[0].area.holds(140.0, 60.0));
        assert_eq!((paint(&DARK, Paint::Step(92)).alpha, paint(&DARK, Paint::Step(92)).level), (0.92, DARK.ink.level));
    }
}
