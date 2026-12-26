//! AC-018 of `model-strip`: the model strip keeps the size, folder, dash and protected path rules.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

mod download_rules;
mod list_look_rules;
mod local_pick_rules;
mod pill_rules;

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).parent().unwrap().to_path_buf()
}

fn git(args: &[&str]) -> String {
    let out = Command::new("git").args(["-C", root().to_str().unwrap()]).args(args).output().unwrap();
    assert!(out.status.success(), "git {args:?} failed");
    String::from_utf8_lossy(&out.stdout).into_owned()
}

fn is_code(path: &Path) -> bool {
    path.is_file() && matches!(path.extension().and_then(|e| e.to_str()), Some("rs" | "mjs" | "js" | "py"))
}

/// Every code file changed or added in the crates this work touches, compared with the main
/// version, plus the files not saved yet. Comparing with main keeps the check alive after the
/// work is saved.
fn touched() -> Vec<String> {
    let crates = ["ui", "voice_rs", "cli", "tests/ui"];
    let changed = git(&[&["diff", "--name-only", "main", "--"][..], &crates[..]].concat());
    let fresh = git(&[&["ls-files", "--others", "--exclude-standard", "--"][..], &crates[..]].concat());
    let mut files: Vec<String> = changed.lines().chain(fresh.lines()).map(str::to_string).filter(|f| is_code(&root().join(f))).collect();
    files.sort();
    files.dedup();
    files
}

fn lock_packages(lock: &str) -> Vec<String> {
    lock.split("[[package]]").skip(1).map(|p| p.lines().filter(|l| l.starts_with("name = ") || l.starts_with("version = ")).collect::<Vec<_>>().join(" ")).collect()
}

#[test]
fn the_model_strip_keeps_every_size_folder_dash_and_protected_path_rule() {
    let root = root();
    let files = touched();
    assert!(files.iter().any(|f| f.ends_with("model_strip/strip_lists.rs")), "the strip files were not found: {files:?}");

    // At most 349 lines a file and no long dash, in every code file this piece adds or changes.
    for file in &files {
        let text = fs::read_to_string(root.join(file)).unwrap();
        assert!(text.lines().count() <= 349, "{file} has {} lines", text.lines().count());
        assert!(!text.contains('\u{2014}') && !text.contains('\u{2013}'), "{file} has an em or en dash");
    }

    // At most 8 code files in every folder they sit in.
    let mut folders: Vec<PathBuf> = files.iter().map(|f| root.join(f).parent().unwrap().to_path_buf()).collect();
    folders.sort();
    folders.dedup();
    for folder in &folders {
        let count = fs::read_dir(folder).unwrap().flatten().filter(|e| is_code(&e.path())).count();
        assert!(count <= 8, "{} holds {count} code files (more than 8)", folder.display());
    }

    // No file is deleted but the ones the one list in `pill_rules` names.
    pill_rules::only_listed_files_are_gone();

    // Cargo.lock gains no package.
    let before = lock_packages(&git(&["show", "main:Cargo.lock"]));
    let now = lock_packages(&fs::read_to_string(root.join("Cargo.lock")).unwrap());
    let added: Vec<&String> = now.iter().filter(|p| !before.contains(p)).collect();
    assert!(!before.is_empty() && added.is_empty(), "Cargo.lock gained packages: {added:?}");

    // Two files are the same as in main, and nothing under the protected paths differs.
    for file in ["ui/Cargo.toml", "ui/src/native/card_flow.rs"] {
        assert_eq!(fs::read_to_string(root.join(file)).unwrap(), git(&["show", &format!("main:{file}")]), "{file} differs from main");
    }
    let protected = [
        "src/blocker-extension", "src/page-regions/regions.mjs", "daemon/src/page_facts.rs", "glide/src/msi", "glide/src/prompt.rs",
        "glide/src/types.rs", "glide/src/tokenizer.rs", "glide/src/model_store.rs", "glide/src/pass_k/prompts.rs", "glide/src/pass_k/stages.rs",
        "glide/src/bin/glide_cpu_bench/manifest.rs", "glide/src/q8_gates/self_contained.rs",
    ];
    let changed = git(&[&["diff", "--name-only", "main", "--"][..], &protected[..]].concat());
    let added = git(&[&["ls-files", "--others", "--exclude-standard", "--"][..], &protected[..]].concat());
    assert!(changed.trim().is_empty() && added.trim().is_empty(), "protected paths touched: {changed} {added}");
}

/// AC-016 of `model-choice`: the choice of model keeps the same size, folder, dash and protected path rules.
#[test]
fn the_model_choice_keeps_every_size_folder_dash_and_protected_path_rule() {
    let root = root();
    let files = touched();
    for needed in ["model_choice/chosen_model.rs", "model_choice/model_turn.rs", "model_choice/model_tools.rs", "src/replies.rs", "src/main.rs"] {
        assert!(files.iter().any(|f| f.ends_with(needed)), "{needed} was not found among the touched files: {files:?}");
    }
    for file in &files {
        let text = fs::read_to_string(root.join(file)).unwrap();
        assert!(text.lines().count() <= 349, "{file} has {} lines", text.lines().count());
        assert!(!text.contains('\u{2014}') && !text.contains('\u{2013}'), "{file} has an em or en dash");
    }
    let mut folders: Vec<PathBuf> = files.iter().map(|f| root.join(f).parent().unwrap().to_path_buf()).collect();
    folders.sort();
    folders.dedup();
    for folder in &folders {
        let count = fs::read_dir(folder).unwrap().flatten().filter(|e| is_code(&e.path())).count();
        assert!(count <= 8, "{} holds {count} code files (more than 8)", folder.display());
    }
    pill_rules::only_listed_files_are_gone();
    let before = lock_packages(&git(&["show", "main:Cargo.lock"]));
    let now = lock_packages(&fs::read_to_string(root.join("Cargo.lock")).unwrap());
    let added: Vec<&String> = now.iter().filter(|p| !before.contains(p)).collect();
    assert!(!before.is_empty() && added.is_empty(), "Cargo.lock gained packages: {added:?}");
    let protected = [
        "src/blocker-extension", "src/page-regions/regions.mjs", "daemon/src/page_facts.rs", "glide/src/msi", "glide/src/prompt.rs",
        "glide/src/types.rs", "glide/src/tokenizer.rs", "glide/src/model_store.rs", "glide/src/pass_k/prompts.rs", "glide/src/pass_k/stages.rs",
        "glide/src/bin/glide_cpu_bench/manifest.rs", "glide/src/q8_gates/self_contained.rs", "ui/Cargo.toml", "ui/src/native/card_flow.rs",
    ];
    let changed = git(&[&["diff", "--name-only", "main", "--"][..], &protected[..]].concat());
    let fresh = git(&[&["ls-files", "--others", "--exclude-standard", "--"][..], &protected[..]].concat());
    assert!(changed.trim().is_empty() && fresh.trim().is_empty(), "protected paths touched: {changed} {fresh}");
}

/// The three named swaps (file, cited name, name that replaces it): "Exit" no longer sends
/// `app_exit`, a press off the rows no longer shuts a page (a hold on the top row does), and the
/// Settings page also lists Time style and Models.
const SWAPS: [(&str, &str, &str); 3] = [
    ("ui/src/native/settings_pages/page_rows.rs", "the_settings_page_lists_mute_voice_a_line_and_exit_and_nothing_else", "the_settings_page_lists_its_rows_a_line_and_exit_and_nothing_else"),
    ("ui/src/native/settings_pages/page_rows.rs", "exit_sends_app_exit_once_and_closes_the_card", "exit_shuts_the_bar_to_the_pill_and_sends_no_app_exit"),
    ("ui/src/native/settings_pages/page_stack.rs", "a_press_off_the_rows_shuts_the_page_and_holding_it_does_not_open_it_again", "a_hold_on_the_top_row_shuts_the_pages_once_and_a_longer_hold_does_not_open_them_again"),
];

/// The name a finished contract's cited test has now: the new name for a swapped one, else the same.
fn current_name<'a>(file: &str, name: &'a str) -> &'a str {
    SWAPS.iter().find(|s| (s.0, s.1) == (file, name)).map_or(name, |s| s.2)
}

/// AC-013 of `settings-rows`, AC-016 of `open-in-place` and AC-009 of `settings-back-arrow`: every
/// test name the finished bar contracts cite as evidence still exists, with the three named swaps above.
#[test]
fn every_test_named_by_the_finished_bar_contracts_still_exists() {
    let root = root();
    let (mut checked, mut swapped) = (0, 0);
    for contract in ["model-strip", "model-choice", "pill-probes-png", "settings-rows", "local-cloud-look", "settings-back-arrow", "model-remove"] {
        let text = fs::read_to_string(root.join(format!(".agent/contracts/{contract}.md"))).unwrap();
        for line in text.lines().filter_map(|l| l.trim().strip_prefix("- evidence: ")) {
            // A line naming a file and a line number (no test name) is a text check, not a test.
            let Some((file, name)) = line.split_once(" \"") else { continue };
            let name = name.trim_end_matches('"');
            let mut source = fs::read_to_string(root.join(file)).unwrap_or_else(|_| panic!("{contract}: {file} is gone"));
            // A test named for the `main.rs` of a test folder may sit in a module file beside it.
            if file.ends_with("/main.rs") && file.contains("/tests/") { source += &list_look_rules::sources_beside(root.join(file).parent().unwrap()).join("\n"); }
            let wanted = current_name(file, name);
            assert!(source.contains(&format!("fn {wanted}(")), "{contract}: {file} no longer has the test {wanted}");
            if wanted != name { assert!(!source.contains(&format!("fn {name}(")), "the old name {name} must not stay on a test that checks the opposite"); swapped += 1; }
            checked += 1;
        }
    }
    assert_eq!(swapped, 3, "each of the three named swaps was used once");
    assert_eq!(checked, 18 + 16 + 4 + 14 + 10 + 10 + 15, "the seven finished contracts name 87 tests");
}

/// AC-028 of `models-page`: the Models page keeps the same size, folder, dash and protected path
/// rules, and every test name its own contract cites exists (a test named for a `main.rs` may sit
/// in a module file of the same folder).
#[test]
fn the_models_page_keeps_every_size_folder_dash_and_protected_path_rule() {
    let root = root();
    let files = touched();
    for needed in [
        "model_strip/strip_lists.rs", "model_strip/model_states.rs", "model_strip/strip_shown_tests.rs", "model_strip/models_icons/icon_art.rs",
        "settings_pages/model_rows.rs", "settings_pages/model_layers.rs", "settings_pages/page_rows.rs", "settings_pages/page_stack.rs",
        "pill_probes/page_scenes.rs", "daily_driver/poll.rs", "model_choice/model_list.rs", "model_choice/model_actions.rs",
        "model_choice/model_setup.rs", "tests/model_list/main.rs", "src/main.rs", "src/replies.rs", "src/ui_bridge.rs",
    ] {
        assert!(files.iter().any(|f| f.ends_with(needed)), "{needed} was not found among the touched files: {files:?}");
    }
    for file in &files {
        let text = fs::read_to_string(root.join(file)).unwrap();
        assert!(text.lines().count() <= 349, "{file} has {} lines", text.lines().count());
        assert!(!text.contains('\u{2014}') && !text.contains('\u{2013}'), "{file} has an em or en dash");
    }
    let mut folders: Vec<PathBuf> = files.iter().map(|f| root.join(f).parent().unwrap().to_path_buf()).collect();
    folders.sort();
    folders.dedup();
    for folder in &folders {
        let count = fs::read_dir(folder).unwrap().flatten().filter(|e| is_code(&e.path())).count();
        assert!(count <= 8, "{} holds {count} code files (more than 8)", folder.display());
    }
    pill_rules::only_listed_files_are_gone();
    let before = lock_packages(&git(&["show", "main:Cargo.lock"]));
    let now = lock_packages(&fs::read_to_string(root.join("Cargo.lock")).unwrap());
    let added: Vec<&String> = now.iter().filter(|p| !before.contains(p)).collect();
    assert!(!before.is_empty() && added.is_empty(), "Cargo.lock gained packages: {added:?}");
    let protected = [
        "src/blocker-extension", "src/page-regions/regions.mjs", "daemon/src/page_facts.rs", "glide/src/msi", "glide/src/prompt.rs",
        "glide/src/types.rs", "glide/src/tokenizer.rs", "glide/src/model_store.rs", "glide/src/pass_k/prompts.rs", "glide/src/pass_k/stages.rs",
        "glide/src/bin/glide_cpu_bench/manifest.rs", "glide/src/q8_gates/self_contained.rs", "ui/Cargo.toml", "ui/src/native/card_flow.rs",
    ];
    let changed = git(&[&["diff", "--name-only", "main", "--"][..], &protected[..]].concat());
    let fresh = git(&[&["ls-files", "--others", "--exclude-standard", "--"][..], &protected[..]].concat());
    assert!(changed.trim().is_empty() && fresh.trim().is_empty(), "protected paths touched: {changed} {fresh}");
    // Every test this contract cites exists in its file, or in a module file beside a test `main.rs`.
    let text = fs::read_to_string(root.join(".agent/contracts/models-page.md")).unwrap();
    let mut checked = 0;
    for line in text.lines().filter_map(|l| l.trim().strip_prefix("- evidence: ")) {
        let (file, name) = line.split_once(" \"").unwrap_or_else(|| panic!("odd evidence line {line}"));
        let needle = format!("fn {}(", name.trim_end_matches('"'));
        let path = root.join(file);
        let mut sources = vec![fs::read_to_string(&path).unwrap_or_else(|_| panic!("{file} is gone"))];
        if file.ends_with("/main.rs") && file.contains("/tests/") {
            sources.extend(fs::read_dir(path.parent().unwrap()).unwrap().flatten().filter(|e| is_code(&e.path())).map(|e| fs::read_to_string(e.path()).unwrap()));
        }
        assert!(sources.iter().any(|s| s.contains(&needle)), "models-page: {file} no longer has the test {line}");
        checked += 1;
    }
    assert_eq!(checked, 28, "the contract names 28 tests");
}

/// AC-028 of `model-download`: no test reaches the internet or the real models folder.
#[test]
fn no_download_test_reaches_the_internet_or_the_real_models_folder() {
    download_rules::no_outside_address_or_real_folder();
}

/// AC-029 of `model-download`: size, folder, dash, lock file, protected paths and cited tests.
#[test]
fn the_model_download_keeps_every_size_folder_dash_and_protected_path_rule() {
    download_rules::size_folder_dash_and_protected_path_rules();
}

/// AC-014 of `local-model-pick`: no test of the pick loads a real model or names the real models folder.
#[test]
fn no_model_pick_test_loads_a_real_model_or_names_the_real_models_folder() {
    local_pick_rules::no_real_model_or_real_folder();
}

/// AC-015 of `local-model-pick`: size, folder, dash, lock file, protected paths and cited tests.
#[test]
fn the_local_model_pick_keeps_every_size_folder_dash_and_protected_path_rule() {
    local_pick_rules::size_folder_dash_and_protected_path_rules();
}

/// AC-014 of `settings-rows`: the Settings rows keep the same size, folder, dash and protected path rules.
#[test]
fn the_settings_rows_keep_every_size_folder_dash_and_protected_path_rule() {
    let root = root();
    let files = touched();
    for needed in ["settings_pages/page_rows.rs", "settings_pages/page_sizes.rs", "settings_pages/page_layers.rs", "settings_pages/page_stack.rs", "pill_probes/page_scenes.rs", "settings_exit/app_exit.rs", "tests/app_exit/main.rs"] {
        assert!(files.iter().any(|f| f.ends_with(needed)), "{needed} was not found among the touched files: {files:?}");
    }
    for file in &files {
        let text = fs::read_to_string(root.join(file)).unwrap();
        assert!(text.lines().count() <= 349, "{file} has {} lines", text.lines().count());
        assert!(!text.contains('\u{2014}') && !text.contains('\u{2013}'), "{file} has an em or en dash");
    }
    let mut folders: Vec<PathBuf> = files.iter().map(|f| root.join(f).parent().unwrap().to_path_buf()).collect();
    folders.sort();
    folders.dedup();
    for folder in &folders {
        let count = fs::read_dir(folder).unwrap().flatten().filter(|e| is_code(&e.path())).count();
        assert!(count <= 8, "{} holds {count} code files (more than 8)", folder.display());
    }
    pill_rules::only_listed_files_are_gone();
    let before = lock_packages(&git(&["show", "main:Cargo.lock"]));
    let now = lock_packages(&fs::read_to_string(root.join("Cargo.lock")).unwrap());
    let added: Vec<&String> = now.iter().filter(|p| !before.contains(p)).collect();
    assert!(!before.is_empty() && added.is_empty(), "Cargo.lock gained packages: {added:?}");
    let protected = [
        "src/blocker-extension", "src/page-regions/regions.mjs", "daemon/src/page_facts.rs", "glide/src/msi", "glide/src/prompt.rs",
        "glide/src/types.rs", "glide/src/tokenizer.rs", "glide/src/model_store.rs", "glide/src/pass_k/prompts.rs", "glide/src/pass_k/stages.rs",
        "glide/src/bin/glide_cpu_bench/manifest.rs", "glide/src/q8_gates/self_contained.rs", "ui/Cargo.toml", "ui/src/native/card_flow.rs",
    ];
    let changed = git(&[&["diff", "--name-only", "main", "--"][..], &protected[..]].concat());
    let fresh = git(&[&["ls-files", "--others", "--exclude-standard", "--"][..], &protected[..]].concat());
    assert!(changed.trim().is_empty() && fresh.trim().is_empty(), "protected paths touched: {changed} {fresh}");
}

#[test]
fn the_local_cloud_look_keeps_every_size_folder_dash_and_protected_path_rule() {
    list_look_rules::size_folder_dash_and_protected_path_rules();
}

/// AC-010 of `settings-back-arrow`: size, folder, dash, lock file, protected paths and cited tests.
#[test]
fn the_settings_back_arrow_keeps_every_size_folder_dash_and_protected_path_rule() {
    list_look_rules::settings_back_arrow_rules();
}

/// AC-015 of `model-remove`: size, folder, dash, lock file, protected paths and cited tests.
#[test]
fn the_model_remove_keeps_every_size_folder_dash_and_protected_path_rule() {
    list_look_rules::model_remove_rules();
}

/// AC-017 of `model-row-options`: size, folder, dash, lock file, protected paths and cited tests.
#[test]
fn the_model_row_options_keep_every_size_folder_dash_and_protected_path_rule() {
    list_look_rules::model_row_options_rules();
}

/// AC-011 of `wide-model-pages`: the date label is in the vocabulary.
#[test]
fn the_upload_date_label_is_in_the_vocabulary() {
    list_look_rules::the_upload_date_label_is_in_the_vocabulary();
}

/// AC-013 of `model-remove`: no remove test touches the real Trash or the real models folder.
#[test]
fn no_remove_test_touches_the_real_trash_or_the_real_models_folder() {
    list_look_rules::no_remove_test_reaches_the_real_trash_or_models_folder();
}
