//! The smoked glass of the real window: the desktop shows through it, text stays readable on it,
//! and the Mac buttons stay clear of the page.
#![cfg(target_os = "macos")]

mod window_check;

use std::path::Path;

use leko_canvas::window::page_files::{list, PageSource};
use window_check::{glass, passed};

fn page_folder() -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("ui")
}

fn number(value: &serde_json::Value) -> f64 {
    value.as_f64().unwrap_or_else(|| panic!("{value} is no number"))
}

#[test]
fn the_desktop_shows_softly_through_the_window() {
    // The page paints nothing solid over the glass.
    passed("see through", 1);
    let facts = glass("glass");
    assert_eq!((&facts["opaque"], &facts["blurred"]), (&false.into(), &true.into()), "{facts}");
    assert_eq!(facts["sameShadeUnfocused"], true, "{facts}");
    assert_eq!(number(&facts["windowColor"]), 0.0, "{facts}");
    let see_through = number(&facts["seeThrough"]);
    assert!((0.1..=0.5).contains(&see_through), "{facts}");
    assert!((number(&facts["tint"]) + see_through - 1.0).abs() < 0.01, "{facts}");

    // The tint is the brown of the page.
    let parts: Vec<u64> = facts["tintColor"].as_array().unwrap().iter().filter_map(|part| part.as_u64()).collect();
    let brown = format!("--bg:#{:02x}{:02x}{:02x}", parts[0], parts[1], parts[2]);
    let theme = std::fs::read_to_string(page_folder().join("styles/glass-theme.css")).unwrap();
    assert!(theme.contains(&brown), "the page has another brown than {brown}");

    // The painted picture is gone from the page and from the program.
    for file in list(&page_folder()) {
        assert!(!file.name.contains("glass-background"), "{} is still there", file.name);
        if [".html", ".css", ".js"].iter().any(|ending| file.name.ends_with(ending)) {
            let text = std::fs::read_to_string(page_folder().join(&file.name)).unwrap();
            assert!(!text.contains("glass-background"), "{} still paints the picture", file.name);
        }
    }
    let address = "leko://canvas/assets/glass-background.webp";
    let picture = leko_canvas::window::page_files::answer(&PageSource::BuiltIn, address, String::new);
    assert_eq!(picture.status, 404);

    // One number in one place.
    let source = std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("src/window/mac_glass.rs")).unwrap();
    assert_eq!(source.matches("SEE_THROUGH: f64").count(), 1);
}

#[test]
fn text_stays_readable_over_a_white_and_a_black_desktop() {
    passed("readable", 1);
}

#[test]
fn reduce_transparency_makes_the_window_solid() {
    // The check sends the Mac's own message about the setting while the window is open.
    let solid = glass("glass reduced");
    assert_eq!((number(&solid["tint"]), &solid["blurred"]), (1.0, &false.into()), "{solid}");
    let clear = glass("glass again");
    assert_eq!((&clear["tint"], &clear["blurred"]), (&glass("glass")["tint"], &true.into()), "{clear}");
}

#[test]
fn the_window_buttons_cover_nothing_on_the_page() {
    let facts = glass("glass");
    let top = number(&facts["pageTop"]);
    assert!((20.0..=40.0).contains(&top), "the strip is not slim: {facts}");
    let buttons = facts["buttons"].as_array().unwrap();
    assert_eq!(buttons.len(), 3);
    for button in buttons {
        assert_eq!(button["shown"], true, "{facts}");
        assert!(number(&button["top"]) >= 0.0 && number(&button["bottom"]) <= top, "{facts}");
    }
    assert_eq!(facts["draggable"], true);
}
