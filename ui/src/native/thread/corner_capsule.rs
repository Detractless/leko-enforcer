//! The twin capsule in the card's top-right corner and the three-row menu under it. Both
//! sit above the scrolling area, so they never move with it. Neutral grays only.

use super::corner_menu::{CornerMenu, Hot, CAP_H, CAP_W, CAP_X, CAP_Y, MENU_H, MENU_PAD, MENU_W, MENU_X, MENU_Y, ROW_H};
use crate::native::palette::Palette;
use crate::native::pill_layers::{as_path, cg, lines, named, rect, rounded_path, set_text, shape, text_layer};
use objc2::rc::Retained;
use objc2_app_kit::NSFont;
use objc2_quartz_core::{kCALineCapRound, CALayer, CAShapeLayer, CATextLayer, CATransaction};

type Key = (usize, Hot, bool, [(&'static str, bool); 3]);

pub struct CornerCapsule {
    group: Retained<CALayer>,
    border: Retained<CAShapeLayer>,
    left: Retained<CAShapeLayer>,
    right: Retained<CAShapeLayer>,
    divider: Retained<CALayer>,
    dots: Retained<CAShapeLayer>,
    cross: Retained<CAShapeLayer>,
    menu: Retained<CAShapeLayer>,
    lights: [Retained<CAShapeLayer>; 3],
    labels: [Retained<CATextLayer>; 3],
    key: Option<Key>,
}

impl CornerCapsule {
    pub fn new(card: &CALayer, scale: f64) -> CornerCapsule {
        let group = CALayer::new();
        named(&group, "corner-capsule");
        group.setFrame(rect(CAP_X, CAP_Y, CAP_W, CAP_H));
        card.addSublayer(&group);
        let half = |radii: [f64; 4], x: f64| {
            let s = shape(&group);
            s.setPath(Some(as_path(&rounded_path(x, 0.0, (CAP_W - 1.0) / 2.0, CAP_H, radii))));
            s.setLineWidth(0.0);
            s
        };
        let left = half([12.0, 0.0, 0.0, 12.0], 0.0);
        let right = half([0.0, 12.0, 12.0, 0.0], (CAP_W + 1.0) / 2.0);
        let border = shape(&group);
        border.setPath(Some(as_path(&rounded_path(0.5, 0.5, CAP_W - 1.0, CAP_H - 1.0, [11.5; 4]))));
        border.setFillColor(None);
        let divider = CALayer::new();
        divider.setFrame(rect((CAP_W - 1.0) / 2.0, 5.0, 1.0, CAP_H - 10.0));
        group.addSublayer(&divider);
        let strokes = |path: &[&[(f64, f64)]], width: f64| {
            let s = shape(&group);
            s.setLineWidth(width);
            s.setLineCap(unsafe { kCALineCapRound });
            s.setFillColor(None);
            s.setPath(Some(as_path(&lines(path))));
            s
        };
        let dots = strokes(&[&[(13.0, 7.5), (13.0, 7.51)], &[(13.0, 12.0), (13.0, 12.01)], &[(13.0, 16.5), (13.0, 16.51)]], 2.4);
        let cross = strokes(&[&[(36.0, 9.0), (43.0, 16.0)], &[(43.0, 9.0), (36.0, 16.0)]], 1.5);
        let menu = shape(card);
        menu.setPath(Some(as_path(&rounded_path(0.5, 0.5, MENU_W - 1.0, MENU_H - 1.0, [9.5; 4]))));
        menu.setFrame(rect(MENU_X, MENU_Y, MENU_W, MENU_H));
        named(&menu, "corner-menu");
        let font = NSFont::systemFontOfSize_weight(12.0, 0.0);
        let lights = [0, 1, 2].map(|i| {
            let s = shape(&menu);
            s.setLineWidth(0.0);
            s.setPath(Some(as_path(&rounded_path(MENU_PAD, MENU_PAD + ROW_H * i as f64, MENU_W - 2.0 * MENU_PAD, ROW_H, [6.0; 4]))));
            s
        });
        let labels = [0, 1, 2].map(|i| {
            let t = text_layer(&menu, &font, scale);
            t.setFrame(rect(MENU_PAD + 10.0, MENU_PAD + ROW_H * i as f64 + 5.0, MENU_W - 2.0 * MENU_PAD - 20.0, 15.0));
            t
        });
        let mut c = CornerCapsule { group, border, left, right, divider, dots, cross, menu, lights, labels, key: None };
        c.set_scale(scale);
        c.menu.setHidden(true);
        c
    }

    pub fn set_scale(&mut self, scale: f64) {
        let layers: [&CALayer; 8] = [&self.group, &self.border, &self.left, &self.right, &self.divider, &self.dots, &self.cross, &self.menu];
        for l in layers { l.setContentsScale(scale); }
        for l in &self.lights { l.setContentsScale(scale); }
        for l in &self.labels { l.setContentsScale(scale); }
        self.key = None;
    }

    /// Hides the menu and forgets the drawn state when the card goes away.
    pub fn clear(&mut self) {
        self.menu.setHidden(true);
        for l in &self.labels { set_text(l, ""); }
        self.key = None;
    }

    /// Draws the capsule halves and the menu for the current state.
    pub fn render(&mut self, menu: &CornerMenu, has_reply: bool, p: &'static Palette, now: f64) {
        let rows = menu.rows(has_reply, now);
        let key: Key = (p as *const Palette as usize, menu.hot, menu.open, rows);
        if self.key == Some(key) { return; }
        self.key = Some(key);
        CATransaction::begin();
        CATransaction::setDisableActions(true);
        self.group.setBackgroundColor(None);
        self.border.setStrokeColor(Some(&cg(p.close_border)));
        self.divider.setBackgroundColor(Some(&cg(p.close_border)));
        for (layer, hot, ink_of) in [(&self.left, Hot::Menu, &self.dots), (&self.right, Hot::Close, &self.cross)] {
            let on = menu.hot == hot;
            layer.setFillColor(Some(&cg(if on { p.close_hover_bg } else { p.fill })));
            ink_of.setStrokeColor(Some(&cg(if on { p.close_hover_ink } else { p.muted })));
        }
        self.dots.setStrokeColor(Some(&cg(if menu.hot == Hot::Menu || menu.open { p.close_hover_ink } else { p.muted })));
        self.menu.setHidden(!menu.open);
        self.menu.setFillColor(Some(&cg(p.hover)));
        self.menu.setStrokeColor(Some(&cg(p.close_border)));
        for (i, (label, dim)) in rows.iter().enumerate() {
            let on = menu.hot == Hot::Row(i) && !dim;
            self.lights[i].setHidden(!on);
            self.lights[i].setFillColor(Some(&cg(p.close_hover_bg)));
            set_text(&self.labels[i], label);
            self.labels[i].setForegroundColor(Some(&cg(if *dim { p.muted } else { p.ink })));
            self.labels[i].setOpacity(if *dim { 0.5 } else { 1.0 });
        }
        CATransaction::commit();
    }
}
