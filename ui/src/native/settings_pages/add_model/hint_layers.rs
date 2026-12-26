//! The faint hint of each empty form row and the folder mark of the File row. A hint is drawn by
//! the row itself, in the grey of the other hints, starting where typed words start (after the
//! row's name) and cut with dots before the row's right end (before the folder mark in the File
//! row). The row that has its text box draws none: the box shows its own.

use super::form::folder_mark::zone_start;
use super::form::form_lines::RowHint;
use crate::native::model_strip::strip_sizes::{name_width, BUTTON_PAD, ROW_H};
use crate::native::palette::Palette;
use crate::native::pill_layers::{cg, line_text, named, rect, round_stroke, set_text};
use crate::native::settings_pages::model_rows::fit_name;
use crate::native::settings_pages::state_icons::{set_glyph, Glyph, ICON_BOX};
use objc2::rc::Retained;
use objc2_app_kit::NSFont;
use objc2_quartz_core::{CALayer, CAShapeLayer, CATextLayer};

/// The gap between a row's name and where its words (or its box) start.
pub const NAME_GAP: f64 = 8.0;
/// The name of the folder mark's layer.
pub const MARK_NAME: &str = "folder-mark";

/// Where a row's words start, counted from the row's left: after its name.
pub fn hint_x(title: &str) -> f64 { BUTTON_PAD + name_width(title) + NAME_GAP }

/// The room of a hint in a row `row_w` wide: up to the row's right end, or the folder mark's zone.
pub fn hint_room(row_w: f64, title: &str, file: bool) -> f64 {
    let end = if file { zone_start(row_w) } else { row_w - BUTTON_PAD };
    (end - hint_x(title)).max(1.0)
}

/// The hint and the folder mark of one form row.
pub struct RowParts { hint: Retained<CATextLayer>, mark: Option<Retained<CAShapeLayer>>, row_w: f64 }

impl RowParts {
    /// Builds the parts of a row inside `group`, the row's layer, `row_w` wide.
    pub fn new(group: &CALayer, scale: f64, font: &NSFont, fact: &RowHint, row_w: f64) -> RowParts {
        let hint = line_text(group, font, scale, false);
        let room = hint_room(row_w, fact.title, fact.file);
        hint.setFrame(rect(hint_x(fact.title), (ROW_H - 18.0) / 2.0, room, 18.0));
        set_text(&hint, &fit_name(fact.hint, room));
        let mark = fact.file.then(|| {
            let mark = round_stroke(group, 1.5);
            named(&mark, MARK_NAME);
            mark
        });
        RowParts { hint, mark, row_w }
    }

    /// Colors the parts: the hint and the mark in the muted grey.
    pub fn paint(&self, p: &Palette) {
        self.hint.setForegroundColor(Some(&cg(p.muted)));
        if let Some(mark) = &self.mark { set_glyph(mark, Glyph::Folder, &cg(p.muted), self.row_w - BUTTON_PAD - ICON_BOX, ROW_H / 2.0); }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native::model_strip::strip_layers::StripLayers;
    use crate::native::model_strip::strip_lists::{Open, StripLists};
    use crate::native::palette::{DARK, LIGHT};
    use crate::native::settings_pages::add_model::form::{folder_mark::MARK_ROOM, form_fields::Way};
    use crate::native::settings_pages::one_model::fixtures::mixed;
    use crate::native::settings_pages::state_icons::ICON_BOX;
    use crate::native::model_strip::strip_sizes::ICON_GAP;
    use crate::native::thread::corner_menu::CornerMenu;
    use objc2_core_graphics::CGColor;

    fn rgba(c: Option<Retained<CGColor>>) -> [f64; 4] {
        let c = c.expect("a color");
        let all = unsafe { std::slice::from_raw_parts(CGColor::components(Some(&c)), CGColor::number_of_components(Some(&c))) };
        [all[0], all[1], all[2], all[all.len() - 1]]
    }

    fn text_of(t: &CATextLayer) -> Option<String> { t.string().and_then(|s| s.downcast::<objc2_foundation::NSString>().ok()).map(|s| s.to_string()) }

    /// Every text layer under `layer` with its words, its left edge in its row and its color.
    fn texts(layer: &CALayer, out: &mut Vec<(String, f64, f64, [f64; 4])>) {
        for sub in unsafe { layer.sublayers() }.into_iter().flat_map(|s| s.iter().collect::<Vec<_>>()) {
            texts(&sub, out);
            if let Ok(t) = sub.downcast::<CATextLayer>() {
                if let Some(words) = text_of(&t) { out.push((words, t.frame().origin.x, t.frame().size.width, rgba(t.foregroundColor()))); }
            }
        }
    }

    fn marks(layer: &CALayer) -> usize {
        let own = layer.name().is_some_and(|n| n.to_string() == MARK_NAME) as usize;
        own + unsafe { layer.sublayers() }.map_or(0, |s| s.iter().map(|l| marks(&l)).sum())
    }

    /// The Add model page's form `way`, with `boxed` as the form's box flag, drawn in look `p`.
    fn drawn(way: Way, boxed: bool, p: &'static Palette) -> (Vec<(String, f64, f64, [f64; 4])>, usize) {
        let mut lists = StripLists::default();
        lists.follow(mixed());
        lists.toggle(Open::Menu);
        lists.show_models_page();
        lists.show_add_page();
        lists.open_form(way);
        let form = lists.form.as_mut().expect("the form is open");
        if boxed { form.tap(0); form.boxed = true; }
        let (card, mut menu) = (CALayer::new(), CornerMenu::default());
        let mut strip = StripLayers::new(&card, 2.0);
        menu.lists = lists;
        strip.render(&menu, p, 300.0);
        let mut found = Vec::new();
        texts(&card, &mut found);
        (found, marks(&card))
    }

    #[test]
    fn an_empty_row_draws_its_hint_in_grey_after_its_name_and_never_under_a_box() {
        assert_eq!(MARK_ROOM, ICON_BOX + ICON_GAP, "the room kept for the mark is its box and its gap");
        objc2::rc::autoreleasepool(|_| {
            for (look, p) in [("light", &LIGHT), ("dark", &DARK)] {
                let grey = [p.muted.level, p.muted.level, p.muted.level, p.muted.alpha];
                let ink = [p.ink.level, p.ink.level, p.ink.level, p.ink.alpha];
                // The command-line tool form at rest: both rows show their hint, in grey, after the row's name.
                let (found, folders) = drawn(Way::Tool, false, p);
                let hint = |words: &str| found.iter().filter(|t| t.0 == words).collect::<Vec<_>>();
                for (title, words) in [("Name", "shown in your list"), ("Command", "as you type it in Terminal")] {
                    let seen = hint(words);
                    assert_eq!(seen.len(), 1, "{look}: the hint of {title} is drawn once");
                    assert_eq!((seen[0].1, seen[0].3), (hint_x(title), grey), "{look}: {title}: grey, starting after the name");
                    assert!(seen[0].3 != ink, "{look}: not the black of typed words");
                }
                assert_eq!(folders, 0, "{look}: the tool form has no folder mark");
                // A row with its text box draws no hint (the box shows its own); the other row still does.
                let (under_box, _) = drawn(Way::Tool, true, p);
                assert!(!under_box.iter().any(|t| t.0 == "shown in your list"), "{look}: no hint under the box");
                assert_eq!(under_box.iter().filter(|t| t.0 == "as you type it in Terminal").count(), 1, "{look}: the other row keeps its hint");
                // The File row: its hint ends before the folder mark, and the mark is drawn once.
                let (found, folders) = drawn(Way::File, false, p);
                let file = found.iter().find(|t| t.0 == "path to a .gguf file").expect("the File row's hint");
                assert_eq!((file.1, file.3, folders), (hint_x("File"), grey, 1), "{look}");
                assert!(file.1 + file.2 <= zone_start(338.0), "{look}: it ends before the folder mark");
                let (under_box, folders) = drawn(Way::File, true, p);
                assert!(!under_box.iter().any(|t| t.0 == "path to a .gguf file") && folders == 1, "{look}: no hint under the box, the mark stays");
                // The Key form: Model name shows its hint, the Key row none.
                let (found, _) = drawn(Way::Key, false, p);
                assert!(found.iter().any(|t| t.0 == "as the service names it") && !found.iter().any(|t| t.0 == "Key" && t.2 < 1.0));
            }
        });
    }

    #[test]
    fn a_hint_wider_than_its_room_ends_in_dots_before_the_row_end_or_the_mark() {
        objc2::rc::autoreleasepool(|_| {
            let font = NSFont::systemFontOfSize_weight(crate::native::model_strip::strip_sizes::NAME_PT, 0.0);
            for file in [false, true] {
                let group = CALayer::new();
                let fact = RowHint { title: if file { "File" } else { "Name" }, hint: "a made-up hint that is far too long to fit in the room of one row of the form", file };
                let parts = RowParts::new(&group, 2.0, &font, &fact, 338.0);
                let mut found = Vec::new();
                texts(&group, &mut found);
                let (words, x, w, _) = found.pop().expect("the hint layer");
                assert!(words.ends_with("...") && name_width(&words) <= w, "{words}");
                let end = x + w;
                assert!(end <= if file { zone_start(338.0) } else { 338.0 - BUTTON_PAD } + 1e-9, "file {file}: the hint ends in time ({end})");
                parts.paint(&LIGHT);
                assert_eq!(marks(&group), usize::from(file));
            }
        });
    }
}
