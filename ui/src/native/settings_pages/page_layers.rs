//! Draws the Settings page with Core Animation layers: the bold title, the "Voice" row with
//! its grey "On" or "Off" at the right (no switch), a line and the red "Exit" row with its icon. The parts are built when the page
//! opens and dropped when it shuts, so the resting bar holds none of them. Every color is neutral
//! gray except the "Exit" word and its icon.

use super::page_rows::{self, Action, PageRow};
use super::page_sizes::{body_of, line_rects, row_rect, title_x, LINE_H};
use super::state_icons::{set_exit_icon, set_glyph, Glyph, ICON_BOX, STROKE};
use crate::corner_column::page_width::WIDE_W;
use crate::native::model_strip::strip_sizes::*;
use crate::native::palette::{Gray, Palette};
use crate::native::pill_layers::{as_path, cg, line_text, named, rect, round_stroke, rounded_path, set_text, shape};
use crate::native::thread::column_parts::part_backing::{backing, lit_backing, Part};
use crate::native::thread::corner_menu::{CornerMenu, Hot};
use objc2::rc::Retained;
use objc2_app_kit::NSFont;
use objc2_core_foundation::CFRetained;
use objc2_core_graphics::CGColor;
use objc2_quartz_core::{CALayer, CAShapeLayer, CATextLayer};

/// The one color on the page: "Exit" and its icon, in the dark theme and in the light one.
pub fn exit_red(p: &Palette) -> CFRetained<CGColor> {
    let (r, g, b) = exit_red_rgb(p);
    CGColor::new_srgb(r as f64 / 255.0, g as f64 / 255.0, b as f64 / 255.0, 1.0)
}

/// The red as bytes: the lighter one in the dark look, the deeper one in the light look.
pub fn exit_red_rgb(p: &Palette) -> (u8, u8, u8) { if p.ink.level > 0.5 { (0xFF, 0x62, 0x59) } else { (0xC4, 0x26, 0x1D) } }

/// The words of "Sure?" on the solid red: black in the dark look, white in the light look.
pub fn sure_word(p: &Palette) -> Gray { Gray { level: if p.ink.level > 0.5 { 0.0 } else { 1.0 }, alpha: 1.0 } }

/// Places a wide page's holder, its fixed part, its clipped room and what scrolls in it, and gives
/// back the room's top and height. The holder keeps the page's own width and the place it has at
/// full width, so its parts stand still while the width glides; the strip's group, which cuts at
/// its edge, uncovers them.
pub fn place_wide_page([holder, fixed, view, content]: [&CALayer; 4], shift: f64, full: f64, rows: &[PageRow], offset: f64) -> (f64, f64) {
    holder.setFrame(rect(shift, 0.0, WIDE_W, full));
    fixed.setFrame(rect(0.0, 0.0, WIDE_W, full));
    let (top, view_h) = body_of(rows);
    view.setFrame(rect(0.0, top, WIDE_W, view_h));
    content.setFrame(rect(0.0, -top - offset, WIDE_W, top + view_h + offset));
    (top, view_h)
}

/// The room of the words "Time style" before the choice is written at the row's right end.
const TIME_LABEL_W: f64 = 90.0;

/// The grey words at the right of a row: the voice's "On" or "Off", or the time style's choice.
pub fn voice_or_style(action: Action, menu: &CornerMenu) -> &'static str {
    if action == Action::Mute { if menu.muted { "Off" } else { "On" } } else { menu.time_style.label() }
}

struct Item {
    group: Retained<CALayer>,
    bg: Retained<CAShapeLayer>,
    label: Retained<CATextLayer>,
    action: Action,
    icon: Option<Retained<CAShapeLayer>>,
    /// The arrow at the right end of the "Models" row.
    arrow: Option<Retained<CAShapeLayer>>,
    /// The choice at the right end of the "Time style" row, or "On" / "Off" on the "Voice" row.
    value: Option<Retained<CATextLayer>>,
}

pub struct PageLayers {
    holder: Retained<CALayer>,
    title: Retained<CATextLayer>,
    /// The back arrow before the title, drawn as on the Models page.
    back: Retained<CAShapeLayer>,
    items: Vec<Item>,
    lines: Vec<Retained<CALayer>>,
}

impl PageLayers {
    /// Builds every part of the page inside `parent`, the strip's group.
    pub fn new(parent: &CALayer, scale: f64) -> PageLayers {
        let holder = CALayer::new();
        named(&holder, "settings-page");
        parent.addSublayer(&holder);
        let title = line_text(&holder, &NSFont::systemFontOfSize_weight(NAME_PT, 0.4), scale, false);
        (set_text(&title, "Settings"), title.setFrame(rect(title_x(), (STRIP_H - DIVIDER_H - 18.0) / 2.0, 120.0, 18.0)));
        let back = round_stroke(&holder, 1.5);
        let font = NSFont::systemFontOfSize_weight(NAME_PT, 0.0);
        let items = (0..page_rows::item_count()).filter_map(|i| Some((i, page_rows::action(i)?))).map(|(i, action)| {
            let (group, r) = (CALayer::new(), row_rect(i));
            group.setFrame(rect(r.0, r.1, r.2, r.3));
            holder.addSublayer(&group);
            let bg = shape(&group);
            bg.setLineWidth(0.0);
            bg.setPath(Some(as_path(&rounded_path(0.0, 0.0, r.2, r.3, [ROW_CORNER; 4]))));
            let icon = (action == Action::Exit).then(|| round_stroke(&group, STROKE));
            let left = if icon.is_some() { BUTTON_PAD + ICON_BOX + ICON_GAP } else { BUTTON_PAD };
            let label = line_text(&group, &font, scale, false);
            let has_value = matches!(action, Action::TimeStyle | Action::Mute);
            let label_w = if has_value { TIME_LABEL_W } else { r.2 - left - BUTTON_PAD };
            label.setFrame(rect(left, (ROW_H - 18.0) / 2.0, label_w, 18.0));
            set_text(&label, action.label());
            let arrow = (action == Action::Models).then(|| round_stroke(&group, STROKE));
            let value = has_value.then(|| {
                let value = line_text(&group, &font, scale, true);
                value.setFrame(rect(left + TIME_LABEL_W, (ROW_H - 18.0) / 2.0, r.2 - left - TIME_LABEL_W - BUTTON_PAD, 18.0));
                value
            });
            Item { group, bg, label, action, icon, arrow, value }
        }).collect();
        let lines = line_rects().into_iter().map(|l| {
            let line = CALayer::new();
            line.setFrame(rect(l.0, l.1, l.2, l.3));
            holder.addSublayer(&line);
            line
        }).collect();
        PageLayers { holder, title, back, items, lines }
    }

    /// How many layers the page holds, its own holder included.
    pub fn part_count(&self) -> usize {
        1 + unsafe { self.holder.sublayers() }.map_or(0, |s| s.len()) + self.items.iter().map(|i| unsafe { i.group.sublayers() }.map_or(0, |s| s.len())).sum::<usize>()
    }

    /// Takes the whole page off the strip.
    pub fn remove(&self) { self.holder.removeFromSuperlayer(); }

    /// Draws the page down to `full` points from the bar's top. A page that is folding away
    /// (`shown` false) keeps its rows, fading as the bar's lower edge covers them, and loses its title.
    pub fn render(&self, menu: &CornerMenu, p: &Palette, full: f64, shown: bool) {
        // In a bar still wider than this page (the glide back from a wide page) it keeps its own place.
        self.holder.setFrame(rect(menu.page_shift(BAR_W), 0.0, BAR_W, full));
        self.title.setHidden(!shown);
        self.back.setHidden(!shown);
        self.title.setForegroundColor(Some(&cg(p.ink)));
        set_glyph(&self.back, Glyph::Back, &cg(p.muted), TITLE_X, (STRIP_H - DIVIDER_H) / 2.0);
        let red = exit_red(p);
        for (i, item) in self.items.iter().enumerate() {
            item.group.setOpacity(((full - row_rect(i).1) / ROW_H).clamp(0.0, 1.0) as f32);
            let lit = shown && menu.hot == Hot::Row(i);
            item.bg.setFillColor(Some(&cg(if lit { lit_backing(Part::MessageBar, p) } else { backing(Part::MessageBar, p) })));
            let ink = if item.action == Action::Exit { red.clone() } else { cg(p.ink) };
            item.label.setForegroundColor(Some(&ink));
            if let Some(icon) = &item.icon { set_exit_icon(icon, &red, BUTTON_PAD, ROW_H / 2.0); }
            if let Some(value) = &item.value { (set_text(value, voice_or_style(item.action, menu)), value.setForegroundColor(Some(&cg(p.muted)))); }
            if let Some(arrow) = &item.arrow { set_glyph(arrow, Glyph::RowArrow, &cg(p.muted), row_rect(i).2 - BUTTON_PAD - Glyph::RowArrow.size().0, ROW_H / 2.0); }
        }
        for line in &self.lines {
            line.setOpacity(((full - line.frame().origin.y) / LINE_H).clamp(0.0, 1.0) as f32);
            line.setBackgroundColor(Some(&cg(p.close_border)));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native::model_strip::strip_layers::StripLayers;
    use crate::native::model_strip::strip_lists::Open;
    use crate::native::palette::{DARK, LIGHT};
    use crate::native::thread::corner_menu::LIST_MS;

    #[test]
    fn the_page_parts_are_built_on_open_and_dropped_on_shut() {
        objc2::rc::autoreleasepool(|_| {
            let (mut strip, mut menu) = (StripLayers::new(&CALayer::new(), 2.0), CornerMenu::default());
            let rest = strip.layer_count();
            assert_eq!((rest, strip.page_parts()), (8, None), "resting: the button, two lines and three model rows, nothing of the page");
            for cycle in 0..4 {
                let p = if cycle % 2 == 0 { &DARK } else { &LIGHT };
                menu.lists.toggle(Open::Menu);
                strip.render(&menu, p, 50.0);
                // The holder, the title, the back arrow, four row groups with their parts, and the line.
                assert_eq!((strip.layer_count(), strip.page_parts()), (rest + 1, Some(1 + 1 + 1 + 4 + (3 + 3 + 3 + 3) + 1)), "cycle {cycle}: built on open");
                menu.close();
                strip.render(&menu, p, 50.0);
                assert_eq!((strip.layer_count(), strip.page_parts()), (rest, None), "cycle {cycle}: dropped on shut, no growth");
            }
            // A page folding away keeps its rows until the fold ends, then drops them.
            menu.lists.toggle(Open::Menu);
            menu.step(0.0);
            menu.step(LIST_MS);
            strip.render(&menu, &DARK, 50.0);
            menu.close();
            menu.step(1000.0);
            menu.step(1016.0);
            assert!(menu.moving());
            strip.render(&menu, &DARK, 50.0);
            assert!(strip.page_parts().is_some(), "kept while it folds");
            menu.step(1000.0 + LIST_MS);
            strip.render(&menu, &DARK, 50.0);
            assert_eq!((strip.layer_count(), strip.page_parts()), (rest, None), "dropped when the fold ends");
        });
    }

    #[test]
    fn a_tap_on_time_style_shows_the_new_choice_at_once_with_the_pointer_still_on_the_row() {
        use crate::native::thread::corner_menu::Hot;
        use objc2_foundation::NSString;
        use objc2_quartz_core::CATextLayer;
        fn words(layer: &CALayer, out: &mut Vec<String>) {
            let Some(subs) = (unsafe { layer.sublayers() }) else { return };
            for sub in subs.iter() {
                words(&sub, out);
                if let Ok(text) = sub.downcast::<CATextLayer>() { out.extend(text.string().and_then(|s| s.downcast::<NSString>().ok()).map(|s| s.to_string())); }
            }
        }
        objc2::rc::autoreleasepool(|_| {
            let card = CALayer::new();
            let (mut strip, mut menu) = (StripLayers::new(&card, 2.0), CornerMenu::default());
            menu.lists.toggle(Open::Menu);
            // The pointer is on the row and stays there: nothing but the choice changes between draws.
            menu.hot = Hot::Row(1);
            let choices = ["Same as my Mac", "12-hour", "24-hour"];
            for want in ["Same as my Mac", "12-hour", "24-hour", "Same as my Mac"] {
                strip.render(&menu, &DARK, 50.0);
                let mut seen = Vec::new();
                words(&card, &mut seen);
                seen.retain(|w| choices.contains(&w.as_str()));
                assert_eq!(seen, [want], "the row says the choice just picked, before the pointer moves");
                menu.time_style = menu.time_style.next();
            }
        });
    }

    #[test]
    fn the_settings_title_has_the_back_arrow_and_starts_where_the_models_title_starts() {
        use super::super::model_layers::ModelLayers;
        use super::super::page_sizes::{page_h, title_x};
        objc2::rc::autoreleasepool(|_| {
            for p in [&DARK, &LIGHT] {
                let mut menu = CornerMenu::default();
                menu.lists.toggle(Open::Menu);
                let settings = PageLayers::new(&CALayer::new(), 2.0);
                settings.render(&menu, p, page_h(), true);
                menu.lists.show_models_page();
                let mut models = ModelLayers::new(&CALayer::new(), 2.0);
                models.render(&menu, p, page_h(), true);
                let (st, sb, (mt, mb)) = (settings.title.frame(), settings.back.frame(), models.top_frames());
                assert!(!settings.back.isHidden(), "the arrow is shown");
                assert_eq!((sb.origin.x, sb.origin.y, sb.size.width, sb.size.height), (mb.origin.x, mb.origin.y, mb.size.width, mb.size.height), "the same arrow in the same place as on Models");
                assert_eq!((st.origin.x, st.origin.y, st.size.height), (mt.origin.x, mt.origin.y, mt.size.height), "the title does not jump when the page changes");
                assert_eq!(st.origin.x, title_x());
                assert!(sb.origin.x + sb.size.width < st.origin.x, "the arrow is before the word, not on it");
                assert!(st.size.width >= name_width("Settings") &&st.origin.x + st.size.width <= BAR_W, "no word is cut off and nothing is at the top right");
                assert_eq!((page_h(), settings.holder.frame().size.height), (183.0, 183.0), "the page is 183 points tall");
                let right = (sb.origin.x + sb.size.width).max(st.origin.x + name_width("Settings"));
                assert!(settings.items.iter().all(|i| i.group.frame().origin.y >= STRIP_H), "no row reaches into the top row, so nothing sits right of the word");
                assert!(right < BAR_W - 20.0, "the top right is empty");
            }
        });
    }

    #[test]
    fn the_models_page_parts_are_built_on_open_and_dropped_on_leave() {
        use crate::native::model_strip::strip_lists::ModelChoice;
        objc2::rc::autoreleasepool(|_| {
            let (mut strip, mut menu) = (StripLayers::new(&CALayer::new(), 2.0), CornerMenu::default());
            let entry = |id: &str, group: &str, state: &str| serde_json::json!({"id": id, "name": id, "group": group, "state": state});
            let list = serde_json::json!({"modelList": [entry("instant", "device", "missing"), entry("claude", "tool", "ready"), entry("gemini", "tool", "connect"), entry("codex", "tool", "ready")]});
            menu.lists.follow(ModelChoice::from_value(&list));
            let rest = strip.layer_count();
            let mut sizes = Vec::new();
            for cycle in 0..4 {
                let p = if cycle % 2 == 0 { &DARK } else { &LIGHT };
                menu.lists.toggle(Open::Menu);
                strip.render(&menu, p, 50.0);
                let settings = strip.page_parts();
                assert!(settings.is_some(), "cycle {cycle}: Settings built on open");
                menu.lists.show_models_page();
                strip.render(&menu, p, 50.0);
                let models = strip.page_parts();
                assert!(models.is_some() && models != settings && strip.layer_count() == rest + 1, "cycle {cycle}: the Models page takes the place of Settings");
                sizes.push(models);
                assert!(menu.lists.back());
                strip.render(&menu, p, 50.0);
                assert_eq!(strip.page_parts(), settings, "cycle {cycle}: the Models parts are dropped on stepping back");
                menu.lists.show_models_page();
                strip.render(&menu, p, 50.0);
                menu.close();
                strip.render(&menu, p, 50.0);
                assert_eq!((strip.layer_count(), strip.page_parts()), (rest, None), "cycle {cycle}: dropped on shut, no growth");
            }
            assert!(sizes.windows(2).all(|w| w[0] == w[1]), "every build holds the same parts");
        });
    }
}
