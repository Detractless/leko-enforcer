//! The limits every finished piece of the bar keeps, written once: file size, no long dash,
//! folder size, no deleted file, no new package and no change under the protected paths.

use super::{folder_cap, git, is_code, lock_packages, pill_rules, root};
use std::fs;
use std::path::PathBuf;

/// The paths no piece of the bar may change.
const PROTECTED: [&str; 12] = [
    "src/blocker-extension", "src/page-regions/regions.mjs", "daemon/src/page_facts.rs", "glide/src/msi", "glide/src/prompt.rs",
    "glide/src/types.rs", "glide/src/tokenizer.rs", "glide/src/model_store.rs", "glide/src/pass_k/prompts.rs", "glide/src/pass_k/stages.rs",
    "glide/src/bin/glide_cpu_bench/manifest.rs", "glide/src/q8_gates/self_contained.rs",
];

/// The pill's package file, which most pieces also leave as it is in main.
pub const PILL_PACKAGE: &str = "ui/Cargo.toml";
/// The card flow file, which the pieces after the first also leave as it is in main.
pub const CARD_FLOW: &str = "ui/src/native/card_flow.rs";

/// Every code file changed or added under `folders` compared with main, plus the files not saved
/// yet. Comparing with main keeps the check alive after the work is saved.
pub fn changed_code(folders: &[&str]) -> Vec<String> {
    let changed = git(&[&["diff", "--name-only", "main", "--"][..], folders].concat());
    let fresh = git(&[&["ls-files", "--others", "--exclude-standard", "--"][..], folders].concat());
    let mut files: Vec<String> = changed.lines().chain(fresh.lines()).map(str::to_string).filter(|f| is_code(&root().join(f))).collect();
    files.sort();
    files.dedup();
    files
}

/// The limits on a piece whose code files are `files`. `also` names the paths the piece leaves
/// as they are in main on top of the protected ones.
pub fn keeps_the_limits(files: &[String], also: &[&str]) {
    let root = root();
    // At most 349 lines a file and no long dash.
    for file in files {
        let text = fs::read_to_string(root.join(file)).unwrap();
        assert!(text.lines().count() <= 349, "{file} has {} lines", text.lines().count());
        assert!(!text.contains('\u{2014}') && !text.contains('\u{2013}'), "{file} has an em or en dash");
    }
    // At most 8 code files in every folder they sit in.
    let mut folders: Vec<PathBuf> = files.iter().map(|f| root.join(f).parent().unwrap().to_path_buf()).collect();
    folders.sort();
    folders.dedup();
    folders.iter().for_each(|folder| folder_cap(folder));
    // No file is deleted but the ones on the one list.
    pill_rules::only_listed_files_are_gone();
    // Cargo.lock gains no package that main does not have.
    let before = lock_packages(&git(&["show", "main:Cargo.lock"]));
    let now = lock_packages(&fs::read_to_string(root.join("Cargo.lock")).unwrap());
    let added: Vec<&String> = now.iter().filter(|p| !before.contains(p)).collect();
    assert!(!before.is_empty() && added.is_empty(), "Cargo.lock gained packages: {added:?}");
    // Nothing under the protected paths differs from main, saved or not.
    let protected = [&PROTECTED[..], also].concat();
    let changed = git(&[&["diff", "--name-only", "main", "--"][..], &protected[..]].concat());
    let fresh = git(&[&["ls-files", "--others", "--exclude-standard", "--"][..], &protected[..]].concat());
    assert!(changed.trim().is_empty() && fresh.trim().is_empty(), "protected paths touched: {changed} {fresh}");
}

/// A Rust file not saved yet is snake_case and has no catch-all word in its name.
pub fn fresh_files_are_named_for_their_job() {
    let fresh = git(&["ls-files", "--others", "--exclude-standard", "--", "ui", "voice_rs", "cli", "tests/ui"]);
    for file in fresh.lines().filter(|f| f.ends_with(".rs")) {
        let name = file.rsplit('/').next().unwrap();
        assert!(name.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_' || c == '.'), "{file} is not snake_case");
        for word in ["utils", "helpers", "misc", "common", "shared", "manager", "temp", "new", "old", "final", "copy", "v2"] {
            assert!(!name.trim_end_matches(".rs").split('_').any(|part| part == word), "{file} has the catch-all word {word}");
        }
    }
}
