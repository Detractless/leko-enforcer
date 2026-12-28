//! AC-028 and AC-029 of `model-download`: no test reaches the internet or the real models folder,
//! and the piece keeps the size, folder, dash, lock file and protected path rules.

use super::{is_code, piece_limits, root};
use std::fs;
use std::path::PathBuf;

/// The folders whose code this piece adds or changes.
const CRATES: [&str; 6] = ["ui", "voice_rs", "core", "daemon", "cli", "tests/ui"];

/// The test files of this piece. A made-up model is served from this Mac to each of them.
const TEST_FILES: [&str; 3] = ["daemon/tests/model_fetch", "voice_rs/tests/model_fetch_run", "core/src/model_catalog"];

/// The paths this piece adds or changes (earlier pieces of the queue changed others, which their own guards cover).
const PIECE: [&str; 17] = [
    "core/src/lib.rs", "core/src/model_catalog/", "daemon/src/model_fetch/", "daemon/tests/model_fetch/", "voice_rs/src/model_choice/",
    "voice_rs/src/settings_exit/app_exit.rs", "voice_rs/tests/model_fetch_run/", "voice_rs/tests/model_bar_guard/", "ui/src/native/settings_pages/",
    "ui/src/native/model_strip/model_states.rs", "ui/src/native/model_strip/strip_lists.rs", "ui/src/native/controller.rs",
    "ui/src/native/controller/thread_actions.rs", "ui/src/pill_probes/page_scenes.rs", "ui/src/pill_probes/render_check.rs",
    "tests/ui/native/cards/pill-native-add-model.test.mjs", "core/tests/model_catalog",
];

fn changed_code() -> Vec<String> {
    piece_limits::changed_code(&CRATES).into_iter().filter(|f| PIECE.iter().any(|p| f.starts_with(p))).collect()
}

fn code_files_in(dir: &str) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let mut todo = vec![root().join(dir)];
    while let Some(d) = todo.pop() {
        for e in fs::read_dir(&d).unwrap().flatten() {
            let p = e.path();
            if p.is_dir() {
                todo.push(p);
            } else if is_code(&p) {
                out.push(p);
            }
        }
    }
    out
}

/// AC-028: every address in a test is this Mac, and no test names the real models folder.
pub fn no_outside_address_or_real_folder() {
    let mut seen = 0;
    for dir in TEST_FILES {
        for path in code_files_in(dir) {
            let text = fs::read_to_string(&path).unwrap();
            seen += 1;
            for (n, line) in text.lines().enumerate() {
                let at = format!("{}:{}", path.display(), n + 1);
                // The one list of addresses a test hands to the worker to see them refused, never opened.
                let refused = line.contains("for base in [") || line.contains("for target in [");
                for scheme in ["http://", "https://"].into_iter().filter(|_| !refused) {
                    for (i, _) in line.match_indices(scheme) {
                        let host = &line[i + scheme.len()..];
                        assert!(host.starts_with("127.0.0.1") || host.starts_with("localhost") || host.starts_with('{') || host.starts_with('"'),"{at} names an outside address: {line}");
                    }
                }
                for real in ["Application Support/Leko", "Library/Application Support", "~/Library", "dirs::data_dir", "dirs::home_dir", "$HOME", "/Users/"] {
                    assert!(!line.contains(real), "{at} reaches for the real models folder ({real}): {line}");
                }
            }
        }
    }
    assert!(seen >= 9, "only {seen} test files were found");
    // The add page tests of the bar run on a made-up list, never on a folder.
    let add = fs::read_to_string(root().join("ui/src/native/settings_pages/add_model/add_rows.rs")).unwrap();
    assert!(!add.contains("Application Support") && !add.contains("https://"), "add_rows.rs names an outside address or the real folder");
}

/// AC-029: the size, folder, dash, deleted file, lock file, protected path and cited test rules.
pub fn size_folder_dash_and_protected_path_rules() {
    let named = [
        "core/src/model_catalog/mod.rs", "daemon/src/model_fetch/main.rs", "voice_rs/src/model_choice/downloads/mod.rs",
        "settings_pages/add_model/add_rows.rs", "settings_pages/model_rows.rs", "pill_probes/page_scenes.rs", "tests/model_bar_guard/main.rs",
    ];
    piece_limits::keeps_the_limits(&super::piece_files(&named, changed_code()), &[piece_limits::PILL_PACKAGE]);
    cited_tests_exist();
}

/// Every test name a finished contract cites, and this contract's own, is a `fn` in its evidence file
/// (or, for a test `main.rs`, in a module file beside it).
fn cited_tests_exist() {
    let root = root();
    let (mut checked, mut missing) = (0, Vec::new());
    for contract in ["model-strip", "model-choice", "pill-probes-png", "settings-rows", "models-page", "model-download"] {
        let text = fs::read_to_string(root.join(format!(".agent/contracts/{contract}.md"))).unwrap();
        for line in text.lines().filter_map(|l| l.trim().strip_prefix("- evidence: ")) {
            let (file, name) = line.split_once(" \"").unwrap_or_else(|| panic!("{contract}: odd evidence line {line}"));
            let name = name.trim_end_matches('"');
            // The two named swaps: a swapped test is cited by its new name.
            let name = super::current_name(file, name);
            if !super::cited_test_exists(file, &format!("fn {name}(")) {
                missing.push(format!("{contract}: {file} has no test {name}"));
            }
            checked += 1;
        }
    }
    assert!(missing.is_empty(), "cited tests that do not exist: {missing:#?}");
    assert!(checked >= 67, "only {checked} evidence lines were found");
}
