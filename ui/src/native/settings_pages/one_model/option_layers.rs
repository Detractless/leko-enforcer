//! Draws one model's page with Core Animation layers: the back arrow and the bold title (with the
//! model's own icon in front, in the icon's own color), the facts as quiet 12 pt lines (a label in
//! gray and its value, or a whole description line, then a thin line) in a clipped room that
//! scrolls, and a bar of pill buttons at the bottom that is always in view: the Hugging Face page,
//! Show in Finder, and Add (filled) or Remove (red), once each. The parts are built when a page
//! opens and dropped when it is left.

use crate::native::model_strip::models_icons::icon_art::set_icon;
use crate::native::model_strip::strip_layers::DIM_OPACITY;
use crate::native::model_strip::strip_sizes::*;
use crate::native::palette::Palette;
use crate::native::pill_layers::{as_path, cg, line_text, named, rect, round_stroke, rounded_path, set_text, shape};
use crate::native::settings_pages::model_layers::count;
use crate::native::settings_pages::page_layers::exit_red;
use crate::native::settings_pages::page_rows::{Action, PageRow};
use crate::native::settings_pages::page_sizes::{body_of, placed_of, title_x, PILL_PT};
use crate::native::settings_pages::state_icons::{set_glyph, Glyph};
use crate::native::thread::corner_menu::{CornerMenu, Hot};
use objc2::rc::Retained;
use objc2_app_kit::NSFont;
use objc2_quartz_core::{kCAAlignmentCenter, kCATruncationEnd, CALayer, CAShapeLayer, CATextLayer};

/// Where a fact's value starts, from the line's left edge; a label has the room before it.
const VALUE_X: f64 = 142.0;

/// A pill of the bottom bar: its group, outline and fill, its words and its number among the taps.
struct Pill { group: Retained<CALayer>, bg: Retained<CAShapeLayer>, label: Retained<CATextLayer>, action: Action, number: usize, y: f64, h: f64 }

/// A line of words of the scrolling facts: a label (none for a description line) and a value.
struct Words { label: Retained<CATextLayer>, value: Retained<CATextLayer>, y: f64, h: f64 }

pub struct OneLayers {
    holder: Retained<CALayer>,
    title: Retained<CATextLayer>,
    back: Retained<CAShapeLayer>,
    /// The model's own icon in front of its name; hidden on the info page.
    icon: Retained<CAShapeLayer>,
    /// The bar of pills stays where it is; the facts are in a clipped room and move inside it.
    fixed: Retained<CALayer>,
    view: Retained<CALayer>,
    content: Retained<CALayer>,
    pills: Vec<Pill>,
    lines: Vec<(Retained<CALayer>, f64)>,
    words: Vec<Words>,
    /// What the parts were built from: the rows, the title and the facts.
    key: String,
    rows: Vec<PageRow>,
    offset: f64,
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
        let view = CALayer::new();
        view.setMasksToBounds(true);
        holder.addSublayer(&view);
        let content = CALayer::new();
        view.addSublayer(&content);
        let fixed = CALayer::new();
        holder.addSublayer(&fixed);
        OneLayers { holder, title, back, icon, fixed, view, content, pills: Vec::new(), lines: Vec::new(), words: Vec::new(), key: String::new(), rows: Vec::new(), offset: 0.0, scale }
    }

    /// How many layers the page holds, its own holder included.
    pub fn part_count(&self) -> usize { count(&self.holder) }

    /// Takes the whole page off the strip.
    pub fn remove(&self) { self.holder.removeFromSuperlayer(); }

    /// Builds the rows of `rows` anew, dropping the ones there were.
    fn build(&mut self, rows: &[PageRow], facts: &[(String, String)]) {
        for parent in [&self.content, &self.fixed] {
            let old: Vec<_> = unsafe { parent.sublayers() }.map_or_else(Vec::new, |subs| subs.iter().collect());
            old.iter().for_each(|l| l.removeFromSuperlayer());
        }
        let (font, small) = (NSFont::systemFontOfSize_weight(PILL_PT, 0.2), NSFont::systemFontOfSize_weight(HINT_PT, 0.0));
        let (mut pills, mut lines, mut words, mut number) = (Vec::new(), Vec::new(), Vec::new(), 0);
        for (r, row, scrolls) in placed_of(rows) {
            match row {
                PageRow::Line => {
                    let line = CALayer::new();
                    line.setFrame(rect(r.0, r.1 + 4.0, r.2, 1.0));
                    self.content.addSublayer(&line);
                    lines.push((line, r.1 + 4.0));
                }
                PageRow::Text(i) | PageRow::Quiet(i) if scrolls => {
                    let (name, text) = facts.get(i as usize).cloned().unwrap_or_default();
                    let (label, value) = (line_text(&self.content, &small, self.scale, false), line_text(&self.content, &small, self.scale, false));
                    let (x, y, room) = (r.0 + BUTTON_PAD, r.1 + (r.3 - 16.0) / 2.0, r.2 - 2.0 * BUTTON_PAD);
                    let shift = if name.is_empty() { 0.0 } else { VALUE_X };
                    label.setFrame(rect(x, y, VALUE_X - 6.0, 16.0));
                    value.setFrame(rect(x + shift, y, room - shift, 16.0));
                    value.setTruncationMode(unsafe { kCATruncationEnd });
                    (set_text(&label, &name), set_text(&value, &text));
                    words.push(Words { label, value, y: r.1, h: r.3 });
                }
                PageRow::Button(action) => {
                    let group = CALayer::new();
                    group.setFrame(rect(r.0, r.1, r.2, r.3));
                    self.fixed.addSublayer(&group);
                    let bg = shape(&group);
                    bg.setLineWidth(1.0);
                    bg.setPath(Some(as_path(&rounded_path(0.5, 0.5, r.2 - 1.0, r.3 - 1.0, [r.3 / 2.0 - 0.5; 4]))));
                    let label = line_text(&group, &font, self.scale, false);
                    label.setFrame(rect(0.0, (r.3 - 18.0) / 2.0, r.2, 18.0));
                    label.setAlignmentMode(unsafe { kCAAlignmentCenter });
                    set_text(&label, action.label());
                    pills.push(Pill { group, bg, label, action, number, y: r.1, h: r.3 });
                    number += 1;
                }
                _ => {}
            }
        }
        (self.pills, self.lines, self.words) = (pills, lines, words);
        self.rows = rows.to_vec();
    }

    /// Draws the page down to `full` points from the bar's top. A page that is folding away
    /// (`shown` false) keeps the rows it had, fading as the bar's lower edge covers them.
    pub fn render(&mut self, menu: &CornerMenu, p: &Palette, full: f64, shown: bool) {
        let lists = &menu.lists;
        if shown {
            let rows = lists.page_rows();
            let facts = lists.fact_list();
            let key = format!("{:?}", (&rows, lists.page, lists.title(), &facts));
            if key != self.key {
                self.build(&rows, &facts);
                set_text(&self.title, &lists.title());
                let x = title_x() + lists.title_icon_w();
                self.title.setFrame(rect(x, (STRIP_H - DIVIDER_H - 18.0) / 2.0, BAR_W - x - ROWS_X, 18.0));
                self.key = key;
            }
            self.offset = lists.scroll;
        }
        self.holder.setFrame(rect(0.0, 0.0, BAR_W, full));
        self.fixed.setFrame(rect(0.0, 0.0, BAR_W, full));
        let (top, view_h) = body_of(&self.rows);
        self.view.setFrame(rect(0.0, top, BAR_W, view_h));
        self.content.setFrame(rect(0.0, -top - self.offset, BAR_W, top + view_h + self.offset));
        self.title.setHidden(!shown);
        self.back.setHidden(!shown);
        let icon = lists.title_icon().filter(|_| shown);
        self.icon.setHidden(icon.is_none());
        if let Some(icon) = icon { set_icon(&self.icon, icon, p, title_x(), (STRIP_H - DIVIDER_H) / 2.0); }
        self.title.setForegroundColor(Some(&cg(p.ink)));
        set_glyph(&self.back, Glyph::Back, &cg(p.muted), TITLE_X, (STRIP_H - DIVIDER_H) / 2.0);
        let (red, dimmed) = (exit_red(p), lists.remove_dimmed());
        // The pills: Add is filled, the others are outlined, Remove in red; a dimmed one does nothing.
        for pill in &self.pills {
            let dim = (pill.action == Action::Remove && dimmed) || pill.action.is_dim() || (pill.action == Action::Add && lists.one.adding.is_some());
            pill.group.setOpacity(((full - pill.y) / pill.h).clamp(0.0, 1.0) as f32 * if dim { DIM_OPACITY } else { 1.0 });
            let lit = shown && !dim && menu.hot == Hot::Row(pill.number);
            let (stroke, ink) = match pill.action { Action::Remove => (red.clone(), red.clone()), Action::Add => (cg(p.ink), cg(p.fill)), _ => (cg(p.close_border), cg(p.ink)) };
            let fill = if pill.action == Action::Add { Some(cg(p.ink)) } else if lit { Some(cg(p.hover)) } else { None };
            pill.bg.setFillColor(fill.as_deref());
            pill.bg.setStrokeColor(Some(&stroke));
            pill.label.setForegroundColor(Some(&ink));
        }
        for (line, y) in &self.lines {
            line.setOpacity(((full - (y - self.offset)) / 9.0).clamp(0.0, 1.0) as f32);
            line.setBackgroundColor(Some(&cg(p.close_border)));
        }
        for w in &self.words {
            let fade = ((full - (w.y - self.offset)) / w.h).clamp(0.0, 1.0) as f32;
            (w.label.setOpacity(fade), w.value.setOpacity(fade));
            w.label.setForegroundColor(Some(&cg(p.muted)));
            w.value.setForegroundColor(Some(&cg(p.ink)));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native::model_strip::strip_layers::StripLayers;
    use crate::native::model_strip::strip_lists::{Open, Page};
    use crate::native::palette::{DARK, LIGHT};
    use crate::native::model_strip::model_states::{About, Entry, State, Via};
    use crate::native::settings_pages::one_model::{fixtures::{mixed, models_page}, scene, Candidate};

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
                // The holder, the title, the back arrow, the model's icon, the facts' room (clipped, with its content) and the bar; a label and a value for each of five facts and one Remove pill (group, outline, words).
                assert_eq!((strip.layer_count(), strip.page_parts()), (rest + 1, Some(7 + 2 * 5 + 3)), "cycle {cycle}: built on open, in the place of the Models page");
                assert!(menu.lists.back());
                strip.render(&menu, p, 50.0);
                assert_eq!((strip.layer_count(), strip.page_parts()), models, "cycle {cycle}: the Models page holds what it held before, and the page is dropped");
            }
            menu.close();
            strip.render(&menu, &DARK, 50.0);
            assert_eq!((strip.layer_count(), strip.page_parts()), (rest, None), "dropped on shut, no growth");
            // The scene the probe draws is the same page.
            scene(&mut menu.lists);
            assert_eq!(menu.lists.page, Page::One);
        });
    }

    fn items(lists: &crate::native::model_strip::strip_lists::StripLists) -> Vec<Action> {
        lists.page_rows().into_iter().filter_map(|r| if let PageRow::Button(a) = r { Some(a) } else { None }).collect()
    }

    fn found(block: u8) -> Candidate {
        let about = About { repo: "a/B-GGUF".into(), maker: "A".into(), bytes: 5_000_000, ..Default::default() };
        Candidate { entry: Entry { id: "a/B-GGUF".into(), name: "B".into(), device: true, state: State::Missing, via: Via::Nothing, about }, words: "{\"kind\":\"hub\"}".into(), block }
    }

    #[test]
    fn the_same_page_adds_a_new_model_and_removes_an_added_one() {
        // A tap on Add starts the helper: take the stand-in's place, so no other test's helper answers into this one.
        let _one = crate::native::settings_pages::add_model::form::form_send::ONE_AT_A_TIME.lock().unwrap_or_else(|p| p.into_inner());
        crate::native::settings_pages::add_model::form::form_send::use_helper(Some(std::path::PathBuf::from("/nonexistent/leko-model-ask")));
        objc2::rc::autoreleasepool(|_| {
            // A model found in Browse has Add and no Remove; an added one has Remove and no Add; each shows once.
            let mut c = models_page(mixed());
            c.thread.menu.lists.open_candidate(found(0));
            assert_eq!(items(&c.thread.menu.lists), [Action::OpenPage, Action::Add]);
            assert_eq!((c.thread.menu.lists.page, c.thread.menu.lists.title().as_str()), (Page::One, "B"));
            let (mut strip, mut menu) = (StripLayers::new(&CALayer::new(), 2.0), CornerMenu::default());
            menu.lists = c.thread.menu.lists.clone();
            strip.render(&menu, &DARK, 200.0);
            let candidate_parts = strip.page_parts();
            // The first tap on Add starts one add; a second tap starts nothing more.
            c.menu_row(1, 10.0);
            let run = c.thread.menu.lists.one.adding;
            assert!(run.is_some());
            c.menu_row(1, 11.0);
            assert_eq!(c.thread.menu.lists.one.adding, run, "a second Add starts nothing");
            assert!(c.take_posts().is_empty(), "the add word goes to the helper, not the voice");
            // A model too big or not addable here shows a dimmed note in the place of Add.
            for (block, label) in [(3, "Too big for this Mac"), (4, "Can't be added here")] {
                c.thread.menu.lists.open_candidate(found(block));
                assert_eq!(items(&c.thread.menu.lists), [Action::OpenPage, Action::Note(block)]);
                assert_eq!(Action::Note(block).label(), label);
                assert!(Action::Note(block).is_dim());
                c.menu_row(1, 12.0);
                assert_eq!(c.thread.menu.lists.one.adding, None, "{label}: a tap starts nothing");
            }
            // An added model has Remove, right-click and the page agree, and Instant has none.
            let mut c = models_page(mixed());
            assert!(c.thread.menu.lists.open_one(1));
            assert_eq!(items(&c.thread.menu.lists), [Action::Remove]);
            c.thread.menu.lists.show_models_page();
            assert!(c.thread.menu.lists.open_one(0));
            assert!(items(&c.thread.menu.lists).is_empty(), "Instant cannot be removed");
            assert!(candidate_parts.is_some_and(|n| n > 5));
        });
    }
}
