//! The Teacher keeps the layout caps and leaves protected files as they were.

use std::path::{Path, PathBuf};
use std::process::Command;

// 2026-12-27: moved to the commit that gave the speech worker its own decode threads (rayon, a
// package the lock already held, became a direct dependency of the voice program).
const BASE: &str = "bd3cf55a24b4ba57fd5cd81802c3c24b3a051a8e";
const CAP: usize = 349;

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap().to_path_buf()
}

fn code_files(dir: &Path, out: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(dir).unwrap().flatten() {
        let path = entry.path();
        if path.is_dir() {
            code_files(&path, out);
        } else if path.extension().is_some_and(|e| e == "rs") {
            out.push(path);
        }
    }
}

fn git(args: &[&str]) -> std::process::Output {
    Command::new("git").current_dir(root()).args(args).output().unwrap()
}

pub fn the_teacher_keeps_layout_caps_and_leaves_protected_files_unchanged() {
    let root = root();
    let mut files = Vec::new();
    for dir in ["voice_rs/src/teacher", "voice_rs/tests/live_teacher", "voice_rs/tests/flywheel"] {
        code_files(&root.join(dir), &mut files);
    }
    files.push(root.join("ui/src/native/thread/reply_thumbs/reply_ratings.rs"));
    assert!(files.len() > 25, "the scan found {} files", files.len());
    for file in &files {
        let lines = std::fs::read_to_string(file).unwrap().lines().count();
        assert!(lines <= CAP, "{} has {lines} lines", file.display());
    }

    // Protected paths are byte for byte what they were.
    // 2026-12-21: the extension and the model kernels are checked from e3162b5, as the CLI guardrail is.
    let same = git(&["diff", "--quiet", "e3162b5", "--", "src/blocker-extension"]);
    assert!(same.status.success(), "the extension changed");
    let msi = git(&["diff", "--quiet", "e3162b5", "--", "glide/src/msi"]);
    assert!(msi.status.success(), "a protected path changed");
    let before = String::from_utf8(git(&["show", &format!("{BASE}:Cargo.lock")]).stdout).unwrap();
    let now = std::fs::read_to_string(root.join("Cargo.lock")).unwrap();
    assert_eq!(crate::lock_reach::gained(&before, &now), Vec::<String>::new(), "Cargo.lock gained a package");

    // The voice entry file grew by at most one line (net: lines added minus lines removed).
    let numstat = String::from_utf8(git(&["diff", "--numstat", BASE, "--", "voice_rs/src/main.rs"]).stdout).unwrap();
    let mut counts = numstat.split_whitespace().map(|n| n.parse::<i64>().unwrap_or(0));
    let (added, removed) = (counts.next().unwrap_or(0), counts.next().unwrap_or(0));
    assert!(added - removed <= 1, "voice_rs/src/main.rs grew by {} lines", added - removed);

    // The structure check of the repository passes.
    let check = Command::new("python3").current_dir(&root).arg("tools/contract-runtime/check_structure.py").output().unwrap();
    assert!(check.status.success(), "{}{}", String::from_utf8_lossy(&check.stdout), String::from_utf8_lossy(&check.stderr));
}
