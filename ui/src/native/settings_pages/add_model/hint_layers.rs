//! The folder mark of the File row. No row draws a hint: the only grey hint is the placeholder of
//! the real text box in the row that has the cursor.

use crate::native::model_strip::strip_sizes::{BUTTON_PAD, ROW_H};
use crate::native::palette::Palette;
use crate::native::pill_layers::{cg, named, round_stroke};
use crate::native::settings_pages::state_icons::{set_glyph, Glyph, ICON_BOX};
use objc2::rc::Retained;
use objc2_quartz_core::{CALayer, CAShapeLayer};

/// The name of the folder mark's layer.
pub const MARK_NAME: &str = "folder-mark";

/// The folder mark of the File row.
pub struct RowParts { mark: Retained<CAShapeLayer>, row_w: f64 }

impl RowParts {
    /// Builds the folder mark inside `group`, the row's layer, `row_w` wide.
    pub fn new(group: &CALayer, row_w: f64) -> RowParts {
        let mark = round_stroke(group, 1.5);
        named(&mark, MARK_NAME);
        RowParts { mark, row_w }
    }

    /// Colors the mark in the muted grey.
    pub fn paint(&self, p: &Palette) {
        set_glyph(&self.mark, Glyph::Folder, &cg(p.muted), self.row_w - BUTTON_PAD - ICON_BOX, ROW_H / 2.0);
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
    use objc2_quartz_core::CATextLayer;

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
    fn no_hint_is_drawn_outside_the_box_and_every_row_name_ends_in_a_colon() {
        assert_eq!(MARK_ROOM, ICON_BOX + ICON_GAP, "the room kept for the mark is its box and its gap");
        let hints = ["as the service names it", "https://...", "shown in your list", "as you type it in Terminal", "name or link", "path to a .gguf file", "paste your key"];
        objc2::rc::autoreleasepool(|_| {
            for (look, p) in [("light", &LIGHT), ("dark", &DARK)] {
                for way in [Way::Key, Way::Tool, Way::Hub, Way::File] {
                    for boxed in [false, true] {
                        let (found, folders) = drawn(way, boxed, p);
                        assert!(!found.iter().any(|t| hints.contains(&t.0.as_str())), "{look} {way:?} boxed {boxed}: a hint is drawn: {found:?}");
                        assert_eq!(folders, usize::from(way == Way::File), "{look} {way:?}: the folder mark stays in the File form only");
                        let name = |w: &str| found.iter().any(|t| t.0 == w);
                        match way {
                            Way::Tool => assert!(name("Name:") && name("Command:"), "{look}: {found:?}"),
                            Way::File => assert!(name("File:"), "{look}: {found:?}"),
                            Way::Hub => assert!(name("Hugging Face:"), "{look}: {found:?}"),
                            Way::Key => assert!(name("Model name:") && name("Key:"), "{look}: {found:?}"),
                        }
                    }
                }
            }
        });
    }

    #[test]
    fn the_folder_mark_is_the_only_part_a_row_builds_and_it_adds_no_words() {
        objc2::rc::autoreleasepool(|_| {
            let group = CALayer::new();
            let parts = RowParts::new(&group, 338.0);
            let mut found = Vec::new();
            texts(&group, &mut found);
            assert!(found.is_empty(), "no words are drawn by the row's parts: {found:?}");
            parts.paint(&LIGHT);
            assert_eq!(marks(&group), 1);
        });
    }
}
