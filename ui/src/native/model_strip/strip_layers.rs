//! Draws the message bar's top strip and its open list with Core Animation layers: the model
//! button, the dividers, the rows and the shade a hold sweeps across the bar. Every fill but that
//! shade is solid, and all of it is neutral gray but the Claude and Gemini marks, in their own color.

use super::strip_lists::{Icon, ListRow, Open, StripLists, MODEL_ROWS};
use super::strip_sizes::*;
use crate::native::palette::{Gray, Palette};
use crate::native::pill_layers::{as_path, cg, line_text, lines, named, rect, round_stroke, rounded_path, run_width, set_sweep, set_text, shape, sweep_layer};
use crate::native::robot_art::path_data::{bounds, parse_path};
use crate::native::thread::column_parts::part_backing::{backing, lit_backing, Part, BAR_RADIUS};
use crate::native::thread::corner_menu::{CornerMenu, Hot};
use objc2::rc::Retained;
use objc2_app_kit::NSFont;
use objc2_core_foundation::{CFRetained, CGAffineTransform};
use objc2_core_graphics::{CGColor, CGMutablePath};
use objc2_quartz_core::{kCAFillRuleEvenOdd, kCAFillRuleNonZero, CALayer, CAShapeLayer, CATextLayer, CATransaction};

/// A row that is not set up is drawn at this strength.
pub const DIM_OPACITY: f32 = 0.45;

struct Row {
    group: Retained<CALayer>,
    bg: Retained<CAShapeLayer>,
    icon: Retained<CAShapeLayer>,
    label: Retained<CATextLayer>,
    hint: Retained<CATextLayer>,
}

pub struct StripLayers {
    group: Retained<CALayer>,
    dividers: [Retained<CALayer>; 2],
    pub icon: Retained<CAShapeLayer>,
    name: Retained<CATextLayer>,
    pub arrow: Retained<CAShapeLayer>,
    /// The shade a hold sweeps across the whole bar, over everything else on it.
    pub shade: Retained<CALayer>,
    /// What the shade was last drawn from, and the stretch the screen is drawing: its end and start.
    shade_key: ((f64, f64, f64), Option<(f64, f64)>),
    rows: [Row; MODEL_ROWS],
    /// How strong each row is drawn once it is fully uncovered.
    strength: [f32; MODEL_ROWS],
    /// True while the model list is open: the arrow points up.
    pub arrow_up: bool,
    /// The settings look's own parts: its title, the "Done" word, and the mute switch on row 0.
    settings: (Retained<CATextLayer>, Retained<CATextLayer>, Retained<CAShapeLayer>),
    key: Option<String>,
}

pub(super) const ICONS: [Icon; 4] = [Icon::Bolt, Icon::Claude, Icon::Gemini, Icon::Codex];

/// The drawing an icon is read from: Instant's bolt and the marks of Claude, Gemini and Codex.
fn drawing(icon: Icon) -> &'static str {
    match icon {
        Icon::Bolt => include_str!("../../../assets/model-icons/instant.svg"),
        Icon::Claude => include_str!("../../../assets/model-icons/claude.svg"),
        Icon::Gemini => include_str!("../../../assets/model-icons/gemini.svg"),
        Icon::Codex => include_str!("../../../assets/model-icons/codex.svg"),
    }
}

/// The text of attribute `name` in a drawing, such as its path data or its fill.
fn attr<'a>(svg: &'a str, name: &str) -> Option<&'a str> {
    let from = svg.find(&format!(" {name}=\""))? + name.len() + 3;
    svg[from..].find('"').map(|len| &svg[from..from + len])
}

/// The mark's own color as red, green and blue from 0 to 1; `None` means it takes the ink.
pub(super) fn tint(icon: Icon) -> Option<[f64; 3]> {
    let hex = attr(drawing(icon), "fill")?.strip_prefix('#').filter(|h| h.len() == 6)?;
    let part = |i: usize| u8::from_str_radix(hex.get(i..i + 2)?, 16).ok().map(|v| v as f64 / 255.0);
    Some([part(0)?, part(2)?, part(4)?])
}

/// True when the drawing's holes are cut with the even-odd rule.
pub(super) fn even_odd(icon: Icon) -> bool { attr(drawing(icon), "fill-rule") == Some("evenodd") }

/// The outline scaled to fit the square icon box and centered in it. A drawing that cannot be
/// read gives an empty outline, so the row shows no icon instead of a crash.
fn fitted(icon: Icon) -> CFRetained<CGMutablePath> {
    let out = CGMutablePath::new();
    let Some(src) = attr(drawing(icon), "d").and_then(|d| parse_path(d).ok()) else { return out };
    let (x, y, w, h) = bounds(as_path(&src));
    if w <= 0.0 || h <= 0.0 { return out; }
    let s = (ICON_W / w).min(ICON_W / h);
    let t = CGAffineTransform { a: s, b: 0.0, c: 0.0, d: s, tx: (ICON_W - w * s) / 2.0 - x * s, ty: (ICON_W - h * s) / 2.0 - y * s };
    unsafe { CGMutablePath::add_path(Some(&out), &t, Some(as_path(&src))) };
    out
}

thread_local! {
    /// Each drawing is read once per run.
    static OUTLINES: [CFRetained<CGMutablePath>; 4] = ICONS.map(fitted);
}

pub(super) fn outline(icon: Icon) -> CFRetained<CGMutablePath> {
    OUTLINES.with(|all| all[ICONS.iter().position(|i| *i == icon).unwrap_or(0)].clone())
}

/// Puts `icon` on `layer` with its left edge at `x`, centered on `center_y`: a mark in its own
/// color, the bolt and the Codex knot in the ink.
pub(super) fn set_icon(layer: &CAShapeLayer, icon: Icon, p: &Palette, x: f64, center_y: f64) {
    layer.setFrame(rect(x, center_y - ICON_W / 2.0, ICON_W, ICON_W));
    layer.setPath(Some(as_path(&outline(icon))));
    layer.setFillRule(unsafe { if even_odd(icon) { kCAFillRuleEvenOdd } else { kCAFillRuleNonZero } });
    let color = match tint(icon) { Some([r, g, b]) => CGColor::new_srgb(r, g, b, 1.0), None => cg(p.ink) };
    layer.setFillColor(Some(&color));
}

impl StripLayers {
    pub fn new(card: &CALayer, scale: f64) -> StripLayers {
        let group = CALayer::new();
        named(&group, "model-strip");
        card.addSublayer(&group);
        let dividers = [(); 2].map(|_| { let d = CALayer::new(); group.addSublayer(&d); d });
        let name_font = NSFont::systemFontOfSize_weight(NAME_PT, 0.0);
        let hint_font = NSFont::systemFontOfSize_weight(HINT_PT, 0.0);
        let icon = shape(&group);
        icon.setLineWidth(0.0);
        let name = line_text(&group, &name_font, scale, false);
        let arrow = round_stroke(&group, 1.5);
        let title = line_text(&group, &NSFont::systemFontOfSize_weight(NAME_PT, 0.3), scale, false);
        let (done, d) = (line_text(&group, &NSFont::systemFontOfSize_weight(DONE_PT, 0.0), scale, true), done_rect());
        (set_text(&title, "Settings"), title.setFrame(rect(TITLE_X, d.1 + (d.3 - 18.0) / 2.0, 120.0, 18.0)), set_text(&done, "Done"), done.setFrame(rect(d.0 + BUTTON_PAD, d.1 + (d.3 - 16.0) / 2.0, DONE_W, 16.0)));
        let shade = sweep_layer(card);
        (named(&shade, "hold-shade"), shade.setHidden(true));
        let rows = [0, 1, 2].map(|i| {
            let g = CALayer::new();
            let r = row_rect(i);
            g.setFrame(rect(r.0, r.1, r.2, r.3));
            group.addSublayer(&g);
            let bg = shape(&g);
            bg.setLineWidth(0.0);
            bg.setPath(Some(as_path(&rounded_path(0.0, 0.0, r.2, r.3, [ROW_CORNER; 4]))));
            let icon = shape(&g);
            icon.setLineWidth(0.0);
            let label = line_text(&g, &name_font, scale, false);
            let hint = line_text(&g, &hint_font, scale, true);
            hint.setFrame(rect(r.2 - BUTTON_PAD - HINT_W, (ROW_H - 15.0) / 2.0, HINT_W, 15.0));
            Row { group: g, bg, icon, label, hint }
        });
        let (switch, s) = (shape(&rows[0].group), switch_rect());
        (switch.setLineWidth(0.0), switch.setCornerRadius(SWITCH_H / 2.0), switch.setFrame(rect(s.0, s.1, s.2, s.3)), switch.setHidden(true));
        group.setMasksToBounds(true);
        let mut s = StripLayers { group, dividers, icon, name, arrow, shade, shade_key: ((0.0, 0.0, 0.0), None), rows, strength: [1.0; MODEL_ROWS], arrow_up: false, settings: (title, done, switch), key: None };
        (s.set_scale(scale), s.group.setHidden(true));
        s
    }

    pub fn set_scale(&mut self, scale: f64) {
        for t in [&self.name, &self.settings.0, &self.settings.1].into_iter().chain(self.rows.iter().flat_map(|r| [&r.label, &r.hint])) { t.setContentsScale(scale); }
        self.key = None;
    }

    /// Hides the strip and forgets what was drawn when the card goes away.
    pub fn clear(&mut self) { self.group.setHidden(true); self.key = None; self.render_shade(0.0, None, &crate::native::palette::DARK, 0.0, 0.0); }

    /// Draws the hold's shade `share` of the way across the bar (top at `bar_y`, `bar_h` tall), in a
    /// faint ink. A new `leg` of the hold is handed to the screen whole, which then draws every step.
    pub fn render_shade(&mut self, share: f64, leg: Option<(f64, f64, f64, f64)>, p: &Palette, bar_y: f64, bar_h: f64) {
        let (key, shown) = (((share, bar_y, bar_h), leg.map(|l| (l.0, l.3))), share > 0.0 || leg.is_some());
        if self.shade_key == key || (!shown && self.shade.isHidden()) { return; }
        let new_leg = std::mem::replace(&mut self.shade_key, key).1 != key.1;
        (CATransaction::begin(), CATransaction::setDisableActions(true));
        self.shade.setHidden(!shown);
        let ink = Gray { level: p.ink.level, alpha: shade_alpha(p.ink.level) };
        set_sweep(&self.shade, (crate::corner_column::SIDE, bar_y, BAR_W, bar_h), BAR_RADIUS, ink, share);
        if new_leg { run_width(&self.shade, leg.map(|l| (BAR_W * share, BAR_W * l.0, l.1 / 1000.0, l.2 / 1000.0))); }
        CATransaction::commit();
    }

    /// Draws the strip and its open list with the bar's top-left at (`SIDE`, `bar_y`) in the card.
    pub fn render(&mut self, menu: &CornerMenu, p: &'static Palette, bar_y: f64) {
        // The list is drawn as far as it has opened: the strip's lower edge uncovers the rows.
        let edge = menu.top_h();
        let key = format!("{:?}", (p as *const Palette as usize, menu.hot, &menu.lists, menu.muted, bar_y.round() as i64, edge.to_bits()));
        if self.key.as_deref() == Some(key.as_str()) { return; }
        self.key = Some(key);
        let lists: &StripLists = &menu.lists;
        // The settings look has no typing line: its rows run down to the room at the bar's foot.
        let (shown, settings) = (lists.shown(), lists.settings());
        let full = edge + if settings { TYPING_H - SETTINGS_FOOT } else { 0.0 };
        (CATransaction::begin(), CATransaction::setDisableActions(true));
        self.group.setHidden(false);
        self.group.setFrame(rect(crate::corner_column::SIDE, bar_y, BAR_W, full));
        let ys = if settings || edge <= STRIP_H { divider_ys(None) } else { vec![STRIP_H - DIVIDER_H, edge - DIVIDER_H] };
        let (title, done, switch) = &self.settings;
        (title.setHidden(!settings), done.setHidden(!settings), title.setForegroundColor(Some(&cg(p.ink))), done.setForegroundColor(Some(&cg(p.muted))));
        (self.icon.setHidden(settings), self.name.setHidden(settings), self.arrow.setHidden(settings));
        for (i, d) in self.dividers.iter().enumerate() {
            d.setHidden(i >= ys.len());
            if let Some(y) = ys.get(i) { d.setFrame(rect(0.0, *y, BAR_W, DIVIDER_H)); }
            d.setBackgroundColor(Some(&cg(p.close_border)));
        }
        // The model button is never lit: no fill, and only its arrow turns over while the list is open.
        let b = button_rect(shown.name());
        set_icon(&self.icon, shown.icon(), p, b.0 + BUTTON_PAD, b.1 + b.3 / 2.0);
        let name_x = b.0 + BUTTON_PAD + ICON_W + ICON_GAP;
        self.name.setFrame(rect(name_x, b.1 + (b.3 - 18.0) / 2.0, name_width(shown.name()), 18.0));
        set_text(&self.name, shown.name());
        self.name.setForegroundColor(Some(&cg(p.ink)));
        let up = lists.open == Open::Models;
        self.arrow_up = up;
        let (top, bottom) = if up { (4.5, 0.5) } else { (0.5, 4.5) };
        self.arrow.setFrame(rect(name_x + name_width(shown.name()) + ICON_GAP, b.1 + (b.3 - 5.0) / 2.0, ARROW_W, 5.0));
        self.arrow.setPath(Some(as_path(&lines(&[&[(0.5, top), (4.0, bottom), (7.5, top)]]))));
        self.arrow.setStrokeColor(Some(&cg(p.muted)));
        let list: Vec<ListRow> = match lists.open {
            Open::Models => lists.model_rows(),
            Open::Menu => StripLists::menu_rows(menu.muted),
            Open::Folded => Vec::new(),
        };
        // A folding list keeps the rows it had until it is shut.
        let keep = lists.open == Open::Folded && menu.moving();
        if !keep { switch.setHidden(!settings); }
        let ((track, knob), solid) = (switch_grays(menu.muted, p.ink.level, backing(Part::MessageBar, p).level), |level| cg(Gray { level, alpha: 1.0 }));
        (switch.setBackgroundColor(Some(&solid(track))), switch.setFillColor(Some(&solid(knob))));
        switch.setPath(Some(as_path(&rounded_path(knob_x(menu.muted), 2.0, KNOB, KNOB, [KNOB / 2.0; 4]))));
        for (i, row) in self.rows.iter().enumerate() {
            // A row is as strong as the part of it the edge has uncovered.
            let seen = ((full - row_rect(i).1) / ROW_H).clamp(0.0, 1.0) as f32;
            if keep { row.group.setOpacity(self.strength[i] * seen); continue; }
            let Some(item) = list.get(i) else { row.group.setHidden(true); continue };
            let lit = menu.hot == Hot::Row(i) && !item.dim;
            self.strength[i] = if item.dim { DIM_OPACITY } else { 1.0 };
            row.group.setHidden(false);
            row.group.setOpacity(self.strength[i] * seen);
            row.bg.setFillColor(Some(&cg(if lit { lit_backing(Part::MessageBar, p) } else { backing(Part::MessageBar, p) })));
            row.icon.setHidden(item.icon.is_none());
            if let Some(icon) = item.icon { set_icon(&row.icon, icon, p, BUTTON_PAD, ROW_H / 2.0); }
            // A row without an icon starts its label where the icon would.
            let left = if item.icon.is_some() { BUTTON_PAD + ICON_W + ICON_GAP } else { BUTTON_PAD };
            row.label.setFrame(rect(left, (ROW_H - 18.0) / 2.0, row_rect(i).2 - HINT_W - left - BUTTON_PAD, 18.0));
            set_text(&row.label, item.label);
            row.label.setForegroundColor(Some(&cg(p.ink)));
            set_text(&row.hint, if settings { "" } else { &item.hint });
            row.hint.setForegroundColor(Some(&cg(p.muted)));
        }
        CATransaction::commit();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native::palette::{DARK, LIGHT};
    use crate::native::model_strip::strip_lists::ModelChoice;
    use serde_json::json;

    fn alpha(c: Option<objc2::rc::Retained<CGColor>>) -> f64 { CGColor::alpha(c.as_deref()) }

    #[test]
    fn every_model_icon_fills_its_square_box_and_sits_in_the_middle() {
        for icon in ICONS {
            let (x, y, w, h) = bounds(as_path(&outline(icon)));
            assert!(w > 0.0 && h > 0.0, "{icon:?} has a drawing");
            assert!((w.max(h) - ICON_W).abs() < 0.01, "{icon:?} fills the box: {w} by {h}");
            let off = ((x + w / 2.0 - ICON_W / 2.0).abs()).max((y + h / 2.0 - ICON_W / 2.0).abs());
            assert!(off < 0.01, "{icon:?} is centered, off by {off}");
        }
    }

    #[test]
    fn claude_and_gemini_keep_their_own_color_and_the_bolt_and_codex_take_the_ink() {
        let rgb = |r: u8, g: u8, b: u8| Some([r as f64 / 255.0, g as f64 / 255.0, b as f64 / 255.0]);
        assert_eq!(tint(Icon::Claude), rgb(0xd9, 0x77, 0x57));
        assert_eq!(tint(Icon::Gemini), rgb(0x47, 0x96, 0xe3));
        assert_eq!((tint(Icon::Bolt), tint(Icon::Codex)), (None, None), "they follow the theme's ink");
        assert_eq!(ICONS.map(even_odd), [false, false, false, true], "only the Codex knot cuts holes");
    }

    #[test]
    fn the_strip_has_no_dots_and_no_x_and_a_hold_sweeps_a_shade_of_the_bars_ink() {
        objc2::rc::autoreleasepool(|_| {
            let (mut strip, mut menu) = (StripLayers::new(&CALayer::new(), 2.0), CornerMenu::default());
            // The icon, the name, the arrow, two dividers, three rows and the settings title and "Done".
            assert_eq!(unsafe { strip.group.sublayers() }.map_or(0, |s| s.len()), 10, "no dots and no X are drawn");
            assert!(DARK.ink.level > 0.9 && LIGHT.ink.level < 0.2, "the ink is white on the dark bar, black on the light one");
            for p in [&DARK, &LIGHT] {
                strip.render(&menu, p, 100.0);
                let (n, a, real) = (strip.name.frame(), strip.arrow.frame(), strip.name.preferredFrameSize().width);
                assert!(a.origin.x - (n.origin.x + n.size.width) == ICON_GAP && (n.size.width - real).abs() <= 1.0, "the arrow sits one gap after the name's last letter: {n:?}, the text layer asks for {real}");
                assert!(strip.shade.isHidden(), "at rest there is no shade");
                for share in [0.0, 0.25, 0.5, 1.0] {
                    strip.render_shade(share, Some((1.0, 0.0, 550.0 * (1.0 - share), 5.0)), p, 100.0, CLOSED_H);
                    let runs = (strip.shade_key.1, strip.shade.animationKeys().map_or(0, |k| k.len()));
                    assert_eq!((strip.shade.isHidden(), strip.shade.frame().size.width, strip.shade.masksToBounds(), runs), (false, 348.0 * share, true, (Some((1.0, 5.0)), 1)), "one stretch for the whole hold");
                }
                let f = { let f = strip.shade.frame(); (f.origin.x, f.origin.y, f.size.width, f.size.height) };
                let fill = unsafe { strip.shade.sublayers() }.and_then(|s| s.firstObject()).expect("the shade has its fill");
                assert!(f == (12.0, 100.0, 348.0, 76.0) && fill.cornerRadius() == 22.0 && fill.frame().size.width == 348.0 && alpha(fill.backgroundColor()) == shade_alpha(p.ink.level), "it fills the whole bar inside its corners, in a faint ink: {f:?}");
                strip.render_shade(0.0, None, p, 100.0, CLOSED_H);
                assert!(strip.shade.isHidden() && strip.shade.animationKeys().is_none() && !strip.arrow_up, "let go: the shade is gone once it has run back");
                // Over the model button nothing lights, and only the arrow turns when the list opens.
                menu.lists.toggle(Open::Models);
                strip.render(&menu, p, 100.0);
                assert!(strip.arrow_up && strip.group.backgroundColor().is_none(), "the arrow turns over and the strip draws no fill of its own");
                menu.lists.fold();
            }
        });
    }

    #[test]
    fn the_strip_and_rows_draw_solid_gray_parts_in_dark_and_light() {
        objc2::rc::autoreleasepool(|_| {
            let (mut strip, mut menu) = (StripLayers::new(&CALayer::new(), 2.0), CornerMenu::default());
            menu.lists.follow(ModelChoice::from_value(&json!({"chosenModel": "Claude", "modelTools": ["Claude"]})));
            for p in [&DARK, &LIGHT] {
                menu.lists.toggle(Open::Models);
                for hot in [Hot::None, Hot::Row(0)] {
                    menu.hot = hot;
                    strip.render(&menu, p, 50.0);
                    for (i, row) in strip.rows.iter().enumerate() {
                        assert!(!row.group.isHidden(), "row {i} is drawn");
                        assert_eq!(alpha(row.bg.fillColor()), 1.0, "row {i} is solid");
                        assert_eq!(row.group.opacity(), if i == 0 { 1.0 } else { 0.45 }, "only a row that is not set up is dim");
                    }
                    for d in &strip.dividers { assert_eq!(alpha(d.backgroundColor()), p.close_border.alpha); }
                }
                menu.lists.fold();
                strip.render(&menu, p, 50.0);
                let (title, done, switch) = strip.settings.clone();
                assert!(strip.rows.iter().all(|r| r.group.isHidden()) && strip.dividers[1].isHidden() && title.isHidden() && switch.isHidden() && !strip.name.isHidden(), "folded: the model button, no settings parts");
                for muted in [false, true] {
                    (menu.lists.fold(), menu.lists.toggle(Open::Menu), menu.muted = muted, strip.render(&menu, p, 50.0));
                    assert_eq!(strip.rows.each_ref().map(|r| r.group.isHidden()), [false, false, true], "Mute voice and Close");
                    assert!(!title.isHidden() && !done.isHidden() && !switch.isHidden() && strip.icon.isHidden() && strip.name.isHidden() && strip.arrow.isHidden() && strip.dividers[1].isHidden(), "the settings look: a title, Done and a switch, no model button, one line");
                    assert_eq!((strip.group.frame().size.height, bounds(&switch.path().expect("a knob")).0.round(), alpha(switch.backgroundColor()) * alpha(switch.fillColor())), (SETTINGS_H - SETTINGS_FOOT, knob_x(muted), 1.0), "it runs to the bar's foot, the knob on its side, in solid grays");
                }
                menu.lists.fold();
            }
        });
    }

    #[test]
    fn an_opening_list_is_cut_at_its_drawn_height_and_a_folding_one_keeps_its_rows() {
        objc2::rc::autoreleasepool(|_| {
            let (mut strip, mut menu) = (StripLayers::new(&CALayer::new(), 2.0), CornerMenu::default());
            menu.lists.toggle(Open::Models);
            for now in [0.0, 32.0] { menu.step(now); }
            strip.render(&menu, &DARK, 50.0);
            let (h, line) = (strip.group.frame().size.height, strip.dividers[1].frame().origin.y);
            assert!(strip.group.masksToBounds() && h == menu.top_h() && h > 32.0 && h < 137.0 && line == h - DIVIDER_H, "cut at {h}, line at {line}");
            assert!(strip.rows[0].group.opacity() > strip.rows[2].group.opacity(), "rows show as the edge uncovers them");
            menu.close(); menu.step(48.0);
            strip.render(&menu, &DARK, 50.0);
            assert!(!strip.rows[0].group.isHidden() && menu.moving(), "a folding list keeps its rows until it is shut");
        });
    }
}
