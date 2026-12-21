use std::fs;
use std::io::Write;
use std::process::{Command, Stdio};

#[test]
fn cli_runner_handles_valid_empty_and_invalid_inputs() {
    let bin = env!("CARGO_BIN_EXE_glide-eval-cli");

    let bad_arg = Command::new(bin)
        .arg("--unknown-flag")
        .output()
        .expect("run bad arg");
    assert!(!bad_arg.status.success());
    assert!(!String::from_utf8_lossy(&bad_arg.stderr).trim().is_empty());
    assert!(bad_arg.stdout.is_empty());

    let tmp = tempfile::tempdir().expect("tempdir");
    let missing_dir = tmp.path().join("does-not-exist");
    let missing_out = Command::new(bin)
        .args(["--model-dir", missing_dir.to_str().unwrap()])
        .output()
        .expect("run missing dir");
    assert!(!missing_out.status.success());
    assert!(String::from_utf8_lossy(&missing_out.stderr).contains("missing model"));
    assert!(!missing_dir.exists());

    let corrupt_dir = tmp.path().join("corrupt");
    fs::create_dir_all(&corrupt_dir).unwrap();
    let manifest_path = corrupt_dir.join("manifest.json");
    fs::write(&manifest_path, "{\"format_version\":1,\"model_name\":\"glide-0.4b\",\"files\":{}}").unwrap();
    let corrupt_out = Command::new(bin)
        .args(["--model-dir", corrupt_dir.to_str().unwrap()])
        .output()
        .expect("run corrupt dir");
    assert!(!corrupt_out.status.success());
    assert!(!String::from_utf8_lossy(&corrupt_out.stderr).trim().is_empty());
    assert_eq!(
        fs::read_to_string(&manifest_path).unwrap(),
        "{\"format_version\":1,\"model_name\":\"glide-0.4b\",\"files\":{}}"
    );

    let real_dir = leko_glide::resolve_model_dir(None).expect("resolve dir");
    if real_dir.join("manifest.json").is_file() {
        let mut child = Command::new(bin)
            .args(["--model-dir", real_dir.to_str().unwrap()])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("spawn empty stdin");
        child.stdin.take().unwrap().write_all(b"\n   \n").unwrap();
        let empty_out = child.wait_with_output().expect("wait empty stdin");
        assert!(empty_out.status.success());
        assert_eq!(String::from_utf8_lossy(&empty_out.stdout).trim(), "{\"processed\":0}");

        let mut valid_child = Command::new(bin)
            .args(["--model-dir", real_dir.to_str().unwrap()])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("spawn valid cli");
        let payload = "{\"mode\":\"choice\",\"state\":\"block youtube\",\"instructions\":\"Intent?\",\"options\":[[\"change_state\",\"Change rule\"],[\"inspect_state\",\"Inspect rule\"]]}\n";
        valid_child.stdin.take().unwrap().write_all(payload.as_bytes()).unwrap();
        let valid_out = valid_child.wait_with_output().expect("wait valid cli");
        assert!(
            valid_out.status.success(),
            "stderr: {}",
            String::from_utf8_lossy(&valid_out.stderr)
        );
        let parsed: serde_json::Value =
            serde_json::from_slice(&valid_out.stdout).expect("parse cli stdout json");
        assert_eq!(parsed["predicted"], "change_state");
    }
}

fn cpu_bench(args: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_glide-cpu-bench")).args(args).output().expect("run glide-cpu-bench")
}

fn json_lines(out: &std::process::Output) -> Vec<serde_json::Value> {
    String::from_utf8_lossy(&out.stdout)
        .lines()
        .map(|line| serde_json::from_str(line).expect("every stdout line is JSON"))
        .collect()
}

/// A real model folder, or `None` on a machine that has none (the test then checks only the
/// argument and error paths).
fn real_model_dir() -> Option<String> {
    let dir = leko_glide::resolve_model_dir(None).expect("resolve dir");
    dir.join("manifest.json").is_file().then(|| dir.to_str().unwrap().to_string())
}

/// The pinned page scores for the weights in `model_dir`: compressed (q8) weights score a little
/// differently from FP16, so each has its own file and both keep the same limits.
fn reference_for(model_dir: Option<&str>) -> &'static str {
    let q8 = model_dir.is_some_and(|d| std::path::Path::new(d).join("glide-0.4b-fp16.glidem-q8").is_file());
    if q8 {
        concat!(env!("CARGO_MANIFEST_DIR"), "/tests/data/q8_pins/facts_blob_m4_cpu_reference.json")
    } else {
        concat!(env!("CARGO_MANIFEST_DIR"), "/tests/data/facts_blob_m4_cpu_reference.json")
    }
}

/// Contract x86-parity-bench-baseline AC-004.
#[test]
fn cpu_bench_prints_one_line_per_pass_then_a_summary_for_all_four_shapes() {
    // Bad arguments: usage on stderr, nothing on stdout, exit code 2.
    let bad: [&[&str]; 9] = [
        &[],
        &["nope"],
        &["bench", "--runs", "0"],
        &["bench", "--runs", "-1"],
        &["bench", "--runs", "two"],
        &["bench", "--runs"],
        &["bench", "--threads", "0"],
        &["bench", "--threads", "most"],
        &["bench", "--write-reference"],
    ];
    for args in bad {
        let out = cpu_bench(args);
        assert_eq!(out.status.code(), Some(2), "args {args:?}");
        assert!(out.stdout.is_empty(), "args {args:?}");
        assert!(String::from_utf8_lossy(&out.stderr).contains("usage: glide-cpu-bench"), "args {args:?}");
    }
    // A missing model folder is a run failure (exit 1), not a crash, and nothing is created.
    let tmp = tempfile::tempdir().expect("tempdir");
    let missing = tmp.path().join("does-not-exist");
    let out = cpu_bench(&["bench", "--runs", "1", "--threads", "physical", "--model-dir", missing.to_str().unwrap()]);
    assert_eq!(out.status.code(), Some(1));
    assert!(out.stdout.is_empty());
    assert!(String::from_utf8_lossy(&out.stderr).contains("missing model"));
    assert!(!missing.exists());

    let Some(model_dir) = real_model_dir() else { return };
    // One warm-up and one timed pass, with more threads asked for than the machine has.
    let out = cpu_bench(&["bench", "--runs", "1", "--threads", "100000", "--model-dir", &model_dir]);
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(out.status.success(), "stderr: {stderr}");
    assert!(stderr.contains("more than the"), "an oversized --threads is reported: {stderr}");
    let lines = json_lines(&out);
    assert_eq!(lines.len(), 3, "warm-up line, one pass line, summary");
    for (n, line) in lines[..2].iter().enumerate() {
        assert_eq!(line["pass"], n);
        assert_eq!(line["warmup"], n == 0);
        for shape in ["short", "long", "batch8", "pages12"] {
            let s = &line["shapes"][shape];
            let ms = |key: &str| s[key].as_f64().unwrap_or_else(|| panic!("{shape}.{key} is a number"));
            assert!(ms("ms") > 0.0 && ms("gemm_ms") > 0.0 && ms("attention_ms") > 0.0 && ms("other_ms") > 0.0);
            let parts = ms("gemm_ms") + ms("attention_ms") + ms("other_ms");
            assert!(parts <= ms("forward_ms") * 1.001 + 0.01 && ms("forward_ms") <= ms("ms") + 0.01, "{shape}: {s}");
        }
    }
    let summary = &lines[2];
    assert_eq!(summary["command"], "bench");
    assert_eq!(summary["runs"], 1);
    assert_eq!(summary["threads"]["requested"], "100000");
    assert_eq!(summary["threads"]["used"], summary["threads"]["logical_cpus"]);
    for key in ["name", "arch", "os", "avx2", "avx_vnni", "avx512", "fma", "f16c", "gemm"] {
        assert!(!summary["cpu"][key].is_null(), "cpu.{key} is reported");
    }
    let shapes = &summary["shapes"];
    assert_eq!((&shapes["short"]["items"], &shapes["short"]["max_tokens"]), (&serde_json::json!(1), &serde_json::json!(113)));
    assert_eq!((&shapes["long"]["items"], &shapes["long"]["max_tokens"]), (&serde_json::json!(1), &serde_json::json!(264)));
    assert_eq!((&shapes["batch8"]["items"], &shapes["batch8"]["batched"]), (&serde_json::json!(8), &serde_json::json!(true)));
    assert_eq!(shapes["pages12"]["items"], 12);
    for shape in ["short", "long", "batch8", "pages12"] {
        for key in ["median_ms", "p95_ms", "gemm_median_ms", "attention_median_ms", "other_median_ms", "forward_median_ms"] {
            assert!(shapes[shape][key].as_f64().is_some_and(|v| v > 0.0), "{shape}.{key}");
        }
        assert_eq!(shapes[shape]["median_ms"], lines[1]["shapes"][shape]["ms"], "one timed pass is its own median");
    }
}

/// Contract x86-parity-bench-baseline AC-006.
#[test]
fn cpu_bench_parity_passes_on_the_m4_reference_and_fails_on_a_changed_score() {
    let reference_path = reference_for(real_model_dir().as_deref());
    let reference: serde_json::Value =serde_json::from_str(&fs::read_to_string(reference_path).unwrap()).unwrap();
    assert_eq!(reference["pages"].as_array().map(Vec::len), Some(12));
    let tmp = tempfile::tempdir().expect("tempdir");
    let changed = |name: &str, edit: &dyn Fn(&mut serde_json::Value)| {
        let mut copy = reference.clone();
        edit(&mut copy);
        let path = tmp.path().join(name);
        fs::write(&path, serde_json::to_string_pretty(&copy).unwrap()).unwrap();
        path.to_str().unwrap().to_string()
    };

    // A reference that does not fit the 12 pages is refused before any model is opened.
    let missing_model = tmp.path().join("does-not-exist");
    let refused = [
        (changed("eleven.json", &|r| { r["pages"].as_array_mut().unwrap().pop(); }), "11 pages"),
        (changed("unknown.json", &|r| r["pages"][3]["domain"] = "example.org".into()), "not in the reference"),
        (changed("no-score.json", &|r| r["pages"][0]["score"] = serde_json::Value::Null), "invalid reference file"),
        (tmp.path().join("no-file.json").to_str().unwrap().to_string(), "could not read reference file"),
    ];
    for (path, message) in &refused {
        let out = cpu_bench(&["parity", "--reference", path, "--model-dir", missing_model.to_str().unwrap()]);
        assert_eq!(out.status.code(), Some(1), "{message}");
        assert!(out.stdout.is_empty(), "{message}");
        assert!(String::from_utf8_lossy(&out.stderr).contains(message), "{message}: {}", String::from_utf8_lossy(&out.stderr));
    }
    let out = cpu_bench(&["parity", "--model-dir", missing_model.to_str().unwrap()]);
    assert_eq!(out.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&out.stderr).contains("missing model"));

    let Some(model_dir) = real_model_dir() else { return };
    let out = cpu_bench(&["parity", "--threads", "physical", "--reference", reference_path, "--model-dir", &model_dir]);
    assert!(out.status.success(), "stderr: {}", String::from_utf8_lossy(&out.stderr));
    let lines = json_lines(&out);
    assert_eq!(lines.len(), 13, "12 page lines and a summary");
    assert!(lines[..12].iter().all(|l| l["ok"] == true && l["verdict"] == l["reference_verdict"]));
    let summary = &lines[12];
    assert_eq!((&summary["pages"], &summary["verdicts_matched"], &summary["within_limit"]), (&12.into(), &12.into(), &12.into()));
    assert_eq!(summary["pass"], true);
    assert_eq!(summary["limit"], 0.02);
    let max_diff = summary["max_abs_diff"].as_f64().expect("max_abs_diff");
    assert!(max_diff <= 0.02, "max_abs_diff {max_diff}");
    if cfg!(all(target_os = "macos", target_arch = "aarch64")) {
        assert!(max_diff < 1e-6, "the reference was made on this kind of machine: {max_diff}");
    }

    // One reference score moved by 0.05 (same verdict): 12 verdicts match, 11 within the limit, exit 1.
    let moved = changed("moved.json", &|r| {
        let score = r["pages"][11]["score"].as_f64().unwrap();
        r["pages"][11]["score"] = (score + 0.05).into();
    });
    let out = cpu_bench(&["parity", "--threads", "all", "--reference", &moved, "--model-dir", &model_dir]);
    assert_eq!(out.status.code(), Some(1));
    let lines = json_lines(&out);
    assert_eq!(lines.len(), 13);
    assert_eq!(lines[11]["ok"], false);
    assert_eq!(lines.iter().filter(|l| l["ok"] == true).count(), 11);
    assert_eq!((&lines[12]["verdicts_matched"], &lines[12]["within_limit"], &lines[12]["pass"]), (&12.into(), &11.into(), &false.into()));
    assert!(lines[12]["max_abs_diff"].as_f64().is_some_and(|d| (d - 0.05).abs() < 1e-6));

    // A flipped reference verdict fails even when the score is inside the limit.
    let flipped = changed("flipped.json", &|r| r["pages"][0]["verdict"] = "ALLOW".into());
    let out = cpu_bench(&["parity", "--threads", "4", "--reference", &flipped, "--model-dir", &model_dir]);
    assert_eq!(out.status.code(), Some(1));
    let lines = json_lines(&out);
    assert_eq!((&lines[12]["verdicts_matched"], &lines[12]["within_limit"], &lines[12]["pass"]), (&11.into(), &12.into(), &false.into()));
}

/// Contract glide-x86-avx2-gemm AC-006.
#[test]
fn cpu_bench_limit_flags_fail_the_run_when_a_score_or_a_time_is_over() {
    // A bad, unknown or misplaced limit is a usage error (exit 2), never silently ignored.
    let bad: [&[&str]; 15] = [
        &["parity", "--limit"],
        &["parity", "--limit", "abc"],
        &["parity", "--limit", "-1"],
        &["parity", "--limit", "NaN"],
        &["parity", "--limit", "inf"],
        &["bench", "--max-ms"],
        &["bench", "--max-ms", "short"],
        &["bench", "--max-ms", "short="],
        &["bench", "--max-ms", "tiny=100"],
        &["bench", "--max-ms", "short=abc"],
        &["bench", "--max-ms", "short=0"],
        &["bench", "--max-ms", "short=-5"],
        &["bench", "--limit", "0.1"],
        &["parity", "--max-ms", "short=100"],
        &["bench", "--max-ms", "short=100", "--max-ms", "short=200"],
    ];
    for args in bad {
        let out = cpu_bench(args);
        assert_eq!(out.status.code(), Some(2), "args {args:?}");
        assert!(out.stdout.is_empty(), "args {args:?}");
        assert!(String::from_utf8_lossy(&out.stderr).contains("usage: glide-cpu-bench"), "args {args:?}");
    }
    // Good limits are accepted; a missing model folder is then a run failure (exit 1).
    let tmp = tempfile::tempdir().expect("tempdir");
    let missing = tmp.path().join("does-not-exist");
    let missing = missing.to_str().unwrap();
    let good: [&[&str]; 2] = [
        &["parity", "--limit", "0.001", "--model-dir", missing],
        &["bench", "--runs", "1", "--max-ms", "short=1000", "--max-ms", "pages12=5000", "--model-dir", missing],
    ];
    for args in good {
        let out = cpu_bench(args);
        let stderr = String::from_utf8_lossy(&out.stderr);
        assert_eq!(out.status.code(), Some(1), "args {args:?}");
        assert!(stderr.contains("missing model") && !stderr.contains("usage:"), "args {args:?}: {stderr}");
    }

    let Some(model_dir) = real_model_dir() else { return };
    // A tight limit on the reference made on this machine passes and is reported.
    let reference_path = reference_for(Some(&model_dir));
    let out = cpu_bench(&["parity", "--limit", "0.001", "--reference", reference_path, "--model-dir", &model_dir]);
    assert!(out.status.success(), "stderr: {}", String::from_utf8_lossy(&out.stderr));
    let summary = json_lines(&out).pop().expect("summary line");
    assert_eq!((&summary["limit"], &summary["pass"]), (&0.001.into(), &true.into()));
    let gemm = summary["cpu"]["gemm"].as_str().unwrap_or_default().to_string();
    if cfg!(target_os = "macos") {
        assert_eq!(gemm, "accelerate");
    } else {
        assert!(gemm == "avx2_fma_f16c" || gemm == "scalar", "cpu.gemm {gemm}");
    }

    // A score moved by 0.05 fails at the default 0.02 (see AC-006 of the baseline) but passes at 0.1.
    let mut moved: serde_json::Value = serde_json::from_str(&fs::read_to_string(reference_path).unwrap()).unwrap();
    let score = moved["pages"][11]["score"].as_f64().unwrap();
    moved["pages"][11]["score"] = (score + 0.05).into();
    let moved_path = tmp.path().join("moved.json");
    fs::write(&moved_path, serde_json::to_string(&moved).unwrap()).unwrap();
    let out = cpu_bench(&["parity", "--limit", "0.1", "--reference", moved_path.to_str().unwrap(), "--model-dir", &model_dir]);
    assert!(out.status.success(), "stderr: {}", String::from_utf8_lossy(&out.stderr));
    let summary = json_lines(&out).pop().expect("summary line");
    assert_eq!((&summary["within_limit"], &summary["limit"], &summary["pass"]), (&12.into(), &0.1.into(), &true.into()));

    // One shape over its time limit: all normal lines are printed first, then exit 1.
    let out = cpu_bench(&["bench", "--runs", "1", "--max-ms", "short=100000", "--max-ms", "long=0.001", "--model-dir", &model_dir]);
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert_eq!(out.status.code(), Some(1), "stderr: {stderr}");
    let lines = json_lines(&out);
    assert_eq!(lines.len(), 3, "warm-up line, one pass line, summary");
    let summary = &lines[2];
    assert_eq!(summary["command"], "bench");
    assert_eq!(summary["max_ms"], serde_json::json!({ "short": 100000.0, "long": 0.001 }));
    assert_eq!(summary["pass"], false);
    assert!(stderr.contains("long median") && stderr.contains("over the --max-ms limit of 0.001 ms"), "{stderr}");
    assert!(!stderr.contains("short median"), "short is under its limit: {stderr}");
}
