//! Draws the message bar's top strip and its open list with Core Animation layers: the model
//! button, the dividers, the rows and the shade a hold sweeps across the bar. Every fill but that
//! shade is solid, and all of it is neutral gray but the Claude and Gemini marks, in their own color.

use super::strip_lists::{ListRow, Open, StripLists, MODEL_ROWS};
use super::strip_sizes::*;
use crate::native::palette::{Gray, Palette};
use crate::native::pill_layers::{as_path, cg, line_text, lines, named, rect, round_stroke, rounded_path, run_width, set_sweep, set_text, shape, sweep_layer};
use crate::native::settings_pages::{model_layers::Pages, page_sizes::{FOOT, LINE_H, LINE_PT, MAX_ROWS}, state_icons::{set_glyph, Glyph}};
use super::models_icons::icon_art::set_icon;
use crate::native::thread::column_parts::part_backing::{backing, lit_backing, Part, BAR_RADIUS};
use crate::native::thread::corner_menu::{CornerMenu, Hot};
use objc2::rc::Retained;
use objc2_app_kit::NSFont;
use objc2_quartz_core::{CALayer, CAShapeLayer, CATextLayer, CATransaction};

/// A row that is not set up is drawn at this strength.
pub const DIM_OPACITY: f32 = 0.45;

struct Row {
    group: Retained<CALayer>,
    bg: Retained<CAShapeLayer>,
    icon: Retained<CAShapeLayer>,
    label: Retained<CATextLayer>,
    hint: Retained<CATextLayer>,
}

/// One list row's layers at row place `i`, drawn at the strip's current scale.
fn new_row(group: &CALayer, i: usize, scale: f64) -> Row {
    let (name_font, hint_font) = (NSFont::systemFontOfSize_weight(NAME_PT, 0.0), NSFont::systemFontOfSize_weight(HINT_PT, 0.0));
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
    g.setHidden(true);
    for t in [&label, &hint] { t.setContentsScale(scale); }
    Row { group: g, bg, icon, label, hint }
}

pub struct StripLayers {
    group: Retained<CALayer>,
    dividers: [Retained<CALayer>; 2],
    pub icon: Retained<CAShapeLayer>,
    pub(super) name: Retained<CATextLayer>,
    pub arrow: Retained<CAShapeLayer>,
    /// The shade a hold sweeps across the whole bar, over everything else on it.
    pub shade: Retained<CALayer>,
    /// What the shade was last drawn from, and the stretch the screen is drawing: its end and start.
    shade_key: ((f64, f64, f64, f64, f64), Option<(f64, f64)>),
    /// Where the bar's left edge is in the card and how wide it is, as the last `render` drew it.
    span: (f64, f64),
    /// Three rows to start with; more are made when a longer list opens, up to the 8 a list shows.
    rows: Vec<Row>,
    /// How strong each row is drawn once it is fully uncovered.
    strength: Vec<f32>,
    /// The line between the local and the cloud rows; made when a list first shows both.
    line: Option<Retained<CALayer>>,
    /// True while the model list is open: the arrow points up.
    pub arrow_up: bool,
    /// The Settings page's parts, built when the page opens and dropped when it shuts.
    page: Pages,
    scale: f64,
    key: Option<String>,
}

impl StripLayers {
    pub fn new(card: &CALayer, scale: f64) -> StripLayers {
        let group = CALayer::new();
        named(&group, "model-strip");
        card.addSublayer(&group);
        let dividers = [(); 2].map(|_| { let d = CALayer::new(); group.addSublayer(&d); d });
        let name_font = NSFont::systemFontOfSize_weight(NAME_PT, 0.0);
        let icon = shape(&group);
        icon.setLineWidth(0.0);
        let name = line_text(&group, &name_font, scale, false);
        let arrow = round_stroke(&group, 1.5);
        let shade = sweep_layer(card);
        (named(&shade, "hold-shade"), shade.setHidden(true));
        let rows = (0..MODEL_ROWS).map(|i| new_row(&group, i, scale)).collect();
        group.setMasksToBounds(true);
        let mut s = StripLayers { group, dividers, icon, name, arrow, shade, shade_key: ((0.0, 0.0, 0.0, 0.0, 0.0), None), span: (crate::corner_column::SIDE, BAR_W), rows, strength: vec![1.0; MODEL_ROWS], line: None, arrow_up: false, page: Pages::default(), scale, key: None };
        (s.set_scale(scale), s.group.setHidden(true));
        s
    }

    /// Makes the rows a longer list needs: row layers are added until there are `n`.
    fn grow_rows(&mut self, n: usize) {
        while self.rows.len() < n.min(MAX_ROWS) {
            let row = new_row(&self.group, self.rows.len(), self.scale);
            self.rows.push(row);
            self.strength.push(1.0);
        }
    }

    pub fn set_scale(&mut self, scale: f64) {
        for t in [&self.name].into_iter().chain(self.rows.iter().flat_map(|r| [&r.label, &r.hint])) { t.setContentsScale(scale); }
        (self.scale, self.key) = (scale, None);
        self.drop_page();
    }

    /// Takes the Settings page's parts off the strip.
    fn drop_page(&mut self) { self.page.drop_all(); }

    /// How many layers the strip holds, and how many the open page holds (none when it is shut).
    pub fn layer_count(&self) -> usize { unsafe { self.group.sublayers() }.map_or(0, |s| s.len()) }
    pub fn page_parts(&self) -> Option<usize> { self.page.part_count() }

    /// Hides the strip and forgets what was drawn when the card goes away.
    pub fn clear(&mut self) { self.group.setHidden(true); self.key = None; self.drop_page(); self.render_shade(0.0, None, &crate::native::palette::DARK, 0.0, 0.0); }

    /// Draws the hold's shade `share` of the way across the bar (top at `bar_y`, `bar_h` tall), in a
    /// faint ink. A new `leg` of the hold is handed to the screen whole, which then draws every step.
    pub fn render_shade(&mut self, share: f64, leg: Option<(f64, f64, f64, f64)>, p: &Palette, bar_y: f64, bar_h: f64) {
        let (x, w) = self.span;
        let (key, shown) = (((share, bar_y, bar_h, x, w), leg.map(|l| (l.0, l.3))), share > 0.0 || leg.is_some());
        if self.shade_key == key || (!shown && self.shade.isHidden()) { return; }
        let new_leg = std::mem::replace(&mut self.shade_key, key).1 != key.1;
        (CATransaction::begin(), CATransaction::setDisableActions(true));
        self.shade.setHidden(!shown);
        let ink = Gray { level: p.ink.level, alpha: shade_alpha(p.ink.level) };
        set_sweep(&self.shade, (x, bar_y, w, bar_h), BAR_RADIUS, ink, share);
        if new_leg { run_width(&self.shade, leg.map(|l| (w * share, w * l.0, l.1 / 1000.0, l.2 / 1000.0))); }
        CATransaction::commit();
    }

    /// Draws the strip and its open list with the bar's top-left at (`SIDE`, `bar_y`) in the card.
    pub fn render(&mut self, menu: &CornerMenu, p: &'static Palette, bar_y: f64) {
        // The list is drawn as far as it has opened: the strip's lower edge uncovers the rows.
        let edge = menu.top_h();
        let (w, (left, _)) = (menu.drawn_w(), menu.page_reach());
        let key = format!("{:?}", (p as *const Palette as usize, menu.hot, &menu.lists, menu.muted, menu.time_style, bar_y.round() as i64, edge.to_bits(), (w.to_bits(), left.to_bits())));
        if self.key.as_deref() == Some(key.as_str()) { return; }
        self.key = Some(key);
        self.span = (crate::corner_column::SIDE - left, w);
        let lists: &StripLists = &menu.lists;
        // The settings page has no typing line: its rows run down to the room at the bar's foot.
        let (shown, shown_icon, settings) = (lists.shown_name(), lists.shown_icon(), lists.settings());
        let full = edge + if settings { TYPING_H - FOOT } else { 0.0 };
        (CATransaction::begin(), CATransaction::setDisableActions(true));
        self.group.setHidden(false);
        self.group.setFrame(rect(self.span.0, bar_y, w, full));
        let ys = if settings || edge <= STRIP_H { divider_ys(None) } else { vec![STRIP_H - DIVIDER_H, edge - DIVIDER_H] };
        // With no model ready the button is the download icon alone; a lone model has no list arrow.
        let (none, lone) = (lists.choice().none_ready(), lists.choice().lone());
        (self.icon.setHidden(settings || none), self.name.setHidden(settings || none), self.arrow.setHidden(settings || (lone && !none)));
        for (i, d) in self.dividers.iter().enumerate() {
            d.setHidden(i >= ys.len());
            if let Some(y) = ys.get(i) { d.setFrame(rect(0.0, *y, w, DIVIDER_H)); }
            d.setBackgroundColor(Some(&cg(p.close_border)));
        }
        // The model button is never lit: no fill, and only its arrow turns over while the list is open.
        let b = button_rect(shown);
        set_icon(&self.icon, shown_icon, p, b.0 + BUTTON_PAD, b.1 + b.3 / 2.0);
        let name_x = b.0 + BUTTON_PAD + ICON_W + ICON_GAP;
        self.name.setFrame(rect(name_x, b.1 + (b.3 - 18.0) / 2.0, name_width(shown), 18.0));
        set_text(&self.name, shown);
        self.name.setForegroundColor(Some(&cg(p.ink)));
        let up = lists.open == Open::Models;
        self.arrow_up = up;
        let (top, bottom) = if up { (4.5, 0.5) } else { (0.5, 4.5) };
        if none {
            set_glyph(&self.arrow, Glyph::Download, &cg(p.ink), b.0 + BUTTON_PAD, b.1 + b.3 / 2.0);
        } else {
            self.arrow.setFrame(rect(name_x + name_width(shown) + ICON_GAP, b.1 + (b.3 - 5.0) / 2.0, ARROW_W, 5.0));
            self.arrow.setPath(Some(as_path(&lines(&[&[(0.5, top), (4.0, bottom), (7.5, top)]]))));
            self.arrow.setStrokeColor(Some(&cg(p.muted)));
        }
        // Past 8 rows the list scrolls: the 8 rows from the scrolled place are drawn.
        let list: Vec<ListRow> = if lists.open == Open::Models { lists.model_rows().into_iter().skip(lists.list_offset()).take(MAX_ROWS).collect() } else { Vec::new() };
        let (ys, line_y) = lists.list_places();
        let row_x = row_rect(0);
        self.grow_rows(list.len());
        // A folding list keeps the rows it had until it is shut; so does the page, which is built as it opens.
        let keep = lists.open == Open::Folded && menu.moving();
        if settings || keep {
            let scale = self.scale;
            self.page.render(&self.group, scale, menu, p, full, settings);
        } else { self.drop_page(); }
        for (i, row) in self.rows.iter().enumerate() {
            // A row is as strong as the part of it the edge has uncovered.
            let seen = |row: &Row| ((full - row.group.frame().origin.y) / ROW_H).clamp(0.0, 1.0) as f32;
            if keep { row.group.setOpacity(self.strength[i] * seen(row)); continue; }
            let Some(item) = list.get(i) else { row.group.setHidden(true); continue };
            row.group.setFrame(rect(row_x.0, ys[i], row_x.2, ROW_H));
            let seen = seen(row);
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
            set_text(&row.hint, &item.hint);
            row.hint.setForegroundColor(Some(&cg(p.muted)));
        }
        if !keep { self.place_line(line_y, p); }
        if let Some(line) = &self.line { line.setOpacity(((full - line.frame().origin.y) / LINE_H).clamp(0.0, 1.0) as f32); }
        CATransaction::commit();
    }

    /// The 1 pt line between the local rows and the cloud rows, in the Settings page's gray. It is
    /// made the first time it is needed, and hidden when no list shows both kinds of row.
    fn place_line(&mut self, y: Option<f64>, p: &Palette) {
        let Some(y) = y else { if let Some(l) = &self.line { l.setHidden(true); } return };
        let group = &self.group;
        let line = self.line.get_or_insert_with(|| { let l = CALayer::new(); group.addSublayer(&l); l });
        let r = row_rect(0);
        line.setFrame(rect(r.0, y, r.2, LINE_PT));
        line.setBackgroundColor(Some(&cg(p.close_border)));
        line.setHidden(false);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native::palette::{DARK, LIGHT};
    use crate::native::model_strip::strip_lists::ModelChoice;
    use crate::native::model_strip::models_icons::icon_art::{even_odd, outline, tint, ICONS};
    use crate::native::model_strip::strip_lists::Icon;
    use crate::native::icon_paths::path_data::bounds;
    use objc2_core_graphics::CGColor;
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
    // Cited by the model-strip contract under this name; a hold sweeps a shade of the bar's ink over the model button.
    fn the_dots_and_the_x_rest_at_eighty_percent_and_the_model_button_is_never_lit() {
        objc2::rc::autoreleasepool(|_| {
            let (mut strip, mut menu) = (StripLayers::new(&CALayer::new(), 2.0), CornerMenu::default());
            // The icon, the name, the arrow, two dividers and three rows: no dots, no X, no page parts.
            assert_eq!(strip.layer_count(), 8, "no dots and no X are drawn");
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
                assert!(strip.rows.iter().all(|r| r.group.isHidden()) && strip.dividers[1].isHidden() && strip.page_parts().is_none() && !strip.name.isHidden(), "folded: the model button, no page parts");
                for muted in [false, true] {
                    (menu.lists.fold(), menu.lists.toggle(Open::Menu), menu.muted = muted, strip.render(&menu, p, 50.0));
                    assert!(strip.rows.iter().all(|r| r.group.isHidden()), "the model rows give way to the page's own rows");
                    assert!(strip.page_parts().is_some() && strip.icon.isHidden() && strip.name.isHidden() && strip.arrow.isHidden() && strip.dividers[1].isHidden(), "the page: no model button, one line");
                    assert_eq!(strip.group.frame().size.height, crate::native::settings_pages::page_sizes::page_h() - FOOT, "it runs to the bar's foot");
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

    #[test]
    fn the_bar_is_420_wide_on_browse_and_one_and_348_elsewhere_with_one_right_edge() {
        use crate::native::model_strip::strip_lists::Page; for (page, w) in [(Page::Browse, 420.0), (Page::One, 420.0), (Page::Models, 348.0), (Page::Settings, 348.0)] {
            let (mut strip, mut menu) = (StripLayers::new(&CALayer::new(), 2.0), CornerMenu::default());
            (menu.lists.open, menu.lists.page) = (Open::Menu, page);
            strip.render(&menu, &DARK, 50.0); strip.render_shade(1.0, None, &DARK, 50.0, 76.0);
            let (f, s) = (strip.group.frame(), strip.shade.frame());
            assert_eq!((f.size.width, f.origin.x + f.size.width, s.size.width), (w, 360.0, w), "{page:?}");
        }
    }
}
