//! Reads the Teacher's own sources: no file names a CLI, a model, a flag or a web address, only
//! one file starts a process, the fake CLI switch is debug only, and no web crate was added.

use std::path::{Path, PathBuf};

fn teacher_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("src/teacher")
}

/// Every `.rs` file under `dir` with its text.
pub fn rust_files(dir: &Path) -> Vec<(PathBuf, String)> {
    let mut out = Vec::new();
    for entry in std::fs::read_dir(dir).unwrap().flatten() {
        let path = entry.path();
        if path.is_dir() {
            out.extend(rust_files(&path));
        } else if path.extension().is_some_and(|e| e == "rs") {
            let text = std::fs::read_to_string(&path).unwrap();
            out.push((path, text));
        }
    }
    out
}

pub fn no_rust_file_names_a_backend() {
    let files = rust_files(&teacher_dir());
    assert!(files.len() >= 10, "the scan found {} files", files.len());
    let parts = |a: &str, b: &str| format!("{a}{b}");
    let substrings = [parts("cu", "rl"), parts("secu", "rity"), parts("ht", "tp"), "--".to_string(), ".com".to_string(), "api.".to_string()];
    let names: Vec<String> = [("cla", "ude"), ("co", "dex"), ("gem", "ini"), ("a", "gy"), ("son", "net"), ("o", "pus"), ("anthr", "opic"), ("open", "ai")]
        .iter()
        .map(|(a, b)| parts(a, b))
        .collect();
    for (path, text) in &files {
        let lower = text.to_lowercase();
        for word in &substrings {
            assert!(!lower.contains(word.as_str()), "{} holds {word:?}", path.display());
        }
        for token in lower.split(|c: char| !c.is_alphanumeric()) {
            assert!(!names.iter().any(|n| n == token), "{} names {token:?}", path.display());
        }
    }
}

pub fn the_cli_is_started_in_one_file_and_the_fake_is_debug_only() {
    let files = rust_files(&teacher_dir());
    let process = format!("{}::{}", "Command", "new");
    let spawning: Vec<String> = files.iter().filter(|(_, t)| t.contains(&process) || t.contains("std::process::Command")).map(|(p, _)| p.file_name().unwrap().to_string_lossy().into_owned()).collect();
    assert_eq!(spawning, ["cli_call.rs"], "only cli_call.rs starts a process");
    assert!(files.iter().all(|(p, t)| p.ends_with("cli_call.rs") || !t.contains(".spawn()")), "no other file spawns a child");

    let switch = "LEKO_TEACHER_FAKE_CLI";
    let holders: Vec<&(PathBuf, String)> = files.iter().filter(|(_, t)| t.contains(switch)).collect();
    assert_eq!(holders.len(), 1, "the switch lives in one file");
    let text = &holders[0].1;
    let lines: Vec<&str> = text.lines().collect();
    let at = lines.iter().position(|l| l.contains(switch)).unwrap();
    assert!(lines[at - 1].trim() == "#[cfg(debug_assertions)]", "the switch is behind the debug cfg: {:?}", lines[at - 1]);
    assert!(text.contains("#[cfg(not(debug_assertions))]"), "a release build has a version that finds nothing");

    // No web crate was added: the manifest and the lock file name none.
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let manifest = std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("Cargo.toml")).unwrap();
    for krate in ["reqwest", "hyper", "ureq", "isahc", "surf", "attohttpc", "curl", "tungstenite"] {
        assert!(!manifest.contains(krate), "{krate} in Cargo.toml");
    }
    // 2026-12-27: moved to the commit that gave the speech worker its own decode threads (rayon, a
    // package the lock already held, became a direct dependency of the voice program).
    let base = "bd3cf55a24b4ba57fd5cd81802c3c24b3a051a8e";
    let unchanged = std::process::Command::new("git").current_dir(root).args(["diff", "--quiet", base, "--", "voice_rs/Cargo.toml"]).status().unwrap();
    assert!(unchanged.success(), "voice_rs/Cargo.toml changed");
    let before = std::process::Command::new("git").current_dir(root).args(["show", &format!("{base}:Cargo.lock")]).output().unwrap();
    let now = std::fs::read_to_string(root.join("Cargo.lock")).unwrap();
    assert_eq!(crate::lock_reach::gained(&String::from_utf8(before.stdout).unwrap(), &now), Vec::<String>::new(), "Cargo.lock gained a package");
}
