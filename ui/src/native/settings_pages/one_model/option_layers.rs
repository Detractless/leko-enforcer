//! Draws one model's page with Core Animation layers: the back arrow and the bold title (with the
//! model's own icon in front, in the icon's own color), the facts as quiet 12 pt lines (a label in
//! gray and its value, or a whole description line, then a thin line) in a clipped room that
//! scrolls, the model's kind in grey at the right end of the title row, and a bar of pill buttons
//! at the bottom that is always in view: one file or link button (or the Hugging Face page of a
//! model not added yet), and Add (filled) or Remove (red). The parts are built when a page
//! opens and dropped when it is left.

use crate::native::model_strip::models_icons::icon_art::set_icon;
use crate::native::model_strip::strip_layers::DIM_OPACITY;
use crate::corner_column::page_width::WIDE_W;
use crate::native::model_strip::strip_sizes::*;
use crate::native::palette::Palette;
use crate::native::pill_layers::{cg, line_text, named, rect, round_stroke, set_text, shape};
use super::side_facts;
use crate::native::settings_pages::add_model::add_pill;
use crate::native::settings_pages::model_layers::count;
use crate::native::settings_pages::page_layers::{exit_red, sure_word};
use crate::native::settings_pages::page_rows::{Action, PageRow};
use crate::native::settings_pages::page_sizes::{body_of, placed_of, title_x};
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
struct Words { label: Retained<CATextLayer>, value: Retained<CATextLayer>, y: f64, h: f64, grey: bool }

/// The room kept between two side-by-side cells.
const CELL_GAP: f64 = 8.0;

/// The kind's box in the title row: it ends at `kind_end()`, in line with the facts, and its words are right-aligned in it.
const KIND_BOX_W: f64 = 150.0;
const KIND_H: f64 = 16.0;

pub struct OneLayers {
    holder: Retained<CALayer>,
    title: Retained<CATextLayer>,
    /// The model's kind, small and grey at the right end of the title row.
    kind: Retained<CATextLayer>,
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
        title.setFrame(rect(title_x(), (STRIP_H - DIVIDER_H - 18.0) / 2.0, WIDE_W - title_x() - ROWS_X, 18.0));
        let kind = line_text(&holder, &NSFont::systemFontOfSize_weight(HINT_PT, 0.0), scale, true);
        kind.setFrame(rect(super::info_lines::kind_end() - KIND_BOX_W,(STRIP_H - DIVIDER_H - KIND_H) / 2.0, KIND_BOX_W, KIND_H));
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
        OneLayers { holder, title, kind, back, icon, fixed, view, content, pills: Vec::new(), lines: Vec::new(), words: Vec::new(), key: String::new(), rows: Vec::new(), offset: 0.0, scale }
    }

    /// How many layers the page holds, its own holder included.
    pub fn part_count(&self) -> usize { count(&self.holder) }

    /// Takes the whole page off the strip.
    pub fn remove(&self) { self.holder.removeFromSuperlayer(); }

    /// Builds the rows of `rows` anew, dropping the ones there were.
    fn build(&mut self, rows: &[PageRow], facts: &[(String, String)], copied: bool, sure: bool) {
        for parent in [&self.content, &self.fixed] {
            let old: Vec<_> = unsafe { parent.sublayers() }.map_or_else(Vec::new, |subs| subs.iter().collect());
            old.iter().for_each(|l| l.removeFromSuperlayer());
        }
        let (font, small) = (add_pill::word_font(),NSFont::systemFontOfSize_weight(HINT_PT, 0.0));
        let (mut pills, mut lines, mut words, mut number) = (Vec::new(), Vec::new(), Vec::new(), 0);
        for (r, row, scrolls) in placed_of(rows) {
            match row {
                PageRow::Line => {
                    let line = CALayer::new();
                    line.setFrame(rect(r.0, r.1 + 4.0, r.2, 1.0));
                    self.content.addSublayer(&line);
                    lines.push((line, r.1 + 4.0));
                }
                PageRow::Facts(i) if scrolls => {
                    // Side by side: each cell has its value above a small grey label.
                    let (n, room) = (side_facts::run_len(facts, i as usize), r.2 - 2.0 * BUTTON_PAD);
                    for (k, (dx, w)) in side_facts::spread(n, room).into_iter().enumerate() {
                        let (name, text) = facts.get(i as usize + k).cloned().unwrap_or_default();
                        let (label, value) = (line_text(&self.content, &small, self.scale, false), line_text(&self.content, &small, self.scale, false));
                        let x = r.0 + BUTTON_PAD + dx;
                        value.setFrame(rect(x, r.1 + 3.0, w - CELL_GAP, 16.0));
                        label.setFrame(rect(x, r.1 + 20.0, w - CELL_GAP, 14.0));
                        (value.setTruncationMode(unsafe { kCATruncationEnd }), label.setTruncationMode(unsafe { kCATruncationEnd }));
                        let cut = if name == side_facts::FOLDER { side_facts::shown_start(&text, w - CELL_GAP) } else { side_facts::shown(&text, w - CELL_GAP) };
                        (set_text(&label, &name), set_text(&value, &cut));
                        words.push(Words { label, value, y: r.1, h: r.3, grey: false });
                    }
                }
                PageRow::Text(i) | PageRow::Quiet(i) if scrolls => {
                    let (name, text) = facts.get(i as usize).cloned().unwrap_or_default();
                    let (label, value) = (line_text(&self.content, &small, self.scale, false), line_text(&self.content, &small, self.scale, false));
                    let (x, y, room) = (r.0 + BUTTON_PAD, r.1 + (r.3 - 16.0) / 2.0, r.2 - 2.0 * BUTTON_PAD);
                    let grey = name == side_facts::BY_LINE;
                    let (name, shift) = if grey { (String::new(), 0.0) } else { let s = if name.is_empty() { 0.0 } else { VALUE_X }; (name, s) };
                    label.setFrame(rect(x, y, VALUE_X - 6.0, 16.0));
                    value.setFrame(rect(x + shift, y, room - shift, 16.0));
                    value.setTruncationMode(unsafe { kCATruncationEnd });
                    (set_text(&label, &name), set_text(&value, &text));
                    words.push(Words { label, value, y: r.1, h: r.3, grey });
                }
                PageRow::Button(action) => {
                    let group = CALayer::new();
                    group.setFrame(rect(r.0, r.1, r.2, r.3));
                    self.fixed.addSublayer(&group);
                    let bg = shape(&group);
                    add_pill::shape_outline(&bg, (0.0, 0.0, r.2, r.3));
                    let label = line_text(&group, &font, self.scale, false);
                    label.setFrame(rect(0.0, (r.3 - 18.0) / 2.0, r.2, 18.0));
                    label.setAlignmentMode(unsafe { kCAAlignmentCenter });
                    // The pill keeps the width of its own words; only the words swap while the sign shows.
                    set_text(&label, if copied && matches!(action, Action::Reveal | Action::CopyLink) { "Link copied" } else if sure && action == Action::Remove { "Sure?" } else { action.label() });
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
            let (kind, copied, sure) = (lists.kind(), lists.link_copied(), lists.is_sure());
            let key = format!("{:?}", (&rows, lists.page, lists.title(), &facts, kind, copied, sure));
            if key != self.key {
                self.build(&rows, &facts, copied, sure);
                set_text(&self.title, &lists.title());
                set_text(&self.kind, kind);
                let x = title_x() + lists.title_icon_w();
                self.title.setFrame(rect(x, (STRIP_H - DIVIDER_H - 18.0) / 2.0, WIDE_W - x - ROWS_X, 18.0));
                self.key = key;
            }
            self.offset = lists.scroll;
        }
        // The holder keeps the page's own width and the place it has at full width, so its parts stand
        // still while the width glides; the strip's group, which cuts at its edge, uncovers them.
        self.holder.setFrame(rect(menu.page_shift(WIDE_W), 0.0, WIDE_W, full));
        self.fixed.setFrame(rect(0.0, 0.0, WIDE_W, full));
        let (top, view_h) = body_of(&self.rows);
        self.view.setFrame(rect(0.0, top, WIDE_W, view_h));
        self.content.setFrame(rect(0.0, -top - self.offset, WIDE_W, top + view_h + self.offset));
        self.title.setHidden(!shown);
        self.kind.setHidden(!shown);
        self.kind.setForegroundColor(Some(&cg(p.muted)));
        self.back.setHidden(!shown);
        let icon = lists.title_icon().filter(|_| shown);
        self.icon.setHidden(icon.is_none());
        if let Some(icon) = icon { set_icon(&self.icon, icon, p, title_x(), (STRIP_H - DIVIDER_H) / 2.0); }
        self.title.setForegroundColor(Some(&cg(p.ink)));
        set_glyph(&self.back, Glyph::Back, &cg(p.muted), TITLE_X, (STRIP_H - DIVIDER_H) / 2.0);
        let (red, dimmed) = (exit_red(p), lists.remove_dimmed());
        // The pills: Add is filled, the others are outlined, Remove in red; a dimmed one does nothing.
        for pill in &self.pills {
            let adding = pill.action == Action::Add && lists.one.adding.is_some();
            let dim = (pill.action == Action::Remove && dimmed) || pill.action.is_dim() || adding;
            // Add's own fade (while an add runs) is part of the shared pill; the others fade as a group.
            pill.group.setOpacity(((full - pill.y) / pill.h).clamp(0.0, 1.0) as f32 * if dim && pill.action != Action::Add { DIM_OPACITY } else { 1.0 });
            let lit = shown && !dim && menu.hot == Hot::Row(pill.number);
            let solid = pill.action == Action::Remove && lists.is_sure(); // "Sure?": filled with the red, its words in the look's own contrast
            if pill.action == Action::Add { add_pill::paint(&pill.bg, &pill.label, p, !adding); continue; }
            let (stroke, ink) = match pill.action { Action::Remove if solid => (red.clone(), cg(sure_word(p))), Action::Remove => (red.clone(), red.clone()), _ => (cg(p.close_border), cg(p.ink)) };
            let fill = if solid { Some(red.clone()) } else if lit { Some(cg(p.hover)) } else { None };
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
            w.value.setForegroundColor(Some(&cg(if w.grey { p.muted } else { p.ink })));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native::model_strip::model_states::ModelChoice;
    use crate::native::model_strip::strip_layers::StripLayers;
    use crate::native::model_strip::strip_lists::StripLists;
    use crate::native::palette::DARK;
    use crate::native::settings_pages::one_model::fixtures::{entry, hub_row, models_page, one_page};
    use crate::native::settings_pages::one_model::{link_open, scene, scene_kind};
    use objc2_foundation::NSString;
    use serde_json::json;

    /// Every drawn text of `layer` and below: its words, where it ends on the right, its top and its height.
    fn texts(layer: &CALayer, out: &mut Vec<(String, f64, f64, f64)>) {
        let Some(subs) = (unsafe { layer.sublayers() }) else { return };
        for sub in subs.iter() {
            texts(&sub, out);
            if let Ok(text) = sub.downcast::<CATextLayer>() {
                let f = text.frame();
                out.extend(text.string().and_then(|s| s.downcast::<NSString>().ok()).map(|s| (s.to_string(), f.origin.x + f.size.width, f.origin.y, f.size.height)));
            }
        }
    }

    fn drawn(strip: &mut StripLayers, card: &CALayer, menu: &CornerMenu) -> Vec<(String, f64, f64, f64)> {
        strip.render(menu, &DARK, 300.0);
        let mut seen = Vec::new();
        texts(card, &mut seen);
        seen
    }

    fn page_of(kind: &str) -> StripLists {
        let mut lists = StripLists::default();
        let key = json!({ "id": "own-gpt", "name": "My GPT", "group": "tool", "kind": "key", "state": "ready", "service": "openai" });
        match kind {
            "cloud" => scene(&mut lists),
            "key" => lists = one_page(key).thread.menu.lists,
            _ => scene_kind(&mut lists, kind),
        }
        lists
    }

    #[test]
    fn the_kind_is_drawn_at_the_right_end_of_the_title_row_and_not_under_it() {
        use crate::corner_column::page_width::WIDE_W;
        objc2::rc::autoreleasepool(|_| {
            for (page, want) in [("cloud", "Cloud via CLI"), ("key", "Cloud via API"), ("hub", "Local on disk"), ("file", "Local on disk"), ("instant", "Local on disk"), ("candidate", "Local on disk")] {
                let (card, mut menu) = (CALayer::new(), CornerMenu::default());
                let mut strip = StripLayers::new(&card, 2.0);
                menu.lists = page_of(page);
                let seen = drawn(&mut strip, &card, &menu);
                let at: Vec<_> = seen.iter().filter(|t| t.0 == want).collect();
                assert_eq!(at.len(), 1, "{page}: {want} is drawn once, in the corner and not under the title: {seen:?}");
                let (_, end, top, h) = at[0];
                assert_eq!(*end, WIDE_W - ROWS_X - BUTTON_PAD, "{page}: it ends at the right end of the title row, in line with the facts");
                assert_eq!(top + h / 2.0, (STRIP_H - DIVIDER_H) / 2.0, "{page}: it is centered in the title row, like the title");
                assert!(menu.lists.fact_list().iter().all(|f| f.1 != want && f.0 != "Type"), "{page}: no line of facts holds the kind: {:?}", menu.lists.fact_list());
            }
            // The corner follows the model with no pointer move: the same page, another model.
            let key = json!({ "id": "own-gpt", "name": "My GPT", "group": "tool", "kind": "key", "state": "ready", "service": "openai" });
            let both = ModelChoice::from_value(&json!({ "modelList": [entry("instant", "Instant", "device", "ready"), entry("claude", "Claude", "tool", "ready"), key] }));
            let mut c = models_page(both);
            assert!(c.thread.menu.lists.open_one(1));
            let (card, mut menu) = (CALayer::new(), c.thread.menu.clone());
            let mut strip = StripLayers::new(&card, 2.0);
            let words = |seen: Vec<(String, f64, f64, f64)>| seen.into_iter().map(|t| t.0).filter(|w| w.starts_with("Cloud via")).collect::<Vec<_>>();
            assert_eq!(words(drawn(&mut strip, &card, &menu)), ["Cloud via CLI"]);
            menu.lists.one.id = Some("own-gpt".to_string());
            assert_eq!(words(drawn(&mut strip, &card, &menu)), ["Cloud via API"], "the corner is in the page's redraw key");
        });
    }

    #[test]
    fn the_button_says_link_copied_at_once_and_its_own_words_again_after_a_moment() {
        use crate::native::thread::corner_menu::Hot;
        let _one = link_open::one_tap_at_a_time();
        let file = std::env::temp_dir().join(format!("leko-copied-{}.gguf", std::process::id()));
        std::fs::write(&file, b"x").unwrap();
        objc2::rc::autoreleasepool(|_| {
            for (path, own) in [(file.to_string_lossy().to_string(), "Show in Finder"), ("/no/such/place.gguf".to_string(), "Copy link")] {
                let mut c = one_page(hub_row("Qwen/Qwen3-4B-GGUF", &path));
                c.thread.menu.hot = Hot::Row(0);
                let card = CALayer::new();
                let strip = &mut StripLayers::new(&card, 2.0);
                let say = |strip: &mut StripLayers, c: &crate::native::controller::Controller| -> Vec<String> {
                    drawn(strip, &card, &c.thread.menu).into_iter().map(|t| t.0).filter(|w| ["Show in Finder", "Copy link", "Link copied"].contains(&w.as_str())).collect()
                };
                assert_eq!(say(strip, &c), [own], "before the tap the button has its own words");
                let _ = link_open::take_copied();
                c.menu_row(0, 100.0);
                assert_eq!(c.thread.menu.hot, Hot::Row(0), "the pointer is still on the button");
                assert_eq!(say(strip, &c), ["Link copied"], "at once, with no move of the pointer");
                assert!(crate::native::next_wake(&c, 200.0).is_some_and(|t| t <= 1600.0), "the app wakes by the 1.5 s mark");
                c.hold_tick(1599.0, (0.0, 0.0), false);
                assert_eq!(say(strip, &c), ["Link copied"], "still shown just before the mark");
                c.hold_tick(1600.0, (0.0, 0.0), false);
                assert_eq!(say(strip, &c), [own], "its own words again, the pointer still on it");
                assert_eq!(link_open::take_copied().len(), 1);
                assert_eq!(c.thread.menu.hot, Hot::Row(0));
            }
        });
        let _ = std::fs::remove_file(&file);
    }

    #[test]
    fn no_model_page_is_taller_than_before() {
        use crate::native::settings_pages::page_sizes::page_h_of;
        // The heights measured before the kind moved to the corner (page_h_of of the page's rows).
        let before = [("cloud", 141.0), ("hub", 222.0), ("long", 239.0), ("file", 175.0), ("instant", 118.0), ("candidate", 184.0), ("big", 184.0)];
        for (kind, was) in before {
            let now = page_h_of(&page_of(kind).page_rows());
            assert!(now <= was, "{kind}: {now} is taller than the {was} it was");
            if matches!(kind, "candidate" | "big") { assert_eq!(now, was, "{kind}: nothing changed on this page"); }
        }
    }

}

#[cfg(test)]
#[path = "option_layers_tests.rs"]
mod option_layers_tests;
