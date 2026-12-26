//! The one description of the "Add" pill. A model's page and the four add forms both draw their
//! "Add" through these calls: a 1 pt outline in the ink, the ink inside, the bar's own color for
//! the word, the same word size and weight and the same round ends. A pill that cannot be pressed
//! (a form with a row left empty, an add that is running) is that same pill at `DIM_OPACITY`.

use crate::native::model_strip::strip_layers::DIM_OPACITY;
use crate::native::palette::Palette;
use crate::native::pill_layers::{as_path, cg, rounded_path};
use crate::native::settings_pages::page_sizes::PILL_PT;
use objc2::rc::Retained;
use objc2_app_kit::NSFont;
use objc2_quartz_core::{CAShapeLayer, CATextLayer};

/// The weight of the word in every pill of a page (Add, Remove, the file button).
pub const WORD_WEIGHT: f64 = 0.2;
/// The width of the outline, in points.
pub const LINE_W: f64 = 1.0;

/// The pill's word font.
pub fn word_font() -> Retained<NSFont> { NSFont::systemFontOfSize_weight(PILL_PT, WORD_WEIGHT) }

/// How strong the pill shows: full when it can be pressed, `DIM_OPACITY` when it cannot.
pub fn strength(pressable: bool) -> f32 { if pressable { 1.0 } else { DIM_OPACITY } }

/// Gives `bg` its outline and round ends for a pill whose box starts at (`x`, `y`) and is `w` by `h`.
pub fn shape_outline(bg: &CAShapeLayer, (x, y, w, h): (f64, f64, f64, f64)) {
    bg.setLineWidth(LINE_W);
    bg.setPath(Some(as_path(&rounded_path(x + LINE_W / 2.0, y + LINE_W / 2.0, w - LINE_W, h - LINE_W, [h / 2.0 - LINE_W / 2.0; 4]))));
}

/// Colors the pill: dark inside and round the edge, the light word, all at `strength(pressable)`.
pub fn paint(bg: &CAShapeLayer, word: &CATextLayer, p: &Palette, pressable: bool) {
    bg.setFillColor(Some(&cg(p.ink)));
    bg.setStrokeColor(Some(&cg(p.ink)));
    word.setForegroundColor(Some(&cg(p.fill)));
    (bg.setOpacity(strength(pressable)), word.setOpacity(strength(pressable)));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native::model_strip::strip_layers::StripLayers;
    use crate::native::model_strip::strip_lists::{Open, StripLists};
    use crate::native::model_strip::model_states::{About, Entry, State, Via};
    use crate::native::palette::{DARK, LIGHT};
    use crate::native::settings_pages::add_model::form::form_fields::Way;
    use crate::native::settings_pages::add_model::form::form_state::Step;
    use crate::native::settings_pages::one_model::{fixtures::mixed, Candidate};
    use crate::native::thread::corner_menu::CornerMenu;
    use objc2_core_graphics::{CGColor, CGPath};
    use objc2_quartz_core::CALayer;

    /// Everything the eye reads off one "Add" pill, taken from the drawn layers.
    #[derive(Clone, Copy, Debug, PartialEq)]
    struct Seen { fill: [f64; 4], stroke: [f64; 4], line_w: f64, word: [f64; 4], strength: f32, outline: (f64, f64), word_size: f64 }

    fn rgba(c: Option<Retained<CGColor>>) -> [f64; 4] {
        let c = c.expect("a color");
        let all = unsafe { std::slice::from_raw_parts(CGColor::components(Some(&c)), CGColor::number_of_components(Some(&c))) };
        [all[0], all[1], all[2], all[all.len() - 1]]
    }

    fn word_layer(layer: &CALayer) -> Option<Retained<CATextLayer>> {
        for sub in unsafe { layer.sublayers() }?.iter() {
            if let Some(found) = word_layer(&sub) { return Some(found); }
            let Ok(text) = sub.downcast::<CATextLayer>() else { continue };
            let shown = text.string().and_then(|s| s.downcast::<objc2_foundation::NSString>().ok()).map(|s| s.to_string());
            if shown.as_deref() == Some("Add") { return Some(text); }
        }
        None
    }

    /// The "Add" pill drawn for `lists` in look `p`, or none when no word "Add" is drawn.
    fn seen(lists: &StripLists, p: &'static Palette) -> Option<Seen> {
        let (card, mut menu) = (CALayer::new(), CornerMenu::default());
        let mut strip = StripLayers::new(&card, 2.0);
        menu.lists = lists.clone();
        strip.render(&menu, p, 300.0);
        let word = word_layer(&card)?;
        let group = word.superlayer()?;
        let bg = unsafe { group.sublayers() }?.iter().find_map(|l| l.downcast::<CAShapeLayer>().ok())?;
        let box_ = CGPath::bounding_box(bg.path().as_deref());
        Some(Seen {
            fill: rgba(bg.fillColor()), stroke: rgba(bg.strokeColor()), line_w: bg.lineWidth(), word: rgba(word.foregroundColor()),
            strength: group.opacity() * bg.opacity().min(word.opacity()), outline: ((box_.size.width * 1000.0).round() / 1000.0, (box_.size.height * 1000.0).round() / 1000.0), word_size: word.fontSize(),
        })
    }

    fn model_page(adding: bool) -> StripLists {
        let about = About { repo: "a/B-GGUF".into(), maker: "A".into(), bytes: 5_000_000, ..Default::default() };
        let cand = Candidate { entry: Entry { id: "a/B-GGUF".into(), name: "B".into(), device: true, state: State::Missing, via: Via::Nothing, about }, words: "{\"kind\":\"hub\"}".into(), block: 0 };
        let mut lists = StripLists::default();
        lists.follow(mixed());
        lists.toggle(Open::Menu);
        lists.show_models_page();
        lists.open_candidate(cand);
        if adding { lists.one.adding = Some(1); }
        lists
    }

    fn form_page(way: Way, filled: bool) -> StripLists {
        let mut lists = StripLists::default();
        lists.follow(mixed());
        lists.toggle(Open::Menu);
        lists.show_models_page();
        lists.show_add_page();
        lists.open_form(way);
        let form = lists.form.as_mut().expect("the form is open");
        if filled {
            // Made-up words in every row that takes text; the file row takes its path from the picker.
            for row in 0..form.rows().len() - 1 {
                form.tap(row);
                form.paste("made-up-text");
            }
            if way == Way::File { form.picked(Some("/tmp/made-up.gguf".to_string())); }
        }
        assert_eq!(lists.form_ready(), filled, "{way:?}: the form is ready only when filled");
        lists
    }

    #[test]
    fn the_forms_add_and_the_model_pages_add_are_one_pill() {
        objc2::rc::autoreleasepool(|_| {
            for (look, p) in [("light", &LIGHT), ("dark", &DARK)] {
                // The model page's pill: full strength, and the same pill at 45% while an add runs.
                let idle = seen(&model_page(false), p).unwrap_or_else(|| panic!("{look}: the model page draws Add"));
                let busy = seen(&model_page(true), p).expect("Add while adding");
                let (ink, fill) = ([p.ink.level, p.ink.level, p.ink.level, 1.0], [p.fill.level, p.fill.level, p.fill.level, 1.0]);
                assert_eq!((idle.fill, idle.stroke, idle.word), (ink, ink, fill), "{look}: dark inside, dark outline, light word");
                assert_eq!((idle.line_w, idle.strength), (LINE_W, 1.0), "{look}: 1 pt outline, full strength");
                assert!((idle.outline.1 - (crate::native::settings_pages::page_sizes::PILL_H - LINE_W)).abs() < 1e-6, "{look}: the shared height");
                assert_eq!(idle.word_size, PILL_PT);
                assert_eq!((busy.strength, Seen { strength: 1.0, ..busy }), (DIM_OPACITY, idle), "{look}: while adding it is the same pill at 45%");
                // Each of the four forms: faded and the same pill while a row is empty, full strength once filled.
                for way in [Way::Key, Way::Tool, Way::Hub, Way::File] {
                    let empty = seen(&form_page(way, false), p).unwrap_or_else(|| panic!("{look} {way:?}: an empty form still draws its Add pill, not a grey word"));
                    let ready = seen(&form_page(way, true), p).expect("a filled form draws Add");
                    assert_eq!(ready, idle, "{look} {way:?}: a filled form's Add is the model page's Add");
                    assert_eq!(empty, busy, "{look} {way:?}: an empty form's Add is that same pill at 45%");
                    assert!(empty.fill != [0.0, 0.0, 0.0, 0.0] && empty.word != lookup_muted(p), "{look} {way:?}: not a grey word with no pill");
                }
            }
            // An empty form takes no click on Add; a filled one sends.
            for way in [Way::Key, Way::Tool, Way::Hub, Way::File] {
                let mut empty = form_page(way, false);
                let last = empty.form.as_ref().unwrap().rows().len() - 1;
                assert_eq!(empty.form.as_mut().unwrap().tap(last), Step::Stay, "{way:?}: an empty Add sends nothing");
            }
        });
    }

    fn lookup_muted(p: &Palette) -> [f64; 4] { [p.muted.level, p.muted.level, p.muted.level, p.muted.alpha] }
}
