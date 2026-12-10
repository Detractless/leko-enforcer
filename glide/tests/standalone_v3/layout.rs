//! The layout rules for every code file the queue branch adds or changes, the protected paths,
//! and the model files that must never be tracked.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Command;

const CODE: [&str; 10] = ["rs", "js", "mjs", "ts", "py", "swift", "kt", "java", "go", "sh"];
const MODEL_EXTENSIONS: [&str; 5] = [".glidem", ".glidem-q8", ".krokom", ".onnx", ".alk"];
const MAX_LINES: usize = 349;

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).parent().expect("repo root").to_path_buf()
}

fn git(args: &[&str]) -> Vec<String> {
    let out = Command::new("git").arg("-C").arg(repo()).args(args).output().expect("run git");
    assert!(out.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&out.stderr));
    String::from_utf8_lossy(&out.stdout).lines().filter(|l| !l.is_empty()).map(str::to_string).collect()
}

fn is_code(path: &str) -> bool {
    Path::new(path).extension().and_then(|e| e.to_str()).is_some_and(|e| CODE.contains(&e))
}

/// Index, entry and test files do not count toward the 8 files per folder.
fn counts_in_folder(path: &Path) -> bool {
    let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
    let stem = path.file_stem().and_then(|n| n.to_str()).unwrap_or("");
    is_code(name) && !matches!(stem, "mod" | "main" | "lib" | "index") && !stem.ends_with("_test") && !stem.ends_with(".test")
}

pub fn check_branch() {
    let base = git(&["merge-base", "main", "HEAD"]).remove(0);
    let untracked = git(&["ls-files", "--others", "--exclude-standard"]);
    let mut changed = git(&["diff", "--name-only", &base]);
    changed.extend(untracked.iter().cloned());
    let mut added = git(&["diff", "--name-only", "--diff-filter=A", &base]);
    added.extend(untracked);
    let mut problems = Vec::new();
    for f in changed.iter().filter(|f| is_code(f)) {
        let Ok(text) = std::fs::read_to_string(repo().join(f)) else { continue };
        let lines = text.lines().count();
        if lines > MAX_LINES {
            problems.push(format!("{f} has {lines} lines (cap {MAX_LINES})"));
        }
        if text.contains('\u{2014}') || text.contains('\u{2013}') {
            problems.push(format!("{f} has an em or en dash"));
        }
    }
    let mut folders: BTreeMap<PathBuf, ()> = BTreeMap::new();
    for f in added.iter().filter(|f| is_code(f) && repo().join(f).exists()) {
        let path = Path::new(f);
        let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("");
        if f.ends_with(".rs") && !stem.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_') {
            problems.push(format!("{f} is not a snake_case name"));
        }
        let in_tests = path.components().any(|c| c.as_os_str() == "tests");
        if let (Some(parent), false) = (path.parent(), in_tests) {
            folders.insert(parent.to_path_buf(), ());
        }
    }
    for folder in folders.keys() {
        let count = std::fs::read_dir(repo().join(folder)).map_or(0, |r| r.flatten().filter(|e| counts_in_folder(&e.path())).count());
        if count > 8 {
            problems.push(format!("{} holds {count} code files (cap 8)", folder.display()));
        }
    }
    for f in &changed {
        if f == "daemon/src/page_facts.rs" || f.starts_with("src/blocker-extension/") {
            problems.push(format!("{f} is protected and changed on the branch"));
        }
    }
    for f in git(&["ls-files"]) {
        if MODEL_EXTENSIONS.iter().any(|ext| f.ends_with(ext)) {
            problems.push(format!("{f} is a tracked model file"));
        }
    }
    assert!(problems.is_empty(), "layout problems:\n{}", problems.join("\n"));
}
