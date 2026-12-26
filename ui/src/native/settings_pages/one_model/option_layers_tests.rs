//! The older drawing tests of one model's page: its parts are built and dropped, a long name and
//! four facts fit the wide page, and the same page adds a new model and removes an added one.

use super::*;
use crate::native::model_strip::model_states::{About, Entry, ModelChoice, State, Via};
use serde_json::json;
use crate::native::model_strip::strip_layers::StripLayers;
use crate::native::model_strip::strip_lists::{Open, Page};
use crate::native::palette::{DARK, LIGHT};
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
            // The holder, the title, the kind, the back arrow, the model's icon, the facts' room (clipped, with its content) and the bar; a label and a value for each of two cells and one Remove pill (group, outline, words).
            assert_eq!((strip.layer_count(), strip.page_parts()), (rest + 1, Some(8 + 2 * 2 + 3)), "cycle {cycle}: built on open, in the place of the Models page");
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

#[test]
fn a_long_name_and_four_facts_fit_inside_the_wide_page() {
    use crate::corner_column::page_width::WIDE_W;
    use crate::native::model_strip::strip_lists::StripLists;
    use crate::native::settings_pages::model_rows::fit_name;
    use crate::native::settings_pages::page_sizes::title_x;
    objc2::rc::autoreleasepool(|_| {
        let long = "A very long model name that goes on and on and on past any room the page could have for it";
        let about = |license: &str| About { repo: "a/B-GGUF".into(), maker: "A".into(), bytes: 5_000_000_000, since: "2025-05-05".into(), license: license.into(), tested: true, ..Default::default() };
        let (room, name_room) = (WIDE_W - 2.0 * ROWS_X - 2.0 * BUTTON_PAD, WIDE_W - title_x() - ROWS_X);
        let title = fit_name(long, name_room);
        assert!(title.ends_with("...") && name_width(&title) <= name_room, "a very long name ends with three dots: {title}");
        for (license, cells) in [("mit", 4), ("", 3)] {
            let mut lists = StripLists::default();
            lists.follow(mixed());
            lists.toggle(Open::Menu);
            lists.show_models_page();
            lists.open_candidate(Candidate { entry: Entry { id: "a/B-GGUF".into(), name: long.into(), device: true, state: State::Missing, via: Via::Nothing, about: about(license) }, words: "{}".into(), block: 0 });
            let (facts, rows) = (lists.fact_list(), lists.page_rows());
            assert_eq!(rows.iter().filter(|r| matches!(r, PageRow::Facts(_))).count(), 1, "the facts share one row");
            let at = facts.iter().position(|f| side_facts::is_cell(&f.0)).unwrap();
            assert_eq!(side_facts::run_len(&facts, at), cells, "an unknown fact is left out");
            let places = side_facts::spread(cells, room);
            assert!(places.last().is_some_and(|(x, w)| x + w <= room && x + w > room - cells as f64), "the cells spread over the whole row: {places:?}");
            for ((_, text), (_, w)) in facts[at..].iter().zip(&places) {
                let shown = side_facts::shown(text, w - CELL_GAP);
                assert!(name_width(&shown) <= w - CELL_GAP, "{shown} fits its cell");
            }
            // The page draws the same cells: a value and a label for each, plus the grey line.
            let (mut strip, mut menu) = (StripLayers::new(&CALayer::new(), 2.0), CornerMenu::default());
            menu.lists = lists.clone();
            strip.render(&menu, &DARK, 300.0);
            assert!(strip.page_parts().is_some_and(|n| n >= 2 * cells), "{:?}", strip.page_parts());
        }
    });
}

/// The first three numbers of a drawn color (red, green, blue).
fn rgb(c: &objc2_core_graphics::CGColor) -> [f64; 3] {
    let n = objc2_core_graphics::CGColor::number_of_components(Some(c));
    assert!(n >= 3);
    let all = unsafe { std::slice::from_raw_parts(objc2_core_graphics::CGColor::components(Some(c)), n) };
    [all[0], all[1], all[2]]
}

/// The WCAG contrast ratio of two colors.
fn contrast(a: [f64; 3], b: [f64; 3]) -> f64 {
    let lum = |c: [f64; 3]| { let f = |v: f64| if v <= 0.03928 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }; 0.2126 * f(c[0]) + 0.7152 * f(c[1]) + 0.0722 * f(c[2]) };
    let (x, y) = (lum(a), lum(b));
    (x.max(y) + 0.05) / (x.min(y) + 0.05)
}

/// The layer that draws `word`, found below `layer`.
fn text_of(layer: &CALayer, word: &str) -> Option<objc2::rc::Retained<CATextLayer>> {
    for sub in unsafe { layer.sublayers() }?.iter() {
        if let Some(found) = text_of(&sub, word) { return Some(found); }
        let Ok(text) = sub.downcast::<CATextLayer>() else { continue };
        let shown = text.string().and_then(|s| s.downcast::<objc2_foundation::NSString>().ok()).map(|s| s.to_string());
        if shown.as_deref() == Some(word) { return Some(text); }
    }
    None
}

#[test]
fn sure_is_solid_red_with_words_that_read_in_both_looks() {
    use crate::native::settings_pages::page_layers::exit_red_rgb;
    objc2::rc::autoreleasepool(|_| {
        for (look, p) in [("light", &LIGHT), ("dark", &DARK)] {
            let mut c = models_page(mixed());
            c.right_click(Some(1));
            let card = CALayer::new();
            let mut strip = StripLayers::new(&card, 2.0);
            strip.render(&c.thread.menu, p, 300.0);
            let before = text_of(&card, "Remove").expect("Remove is drawn first");
            let size = (before.frame().size.width, before.frame().size.height);
            c.menu_row(0, 1000.0);
            assert!(c.thread.menu.lists.is_sure(), "{look}: the first click asks");
            strip.render(&c.thread.menu, p, 300.0);
            assert!(text_of(&card, "Remove").is_none(), "{look}: the word is replaced");
            let word = text_of(&card, "Sure?").unwrap_or_else(|| panic!("{look}: Sure? is drawn"));
            assert_eq!((word.frame().size.width, word.frame().size.height), size, "{look}: the pill keeps its size");
            let (r, g, b) = exit_red_rgb(p);
            let red = [r as f64 / 255.0, g as f64 / 255.0, b as f64 / 255.0];
            let group = word.superlayer().expect("the pill");
            let shape = unsafe { group.sublayers() }.unwrap().iter().find_map(|l| l.downcast::<CAShapeLayer>().ok()).expect("its outline");
            let (fill, ink) = (rgb(&shape.fillColor().expect("filled")), rgb(&word.foregroundColor().expect("word color")));
            assert!(fill.iter().zip(red).all(|(a, b)| (a - b).abs() < 0.002), "{look}: the fill is the page's red: {fill:?}");
            let ratio = contrast(ink, fill);
            assert!(ratio >= 4.5, "{look}: the words read at {ratio:.2} to 1 against the red");
            let want = if look == "light" { [1.0; 3] } else { [0.0; 3] };
            assert!(ink.iter().zip(want).all(|(a, b)| (a - b).abs() < 0.002), "{look}: white on the light look, black on the dark: {ink:?}");
        }
    });
}

/// How many text layers below `layer` draw exactly `word`.
fn count_of(layer: &CALayer, word: &str) -> usize {
    let Some(subs) = (unsafe { layer.sublayers() }) else { return 0 };
    subs.iter().map(|sub| {
        let here = sub.clone().downcast::<CATextLayer>().ok().and_then(|t| t.string()).and_then(|s| s.downcast::<objc2_foundation::NSString>().ok()).is_some_and(|s| s.to_string() == word);
        count_of(&sub, word) + usize::from(here)
    }).sum()
}

#[test]
fn instant_and_a_file_model_draw_cells_in_both_looks() {
    objc2::rc::autoreleasepool(|_| {
        let instant = json!({ "id": "instant", "name": "Instant", "group": "device", "state": "ready", "bytes": 494_078_530u64 });
        let file = crate::native::settings_pages::one_model::fixtures::file_row("/data/made-up/notes.gguf");
        for (look, p) in [("light", &LIGHT), ("dark", &DARK)] {
            for (page, row, shown) in [("instant", 0usize, vec![("Ready", "State"), ("494 MB", "Size")]), ("file", 1, vec![("Ready", "State"), ("notes.gguf", "File"), ("/data/made-up", "Folder")])] {
                let mut c = models_page(ModelChoice::from_value(&json!({ "modelList": [instant.clone(), file.clone()] })));
                assert!(c.thread.menu.lists.open_one(row));
                let card = CALayer::new();
                let mut strip = StripLayers::new(&card, 2.0);
                strip.render(&c.thread.menu, p, 300.0);
                for (value, label) in shown {
                    let (v, l) = (text_of(&card, value).unwrap_or_else(|| panic!("{look} {page}: {value} is drawn")), text_of(&card, label).unwrap_or_else(|| panic!("{look} {page}: {label} is drawn")));
                    assert_eq!((count_of(&card, value), count_of(&card, label)), (1, 1), "{look} {page}: {label} is drawn once, with no old row under it");
                    let (vc, lc) = (rgb(&v.foregroundColor().unwrap()), rgb(&l.foregroundColor().unwrap()));
                    let (ink, muted) = (rgb(&cg(p.ink)), rgb(&cg(p.muted)));
                    assert!(vc.iter().zip(ink).all(|(a, b)| (a - b).abs() < 0.002), "{look} {page}: {value} is in the page's ink");
                    assert!(lc.iter().zip(muted).all(|(a, b)| (a - b).abs() < 0.002), "{look} {page}: {label} is grey");
                    assert!(l.frame().origin.y > v.frame().origin.y && l.frame().size.height < v.frame().size.height, "{look} {page}: the label is small and under the value");
                }
                assert_eq!((count_of(&card, "Comes with"), count_of(&card, "Leko")), (0, 0), "{look} {page}: no old words");
            }
        }
    });
}

fn items(lists:&crate::native::model_strip::strip_lists::StripLists) -> Vec<Action> {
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
