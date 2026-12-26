//! Draws the Models page with Core Animation layers: the back arrow and the bold title, then one
//! row per model with its icon, its name and its one mark (a switch, the download icon or the
//! connect icon). The rows sit in a clipped room that is at most 8 rows tall and move up and down
//! inside it as the page scrolls; the title does not move. Every color is neutral gray but the
//! Claude and Gemini icons. The parts are built when the page opens and dropped when it shuts.

use super::add_model::form::form_lines::RowHint;
use super::add_model::hint_layers::RowParts;
use super::add_model::{add_layers::RowExtra, add_pill, fetch_state::side_text};
use super::model_rows::{entry_of, fit_name, hint_room, icon_of, label_room, label_x, mark_of, Mark};
use super::page_rows::{Action, PageRow};
use super::page_sizes::{form_pill, line_rects_of, row_rect_of, title_x, view_h_of, LINE_H};
use super::state_icons::{set_glyph, Glyph, ICON_BOX};
use super::browse_models::browse_layers::BrowseLayers;
use super::one_model::option_layers::OneLayers;
use super::page_layers::PageLayers;
use crate::native::model_strip::model_states::ModelChoice;
use crate::native::model_strip::models_icons::icon_art::set_icon;
use crate::native::model_strip::strip_layers::DIM_OPACITY;
use crate::native::model_strip::strip_lists::Page;
use crate::native::model_strip::strip_sizes::*;
use crate::native::palette::{Gray, Palette};
use crate::native::pill_layers::{as_path, cg, line_text, named, rect, round_stroke, rounded_path, set_text, shape};
use crate::native::thread::column_parts::part_backing::{backing, lit_backing, Part};
use crate::native::thread::corner_menu::{CornerMenu, Hot};
use objc2::rc::Retained;
use objc2_app_kit::NSFont;
use objc2_quartz_core::{kCAAlignmentCenter, CALayer, CAShapeLayer, CATextLayer};

/// The parts of whichever page is open: Settings or Models, never both. Each is built when its page
/// opens and dropped when the page shuts or the other one takes its place.
#[derive(Default)]
pub struct Pages { settings: Option<PageLayers>, models: Option<ModelLayers>, one: Option<OneLayers>, browse: Option<BrowseLayers> }

impl Pages {
    /// Draws the page the lists name. A page that is folding away (`shown` false) keeps the page it had.
    pub fn render(&mut self, parent: &CALayer, scale: f64, menu: &CornerMenu, p: &Palette, full: f64, shown: bool) {
        let one = if shown { menu.lists.page == Page::One } else { self.one.is_some() };
        let browse = if shown { menu.lists.page == Page::Browse } else { self.browse.is_some() };
        let models = if shown { menu.lists.page != Page::Settings && !one && !browse } else { self.models.is_some() };
        if !models { if let Some(page) = self.models.take() { page.remove(); } }
        if !one { if let Some(page) = self.one.take() { page.remove(); } }
        if !browse { if let Some(page) = self.browse.take() { page.remove(); } }
        if models || one || browse { if let Some(page) = self.settings.take() { page.remove(); } }
        if browse { self.browse.get_or_insert_with(|| BrowseLayers::new(parent, scale)).render(menu, p, full, shown); }
        else if one { self.one.get_or_insert_with(|| OneLayers::new(parent, scale)).render(menu, p, full, shown); }
        else if models { self.models.get_or_insert_with(|| ModelLayers::new(parent, scale)).render(menu, p, full, shown); }
        else { self.settings.get_or_insert_with(|| PageLayers::new(parent, scale)).render(menu, p, full, shown); }
    }

    /// Takes every page's parts off the strip.
    pub fn drop_all(&mut self) {
        if let Some(page) = self.settings.take() { page.remove(); }
        if let Some(page) = self.models.take() { page.remove(); }
        if let Some(page) = self.one.take() { page.remove(); }
        if let Some(page) = self.browse.take() { page.remove(); }
    }

    /// How many layers the open page holds, or none when no page is open.
    pub fn part_count(&self) -> Option<usize> {
        self.settings.as_ref().map(PageLayers::part_count).or_else(|| self.models.as_ref().map(ModelLayers::part_count)).or_else(|| self.one.as_ref().map(OneLayers::part_count)).or_else(|| self.browse.as_ref().map(BrowseLayers::part_count))
    }

    pub fn models_open(&self) -> bool { self.models.is_some() }
}

enum MarkLayer { Switch(Retained<CAShapeLayer>), Glyph(Retained<CAShapeLayer>, Glyph), None }

struct Item {
    group: Retained<CALayer>,
    bg: Retained<CAShapeLayer>,
    icon: Option<Retained<CAShapeLayer>>,
    label: Retained<CATextLayer>,
    /// On a form's bar: the state line at the left, with the "Add" pill (`bg` and `label`) at the right.
    state: Option<Retained<CATextLayer>>,
    mark: MarkLayer,
    /// The ring and the words beside the mark, on the rows a download can touch.
    extra: Option<RowExtra>,
    /// The words last drawn beside the mark; the name is cut again when they change.
    side: String,
    action: Action,
    /// On a form row: its hint and, in the File row, the folder mark.
    parts: Option<RowParts>,
    /// The row's place among the tappable rows, which is its number for the lit row.
    number: usize,
}

pub struct ModelLayers {
    holder: Retained<CALayer>,
    title: Retained<CATextLayer>,
    back: Retained<CAShapeLayer>,
    view: Retained<CALayer>,
    content: Retained<CALayer>,
    items: Vec<Item>,
    lines: Vec<Retained<CALayer>>,
    /// What the parts were built from, and what the last drawing showed.
    key: String,
    rows: Vec<PageRow>,
    choice: ModelChoice,
    offset: f64,
    scale: f64,
    /// The form row that is the Add button, and whether it can be pressed now.
    send: Option<usize>,
    ready: bool,
}


/// Every layer under `layer`, itself included.
pub(super) fn count(layer: &CALayer) -> usize { 1 + unsafe { layer.sublayers() }.map_or(0, |s| s.iter().map(|l| count(&l)).sum()) }

impl ModelLayers {
    /// Builds the fixed parts inside `parent`, the strip's group; the rows come with the first draw.
    pub fn new(parent: &CALayer, scale: f64) -> ModelLayers {
        let holder = CALayer::new();
        named(&holder, "models-page");
        parent.addSublayer(&holder);
        let title = line_text(&holder, &NSFont::systemFontOfSize_weight(NAME_PT, 0.4), scale, false);
        (set_text(&title, "Models"), title.setFrame(rect(title_x(), (STRIP_H - DIVIDER_H - 18.0) / 2.0, BAR_W - title_x() - ROWS_X, 18.0)));
        let back = round_stroke(&holder, 1.5);
        let view = CALayer::new();
        view.setMasksToBounds(true);
        holder.addSublayer(&view);
        let content = CALayer::new();
        view.addSublayer(&content);
        ModelLayers { holder, title, back, view, content, items: Vec::new(), lines: Vec::new(), key: String::new(), rows: Vec::new(), choice: ModelChoice::default(), offset: 0.0, scale, send: None, ready: false }
    }

    /// How many layers the page holds, its own holder included.
    pub fn part_count(&self) -> usize { count(&self.holder) }

    /// Takes the whole page off the strip.
    pub fn remove(&self) { self.holder.removeFromSuperlayer(); }

    /// The title word's and the back arrow's frames, for the tests that compare the pages.
    #[cfg(test)]
    pub(super) fn top_frames(&self) -> (objc2_core_foundation::CGRect, objc2_core_foundation::CGRect) { (self.title.frame(), self.back.frame()) }

    /// Builds the rows of `rows` anew, dropping the ones there were.
    fn build(&mut self, rows: &[PageRow], choice: &ModelChoice, form: &[String], hints: &[RowHint], ready: bool) {
        let old: Vec<_> = unsafe { self.content.sublayers() }.map_or_else(Vec::new, |subs| subs.iter().collect());
        old.iter().for_each(|l| l.removeFromSuperlayer());
        let font = NSFont::systemFontOfSize_weight(NAME_PT, 0.0);
        let pill_font = add_pill::word_font();
        let mut number = 0;
        self.send = rows.iter().filter_map(|r| if let PageRow::Item(Action::FormRow(i)) = r { Some(*i) } else { None }).max();
        self.ready = ready;
        let send = self.send;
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
            let button = matches!(action, Action::FormRow(i) if Some(i) == send);
            let pill = form_pill(r.2);
            if button { add_pill::shape_outline(&bg, pill); } else { bg.setPath(Some(as_path(&rounded_path(0.0, 0.0, r.2, r.3, [ROW_CORNER; 4])))); }
            let entry = entry_of(choice, action);
            let icon = entry.as_ref().and_then(icon_of).map(|_| { let s = shape(&group); s.setLineWidth(0.0); s });
            let label = line_text(&group, if button { &pill_font } else { &font }, self.scale, false);
            let state = button.then(|| {
                let (line, room) = (line_text(&group, &font, self.scale, false), pill.0 - 2.0 * BUTTON_PAD);
                line.setFrame(rect(BUTTON_PAD, (ROW_H - 18.0) / 2.0, room, 18.0));
                let words = form.last().filter(|l| *l != super::add_model::form::form_lines::ADD).map_or(String::new(), |l| fit_name(l, room));
                set_text(&line, &words);
                line
            });
            let plus = action == Action::AddModel;
            let (x, room) = entry.as_ref().map_or((if plus { BUTTON_PAD + ICON_BOX + ICON_GAP } else { BUTTON_PAD }, r.2 - 2.0 * BUTTON_PAD), |e| (label_x(e), label_room(e)));
            if button {
                label.setFrame(rect(pill.0, pill.1 + (pill.3 - 18.0) / 2.0, pill.2, 18.0));
                label.setAlignmentMode(unsafe { kCAAlignmentCenter });
            } else {
                label.setFrame(rect(x, (ROW_H - 18.0) / 2.0, room, 18.0));
            }
            let words = if button { Action::Add.label().to_string() } else if let Action::FormRow(i) = action { form.get(i).cloned().unwrap_or_default() } else { action.label().to_string() };
            set_text(&label, &entry.as_ref().map_or(words, |e| fit_name(&e.name, room)));
            let kind = entry.as_ref().map(|e| mark_of(choice, e));
            let extra = matches!(kind, Some(Mark::Download | Mark::Ring(_))).then(|| RowExtra::new(&group, self.scale));
            let mark = match kind {
                _ if plus => MarkLayer::Glyph(round_stroke(&group, 1.5), Glyph::Plus),
                Some(Mark::Ring(_)) => MarkLayer::None,
                Some(Mark::Switch(_)) => {
                    let (sw, s) = (shape(&group), switch_rect());
                    (sw.setLineWidth(0.0), sw.setCornerRadius(SWITCH_H / 2.0), sw.setFrame(rect(s.0, s.1, s.2, s.3)));
                    MarkLayer::Switch(sw)
                }
                Some(Mark::Download) => MarkLayer::Glyph(round_stroke(&group, 1.5), Glyph::Download),
                Some(Mark::Connect) => MarkLayer::Glyph(round_stroke(&group, 1.5), Glyph::Connect),
                None => MarkLayer::None,
            };
            let parts = match action {
                Action::FormRow(i) if !button => hints.get(i).filter(|h| !h.hint.is_empty() || h.file).map(|h| RowParts::new(&group, self.scale, &font, h, r.2)),
                _ => None,
            };
            Some(Item { group, bg, icon, label, state, mark, extra, side: String::new(), action, parts, number: n })
        }).collect();
        self.lines = line_rects_of(rows).into_iter().map(|l| {
            let line = CALayer::new();
            line.setFrame(rect(l.0, l.1, l.2, l.3));
            self.content.addSublayer(&line);
            line
        }).collect();
        self.rows = rows.to_vec();
    }

    /// Draws the page down to `full` points from the bar's top. A page that is folding away
    /// (`shown` false) keeps the rows it had, fading as the bar's lower edge covers them.
    pub fn render(&mut self, menu: &CornerMenu, p: &Palette, full: f64, shown: bool) {
        if shown {
            let (rows, choice) = (menu.lists.page_rows(), menu.lists.choice());
            let rings: Vec<bool> = choice.entries().iter().map(|e| matches!(mark_of(choice, e), Mark::Ring(_))).collect();
            let form = menu.lists.form_lines();
            let (ready, hints) = (menu.lists.form_ready(), menu.lists.form_hints());
            let key = format!("{:?}", (&rows, &form, &hints, ready, choice.entries().iter().map(|e| (&e.id, &e.name, e.state)).collect::<Vec<_>>(), choice.unreadable, &choice.add_models, rings, menu.lists.page));
            if key != self.key {
                self.build(&rows, choice, &form, &hints, ready);
                set_text(&self.title, menu.lists.page_title());
                self.key = key;
            }
            (self.choice, self.offset) = (choice.clone(), menu.lists.scroll);
        }
        // In a bar still wider than this page (the glide back from a wide page) it keeps its own place.
        self.holder.setFrame(rect(menu.page_shift(BAR_W), 0.0, BAR_W, full));
        let (top, view_h) = (STRIP_H + LIST_PAD, view_h_of(&self.rows));
        self.view.setFrame(rect(0.0, top, BAR_W, view_h));
        self.content.setFrame(rect(0.0, -top - self.offset, BAR_W, top + view_h + self.offset));
        self.title.setHidden(!shown);
        self.back.setHidden(!shown);
        self.title.setForegroundColor(Some(&cg(p.ink)));
        set_glyph(&self.back, Glyph::Back, &cg(p.muted), TITLE_X, (STRIP_H - DIVIDER_H) / 2.0);
        let solid = |level| cg(Gray { level, alpha: 1.0 });
        for item in &mut self.items {
            let y = row_rect_of(&self.rows, item.number).map_or(0.0, |r| r.1 - self.offset);
            let dim = item.action.is_dim();
            item.group.setOpacity(((full - y) / ROW_H).clamp(0.0, 1.0) as f32 * if dim { DIM_OPACITY } else { 1.0 });
            let lit = shown && !dim && menu.hot == Hot::Row(item.number);
            let button = matches!(item.action, Action::FormRow(i) if Some(i) == self.send);
            if button {
                // The form's Add is the model page's Add pill, faded while a row is empty.
                add_pill::paint(&item.bg, &item.label, p, self.ready);            } else {
                item.bg.setFillColor(Some(&cg(if lit { lit_backing(Part::MessageBar, p) } else { backing(Part::MessageBar, p) })));
                item.label.setForegroundColor(Some(&cg(p.ink)));
            }
            if let Some(line) = &item.state { line.setForegroundColor(Some(&cg(p.muted))); }
            if let Some(parts) = &item.parts { parts.paint(p); }
            let entry = entry_of(&self.choice, item.action);
            if let (Some(layer), Some(icon)) = (&item.icon, entry.as_ref().and_then(icon_of)) { set_icon(layer, icon, p, BUTTON_PAD, ROW_H / 2.0); }
            match &item.mark {
                MarkLayer::Switch(sw) => {
                    let on = entry.as_ref().is_some_and(|e| mark_of(&self.choice, e) == Mark::Switch(true));
                    let (track, knob) = switch_grays(on, p.ink.level, backing(Part::MessageBar, p).level);
                    (sw.setBackgroundColor(Some(&solid(track))), sw.setFillColor(Some(&solid(knob))));
                    sw.setPath(Some(as_path(&rounded_path(knob_x(on), 2.0, KNOB, KNOB, [KNOB / 2.0; 4]))));
                }
                MarkLayer::Glyph(layer, glyph) => {
                    let x = if *glyph == Glyph::Plus { BUTTON_PAD } else { switch_rect().0 + SWITCH_W - ICON_BOX };
                    set_glyph(layer, *glyph, &cg(p.muted), x, ROW_H / 2.0);
                }
                MarkLayer::None => {}
            }
            if let Some(extra) = &item.extra {
                let side = side_text(&self.choice, item.action);
                let ring = if let Some(Mark::Ring(v)) = entry.as_ref().map(|e| mark_of(&self.choice, e)) { Some(v) } else { None };
                extra.set(&side, ring, p, switch_rect().0 + SWITCH_W - ICON_BOX);
                if let (Some(e), true) = (&entry, side != item.side) {
                    let room = if side.is_empty() { label_room(e) } else { hint_room(e, &side) };
                    (item.label.setFrame(rect(label_x(e), (ROW_H - 18.0) / 2.0, room, 18.0)), set_text(&item.label, &fit_name(&e.name, room)));
                    item.side = side;
                }
            }
        }
        for line in &self.lines {
            line.setOpacity(((full - (line.frame().origin.y - self.offset)) / LINE_H).clamp(0.0, 1.0) as f32);
            line.setBackgroundColor(Some(&cg(p.close_border)));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// AC-011: the title has the room of the whole bar, and the last form row is a pill Add button.
    #[test]
    fn the_add_page_has_a_whole_title_and_a_real_add_button() {
        let mut page = ModelLayers::new(&CALayer::new(), 2.0);
        let title = page.title.frame();
        assert_eq!(title.size.width, BAR_W - title_x() - ROWS_X, "Command-line tool fits whole");
        assert!(title.size.width > 200.0);
        let rows = [PageRow::Item(Action::FormRow(0)), PageRow::Item(Action::FormRow(1))];
        page.build(&rows, &ModelChoice::default(), &["Name".to_string(), "Add".to_string()], &[], true);
        assert!(page.ready && page.send == Some(1), "the last row is the button and it can be pressed");
        let (field, button) = (page.items[0].label.frame(), page.items[1].label.frame());
        let pill = form_pill(row_rect_of(&rows, 1).unwrap().2);
        assert_eq!((button.origin.x, button.size.width), (pill.0, pill.2), "the button is the pill, not the whole row");
        assert!(field.size.width > pill.2, "a field row keeps its full room");
        assert!(pill.2 > 0.0 && pill.3 / 2.0 <= ROW_H / 2.0, "round ends");
        let state = page.items[1].state.as_ref().map(|s| s.frame());
        assert!(state.is_some_and(|s| s.origin.x + s.size.width <= pill.0), "the state line ends before the pill");
        page.build(&rows, &ModelChoice::default(), &["Name".to_string(), "Checking".to_string()], &[], false);
        assert!(!page.ready, "the button is quiet while it cannot be pressed");
    }
}
