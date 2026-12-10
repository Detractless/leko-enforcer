//! The command checks: `glide-eval-cli` and `glide-cpu-bench` run against v3-only test folders.

use std::fs;
use std::io::Write;
use std::path::Path;
use std::process::{Command, Output, Stdio};

use crate::folders::{build, lab, names, v3_only, Weights, FP16, Q8};

const EVAL: &str = env!("CARGO_BIN_EXE_glide-eval-cli");
const BENCH: &str = env!("CARGO_BIN_EXE_glide-cpu-bench");
const REQUEST: &str = r#"{"mode":"choice","state":"A recipe page: boil the pasta for ten minutes, then add the sauce.","instructions":"Is this page about food?","options":[["yes","The page is about food"],["no","The page is not about food"]]}"#;

/// The execution providers this machine has: the CPU, plus Metal on Apple silicon.
pub fn providers() -> Vec<&'static str> {
    let mut v = vec!["cpu"];
    if cfg!(all(target_os = "macos", target_arch = "aarch64")) {
        v.insert(0, "metal");
    }
    v
}

fn run(bin: &str, args: &[&str], stdin: &str) -> Output {
    let mut child = Command::new(bin)
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("start the command");
    child.stdin.take().expect("stdin").write_all(stdin.as_bytes()).expect("write stdin");
    child.wait_with_output().expect("wait for the command")
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

fn s(path: &Path) -> &str {
    path.to_str().expect("utf-8 path")
}

/// AC-005.
pub fn eval_cli_on_v3_folder() {
    let Some(lab) = lab() else { return };
    let dir = v3_only(&lab, "eval-cli");
    for ep in providers() {
        let out = run(EVAL, &["--model-dir", s(&dir), "--ep", ep, "--no-sha"], &format!("{REQUEST}\n"));
        assert_eq!(out.status.code(), Some(0), "{ep}: exit code; stderr: {}", text(&out.stderr));
        let stdout = text(&out.stdout);
        let lines: Vec<&str> = stdout.lines().collect();
        assert_eq!(lines.len(), 1, "{ep}: one JSON line on stdout, got {stdout:?}");
        let v: serde_json::Value = serde_json::from_str(lines[0]).expect("the answer is JSON");
        assert!(v["predicted"].is_string() && v["probabilities"].is_object(), "{ep}: answer {v}");
    }
    let empty = build(&lab, "eval-cli-empty", Weights::None, true, false);
    let out = run(EVAL, &["--model-dir", s(&empty), "--ep", "cpu", "--no-sha"], &format!("{REQUEST}\n"));
    let err = text(&out.stderr);
    assert_eq!(out.status.code(), Some(1), "a folder it cannot open exits 1; stderr: {err}");
    assert!(out.stdout.is_empty(), "nothing on stdout: {}", text(&out.stdout));
    assert_eq!(err.lines().count(), 1, "one stderr line: {err:?}");
    assert!(err.starts_with("error:"), "the line starts with error: {err:?}");
    for args in [vec!["--bogus"], vec!["--model-dir"], vec!["--ep"]] {
        let out = run(EVAL, &args, "");
        assert!(!out.status.success(), "{args:?} must fail");
        assert!(text(&out.stderr).contains("usage: glide-eval-cli"), "{args:?}: usage on stderr: {}", text(&out.stderr));
        assert!(out.stdout.is_empty(), "{args:?}: nothing on stdout");
    }
    let _ = fs::remove_dir_all(dir);
    let _ = fs::remove_dir_all(empty);
}

/// AC-006.
pub fn bench_commands_on_v3_folder() {
    let Some(lab) = lab() else { return };
    let dir = build(&lab, "bench", Weights::V3Only, false, true);
    // A stale manifest that is a hard link to another file: a write in place would change both.
    fs::write(dir.join("stale.json"), b"{\"stale\":true}").expect("write the stale file");
    fs::hard_link(dir.join("stale.json"), dir.join("manifest.json")).expect("link the stale manifest");
    let out = run(BENCH, &["manifest", "--model-dir", s(&dir)], "");
    assert!(out.status.success(), "manifest: {}", text(&out.stderr));
    assert_eq!(fs::read(dir.join("stale.json")).expect("stale"), b"{\"stale\":true}", "the manifest was written in place, not renamed");
    let first = fs::read(dir.join("manifest.json")).expect("manifest");
    let m: serde_json::Value = serde_json::from_slice(&first).expect("manifest is JSON");
    for name in ["tokenizer.json", "decision_config.json", Q8] {
        assert!(m["files"][name].is_object(), "the manifest lists {name}: {m}");
    }
    assert!(m["files"][FP16].is_null(), "the absent FP16 file is not listed: {m}");
    assert!(!names(&dir).iter().any(|n| n.contains(".tmp")), "no temporary file is left: {:?}", names(&dir));
    let out = run(BENCH, &["manifest", "--model-dir", s(&dir)], "");
    assert!(out.status.success(), "second manifest run: {}", text(&out.stderr));
    assert_eq!(fs::read(dir.join("manifest.json")).expect("manifest"), first, "a second run writes the same bytes");
    let out = run(BENCH, &["bench", "--model-dir", s(&dir), "--runs", "1"], "");
    assert!(out.status.success(), "bench: {}\n{}", text(&out.stdout), text(&out.stderr));
    let out = run(BENCH, &["parity", "--model-dir", s(&dir)], "");
    assert!(out.status.success(), "parity: {}\n{}", text(&out.stdout), text(&out.stderr));
    let _ = fs::remove_dir_all(dir);
}

/// AC-007.
pub fn fp16_commands_refuse_without_fp16() {
    let Some(lab) = lab() else { return };
    let dir = v3_only(&lab, "pack");
    let before = names(&dir);
    let (fp16, packed, stats) = (dir.join(FP16), dir.join("packed.glidem-q8"), dir.join("stats.bin"));
    let pack = run(BENCH, &["pack-q8", "--input", s(&fp16), "--output", s(&packed), "--self-contained"], "");
    let calib = run(BENCH, &["calib-stats", "--model-dir", s(&dir), "--output", s(&stats)], "");
    for (what, out) in [("pack-q8", pack), ("calib-stats", calib)] {
        let err = text(&out.stderr);
        assert!(!out.status.success(), "{what} must fail without the FP16 file");
        assert_eq!(err.trim().lines().count(), 1, "{what}: one stderr line: {err:?}");
        assert!(err.contains("FP16 file") && err.contains("needed for this command"), "{what}: {err}");
    }
    assert_eq!(names(&dir), before, "nothing is written");
    let _ = fs::remove_dir_all(dir);
}
