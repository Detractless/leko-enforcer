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
fn voice_protected_paths_and_structure_limits_hold() {
    let root = repo_root();
    let protected = ["src/blocker-extension", "src/page-regions/regions.mjs", "enforcers"];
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
    scan_dir(&root.join("voice_rs"), &mut failures);
    assert!(failures.is_empty(), "guardrail failures: {failures:?}");
}
