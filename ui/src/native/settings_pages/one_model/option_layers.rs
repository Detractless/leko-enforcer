//! Draws one model's page and its info page with Core Animation layers: the back arrow and the
//! bold title (on the model's page with the model's own icon in front, in the icon's own color),
//! then "Get info" (icon, row arrow), a line and "Remove" (icon), and on the info page three quiet
//! 12 pt lines. Everything else is neutral gray except "Remove" and its icon, which are the red
//! of "Exit" (dimmed, not grayed, when it cannot be used). The parts
//! are built when a page opens and dropped when it is left.

use crate::native::model_strip::models_icons::icon_art::set_icon;
use crate::native::model_strip::strip_layers::DIM_OPACITY;
use crate::native::model_strip::strip_sizes::*;
use crate::native::palette::Palette;
use crate::native::pill_layers::{as_path, cg, line_text, named, rect, round_stroke, rounded_path, set_text, shape};
use crate::native::settings_pages::model_layers::count;
use crate::native::settings_pages::page_layers::exit_red;
use crate::native::settings_pages::page_rows::{Action, PageRow};
use crate::native::settings_pages::page_sizes::{line_rects_of, quiet_rects_of, row_rect_of, title_x, LINE_H};
use crate::native::settings_pages::state_icons::{set_glyph, Glyph};
use crate::native::thread::column_parts::part_backing::{backing, lit_backing, Part};
use crate::native::thread::corner_menu::{CornerMenu, Hot};
use objc2::rc::Retained;
use objc2_app_kit::NSFont;
use objc2_quartz_core::{CALayer, CAShapeLayer, CATextLayer};

struct Item { group: Retained<CALayer>, bg: Retained<CAShapeLayer>, icon: Retained<CAShapeLayer>, arrow: Option<Retained<CAShapeLayer>>, label: Retained<CATextLayer>, action: Action, number: usize }

pub struct OneLayers {
    holder: Retained<CALayer>,
    title: Retained<CATextLayer>,
    back: Retained<CAShapeLayer>,
    /// The model's own icon in front of its name; hidden on the info page.
    icon: Retained<CAShapeLayer>,
    /// The rows, lines and words, apart from the title so they are rebuilt alone.
    content: Retained<CALayer>,
    items: Vec<Item>,
    lines: Vec<Retained<CALayer>>,
    quiet: Vec<Retained<CATextLayer>>,
    /// What the parts were built from: the rows, the title and the info lines.
    key: String,
    rows: Vec<PageRow>,
    scale: f64,
}

impl OneLayers {
    /// Builds the fixed parts inside `parent`, the strip's group; the rows come with the first draw.
    pub fn new(parent: &CALayer, scale: f64) -> OneLayers {
        let holder = CALayer::new();
        named(&holder, "one-model-page");
        parent.addSublayer(&holder);
        let title = line_text(&holder, &NSFont::systemFontOfSize_weight(NAME_PT, 0.4), scale, false);
        title.setFrame(rect(title_x(), (STRIP_H - DIVIDER_H - 18.0) / 2.0, BAR_W - title_x() - ROWS_X, 18.0));
        let back = round_stroke(&holder, 1.5);
        let icon = shape(&holder);
        icon.setLineWidth(0.0);
        let content = CALayer::new();
        holder.addSublayer(&content);
        OneLayers { holder, title, back, icon, content, items: Vec::new(), lines: Vec::new(), quiet: Vec::new(), key: String::new(), rows: Vec::new(), scale }
    }

    /// How many layers the page holds, its own holder included.
    pub fn part_count(&self) -> usize { count(&self.holder) }

    /// Takes the whole page off the strip.
    pub fn remove(&self) { self.holder.removeFromSuperlayer(); }

    /// Builds the rows of `rows` anew, dropping the ones there were.
    fn build(&mut self, rows: &[PageRow]) {
        let old: Vec<_> = unsafe { self.content.sublayers() }.map_or_else(Vec::new, |subs| subs.iter().collect());
        old.iter().for_each(|l| l.removeFromSuperlayer());
        let font = NSFont::systemFontOfSize_weight(NAME_PT, 0.0);
        let mut number = 0;
        self.items = rows.iter().filter_map(|row| {
            let PageRow::Item(action) = *row else { return None };
            let n = number;
            number += 1;
            let r = row_rect_of(rows, n)?;
            let group = CALayer::new();
            group.setFrame(rect(r.0, r.1, r.2, r.3));
            self.content.addSublayer(&group);
            let bg = shape(&group);
            bg.setLineWidth(0.0);
            bg.setPath(Some(as_path(&rounded_path(0.0, 0.0, r.2, r.3, [ROW_CORNER; 4]))));
            let icon = round_stroke(&group, 1.5);
            let label = line_text(&group, &font, self.scale, false);
            let left = BUTTON_PAD + ICON_W + ICON_GAP;
            label.setFrame(rect(left, (ROW_H - 18.0) / 2.0, r.2 - left - 2.0 * BUTTON_PAD, 18.0));
            set_text(&label, action.label());
            let arrow = (action == Action::GetInfo).then(|| round_stroke(&group, 1.5));
            Some(Item { group, bg, icon, arrow, label, action, number: n })
        }).collect();
        self.lines = line_rects_of(rows).into_iter().map(|l| {
            let line = CALayer::new();
            line.setFrame(rect(l.0, l.1, l.2, l.3));
            self.content.addSublayer(&line);
            line
        }).collect();
        let small = NSFont::systemFontOfSize_weight(HINT_PT, 0.0);
        self.quiet = quiet_rects_of(rows).into_iter().map(|q| {
            let text = line_text(&self.content, &small, self.scale, false);
            text.setFrame(rect(q.0 + BUTTON_PAD, q.1 + (q.3 - 16.0) / 2.0, q.2 - 2.0 * BUTTON_PAD, 16.0));
            text
        }).collect();
        self.rows = rows.to_vec();
    }

    /// Draws the page down to `full` points from the bar's top. A page that is folding away
    /// (`shown` false) keeps the rows it had, fading as the bar's lower edge covers them.
    pub fn render(&mut self, menu: &CornerMenu, p: &Palette, full: f64, shown: bool) {
        let lists = &menu.lists;
        if shown {
            let rows = lists.page_rows();
            let words: Vec<String> = (0..3).map(|i| lists.info_line(i)).collect();
            let key = format!("{:?}", (&rows, lists.page, lists.title(), &words));
            if key != self.key {
                if rows != self.rows { self.build(&rows); }
                set_text(&self.title, &lists.title());
                let x = title_x() + lists.title_icon_w();
                self.title.setFrame(rect(x, (STRIP_H - DIVIDER_H - 18.0) / 2.0, BAR_W - x - ROWS_X, 18.0));
                self.quiet.iter().zip(&words).for_each(|(t, w)| set_text(t, w));
                self.key = key;
            }
        }
        self.holder.setFrame(rect(0.0, 0.0, BAR_W, full));
        self.title.setHidden(!shown);
        self.back.setHidden(!shown);
        let icon = lists.title_icon().filter(|_| shown);
        self.icon.setHidden(icon.is_none());
        if let Some(icon) = icon { set_icon(&self.icon, icon, p, title_x(), (STRIP_H - DIVIDER_H) / 2.0); }
        self.title.setForegroundColor(Some(&cg(p.ink)));
        set_glyph(&self.back, Glyph::Back, &cg(p.muted), TITLE_X, (STRIP_H - DIVIDER_H) / 2.0);
        let (red, dimmed) = (exit_red(p), lists.remove_dimmed());
        for item in &self.items {
            let y = row_rect_of(&self.rows, item.number).map_or(0.0, |r| r.1);
            let dim = item.action == Action::Remove && dimmed;
            item.group.setOpacity(((full - y) / ROW_H).clamp(0.0, 1.0) as f32 * if dim { DIM_OPACITY } else { 1.0 });
            let lit = shown && !dim && menu.hot == Hot::Row(item.number);
            item.bg.setFillColor(Some(&cg(if lit { lit_backing(Part::MessageBar, p) } else { backing(Part::MessageBar, p) })));
            let (ink, icon, glyph) = if item.action == Action::Remove { (red.clone(), red.clone(), Glyph::Remove) } else { (cg(p.ink), cg(p.muted), Glyph::Info) };
            item.label.setForegroundColor(Some(&ink));
            set_glyph(&item.icon, glyph, &icon, BUTTON_PAD, ROW_H / 2.0);
            if let Some(arrow) = &item.arrow { set_glyph(arrow, Glyph::RowArrow, &cg(p.muted), BAR_W - 2.0 * ROWS_X - BUTTON_PAD - Glyph::RowArrow.size().0, ROW_H / 2.0); }
        }
        for line in &self.lines {
            line.setOpacity(((full - line.frame().origin.y) / LINE_H).clamp(0.0, 1.0) as f32);
            line.setBackgroundColor(Some(&cg(p.close_border)));
        }
        for (text, q) in self.quiet.iter().zip(quiet_rects_of(&self.rows)) {
            text.setOpacity(((full - q.1) / q.3).clamp(0.0, 1.0) as f32);
            text.setForegroundColor(Some(&cg(p.muted)));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native::model_strip::strip_layers::StripLayers;
    use crate::native::model_strip::strip_lists::{Open, Page};
    use crate::native::palette::{DARK, LIGHT};
    use crate::native::settings_pages::one_model::{fixtures::mixed, scene};

    #[test]
    fn the_parts_of_the_model_page_are_built_on_open_and_dropped_on_leave() {
        objc2::rc::autoreleasepool(|_| {
            let (mut strip, mut menu) = (StripLayers::new(&CALayer::new(), 2.0), CornerMenu::default());
            menu.lists.follow(mixed());
            let rest = strip.layer_count();
            menu.lists.toggle(Open::Menu);
            menu.lists.show_models_page();
            strip.render(&menu, &DARK, 50.0);
            let models = (strip.layer_count(), strip.page_parts());
            assert_eq!(models.0, rest + 1);
            for cycle in 0..4 {
                let p = if cycle % 2 == 0 { &DARK } else { &LIGHT };
                menu.lists.open_one(1);
                strip.render(&menu, p, 50.0);
                // The holder, the title, the back arrow, the model's icon and the rows' box; two row groups with their parts, and the line.
                assert_eq!((strip.layer_count(), strip.page_parts()), (rest + 1, Some(5 + (1 + 4) + (1 + 3) + 1)), "cycle {cycle}: built on open, in the place of the Models page");
                menu.lists.open_info();
                strip.render(&menu, p, 50.0);
                assert_eq!((strip.layer_count(), strip.page_parts()), (rest + 1, Some(5 + 3)), "cycle {cycle}: the info page holds the title, the arrow, the hidden icon and three lines");
                assert!(menu.lists.back() && menu.lists.back());
                strip.render(&menu, p, 50.0);
                assert_eq!((strip.layer_count(), strip.page_parts()), models, "cycle {cycle}: the Models page holds what it held before, and the page is dropped");
            }
            menu.close();
            strip.render(&menu, &DARK, 50.0);
            assert_eq!((strip.layer_count(), strip.page_parts()), (rest, None), "dropped on shut, no growth");
            // The scene the probe draws is the same page.
            scene(&mut menu.lists, true);
            assert_eq!(menu.lists.page, Page::Info);
        });
    }
}
