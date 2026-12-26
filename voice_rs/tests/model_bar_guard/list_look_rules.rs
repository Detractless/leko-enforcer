//! The queue `model-list-look`: each piece (`local-cloud-look`, `settings-back-arrow`) keeps the
//! size, folder, dash, deleted file, lock file and protected path rules, and every test its
//! contract cites exists. The checks are written once in `piece_rules`.

use super::{git, is_code, lock_packages, root};
use std::fs;
use std::path::{Path, PathBuf};

/// The saved version this queue started from. Comparing with it, and not with the latest saved
/// version, keeps the checks alive after the work is saved.
const BASE: &str = "288540f54d61bbc9ff9ee72ea3b4ac798c9d9261";

/// The folders whose code this piece adds or changes.
const CRATES: [&str; 5] = ["ui", "voice_rs", "cli", "tests/ui", "platform"];

/// Every code file changed or added in these folders compared with main, plus the unsaved ones.
fn changed_code() -> Vec<String> {
    let changed = git(&[&["diff", "--name-only", "main", "--"][..], &CRATES[..]].concat());
    let fresh = git(&[&["ls-files", "--others", "--exclude-standard", "--"][..], &CRATES[..]].concat());
    let mut files: Vec<String> = changed.lines().chain(fresh.lines()).map(str::to_string).filter(|f| is_code(&root().join(f))).collect();
    files.sort();
    files.dedup();
    files
}

/// The text of every code file in a folder, for a test whose `main.rs` lists module files beside it.
pub fn sources_beside(dir: &Path) -> Vec<String> {
    let (mut out, mut todo) = (Vec::new(), vec![dir.to_path_buf()]);
    while let Some(p) = todo.pop() {
        if p.is_dir() {
            todo.extend(fs::read_dir(&p).unwrap().flatten().map(|e| e.path()));
        } else if is_code(&p) {
            out.push(fs::read_to_string(&p).unwrap());
        }
    }
    out
}

/// Piece 1, `local-cloud-look`: the size, folder, dash, deleted file, lock file, protected path and cited test rules.
pub fn size_folder_dash_and_protected_path_rules() {
    piece_rules("local-cloud-look", &[
        "model_strip/strip_lists.rs", "model_strip/strip_sizes.rs", "model_strip/strip_layers.rs", "model_strip/local_pick/bar_rows.rs",
        "model_strip/strip_shown_tests.rs", "daily_driver/settings_refresh.rs", "pill_probes/page_scenes.rs",
        "model_choice/model_list.rs", "tests/model_list/turn_tests.rs", "model_bar_guard/list_look_rules.rs",
    ]);
}

/// Piece 2, `settings-back-arrow`: the same rules, with the files its work changes.
pub fn settings_back_arrow_rules() {
    piece_rules("settings-back-arrow", &[
        "model_strip/strip_lists.rs", "settings_pages/page_layers.rs", "settings_pages/page_stack.rs", "pill_probes/page_scenes.rs",
        "controller/thread_actions.rs", "model_bar_guard/list_look_rules.rs", "model_bar_guard/main.rs",
    ]);
}

/// Piece 3, `model-remove`: the same rules, with the files its work changes (the Trash call sits in `platform/`).
pub fn model_remove_rules() {
    piece_rules("model-remove", &[
        "removal/mod.rs", "removal/removed_list.rs", "removal/folder_move.rs", "model_choice/model_actions.rs", "model_choice/model_list.rs",
        "downloads/mod.rs", "tests/model_remove/main.rs", "macos/src/trash_move.rs", "model_bar_guard/list_look_rules.rs", "model_bar_guard/main.rs",
    ]);
}

/// Piece 4, `model-row-options`: the same rules, with the files its work changes.
pub fn model_row_options_rules() {
    piece_rules("model-row-options", &[
        "settings_pages/one_model/mod.rs", "settings_pages/one_model/option_rows.rs", "settings_pages/one_model/info_lines.rs",
        "settings_pages/one_model/option_layers.rs", "settings_pages/page_stack.rs", "settings_pages/add_model/add_rows.rs",
        "controller/thread_actions.rs", "pill_probes/page_scenes.rs", "cards/pill-native-model-options.test.mjs",
        "model_bar_guard/list_look_rules.rs", "model_bar_guard/main.rs",
    ]);
}

/// Piece `wide-model-pages`: the date of a model is labelled "Upload date" in the one vocabulary
/// (the words and the ladder), and the older label is nowhere in them.
pub fn the_upload_date_label_is_in_the_vocabulary() {
    let root = root();
    for file in ["docs/vocab/USER_VOCABULARY.md", "docs/vocab/leko-ladder.json"] {
        let text = fs::read_to_string(root.join(file)).unwrap();
        assert!(text.contains("Upload date"), "{file} lacks the label Upload date");
        assert!(!text.contains("On Hugging Face since"), "{file} still holds the older date label");
    }
}

/// Every code file under `dir` with its text.
fn code_under(dir: &Path) -> Vec<(PathBuf, String)> {
    let (mut out, mut todo) = (Vec::new(), vec![dir.to_path_buf()]);
    while let Some(p) = todo.pop() {
        if p.is_dir() {
            todo.extend(fs::read_dir(&p).unwrap().flatten().map(|e| e.path()));
        } else if is_code(&p) {
            out.push((p.clone(), fs::read_to_string(&p).unwrap()));
        }
    }
    out
}

/// AC-013 of `model-remove`: no remove test names the real Trash step, the Trash folder, the real
/// models folder or the home folder, and the real Trash step is named in one place of the service.
pub fn no_remove_test_reaches_the_real_trash_or_models_folder() {
    let root = root();
    let tests = code_under(&root.join("voice_rs/tests/model_remove"));
    assert!(tests.len() >= 4, "the remove tests were not found");
    for (path, text) in &tests {
        for needle in ["move_to_trash", "trash_move", ".Trash", "Application Support/Leko", "home_dir", "HOME", "/Users/", "~/"] {
            assert!(!text.contains(needle), "{} names {needle}", path.display());
        }
    }
    let uses: Vec<PathBuf> = code_under(&root.join("voice_rs/src")).into_iter().filter(|(_, t)| t.contains("move_to_trash")).map(|(p, _)| p).collect();
    assert_eq!(uses.len(), 1, "the real Trash function is named in one place: {uses:?}");
    assert!(uses[0].ends_with("model_choice/removal/mod.rs"), "{uses:?}");
    let text = fs::read_to_string(&uses[0]).unwrap();
    assert_eq!(text.matches("move_to_trash").count(), 1, "named once");
}

/// The rules every piece of the queue keeps: `needed` names files the piece must have touched,
/// and the piece's own contract names the tests that must exist. A later piece adds a few lines
/// that call this with its contract name and its files.
fn piece_rules(contract: &str, needed: &[&str]) {
    let root = root();
    let files = changed_code();
    for needed in needed {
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
    super::pill_rules::only_listed_files_are_gone();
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
    // Paths earlier work moved from main; this queue leaves them as they were when it started.
    let held = ["Cargo.lock", "voice_rs/src/settings_exit/app_exit.rs", "voice_rs/tests/app_exit/main.rs", "tests/ui/native/rules-layout.test.mjs"];
    let moved = git(&[&["diff", "--name-only", BASE, "--"][..], &held[..]].concat());
    assert!(moved.trim().is_empty(), "paths this piece must not touch changed: {moved}");
    // The two files that must not grow: the voice entry file and the replies file.
    for file in ["voice_rs/src/main.rs", "voice_rs/src/replies.rs"] {
        let now = fs::read_to_string(root.join(file)).unwrap().lines().count();
        let was = git(&["show", &format!("{BASE}:{file}")]).lines().count();
        assert!(now <= was, "{file} grew from {was} to {now} lines");
    }
    // Every test this piece's contract cites exists, in its file or in a module file beside a test `main.rs`.
    let text = fs::read_to_string(root.join(format!(".agent/contracts/{contract}.md"))).unwrap();
    let mut checked = 0;
    for line in text.lines().filter_map(|l| l.trim().strip_prefix("- evidence: ")) {
        // A line naming a file and a line number (no test name) is a text check, not a test.
        let Some((file, name)) = line.split_once(" \"") else { continue };
        // A test in a `.mjs` file is found by its quoted title, a Rust test by its function name.
        let name = name.trim_end_matches('"');
        let needle = if file.ends_with(".mjs") { format!("'{name}'") } else { format!("fn {name}(") };
        let path = root.join(file);
        let mut sources = vec![fs::read_to_string(&path).unwrap_or_else(|_| panic!("{file} is gone"))];
        if file.ends_with("/main.rs") && file.contains("/tests/") {
            sources.extend(sources_beside(path.parent().unwrap()));
        }
        assert!(sources.iter().any(|s| s.contains(&needle)), "{contract}: {file} no longer has the test {line}");
        checked += 1;
    }
    assert!(checked >= 1, "{contract} names no tests");
}
