//! Opens the real window unseen, in a throwaway folder, and uses every top button.
#![cfg(target_os = "macos")]

use std::process::Command;

#[test]
fn the_window_opens_with_no_page_errors_and_every_button_works() {
    let run = Command::new(env!("CARGO_BIN_EXE_leko-canvas")).arg("--check").output().unwrap();
    let said = String::from_utf8_lossy(&run.stdout);
    assert!(run.status.success(), "{said}{}", String::from_utf8_lossy(&run.stderr));
    assert!(said.contains("every button works"), "{said}");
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
