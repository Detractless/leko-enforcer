//! The guards of `pill-at-rest` (below) and of `open-in-place` (the last three tests): the robot is gone from the code, only the files
//! named below may be deleted (the one list every older check reads), and the piece keeps the
//! size, folder, dash and protected path rules.

use super::{git, is_code, piece_files, piece_limits, root, touched};
use std::fs;
use std::path::{Path, PathBuf};

/// The corner capsule's drawing file, which an earlier piece moved to the strip's drawing file.
const CORNER_CAPSULE: &str = "ui/src/native/thread/corner_capsule.rs";
const STRIP_LAYERS: &str = "ui/src/native/model_strip/strip_layers.rs";

/// The term test's probe file, which `model-row-options` moved up one folder to keep `cards/` at 8 files.
const TERM_PROBE: &str = "tests/ui/native/cards/term-probe.mjs";
const TERM_PROBE_HOME: &str = "tests/ui/native/term-probe.mjs";

/// Every file that may be gone compared with `main`, spelled out: no pattern, no folder prefix.
/// The first thirteen are the robot's; the last two are files moved to a new home.
pub const MAY_BE_GONE: [&str; 15] = [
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
    TERM_PROBE,
];

/// The voice files that moved to core so the canvas window and `leko` build without the voice
/// program, each with its new home. One may be gone only while its new home exists.
const MOVED_TO_CORE: [(&str, &str); 16] = [
    ("voice_rs/dialogue/app-aliases.toml", "core/dialogue/app-aliases.toml"),
    ("voice_rs/dialogue/maeve.toml", "core/dialogue/maeve.toml"),
    ("voice_rs/src/app_catalog/aliases.rs", "core/src/app_catalog/aliases.rs"),
    ("voice_rs/src/app_catalog/app_list.rs", "core/src/app_catalog/app_list.rs"),
    ("voice_rs/src/app_catalog/bundle_names.rs", "core/src/app_catalog/bundle_names.rs"),
    ("voice_rs/src/app_catalog/edit_distance.rs", "core/src/app_catalog/edit_distance.rs"),
    ("voice_rs/src/app_catalog/mod.rs", "core/src/app_catalog/mod.rs"),
    ("voice_rs/src/app_catalog/name_match.rs", "core/src/app_catalog/name_match.rs"),
    ("voice_rs/src/app_catalog/scan.rs", "core/src/app_catalog/scan.rs"),
    ("voice_rs/src/app_catalog/scan_cache.rs", "core/src/app_catalog/scan_cache.rs"),
    ("voice_rs/src/dialog/setup/plist_read.rs", "core/src/io/plist_read.rs"),
    ("voice_rs/src/dialog/setup/running_apps.rs", "core/src/io/running_apps.rs"),
    ("voice_rs/src/dialog/spec/spec_wording/counts.rs", "core/src/seal_gate/counts.rs"),
    ("voice_rs/src/seal_gate/gated_change.rs", "core/src/seal_gate/gated_change.rs"),
    ("voice_rs/src/seal_gate/pomodoro_start.rs", "core/src/seal_gate/pomodoro_start.rs"),
    ("voice_rs/src/seal_gate/unlock_start.rs", "core/src/seal_gate/unlock_start.rs"),
];

/// Whether `path` may be gone: it is on a list exactly, and a moved file only while its new
/// home exists (the strip's drawing file for the corner capsule, the probe one folder up, core).
pub fn may_be_gone(path: &str, root: &Path) -> bool {
    if let Some((_, home)) = MOVED_TO_CORE.iter().find(|(old, _)| *old == path) {
        return root.join(home).is_file();
    }
    let home = match path { CORNER_CAPSULE => Some(STRIP_LAYERS), TERM_PROBE => Some(TERM_PROBE_HOME), _ => None };
    MAY_BE_GONE.contains(&path) && home.map_or(true, |h| root.join(h).is_file())
}

/// The check the older guards share: no file of the bar's own folders is deleted compared with
/// `main` but the listed ones. Files outside those folders belong to other work.
pub fn only_listed_files_are_gone() {
    let root = root();
    let status = git(&["diff", "--name-status", "--no-renames", "main", "--", "ui", "voice_rs", "cli", "tests/ui"]);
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
    assert_eq!(MAY_BE_GONE.len(), 15, "the list holds the thirteen robot paths and the two moved files");
    for entry in MAY_BE_GONE {
        assert!(!entry.contains(['*', '?', '[', ']', '{', '}']), "{entry} is a pattern");
        assert!(!entry.ends_with('/') && entry.rsplit('/').next().unwrap().contains('.'), "{entry} is not a literal file path");
        // A listed path is one a saved version once held as a file, never an invented one.
        assert!(!git(&["rev-list", "-1", "HEAD", "--", entry]).trim().is_empty(), "{entry} was never a file of the project");
    }
    let mut sorted = MAY_BE_GONE.to_vec();
    sorted.sort();
    sorted.dedup();
    assert_eq!(sorted.len(), 15, "no entry twice");
    for planted in ["ui/src/native/app.rs", "ui/src/native/robot_art/other.rs", "ui/src/native/robot_art", "ui/src/native/robot_art/", "ui/assets", "ui/tests/robot_vector/extra.rs", "Cargo.lock"] {
        assert!(!may_be_gone(planted, &root), "{planted} is refused");
    }
    assert!(may_be_gone("ui/assets/robot.svg", &root), "a listed path passes");
    assert_eq!(may_be_gone(TERM_PROBE, &root), root.join(TERM_PROBE_HOME).is_file(), "the moved probe passes only while its new home exists");
    assert!(!may_be_gone(TERM_PROBE_HOME, &root), "the new home of the probe is guarded like any other file");
    // Every older check reads this list, itself or through the shared limits, and no longer
    // carries a list of its own. The shared limits read it in one place.
    for (name, text, uses) in [
        ("main.rs", include_str!("main.rs"), 4),
        ("download_rules.rs", include_str!("download_rules.rs"), 1),
        ("local_pick_rules.rs", include_str!("local_pick_rules.rs"), 1),
    ] {
        let reads = text.matches("pill_rules::only_listed_files_are_gone()").count() + text.matches("piece_limits::keeps_the_limits(").count();
        assert_eq!(reads, uses, "{name} reads the one list");
        assert!(!text.contains("starts_with('D')"), "{name} has no list of its own");
    }
    let limits = include_str!("piece_limits.rs");
    assert_eq!(limits.matches("pill_rules::only_listed_files_are_gone()").count(), 1, "the shared limits read the one list");
    assert!(!limits.contains("starts_with('D')"), "the shared limits have no list of their own");
    only_listed_files_are_gone();
    println!("only the approved robot files are gone and every other file is still guarded: ok");
}

#[test]
fn the_pill_at_rest_keeps_every_size_folder_dash_and_protected_path_rule() {
    let files = piece_files(&["rest_pill/mod.rs", "rest_pill/pill_sizes.rs", "rest_pill/pill_draw.rs", "rest_pill/saved_spot.rs", "rest_pill/pill_press_tests.rs", "pill_probes/pill_scenes.rs", "model_bar_guard/pill_rules.rs", "icon_paths/path_data.rs"], touched());
    piece_limits::fresh_files_are_named_for_their_job();
    piece_limits::keeps_the_limits(&files, &[piece_limits::PILL_PACKAGE, piece_limits::CARD_FLOW]);
    println!("the pill at rest keeps every size folder dash and protected path rule: ok");
}

/// AC-010 of `open-in-place`: nothing under `ui/src` sends the word that ended the app, and the
/// voice service's quit steps and their 3 tests are the same as in commit 39bfd63.
#[test]
fn nothing_in_the_bar_sends_app_exit_and_the_quit_steps_stay_unused() {
    let root = root();
    let mut files = Vec::new();
    code_under(&root.join("ui/src"), &mut files);
    assert!(files.len() > 50, "only {} code files were found", files.len());
    for file in &files {
        let text = fs::read_to_string(file).unwrap();
        assert!(!text.contains("\"app_exit\"") && !text.contains("post(\"app_exit"), "{} sends the word app_exit", file.display());
    }
    for path in ["voice_rs/src/settings_exit/app_exit.rs", "voice_rs/tests/app_exit/main.rs"] {
        let was = git(&["show", &format!("39bfd63:{path}")]);
        assert_eq!(fs::read_to_string(root.join(path)).unwrap(), was, "{path} is changed");
    }
    let tests = fs::read_to_string(root.join("voice_rs/tests/app_exit/main.rs")).unwrap();
    assert_eq!(tests.matches("#[test]").count(), 3, "the 3 quit tests are still there");
    println!("nothing in the bar sends app exit and the quit steps stay unused: ok");
}

/// AC-015 of `open-in-place`: the one vocabulary says "Exit" shuts the bar back to the pill.
#[test]
fn the_vocabulary_says_exit_shuts_the_bar_back_to_the_pill() {
    let text = fs::read_to_string(root().join("docs/vocab/USER_VOCABULARY.md")).unwrap();
    assert!(text.contains("\"Exit\" shuts the bar back to the pill and the app keeps running"), "the Exit sentence is missing");
    // The pill's look has changed since (a later piece owns its size); what stays is that the
    // vocabulary names the pill as the thing that shows at rest.
    let named = text.split("The pill, a small ").nth(1).and_then(|rest| rest.split('.').next()).is_some_and(|s| s.ends_with(", is what shows at rest"));
    assert!(named, "the pill at rest is not named");
    for line in text.lines().filter(|l| l.contains("Exit")) {
        for gone in ["app_exit", "unloads", "launch entry", "ends itself", "ends the app"] {
            assert!(!line.contains(gone), "a line about Exit still says {gone}: {line}");
        }
    }
    println!("the vocabulary says exit shuts the bar back to the pill: ok");
}

/// AC-017 of `open-in-place`: the same size, folder, dash and protected path rules, one new file.
#[test]
fn the_bar_in_place_keeps_every_size_folder_dash_and_protected_path_rule() {
    let named = [
        "corner_column/open_in_place.rs", "corner_column/placement.rs", "native/app.rs", "footer/footer_window.rs", "native/controller.rs",
        "settings_pages/page_rows.rs", "rest_pill/pill_press_tests.rs", "model_bar_guard/pill_rules.rs", "model_bar_guard/main.rs",
    ];
    piece_limits::fresh_files_are_named_for_their_job();
    piece_limits::keeps_the_limits(&piece_files(&named, touched()), &[piece_limits::PILL_PACKAGE, piece_limits::CARD_FLOW]);
    println!("the bar in place keeps every size folder dash and protected path rule: ok");
}

/// AC-012 of `pill-grow`: the same size, folder, dash and protected path rules, two new files.
#[test]
fn the_grow_keeps_every_size_folder_dash_and_protected_path_rule() {
    let files = piece_files(&["rest_pill/grow_steps.rs", "rest_pill/grow_layers.rs", "native/app.rs", "native/card_layers.rs", "native/pill_layers.rs", "model_bar_guard/pill_rules.rs"], touched());
    piece_limits::fresh_files_are_named_for_their_job();
    piece_limits::keeps_the_limits(&files, &[piece_limits::PILL_PACKAGE, piece_limits::CARD_FLOW]);
    println!("the grow keeps every size folder dash and protected path rule: ok");
}
