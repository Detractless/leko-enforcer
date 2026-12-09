use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .to_path_buf()
}

fn scan_dir(dir: &Path, failures: &mut Vec<String>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    let mut file_count = 0usize;
    for entry in entries.flatten() {
        let path = entry.path();
        let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
        if matches!(name, "__pycache__" | "target" | ".git") {
            continue;
        }
        if path.is_dir() {
            scan_dir(&path, failures);
        } else if path.is_file() {
            file_count += 1;
            let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("");
            if matches!(ext, "rs" | "py" | "md" | "toml") {
                if let Ok(text) = fs::read_to_string(&path) {
                    if text.contains('\u{2014}') || text.contains('\u{2013}') {
                        failures.push(format!("em/en dash in {}", path.display()));
                    }
                    if matches!(ext, "rs" | "py") && text.lines().count() >= 350 {
                        failures.push(format!("file {} >= 350 lines", path.display()));
                    }
                }
            }
        }
    }
    if file_count > 8 {
        failures.push(format!("dir {} has {file_count} files (> 8)", dir.display()));
    }
}

#[test]
fn daemon_protected_paths_and_structure_limits_hold() {
    let root = repo_root();
    let protected = [
        "src/blocker-extension",
        "src/page-regions/regions.mjs",
        "enforcers",
    ];
    let diff = Command::new("git")
        .args(["-C", root.to_str().unwrap(), "diff", "--name-only", "main", "--"])
        .args(protected)
        .output()
        .unwrap();
    assert!(diff.status.success());
    let out = String::from_utf8_lossy(&diff.stdout);
    let allowed = [
        "src/blocker-extension/background.js",
        "src/blocker-extension/manifest.json",
        "src/blocker-extension/ui/snail-loader.js",
        "src/blocker-extension/inspection_curtain.js",
        "src/blocker-extension/content.js",
    ];
    let extra: Vec<&str> = out.lines().filter(|line| !allowed.contains(line)).collect();
    assert!(extra.is_empty(), "protected paths modified: {extra:?}");

    let mut failures = Vec::new();
    scan_dir(&root.join("daemon"), &mut failures);
    assert!(failures.is_empty(), "guardrail failures: {failures:?}");
}

#[test]
fn daemon_source_has_no_summarizer_worker_or_llama_server_code() {
    let src = repo_root().join("daemon/src");
    assert!(!src.join("klm_worker.rs").exists(), "the summarizer worker file must stay deleted");
    let banned = ["llama", "klm", "lfm3", "python", "summariz", "transformers", "gguf", "safetensors"];
    let mut hits = Vec::new();
    let mut checked = 0usize;
    for entry in fs::read_dir(&src).unwrap().flatten() {
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) != Some("rs") {
            continue;
        }
        checked += 1;
        let text = fs::read_to_string(&path).unwrap().to_ascii_lowercase();
        for (n, line) in text.lines().enumerate() {
            for word in banned {
                if line.contains(word) {
                    hits.push(format!("{}:{} has {word:?}", path.display(), n + 1));
                }
            }
        }
    }
    assert!(checked >= 5, "expected the daemon source files, found {checked}");
    assert!(hits.is_empty(), "summarizer code found: {hits:?}");
}

/// Contract x86-parity-bench-baseline AC-001: a daemon test file that uses the unix-only std
/// module must be gated for unix as a whole file, or the Windows test build breaks.
#[test]
fn unix_only_test_code_is_gated_for_windows() {
    let needle = ["std::os", "::unix"].concat();
    let gate = ["#![cfg(", "unix)]"].concat();
    let tests = repo_root().join("daemon/tests");
    let (mut checked, mut gated, mut bad) = (0usize, 0usize, Vec::new());
    for entry in fs::read_dir(&tests).unwrap().flatten() {
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) != Some("rs") {
            continue;
        }
        checked += 1;
        let text = fs::read_to_string(&path).unwrap();
        if !text.contains(&needle) {
            continue;
        }
        let first_code = text.lines().find(|l| !l.trim().is_empty()).unwrap_or("");
        if first_code.trim() == gate {
            gated += 1;
        } else {
            bad.push(path.display().to_string());
        }
    }
    assert!(checked >= 5, "expected the daemon test files, found {checked}");
    assert!(gated >= 1, "the mock-worker tests should be found and gated");
    assert!(bad.is_empty(), "unix-only code without a file-level unix gate: {bad:?}");
}
