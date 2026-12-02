use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("workspace root")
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
            if matches!(ext, "rs" | "py" | "md" | "toml" | "json") {
                if let Ok(text) = fs::read_to_string(&path) {
                    if text.contains('\u{2014}') || text.contains('\u{2013}') {
                        failures.push(format!("em/en dash found in {}", path.display()));
                    }
                    if matches!(ext, "rs" | "py") && text.lines().count() >= 350 {
                        failures.push(format!(
                            "file {} has {} lines (max 349)",
                            path.display(),
                            text.lines().count()
                        ));
                    }
                }
            }
        }
    }
    if file_count > 8 {
        failures.push(format!("directory {} has {file_count} files (max 8)", dir.display()));
    }
}

#[test]
fn protected_paths_structure_and_policy_invariants_hold() {
    let root = repo_root();
    let protected = [
        "src/daemon",
        "src/blocker-extension",
        "src/page-regions/regions.mjs",
        "enforcers",
        "voice/audio_io",
        "voice/normalization",
    ];
    let diff = Command::new("git")
        .args(["-C", root.to_str().unwrap(), "diff", "--name-only", "main", "--"])
        .args(protected)
        .output()
        .expect("git diff protected paths");
    assert!(diff.status.success(), "git diff failed");
    assert!(
        String::from_utf8_lossy(&diff.stdout).trim().is_empty(),
        "protected paths modified: {}",
        String::from_utf8_lossy(&diff.stdout)
    );

    let mut failures = Vec::new();
    scan_dir(&root.join("glide"), &mut failures);
    scan_dir(&root.join("tools/glide-export"), &mut failures);
    assert!(failures.is_empty(), "guardrail failures: {failures:?}");

    let cfg_path = root.join("src/daemon/policy_packs/config.json");
    let cfg: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(&cfg_path).expect("read config.json")).unwrap();
    let hard_safety: Vec<String> = cfg["hard_safety"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|v| v.as_str().map(str::to_string))
        .collect();
    leko_glide::enforce_policy_invariants(
        cfg["shadow_mode"].as_bool().unwrap_or(true),
        cfg["allow_overrides_hard_safety"].as_bool().unwrap_or(true),
        &hard_safety,
    )
    .expect("policy invariants hold");
}
