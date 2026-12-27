//! Reads the harness's own sources: it cannot save a rule or judge a seal itself, it names no
//! cloud service, and its files stay small.

use std::path::{Path, PathBuf};

/// The paths directly in one folder. A missing folder fails.
fn paths_in(dir: &Path) -> Vec<PathBuf> {
    let entries = std::fs::read_dir(dir).unwrap_or_else(|why| panic!("{}: {why}", dir.display()));
    entries.map(|entry| entry.unwrap().path()).collect()
}

/// Every file in a folder of this crate and in the folders directly inside it, with its text.
fn files(folder: &str) -> Vec<(PathBuf, String)> {
    let mut found = Vec::new();
    for path in paths_in(&Path::new(env!("CARGO_MANIFEST_DIR")).join(folder)) {
        if path.is_dir() {
            found.extend(paths_in(&path).into_iter().inspect(|inner| assert!(inner.is_file(), "{} is a folder the scan would miss", inner.display())));
        } else {
            found.push(path);
        }
    }
    let mut out: Vec<(PathBuf, String)> = found.into_iter().map(|path| (path.clone(), std::fs::read_to_string(&path).unwrap())).collect();
    out.sort();
    out
}

#[test]
fn no_harness_file_saves_a_rule_or_calls_the_rule_check_itself() {
    let sources = files("src/harness");
    assert_eq!(sources.len(), 9, "the seven harness files, the reader of one call and the press check");
    let banned = [
        "atomic::save", "save_noted", "allow_edit(", "save_pass_state(", "save_usage_state(", "reset_engagement(", "fs::write", "File::create", "OpenOptions",
        "Command::new",
    ];
    let services = ["claude", "codex", "gemini", "anthropic", "openai", "google"];
    for (path, text) in &sources {
        for word in banned {
            assert!(!text.contains(word), "{} holds {word:?}", path.display());
        }
        let lower = text.to_lowercase();
        for name in services {
            assert!(!lower.contains(name), "{} names {name:?}", path.display());
        }
    }
    // The harness count is its seven files and the two of the folder inside it.
    for (folder, most) in [("src/harness", 9), ("tests/harness_chat", 8)] {
        let all = files(folder);
        assert!(all.len() <= most, "{folder} holds {} files", all.len());
        for (path, text) in &all {
            assert!(text.lines().count() <= 349, "{} is too long", path.display());
            assert!(!text.contains(['\u{2013}', '\u{2014}']), "{} has a long dash", path.display());
        }
    }
}
