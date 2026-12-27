//! Only the helper program `leko-model-ask` touches a key or a model service: the voice service and
//! the bar hold no web client, no service address and no Keychain call. The locked files stay as
//! they were, and the new files stay small.

use std::path::{Path, PathBuf};
use std::process::Command;

const ROOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/..");

/// Words that mean a model service, a web client or the Keychain.
const FORBIDDEN: [&str; 14] = [
    "reqwest", "ureq", "hyper::", "api.openai.com", "api.anthropic.com", "generativelanguage", "openrouter.ai",
    "/usr/bin/security", "generic-password", "com.leko.model-key", "x-api-key", "anthropic-version", "Bearer ", "Authorization",
];

fn rust_files(dir: &Path, out: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let path = entry.path();
        if path.is_dir() { rust_files(&path, out); } else if path.extension().is_some_and(|e| e == "rs") { out.push(path); }
    }
}

fn git(args: &[&str]) -> Option<String> {
    let out = Command::new("git").args(args).current_dir(ROOT).output().ok().filter(|o| o.status.success())?;
    Some(String::from_utf8_lossy(&out.stdout).to_string())
}

#[test]
fn only_the_helper_program_touches_a_key_or_a_service() {
    let root = Path::new(ROOT);
    // The voice service and the bar hold none of it.
    let mut files = Vec::new();
    for dir in ["voice_rs/src", "ui/src"] { rust_files(&root.join(dir), &mut files); }
    assert!(files.len() > 50, "the scan found the sources");
    for file in &files {
        let text = std::fs::read_to_string(file).unwrap();
        for word in FORBIDDEN {
            assert!(!text.contains(word), "{} holds \"{word}\"", file.display());
        }
    }
    // The helper holds all of it: the scan looks for the right words.
    let mut helper = Vec::new();
    rust_files(&root.join("daemon/src/model_ask"), &mut helper);
    let all: String = helper.iter().map(|f| std::fs::read_to_string(f).unwrap()).collect();
    for word in ["api.openai.com", "/usr/bin/security", "com.leko.model-key", "x-api-key"] {
        assert!(all.contains(word), "the helper no longer holds \"{word}\"");
    }
    // The bar and the voice service start the helper by its name only, and give it no key.
    let voice = std::fs::read_to_string(root.join("voice_rs/src/model_choice/add_model/mod.rs")).unwrap();
    assert!(voice.contains("leko-model-ask") && !voice.to_lowercase().contains("key\""));

    // No dependency was added and the locked files are as they were (skipped outside a checkout).
    // The dialogue file and the policy file are no longer on this list: later work is approved
    // to change them, and their own tests (dialogue_spec, capability_lock) guard them.
    if let Some(diff) = git(&["diff", "--name-only", "HEAD", "--", "Cargo.lock", "ui/Cargo.toml", "voice_rs/Cargo.toml"]) {
        assert_eq!(diff.trim(), "", "a locked file changed");
    }
    // New files stay at 349 lines or fewer.
    if let Some(new) = git(&["ls-files", "--others", "--exclude-standard"]) {
        for path in new.lines().filter(|p| p.ends_with(".rs")) {
            let lines = std::fs::read_to_string(root.join(path)).map(|t| t.lines().count()).unwrap_or(0);
            assert!(lines <= 349, "{path} has {lines} lines");
        }
    }
}
