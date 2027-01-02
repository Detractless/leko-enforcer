//! Opens the real window unseen, in a throwaway folder, and uses all four pages. The scripts are in
//! `src/window/window-checks/`.
#![cfg(target_os = "macos")]

mod window_check;

use std::process::Command;

use window_check::{no_trouble, passed};

#[test]
fn all_four_pages_open_and_every_button_works() {
    passed("pages", 1);
    no_trouble();
}

#[test]
fn the_approved_look_is_kept_on_every_page() {
    passed("look", 1);
}

#[test]
fn nothing_moves_while_the_window_rests() {
    passed("rest", 1);
}

#[test]
fn only_a_full_hold_hands_a_rule_to_leko() {
    passed("hold", 1);
}

#[test]
fn a_canvas_saved_by_the_earlier_page_still_opens() {
    passed("earlier canvas", 1);
}

#[test]
fn empty_and_failed_states_say_so() {
    passed("plain words", 1);
    passed("appears", 1);
}

#[test]
fn every_page_fits_the_smallest_and_the_largest_window() {
    passed("fits", 2);
}

#[test]
fn an_unknown_option_shows_the_help_and_opens_nothing() {
    for options in [vec!["--rules"], vec!["--dev", "--check"]] {
        let run = Command::new(env!("CARGO_BIN_EXE_leko-canvas")).args(&options).output().unwrap();
        assert_eq!(run.status.code(), Some(2), "{options:?}");
        assert!(String::from_utf8_lossy(&run.stderr).contains("--dev"));
    }
}

/// Live reload is for drawing the page, so it must never reach the real rules.
#[test]
fn live_reload_refuses_the_folder_of_the_real_rules() {
    let home = tempfile::tempdir().unwrap();
    let real = home.path().join("Library/Application Support/Leko");
    std::fs::create_dir_all(&real).unwrap();
    let pointed = tempfile::tempdir().unwrap();
    let settings = serde_json::json!({ "store_path": real.join("rules.json") });
    std::fs::write(pointed.path().join("leko-settings.json"), settings.to_string()).unwrap();
    for folder in [real.as_path(), pointed.path()] {
        let run = Command::new(env!("CARGO_BIN_EXE_leko-canvas")).arg("--dev").env("HOME", home.path()).env("LEKO_PILL_CONFIG_DIR", folder).output().unwrap();
        let said = String::from_utf8_lossy(&run.stderr);
        assert!(!run.status.success() && said.contains("never works on the real rules"), "{said}");
    }
}
