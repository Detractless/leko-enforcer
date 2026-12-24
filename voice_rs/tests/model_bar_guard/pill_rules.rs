//! AC-014, AC-015 and AC-017 of `pill-at-rest`: the robot is gone from the code, only the files
//! named below may be deleted (the one list every older check reads), and the piece keeps the
//! size, folder, dash and protected path rules.

use super::{git, is_code, lock_packages, root, touched};
use std::fs;
use std::path::{Path, PathBuf};

/// The corner capsule's drawing file, which an earlier piece moved to the strip's drawing file.
const CORNER_CAPSULE: &str = "ui/src/native/thread/corner_capsule.rs";
const STRIP_LAYERS: &str = "ui/src/native/model_strip/strip_layers.rs";

/// Every file that may be gone compared with `main`, spelled out: no pattern, no folder prefix.
/// The first thirteen are the robot's; the last is the earlier piece's moved file.
pub const MAY_BE_GONE: [&str; 14] = [
    "ui/assets/robot.svg",
    "ui/src/native/robot_art/antenna_glow.rs",
    "ui/src/native/robot_art/gradient_defs.rs",
    "ui/src/native/robot_art/mod.rs",
    "ui/src/native/robot_art/paint.rs",
    "ui/src/native/robot_art/part_layers.rs",
    "ui/src/native/robot_art/path_data.rs",
    "ui/src/native/robot_art/transform_list.rs",
    "ui/src/native/robot_art/xml_tree.rs",
    "ui/tests/robot_vector/fidelity.rs",
    "ui/tests/robot_vector/main.rs",
    "ui/tests/robot_vector/parts.rs",
    "ui/tests/robot_vector/reference@2x.png",
    CORNER_CAPSULE,
];

/// Whether `path` may be gone: it is on the list exactly, and the corner capsule's file only
/// while the strip's drawing file, its new home, exists.
pub fn may_be_gone(path: &str, root: &Path) -> bool {
    MAY_BE_GONE.contains(&path) && (path != CORNER_CAPSULE || root.join(STRIP_LAYERS).is_file())
}

/// The check the older guards share: no file is deleted compared with `main` but the listed ones.
pub fn only_listed_files_are_gone() {
    let root = root();
    let status = git(&["diff", "--name-status", "--no-renames", "main"]);
    for line in status.lines().filter(|l| l.starts_with('D')) {
        let gone = line[1..].trim();
        assert!(may_be_gone(gone, &root), "a file was deleted: {gone}");
    }
}

fn code_under(folder: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(folder) else { return };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() { code_under(&path, out) } else if is_code(&path) { out.push(path) }
    }
}

#[test]
fn the_robot_is_gone_and_the_icons_keep_their_path_reader() {
    let root = root();
    let mut files = Vec::new();
    for folder in ["ui/src", "tests/ui"] { code_under(&root.join(folder), &mut files); }
    assert!(files.len() > 50, "only {} code files were found", files.len());
    // One test of the saved spot is named for the old build's robot, as its contract says; those
    // two phrases in that one file are the only mentions left.
    let exempt = ["a_spot_saved_by_the_robot_build_puts_the_pill_at_the_robots_lower_middle", "a spot saved by the robot build puts the pill at the robots lower middle"];
    for file in &files {
        let mut text = fs::read_to_string(file).unwrap().to_lowercase();
        if file.ends_with("native/rest_pill/saved_spot.rs") { for phrase in exempt { text = text.replace(phrase, ""); } }
        assert!(!text.contains("robot"), "{} still says robot", file.display());
    }
    let reader = root.join("ui/src/native/icon_paths/path_data.rs");
    assert!(reader.is_file(), "the path reader lives at icon_paths/path_data.rs");
    assert!(!root.join("ui/src/native/icon_paths/mod.rs").exists(), "icon_paths has no mod.rs of its own");
    let declared = fs::read_to_string(root.join("ui/src/native/mod.rs")).unwrap();
    assert!(declared.contains("pub mod icon_paths { pub mod path_data; }"), "native/mod.rs declares it inline");
    for user in ["model_strip/strip_layers.rs", "model_strip/models_icons/icon_art.rs", "settings_pages/state_icons.rs"] {
        let text = fs::read_to_string(root.join("ui/src/native").join(user)).unwrap();
        assert!(text.contains("icon_paths::path_data"), "{user} reads paths from the path reader");
    }
    println!("the robot is gone and the icons keep their path reader: ok");
}

#[test]
fn only_the_approved_robot_files_are_gone_and_every_other_file_is_still_guarded() {
    let root = root();
    assert_eq!(MAY_BE_GONE.len(), 14, "the list holds the thirteen robot paths and the moved capsule file");
    for entry in MAY_BE_GONE {
        assert!(!entry.contains(['*', '?', '[', ']', '{', '}']), "{entry} is a pattern");
        assert!(!entry.ends_with('/') && entry.rsplit('/').next().unwrap().contains('.'), "{entry} is not a literal file path");
        assert!(git(&["ls-tree", "--name-only", "main", entry]).trim() == entry, "{entry} is not a file on main");
    }
    let mut sorted = MAY_BE_GONE.to_vec();
    sorted.sort();
    sorted.dedup();
    assert_eq!(sorted.len(), 14, "no entry twice");
    for planted in ["ui/src/native/app.rs", "ui/src/native/robot_art/other.rs", "ui/src/native/robot_art", "ui/src/native/robot_art/", "ui/assets", "ui/tests/robot_vector/extra.rs", "Cargo.lock"] {
        assert!(!may_be_gone(planted, &root), "{planted} is refused");
    }
    assert!(may_be_gone("ui/assets/robot.svg", &root), "a listed path passes");
    // Every older check reads this list and no longer carries a list of its own.
    for (name, text, uses) in [
        ("main.rs", include_str!("main.rs"), 4),
        ("download_rules.rs", include_str!("download_rules.rs"), 1),
        ("local_pick_rules.rs", include_str!("local_pick_rules.rs"), 1),
    ] {
        assert_eq!(text.matches("pill_rules::only_listed_files_are_gone()").count(), uses, "{name} reads the one list");
        assert!(!text.contains("starts_with('D')"), "{name} has no list of its own");
    }
    only_listed_files_are_gone();
    println!("only the approved robot files are gone and every other file is still guarded: ok");
}

#[test]
fn the_pill_at_rest_keeps_every_size_folder_dash_and_protected_path_rule() {
    let root = root();
    let files = touched();
    for needed in ["rest_pill/mod.rs", "rest_pill/pill_sizes.rs", "rest_pill/pill_draw.rs", "rest_pill/saved_spot.rs", "rest_pill/pill_press_tests.rs", "pill_probes/pill_scenes.rs", "model_bar_guard/pill_rules.rs", "icon_paths/path_data.rs"] {
        assert!(files.iter().any(|f| f.ends_with(needed)), "{needed} was not found among the touched files: {files:?}");
    }
    for file in &files {
        let text = fs::read_to_string(root.join(file)).unwrap();
        assert!(text.lines().count() <= 349, "{file} has {} lines", text.lines().count());
        assert!(!text.contains('\u{2014}') && !text.contains('\u{2013}'), "{file} has an em or en dash");
    }
    let fresh = git(&["ls-files", "--others", "--exclude-standard", "--", "ui", "voice_rs", "cli", "tests/ui"]);
    for file in fresh.lines().filter(|f| f.ends_with(".rs")) {
        let name = file.rsplit('/').next().unwrap();
        assert!(name.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_' || c == '.'), "{file} is not snake_case");
        for word in ["utils", "helpers", "misc", "common", "shared", "manager", "temp", "new", "old", "final", "copy", "v2"] {
            assert!(!name.trim_end_matches(".rs").split('_').any(|part| part == word), "{file} has the catch-all word {word}");
        }
    }
    let mut folders: Vec<PathBuf> = files.iter().map(|f| root.join(f).parent().unwrap().to_path_buf()).collect();
    folders.sort();
    folders.dedup();
    for folder in &folders {
        let count = fs::read_dir(folder).unwrap().flatten().filter(|e| is_code(&e.path())).count();
        assert!(count <= 8, "{} holds {count} code files (more than 8)", folder.display());
    }
    only_listed_files_are_gone();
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
    let added = git(&[&["ls-files", "--others", "--exclude-standard", "--"][..], &protected[..]].concat());
    assert!(changed.trim().is_empty() && added.trim().is_empty(), "protected paths touched: {changed} {added}");
    println!("the pill at rest keeps every size folder dash and protected path rule: ok");
}
