use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).parent().expect("workspace root").to_path_buf()
}

fn scan_dir(dir: &Path, failures: &mut Vec<String>) {
    let Ok(entries) = fs::read_dir(dir) else { return };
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
                        failures.push(format!("file {} has {} lines (max 349)", path.display(), text.lines().count()));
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
    let protected = ["src/blocker-extension", "src/page-regions/regions.mjs", "enforcers"];
    let diff = Command::new("git")
        .args(["-C", root.to_str().unwrap(), "diff", "--name-only", "main", "--"])
        .args(protected)
        .output()
        .expect("git diff protected paths");
    assert!(diff.status.success(), "git diff failed");
    let out = String::from_utf8_lossy(&diff.stdout);
    assert!(out.lines().all(|l| matches!(l, "src/blocker-extension/background.js" | "src/blocker-extension/manifest.json" | "src/blocker-extension/ui/snail-loader.js" | "src/blocker-extension/inspection_curtain.js" | "src/blocker-extension/content.js")), "protected paths modified: {out}");

    let mut failures = Vec::new();
    scan_dir(&root.join("glide"), &mut failures);
    scan_dir(&root.join("tools/glide-export"), &mut failures);
    assert!(failures.is_empty(), "guardrail failures: {failures:?}");

    leko_glide::enforce_policy_invariants(false, false, &["nsfw".to_string()]).expect("policy invariants hold");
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

/// Contract glide-x86-avx2-gemm AC-008: the saved summaries of one green GitHub run show, on
/// Linux and Windows, the AVX2 kernel, 12 of 12 verdicts within 0.001 of the Mac, a 1x113 median
/// under the wall-time limit, a GEMM stage at least 8x faster than the scalar baseline, and the
/// GEMM, attention and other split for every shape.
#[test]
fn recorded_x86_run_meets_the_parity_and_speed_targets() {
    let text = fs::read_to_string(repo_root().join("glide/tests/data/x86_avx2_gemm_ci_report.json")).expect("saved run report");
    let report: serde_json::Value = serde_json::from_str(&text).expect("report is JSON");
    let num = |v: &serde_json::Value, what: &str| {
        let x = v.as_f64().unwrap_or_else(|| panic!("{what} is not a number: {v}"));
        assert!(x.is_finite(), "{what} is not finite");
        x
    };

    assert_eq!(report["contract"], "glide-x86-avx2-gemm");
    assert_eq!(report["conclusion"], "success", "the saved run must be green");
    let sha = report["head_sha"].as_str().expect("head_sha");
    assert!(sha.len() == 40 && sha.chars().all(|c| c.is_ascii_hexdigit()), "head_sha {sha}");
    assert!(report["run_id"].as_u64().is_some_and(|id| id != 47959201994), "a new run, not the baseline");
    assert_eq!(report["baseline"]["run_id"], 47959201994_u64);
    assert_eq!(report["baseline"]["kernel"], "scalar");

    for (os, wall_limit, baseline_gemm) in [("linux", 1000.0, 5426.002), ("windows", 1500.0, 10161.938)] {
        let sys = &report[os];
        assert_eq!(report["baseline"][os]["short_gemm_median_ms"].as_f64(), Some(baseline_gemm), "{os} baseline");
        assert_eq!(sys["job_conclusion"], "success", "{os} job");
        assert_eq!(sys["kernel_test_line_found"], true, "{os} ran the AVX2 kernel unit test");

        for (part, kernel) in [("parity_all", "avx2_fma_f16c"), ("parity_physical", "avx2_fma_f16c"), ("parity_scalar", "scalar")] {
            let p = &sys[part];
            assert_eq!(p["cpu"]["gemm"], kernel, "{os} {part} kernel");
            assert_eq!(p["cpu"]["arch"], "x86_64", "{os} {part} arch");
            assert_eq!(p["cpu"]["os"], os, "{os} {part} system");
            assert_eq!(p["pages"], 12, "{os} {part} pages");
            assert_eq!(p["verdicts_matched"], 12, "{os} {part} verdicts");
            assert_eq!(p["limit"].as_f64(), Some(0.001), "{os} {part} limit");
            let diff = num(&p["max_abs_diff"], "max_abs_diff");
            assert!((0.0..=0.001).contains(&diff), "{os} {part} differs from the Mac by {diff}");
            assert_eq!(p["pass"], true, "{os} {part} pass");
        }

        let bench = &sys["bench_all"];
        assert_eq!(bench["cpu"]["gemm"], "avx2_fma_f16c", "{os} bench kernel");
        assert_eq!(bench["threads"]["used"], 4, "{os} speed gate runs at 4 vCPUs");
        assert_eq!(bench["max_ms"]["short"].as_f64(), Some(wall_limit), "{os} wall-time limit");
        assert_eq!(bench["pass"], true, "{os} bench pass");
        let short = &bench["shapes"]["short"];
        let wall = num(&short["median_ms"], "short median_ms");
        assert!(wall > 0.0 && wall < wall_limit, "{os} 1x113 median {wall} ms is not under {wall_limit} ms");
        let gemm = num(&short["gemm_median_ms"], "short gemm_median_ms");
        assert!(gemm > 0.0 && baseline_gemm / gemm >= 8.0, "{os} GEMM stage {gemm} ms is not 8x under {baseline_gemm} ms");

        // The physical-core bench is reported (no limit), and every shape has the new stage split.
        let physical = &sys["bench_physical"];
        assert_eq!(physical["threads"]["used"], physical["threads"]["physical_cores"], "{os} physical bench threads");
        assert_eq!(physical["pass"], true, "{os} physical bench pass");
        for b in [bench, physical] {
            for shape in ["short", "long", "batch8", "pages12"] {
                for stage in ["median_ms", "gemm_median_ms", "attention_median_ms", "other_median_ms"] {
                    assert!(num(&b["shapes"][shape][stage], stage) > 0.0, "{os} {shape} {stage}");
                }
            }
        }
    }

    // Numbers only: no private path, address, weight or token in the saved report.
    for private in ["/Users/", "/home/", "C:\\", "@", "hf_", "ghp_", ".glidem", ".safetensors"] {
        assert!(!text.contains(private), "saved report holds {private}");
    }
}

/// Contract glide-speed-wave1a AC-009: on both systems the x86 workflow fails unless the AVX2 + FMA
/// ops ran, the pages match with those ops and with scalar ops, and pages12 beats scalar ops.
#[test]
fn x86_workflow_gates_simd_ops_parity_and_ratios() {
    let text = fs::read_to_string(repo_root().join(".github/workflows/x86-parity-and-bench.yml")).expect("workflow file");
    let at = |needle: &str| text.find(needle).unwrap_or_else(|| panic!("workflow is missing: {needle}"));
    let has = |name: &str, parts: &[&str]| {
        let step = workflow_step(&text, name);
        for part in parts.iter().chain(&["if: ${{ !cancelled() }}"]) {
            assert!(step.contains(part), "step {name} is missing {part}: {step}");
        }
    };
    at("on:\n  workflow_dispatch:\n");
    for trigger in ["\n  push:", "pull_request", "schedule:", "workflow_run", "repository_dispatch", "\n  release:"] {
        assert!(!text.contains(trigger), "workflow must not start on {trigger}");
    }
    at("'[\"ubuntu-latest\", \"windows-latest\"]'");
    assert!(!text.contains("continue-on-error"), "every gate must be able to fail the job");

    let check = "Check that the SIMD ops test ran";
    has(check, &["if ! grep -q \"X86_OPS_KERNEL_TESTED=avx2_fma\" \"$REPORT_DIR/glide-tests.log\"; then", "exit 1"]);
    assert!(at("| tee \"$REPORT_DIR/glide-tests.log\"") < at(check) && at(check) < at("uses: actions/cache/restore@v4"));

    // Parity at 0.001 with the SIMD ops and with LEKO_GLIDE_OPS=scalar, each checking the ops it used.
    let scalar_env = "env:\n          LEKO_GLIDE_OPS: scalar\n";
    has("Parity, all vCPUs", &["--limit 0.001 ", r#"grep -q "\"ops\":\"avx2_fma\"" "$REPORT_DIR/parity-all.json""#]);
    has("Parity, scalar ops", &[scalar_env, "--limit 0.001 ", r#"grep -q "\"ops\":\"scalar\"" "$REPORT_DIR/parity-scalar-ops.json""#]);

    // Both benches in the same job at the same runs and threads, then the same-runner ratio gate.
    let bench = "bench --runs \"$RUNS\" --threads \"${{ steps.cpu.outputs.all }}\" ";
    has("Bench, all vCPUs", &[bench, "--max-ms short=1500", "--max-ms short=1000", "| tee \"$REPORT_DIR/bench-all.json\""]);
    has("Bench, scalar ops", &["RUNS: ${{ inputs.runs }}", "LEKO_GLIDE_OPS: scalar\n", bench, "| tee \"$REPORT_DIR/bench-scalar-ops.json\""]);
    let compare = "Compare, SIMD ops against scalar ops";
    has(compare, &[
        "compare --base \"$REPORT_DIR/bench-scalar-ops.json\" --new \"$REPORT_DIR/bench-all.json\" --max-ratio pages12.attention=0.40 --max-ratio pages12.total=0.85 ",
        r#"grep -q "\"base_ops\":\"scalar\"" "$REPORT_DIR/compare-ops.json""#,
        r#"grep -q "\"new_ops\":\"avx2_fma\"" "$REPORT_DIR/compare-ops.json""#,
    ]);
    assert!(at("- name: Bench, all vCPUs") < at(compare) && at("- name: Bench, scalar ops") < at(compare));
    assert_eq!(text.matches("LEKO_GLIDE_OPS: scalar").count(), 2, "only the two scalar-ops steps force the scalar ops");
    assert_eq!(text.matches("--max-ms").count(), 2, "the wall-time gate stays in the all-vCPU bench only");
    assert!(at("uses: actions/upload-artifact@v4") > at(compare) && text.contains("path: target/x86-report/"));
}

/// Contract glide-speed-wave1a AC-001: Cargo.toml's `[profile.release]` is the variant that the
/// recorded same-Mac A/B picks by the contract rule; with no clear win the Cargo defaults stay.
#[test]
fn release_profile_follows_the_recorded_ab_choice() {
    let root = repo_root();
    let text = fs::read_to_string(root.join("glide/tests/data/speed_wave1a_mac_report.json")).expect("Mac report");
    let ab = &serde_json::from_str::<serde_json::Value>(&text).expect("report is JSON")["release_profile"];
    assert_eq!(ab["rounds"], 8, "8 alternating rounds");
    let ms = |v: &str, ep: &str, shape: &str| {
        let x = ab["variants"][v][ep][format!("{shape}_median_ms")].as_f64().unwrap_or(0.0);
        assert!(x.is_finite() && x > 0.0, "{v} {ep} {shape} median is {x}");
        x
    };
    let build = |v: &str| ab["variants"][v]["build_seconds"].as_f64().filter(|s| *s > 0.0).expect("build seconds");
    // Adoptable: at least 2% faster on one shape and none more than 1% slower. Among the defaults and
    // the adoptable variants, the shortest build within 1% of the best mean ratio wins.
    let mut candidates = vec![("defaults", 1.0, build("defaults"))];
    for v in ["thin", "fat"] {
        let points = [("cpu", "1x113"), ("cpu", "1x264"), ("metal", "1x113"), ("metal", "1x264")];
        let ratios: Vec<f64> = points.iter().map(|&(ep, s)| ms(v, ep, s) / ms("defaults", ep, s)).collect();
        let seconds = build(v);
        if ratios.iter().any(|r| *r <= 0.98) && ratios.iter().all(|r| *r <= 1.01) {
            candidates.push((v, ratios.iter().sum::<f64>() / 4.0, seconds));
        }
    }
    let best = candidates.iter().map(|c| c.1).fold(f64::INFINITY, f64::min);
    let chosen = candidates.iter().filter(|c| c.1 <= best + 0.01).min_by(|a, b| a.2.total_cmp(&b.2)).expect("a choice").0;
    assert_eq!(ab["chosen"], chosen, "the recorded choice does not follow the rule");
    let cargo = fs::read_to_string(root.join("Cargo.toml")).expect("Cargo.toml");
    let section = cargo.split("[profile.release]").nth(1).map(|s| s.split("\n[").next().unwrap_or(s).trim());
    match chosen {
        "defaults" => assert!(section.is_none_or(|s| !s.contains("lto") && !s.contains("codegen-units")), "{section:?}"),
        v => assert_eq!(section, Some(format!("lto = \"{v}\"\ncodegen-units = 1").as_str()), "Cargo.toml differs"),
    }
}

/// Contract policy-packs-and-voice-custom-rules AC-019: no MSI or blocker extension change, small files and folders. The MSI part ends at a07856f, where gen1-consolidation decision 1a lifted it.
#[test]
fn policy_pack_work_leaves_msi_and_blocker_extension_untouched() {
    let root = repo_root();
    let git = |args: &[&str]| Command::new("git").arg("-C").arg(&root).args(args).output().expect("git").stdout;
    let changed = [git(&["diff", "--name-only", "8bcc68b"]), git(&["ls-files", "--others", "--exclude-standard"])].concat();
    let code = |p: &Path| matches!(p.extension().and_then(|e| e.to_str()), Some("rs" | "py" | "js" | "mjs" | "ts" | "kt" | "swift"));
    let counted = |p: &Path| code(p) && !matches!(p.file_stem().and_then(|s| s.to_str()), Some("index" | "mod" | "main")) && !p.to_string_lossy().contains("test");
    for file in String::from_utf8_lossy(&changed).lines() {
        assert!(!file.starts_with("glide/src/msi/") || git(&["diff", "--name-only", "8bcc68b", "a07856f", "--", file]).is_empty(), "protected path changed before decision 1a: {file}");
        let path = root.join(file);
        let Ok(text) = fs::read_to_string(&path) else { continue };
        assert!(!file.ends_with(".rs") || text.lines().count() < 350, "{file} has {} lines (max 349)", text.lines().count());
        let n = fs::read_dir(path.parent().unwrap()).unwrap().flatten().filter(|e| e.path().is_file() && counted(&e.path())).count();
        assert!(!code(&path) || n <= 8, "the folder of {file} holds {n} code files (max 8)");
    }
}
