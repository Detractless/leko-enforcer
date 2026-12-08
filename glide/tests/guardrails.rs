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
        "src/blocker-extension",
        "src/page-regions/regions.mjs",
        "enforcers",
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

    leko_glide::enforce_policy_invariants(false, false, &["nsfw".to_string()])
        .expect("policy invariants hold");
}

/// Contract x86-parity-bench-baseline AC-007: the x86 workflow starts by hand only, needs no
/// secret, keeps Windows behind a switch, and keeps the model away from the unit-test step.
#[test]
fn x86_workflow_is_manual_only_with_runs_and_windows_inputs() {
    let root = repo_root();
    let text = fs::read_to_string(root.join(".github/workflows/x86-parity-and-bench.yml")).expect("workflow file");
    let at = |needle: &str| text.find(needle).unwrap_or_else(|| panic!("workflow is missing: {needle}"));

    // Started by hand only: no other trigger anywhere in the file.
    at("on:\n  workflow_dispatch:\n    inputs:\n");
    for trigger in ["\n  push:", "pull_request", "schedule:", "workflow_run", "repository_dispatch", "\n  release:"] {
        assert!(!text.contains(trigger), "workflow must not start on {trigger}");
    }
    at("      runs:\n        description: Timed bench passes after 1 warm-up pass\n        type: string\n        required: false\n        default: '3'\n");
    at("      include_windows:\n        description: Also run on windows-latest\n        type: boolean\n        required: false\n        default: true\n");
    at("fromJSON(inputs.include_windows && '[\"ubuntu-latest\", \"windows-latest\"]' || '[\"ubuntu-latest\"]')");
    at("fail-fast: false");

    // Full history with a local main (the guardrail tests diff against main), and the Rust cache.
    assert!(at("fetch-depth: 0") < at("git branch main origin/main"));
    at("Swatinem/rust-cache@v2");
    at("lscpu");
    at("Win32_Processor");

    // The model is packed once, kept with actions/cache for both systems, and never needs a secret.
    assert_eq!(text.matches("enableCrossOsArchive: true").count(), 2);
    at("uses: actions/cache@v4");
    at("uses: actions/cache/restore@v4");
    let copy = at("cp snap/tokenizer.json snap/decision_config.json \"$MODEL_DIR/\"");
    assert!(at("pack_weights.py --snapshot snap") < copy);
    assert!(copy < at("--bin glide-cpu-bench -- manifest --model-dir \"$MODEL_DIR\""), "manifest is written after the copy");
    at("HF_TOKEN: ${{ secrets.HF_TOKEN }}");
    at("token = os.environ.pop(\"HF_TOKEN\", \"\").strip() or None");
    assert_eq!(text.matches("secrets.").count(), 1, "no secret other than the optional HF_TOKEN");

    // Unit tests run before the model is restored and with no model folder variable at all.
    for var in ["LEKO_GLIDE_MSI_DIR", "LEKO_GLIDE_ONNX_DIR"] {
        assert!(!text.contains(var), "{var} would let the slow real-model tests run");
    }
    let restore = at("uses: actions/cache/restore@v4");
    assert!(at("cargo test --release --locked -p leko-glide") < restore);
    assert!(at("cargo test --release --locked -p leko-daemon") < restore);

    // Parity and bench at both thread counts, the runs input, and the upload.
    for step in ["parity --threads \"${{ steps.cpu.outputs.all }}\"", "parity --threads \"${{ steps.cpu.outputs.physical }}\""] {
        assert!(at(step) > restore);
    }
    at("bench --runs \"$RUNS\" --threads \"${{ steps.cpu.outputs.all }}\"");
    at("bench --runs \"$RUNS\" --threads \"${{ steps.cpu.outputs.physical }}\"");
    at("RUNS: ${{ inputs.runs }}");
    assert!(at("uses: actions/upload-artifact@v4") > restore);

    // Nothing personal in the workflow, and no weight or tokenizer file in git.
    for private in ["/Users/", "/home/", "@gmail", "C:\\Users"] {
        assert!(!text.contains(private), "workflow holds a private path or address: {private}");
    }
    let tracked = Command::new("git").args(["-C", root.to_str().unwrap(), "ls-files"]).output().expect("git ls-files");
    assert!(tracked.status.success());
    for file in String::from_utf8_lossy(&tracked.stdout).lines() {
        let name = file.rsplit('/').next().unwrap_or(file);
        let weights = [".glidem", ".safetensors", ".onnx", ".metallib_archive"].iter().any(|ext| name.ends_with(ext));
        assert!(!weights && name != "tokenizer.json", "model file tracked in git: {file}");
    }
}

/// The text of one workflow step, from its `- name:` line to the next step.
fn workflow_step<'a>(text: &'a str, name: &str) -> &'a str {
    let start = text.find(&format!("      - name: {name}\n")).unwrap_or_else(|| panic!("workflow has no step {name}"));
    let rest = &text[start + 1..];
    &text[start..start + 1 + rest.find("\n      - ").unwrap_or(rest.len())]
}

/// Contract glide-x86-avx2-gemm AC-007: on both systems the x86 workflow fails unless the AVX2
/// kernel really ran, both kernels match the Mac scores within 0.001, and 1x113 is fast enough.
#[test]
fn x86_workflow_gates_avx2_parity_and_speed() {
    let text = fs::read_to_string(repo_root().join(".github/workflows/x86-parity-and-bench.yml")).expect("workflow file");
    let at = |needle: &str| text.find(needle).unwrap_or_else(|| panic!("workflow is missing: {needle}"));

    // Still started by hand only, on Linux and Windows, with bash so a failed command fails its step.
    at("on:\n  workflow_dispatch:\n");
    for trigger in ["\n  push:", "pull_request", "schedule:", "workflow_run", "repository_dispatch", "\n  release:"] {
        assert!(!text.contains(trigger), "workflow must not start on {trigger}");
    }
    at("'[\"ubuntu-latest\", \"windows-latest\"]'");
    at("    defaults:\n      run:\n        shell: bash\n");
    assert!(!text.contains("continue-on-error"), "every gate must be able to fail the job");

    // The kernel check reads the unit-test log, right after the tests and before the model.
    let check = workflow_step(&text, "Check that the AVX2 kernel test ran");
    assert!(at("| tee \"$REPORT_DIR/glide-tests.log\"") < at("Check that the AVX2 kernel test ran"));
    assert!(at("Check that the AVX2 kernel test ran") < at("uses: actions/cache/restore@v4"));
    assert!(check.contains("if ! grep -q \"X86_GEMM_KERNEL_TESTED=avx2_fma_f16c\" \"$REPORT_DIR/glide-tests.log\"; then"));
    assert!(check.contains("exit 1"));

    // Parity at 0.001 with the fast kernel (at both thread counts) and once with the scalar loop.
    let gates = [
        ("Parity, all vCPUs", "parity --threads \"${{ steps.cpu.outputs.all }}\" --limit 0.001 ", r#"grep -q "\"gemm\":\"avx2_fma_f16c\"" "$REPORT_DIR/parity-all.json""#),
        ("Parity, physical cores", "parity --threads \"${{ steps.cpu.outputs.physical }}\" --limit 0.001 ", ""),
        ("Parity, scalar loop", "parity --threads \"${{ steps.cpu.outputs.all }}\" --limit 0.001 ", r#"grep -q "\"gemm\":\"scalar\"" "$REPORT_DIR/parity-scalar.json""#),
    ];
    for (name, command, kernel) in gates {
        let step = workflow_step(&text, name);
        assert!(step.contains("if: ${{ !cancelled() }}") && step.contains(command), "{name}: {step}");
        assert!(step.contains(kernel), "{name} checks which kernel scored the pages: {step}");
    }
    assert!(workflow_step(&text, "Parity, scalar loop").contains("env:\n          LEKO_GLIDE_GEMM: scalar\n"));
    assert_eq!(text.matches("LEKO_GLIDE_GEMM").count(), 1, "only the scalar step may force the old loop");
    assert!(workflow_step(&text, "Parity, scalar loop").contains("| tee \"$REPORT_DIR/parity-scalar.json\""));

    // The all-vCPU bench fails on a slow 1x113 median: 1,000 ms on Linux, 1,500 ms on Windows.
    let bench = workflow_step(&text, "Bench, all vCPUs");
    assert!(bench.contains("if: ${{ !cancelled() }}"));
    assert!(bench.contains(
        "if [ \"$RUNNER_OS\" = \"Windows\" ]; then SPEED_LIMIT=\"--max-ms short=1500\"; else SPEED_LIMIT=\"--max-ms short=1000\"; fi\n"
    ));
    assert!(bench.contains("bench --runs \"$RUNS\" --threads \"${{ steps.cpu.outputs.all }}\" $SPEED_LIMIT --model-dir"));
    assert_eq!(text.matches("--max-ms").count(), 2, "the speed limit is set in the all-vCPU bench only");
    assert!(!workflow_step(&text, "Bench, physical cores").contains("SPEED_LIMIT"));
}
