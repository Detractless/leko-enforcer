//! AC-014 and AC-015 of `local-model-pick`: no test of this piece loads a real model or names the
//! real models folder, and the piece keeps the size, folder, dash, lock file and protected path rules.

use super::{is_code, piece_limits, root};
use std::fs;
use std::path::PathBuf;

/// The folders whose code this piece adds or changes.
const CRATES: [&str; 4] = ["ui", "voice_rs", "cli", "tests/ui"];

/// The test files of this piece: a folder of voice tests, and the strip and probe tests.
const TESTS: [&str; 3] = ["voice_rs/tests/local_model_pick", "ui/src/native/model_strip/strip_shown_tests.rs", "ui/src/pill_probes/page_scenes.rs"];

fn files_under(path: &str) -> Vec<PathBuf> {
    let (mut out, mut todo) = (Vec::new(), vec![root().join(path)]);
    while let Some(p) = todo.pop() {
        if p.is_dir() {
            todo.extend(fs::read_dir(&p).unwrap().flatten().map(|e| e.path()));
        } else if is_code(&p) {
            out.push(p);
        }
    }
    out
}

/// AC-014: the tests run on made-up folders and a stand-in worker, and name nothing real.
pub fn no_real_model_or_real_folder() {
    // The places the real models and settings live in, written in two halves so this file names none of them.
    let real = [
        ["Application", " Support/Leko"].concat(), ["Library/", "Application Support"].concat(), ["~/", "Library"].concat(),
        ["dirs::", "data_dir"].concat(), ["dirs::", "home_dir"].concat(), ["$", "HOME"].concat(), ["/Us", "ers/"].concat(),
        ["launch", "ctl"].concat(), ["glide-eval", "-cli"].concat(), ["~/", "bin"].concat(),
    ];
    let mut seen = 0;
    for path in TESTS.iter().flat_map(|t| files_under(t)) {
        let text = fs::read_to_string(&path).unwrap();
        seen += 1;
        for (n, line) in text.lines().enumerate() {
            let at = format!("{}:{}", path.display(), n + 1);
            for bad in &real {
                assert!(!line.contains(bad.as_str()), "{at} reaches for a real place ({bad}): {line}");
            }
            // A worker in a test is always the stand-in script; a settings file is always in the temp folder.
            if line.contains("GlideWorker::new(") {
                assert!(line.contains("script"), "{at} starts a worker that is not the stand-in script: {line}");
            }
            if line.contains("pill-config.json") && !line.trim_start().starts_with("//") {
                assert!(line.contains("root.path()"), "{at} names a settings file outside the temp folder: {line}");
            }
        }
    }
    assert!(seen >= 7, "only {seen} test files were found");
    // The made-up world: a temp folder, swapped places, no real catalog.
    let lab = fs::read_to_string(root().join("voice_rs/tests/local_model_pick/lab.rs")).unwrap();
    assert!(lab.contains("tempfile::tempdir()") && lab.contains("use_where(Some(Where"), "lab.rs no longer builds a temp world");
}

/// AC-015: the size, folder, dash, deleted file, lock file, protected path and cited test rules.
pub fn size_folder_dash_and_protected_path_rules() {
    let root = root();
    let named = [
        "model_strip/local_pick/bar_rows.rs", "model_strip/local_pick/picked_added.rs", "model_choice/picked_model.rs", "voice_rs/src/workers.rs",
        "tests/local_model_pick/main.rs", "cli/src/daily_driver/pill_config.rs", "pill_probes/page_scenes.rs", "model_strip/strip_shown_tests.rs",
    ];
    let files = super::piece_files(&named, piece_limits::changed_code(&CRATES));
    piece_limits::keeps_the_limits(&files, &[piece_limits::PILL_PACKAGE]);
    // Every test this piece's contract cites exists, in its file or in a module file beside a test `main.rs`.
    let text = fs::read_to_string(root.join(".agent/contracts/local-model-pick.md")).unwrap();
    let mut checked = 0;
    for line in text.lines().filter_map(|l| l.trim().strip_prefix("- evidence: ")) {
        let (file, name) = line.split_once(" \"").unwrap_or_else(|| panic!("odd evidence line {line}"));
        let needle = format!("fn {}(", super::current_name(file, name.trim_end_matches('"')));
        assert!(super::cited_test_exists(file, &needle), "local-model-pick: {file} no longer has the test {line}");
        checked += 1;
    }
    assert_eq!(checked, 15, "the contract names 15 tests");
}
