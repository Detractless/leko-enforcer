//! Draws the message bar's top strip and its open list with Core Animation layers: the model
//! button, the three dots, the X, the dividers and the rows. Neutral grays only, every fill solid.

use super::strip_lists::{Icon, ListRow, Open, StripLists, MODEL_ROWS};
use super::strip_sizes::*;
use crate::native::footer::layout::BODY_FONT_PT;
use crate::native::palette::Palette;
use crate::native::pill_layers::{as_path, cg, lines, named, rect, rounded_path, set_text, shape, text_layer};
use crate::native::thread::column_parts::part_backing::{backing, lit_backing, Part};
use crate::native::thread::corner_menu::{CornerMenu, Hot};
use objc2::rc::Retained;
use objc2_app_kit::NSFont;
use objc2_core_graphics::CGMutablePath;
use objc2_quartz_core::{kCAAlignmentRight, kCALineCapRound, kCALineJoinRound, CALayer, CAShapeLayer, CATextLayer, CATransaction};

/// How strong the dots and the X are drawn at rest; the pointer on one makes it full.
pub const REST_OPACITY: f32 = 0.8;
/// A row that is not set up is drawn at this strength.
pub const DIM_OPACITY: f32 = 0.45;
const NAME_PT: f64 = BODY_FONT_PT + 1.0;
const HINT_PT: f64 = 11.0;
const HINT_W: f64 = 175.0;
const ROW_CORNER: f64 = 8.0;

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
    pub dots: Retained<CAShapeLayer>,
    pub cross: Retained<CAShapeLayer>,
    rows: [Row; MODEL_ROWS],
    /// True while the model list is open: the arrow points up.
    pub arrow_up: bool,
    key: Option<String>,
}

fn bolt() -> Vec<(f64, f64)> { vec![(6.2, 0.0), (0.5, 6.8), (4.6, 6.8), (3.6, 12.0), (9.5, 5.0), (5.4, 5.0), (6.2, 0.0)] }

fn spark() -> Vec<(f64, f64)> {
    vec![(5.0, 0.0), (6.2, 3.8), (10.0, 5.0), (6.2, 6.2), (5.0, 10.0), (3.8, 6.2), (0.0, 5.0), (3.8, 3.8), (5.0, 0.0)]
}

fn set_icon(layer: &CAShapeLayer, icon: Icon, x: f64, center_y: f64) {
    let (points, h) = match icon { Icon::Bolt => (bolt(), 12.0), Icon::Spark => (spark(), 10.0) };
    layer.setFrame(rect(x, center_y - h / 2.0, ICON_W, h));
    layer.setPath(Some(as_path(&lines(&[&points]))));
}

fn text(parent: &CALayer, font: &NSFont, scale: f64, right: bool) -> Retained<CATextLayer> {
    let t = text_layer(parent, font, scale);
    t.setWrapped(false);
    if right { t.setAlignmentMode(unsafe { kCAAlignmentRight }); }
    t
}

fn stroked(parent: &CALayer, width: f64) -> Retained<CAShapeLayer> {
    let s = shape(parent);
    s.setLineWidth(width);
    s.setLineCap(unsafe { kCALineCapRound });
    s.setLineJoin(unsafe { kCALineJoinRound });
    s.setFillColor(None);
    s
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
        let name = text(&group, &name_font, scale, false);
        let arrow = stroked(&group, 1.5);
        let dots = shape(&group);
        dots.setLineWidth(0.0);
        let cross = stroked(&group, 1.5);
        let d = centered(dots_rect(), DOTS_SIZE.0, DOTS_SIZE.1);
        dots.setFrame(rect(d.0, d.1, d.2, d.3));
        let all = CGMutablePath::new();
        for i in 0..3 {
            let circle = rounded_path(0.0, 4.0 * i as f64, 2.0, 2.0, [1.0; 4]);
            unsafe { CGMutablePath::add_path(Some(&all), std::ptr::null(), Some(&circle)) };
        }
        dots.setPath(Some(as_path(&all)));
        let x = centered(close_rect(), X_SIZE, X_SIZE);
        cross.setFrame(rect(x.0, x.1, x.2, x.3));
        cross.setPath(Some(as_path(&lines(&[&[(0.0, 0.0), (X_SIZE, X_SIZE)], &[(X_SIZE, 0.0), (0.0, X_SIZE)]]))));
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
            let label = text(&g, &name_font, scale, false);
            let hint = text(&g, &hint_font, scale, true);
            hint.setFrame(rect(r.2 - BUTTON_PAD - HINT_W, (ROW_H - 14.0) / 2.0, HINT_W, 14.0));
            Row { group: g, bg, icon, label, hint }
        });
        let mut s = StripLayers { group, dividers, icon, name, arrow, dots, cross, rows, arrow_up: false, key: None };
        s.set_scale(scale);
        s.group.setHidden(true);
        s
    }

    pub fn set_scale(&mut self, scale: f64) {
        for t in [&self.name].into_iter().chain(self.rows.iter().flat_map(|r| [&r.label, &r.hint])) { t.setContentsScale(scale); }
        self.key = None;
    }

    /// Hides the strip and forgets what was drawn when the card goes away.
    pub fn clear(&mut self) { self.group.setHidden(true); self.key = None; }

    /// Draws the strip and its open list with the bar's top-left at (`SIDE`, `bar_y`) in the card.
    pub fn render(&mut self, menu: &CornerMenu, p: &'static Palette, bar_y: f64) {
        let key = format!("{:?}", (p as *const Palette as usize, menu.hot, &menu.lists, menu.muted, bar_y.round() as i64));
        if self.key.as_deref() == Some(key.as_str()) { return; }
        self.key = Some(key);
        let lists: &StripLists = &menu.lists;
        let (open, shown) = (lists.open_rows(), lists.shown());
        CATransaction::begin();
        CATransaction::setDisableActions(true);
        self.group.setHidden(false);
        self.group.setFrame(rect(crate::corner_column::SIDE, bar_y, BAR_W, top_height(open)));
        let ys = divider_ys(open);
        for (i, d) in self.dividers.iter().enumerate() {
            d.setHidden(i >= ys.len());
            if let Some(y) = ys.get(i) { d.setFrame(rect(0.0, *y, BAR_W, DIVIDER_H)); }
            d.setBackgroundColor(Some(&cg(p.close_border)));
        }
        // The model button is never lit: no fill, and only its arrow turns over while the list is open.
        let b = button_rect(shown.name());
        set_icon(&self.icon, if shown.is_tool() { Icon::Spark } else { Icon::Bolt }, b.0 + BUTTON_PAD, b.1 + b.3 / 2.0);
        self.icon.setFillColor(Some(&cg(p.ink)));
        let name_x = b.0 + BUTTON_PAD + ICON_W + ICON_GAP;
        self.name.setFrame(rect(name_x, b.1 + (b.3 - 17.0) / 2.0, name_width(shown.name()), 17.0));
        set_text(&self.name, shown.name());
        self.name.setForegroundColor(Some(&cg(p.ink)));
        let up = lists.open == Open::Models;
        self.arrow_up = up;
        let (top, bottom) = if up { (4.5, 0.5) } else { (0.5, 4.5) };
        self.arrow.setFrame(rect(name_x + name_width(shown.name()) + ICON_GAP, b.1 + (b.3 - 5.0) / 2.0, ARROW_W, 5.0));
        self.arrow.setPath(Some(as_path(&lines(&[&[(0.5, top), (4.0, bottom), (7.5, top)]]))));
        self.arrow.setStrokeColor(Some(&cg(p.muted)));
        for (layer, on, filled) in [(&self.dots, menu.hot == Hot::Menu, true), (&self.cross, menu.hot == Hot::Close, false)] {
            layer.setOpacity(if on { 1.0 } else { REST_OPACITY });
            let ink = cg(if on { p.close_hover_ink } else { p.muted });
            if filled { layer.setFillColor(Some(&ink)); } else { layer.setStrokeColor(Some(&ink)); }
        }
        let list: Vec<ListRow> = match lists.open {
            Open::Models => lists.model_rows(),
            Open::Menu => StripLists::menu_rows(menu.muted),
            Open::Folded => Vec::new(),
        };
        for (i, row) in self.rows.iter().enumerate() {
            let Some(item) = list.get(i) else { row.group.setHidden(true); continue };
            let lit = menu.hot == Hot::Row(i) && !item.dim;
            row.group.setHidden(false);
            row.group.setOpacity(if item.dim { DIM_OPACITY } else { 1.0 });
            row.bg.setFillColor(Some(&cg(if lit { lit_backing(Part::MessageBar, p) } else { backing(Part::MessageBar, p) })));
            row.icon.setHidden(item.icon.is_none());
            if let Some(icon) = item.icon { set_icon(&row.icon, icon, BUTTON_PAD, ROW_H / 2.0); }
            row.icon.setFillColor(Some(&cg(p.ink)));
            // A row without an icon starts its label where the icon would.
            let left = if item.icon.is_some() { BUTTON_PAD + ICON_W + ICON_GAP } else { BUTTON_PAD };
            row.label.setFrame(rect(left, (ROW_H - 17.0) / 2.0, row_rect(i).2 - HINT_W - left - BUTTON_PAD, 17.0));
            set_text(&row.label, item.label);
            row.label.setForegroundColor(Some(&cg(p.ink)));
            set_text(&row.hint, &item.hint);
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
    use objc2_core_graphics::CGColor;
    use serde_json::json;

    fn alpha(c: Option<objc2::rc::Retained<CGColor>>) -> f64 { CGColor::alpha(c.as_deref()) }

    #[test]
    fn the_dots_and_the_x_rest_at_eighty_percent_and_the_model_button_is_never_lit() {
        assert_eq!(REST_OPACITY, 0.8);
        objc2::rc::autoreleasepool(|_| {
            let card = CALayer::new();
            let mut strip = StripLayers::new(&card, 2.0);
            let mut menu = CornerMenu::default();
            for p in [&DARK, &LIGHT] {
                for (hot, dots, cross) in [(Hot::None, 0.8, 0.8), (Hot::Menu, 1.0, 0.8), (Hot::Close, 0.8, 1.0), (Hot::None, 0.8, 0.8)] {
                    menu.hot = hot;
                    strip.render(&menu, p, 100.0);
                    assert_eq!((strip.dots.opacity(), strip.cross.opacity()), (dots, cross), "{hot:?}");
                }
                // Over the model button nothing lights, and only the arrow turns when the list opens.
                assert!(!strip.arrow_up);
                menu.lists.toggle(Open::Models);
                menu.hot = Hot::None;
                strip.render(&menu, p, 100.0);
                assert!(strip.arrow_up, "the arrow turns over");
                assert!(strip.group.backgroundColor().is_none(), "the strip draws no fill of its own");
                assert_eq!((strip.dots.opacity(), strip.cross.opacity()), (0.8, 0.8));
                menu.lists.fold();
            }
        });
    }

    #[test]
    fn the_strip_and_rows_draw_solid_gray_parts_in_dark_and_light() {
        objc2::rc::autoreleasepool(|_| {
            let card = CALayer::new();
            let mut strip = StripLayers::new(&card, 2.0);
            let mut menu = CornerMenu::default();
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
                assert!(strip.rows.iter().all(|r| r.group.isHidden()) && strip.dividers[1].isHidden());
                menu.lists.toggle(Open::Menu);
                strip.render(&menu, p, 50.0);
                assert_eq!((strip.rows[0].group.isHidden(), strip.rows[1].group.isHidden()), (false, true));
                menu.lists.fold();
            }
        });
    }
}
