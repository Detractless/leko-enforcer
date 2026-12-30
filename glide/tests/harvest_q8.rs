//! Gates for the q8 harvest: the merge, the `pack-q8` command, git hygiene, FP16 parity and the
//! layout rules. Real-model tests read `LEKO_GLIDE_Q8_GATES_DIR` (a lab folder, never the live one,
//! with the FP16 `.glidem` or a link to it, `tokenizer.json`, `decision_config.json` and
//! `manifest.json`); with it unset they fail.

use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use sha2::{Digest, Sha256};

const BIN: &str = env!("CARGO_BIN_EXE_glide-cpu-bench");
const LAB_COMMIT: &str = "21f2ff3469d6cd78a03a40cafe55be3a37caa437";
const FP16: &str = "glide-0.4b-fp16.glidem";
const MODEL_EXTENSIONS: [&str; 5] = ["glidem", "glidem-q8", "krokom", "onnx", "alk"];
const LIMIT_BYTES: u64 = 2_097_152;

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).parent().expect("repo root").to_path_buf()
}

fn git(args: &[&str]) -> Output {
    Command::new("git").arg("-C").arg(repo()).args(args).output().expect("run git")
}

fn git_lines(args: &[&str]) -> Vec<String> {
    let out = git(args);
    assert!(out.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&out.stderr));
    String::from_utf8_lossy(&out.stdout).lines().map(str::to_string).collect()
}

fn lab() -> PathBuf {
    let var = std::env::var_os("LEKO_GLIDE_Q8_GATES_DIR").expect("LEKO_GLIDE_Q8_GATES_DIR is not set: point it at the lab folder (see harvest_q8.rs)");
    let dir = PathBuf::from(var).canonicalize().expect("the lab folder exists");
    assert!(!dir.starts_with(live_dir()), "LEKO_GLIDE_Q8_GATES_DIR must not be the live model folder");
    assert!(dir.join(FP16).exists(), "{} has no {FP16}", dir.display());
    dir
}

fn live_dir() -> PathBuf {
    let live = Path::new(&std::env::var("HOME").expect("HOME")).join("Library/Application Support/Leko/models");
    live.canonicalize().unwrap_or(live)
}

fn bench(args: &[&str]) -> Output {
    Command::new(BIN).args(args).output().expect("run glide-cpu-bench")
}

fn file_sha(path: &Path) -> String {
    let (mut f, mut h, mut buf) = (fs::File::open(path).expect("open"), Sha256::new(), vec![0u8; 1 << 20]);
    loop {
        let n = f.read(&mut buf).expect("read");
        if n == 0 {
            break;
        }
        h.update(&buf[..n]);
    }
    h.finalize().iter().map(|b| format!("{b:02x}")).collect()
}

fn stdout_json(out: &Output) -> serde_json::Value {
    let text = String::from_utf8_lossy(&out.stdout);
    serde_json::from_str(text.lines().last().expect("a stdout line")).expect("stdout is JSON")
}

fn stderr(out: &Output) -> String {
    String::from_utf8_lossy(&out.stderr).into_owned()
}

fn folder_entries(dir: &Path) -> Vec<String> {
    let mut v: Vec<String> = fs::read_dir(dir).expect("list").flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect();
    v.sort();
    v
}

#[test]
fn the_lab_q8_commit_is_part_of_this_build() {
    let out = git(&["merge-base", "--is-ancestor", LAB_COMMIT, "HEAD"]);
    assert!(out.status.success(), "{LAB_COMMIT} is not an ancestor of HEAD: {}", stderr(&out));
    println!("the lab q8 commit is part of this build");
}

#[test]
fn pack_q8_checks_its_arguments_and_packs_the_same_bytes_twice() {
    let lab = lab();
    let fp16 = lab.join(FP16);
    let tmp = tempfile::tempdir_in(&lab).expect("tempdir in the lab folder");
    let out_path = tmp.path().join("one.glidem-q8");
    let (input, output) = (fp16.to_str().unwrap(), out_path.to_str().unwrap());
    let bad: Vec<Vec<&str>> = vec![
        vec!["pack-q8"],
        vec!["pack-q8", "--input", input],
        vec!["pack-q8", "--output", output],
        vec!["pack-q8", "--input", input, "--output"],
        vec!["pack-q8", "--input", input, "--output", output, "--bogus", "1"],
        vec!["pack-q8", "--input", input, "--input", input, "--output", output],
        vec!["pack-q8", "--input", input, "--output", output, "--self-contained", "--self-contained"],
        vec!["pack-q8", "--input", input, "--output", output, "--stats"],
    ];
    for args in bad {
        let out = bench(&args);
        let err = stderr(&out);
        assert_eq!(out.status.code(), Some(2), "{args:?}: {err}");
        assert!(out.stdout.is_empty(), "{args:?}: stdout must stay empty");
        assert!(err.contains("bad arguments") && err.contains("pack-q8 --input"), "{args:?}: no usage line in: {err}");
        assert!(!out_path.exists(), "{args:?}: wrote a file");
    }
    let missing = tmp.path().join("no-such.glidem");
    let out = bench(&["pack-q8", "--input", missing.to_str().unwrap(), "--output", output]);
    assert_eq!(out.status.code(), Some(2));
    assert!(folder_entries(tmp.path()).is_empty(), "a failed run left files: {:?}", folder_entries(tmp.path()));

    let run = |path: &Path| {
        let out = bench(&["pack-q8", "--input", input, "--output", path.to_str().unwrap()]);
        assert_eq!(out.status.code(), Some(0), "{}", stderr(&out));
        let (line, sha, size) = (stdout_json(&out), file_sha(path), fs::metadata(path).expect("size").len());
        assert_eq!(line["path"].as_str(), path.to_str());
        assert_eq!((line["bytes"].as_u64(), line["sha256"].as_str()), (Some(size), Some(sha.as_str())), "stdout path, size and SHA-256 must match the file");
        assert_eq!(folder_entries(tmp.path()), vec![path.file_name().unwrap().to_string_lossy().into_owned()], "only the output may remain");
        (sha, size)
    };
    let first = run(&out_path);
    fs::remove_file(&out_path).expect("remove the first file to keep disk free");
    let second = run(&out_path);
    assert_eq!(first, second, "two packs of the same input must give the same bytes");
    println!("pack q8 checks its arguments and packs the same bytes twice");
}

#[test]
fn a_failed_pack_leaves_no_partial_q8_file() {
    let lab = lab();
    let tmp = tempfile::tempdir_in(&lab).expect("tempdir in the lab folder");
    let out_path = tmp.path().join("cut.glidem-q8");
    let script = format!(
        "trap '' XFSZ; ulimit -f 100000; exec '{BIN}' pack-q8 --input '{}' --output '{}'",
        lab.join(FP16).display(),
        out_path.display()
    );
    let out = Command::new("sh").args(["-c", &script]).output().expect("run sh");
    let err = stderr(&out);
    assert_eq!(out.status.code(), Some(2), "{err}");
    assert!(out.stdout.is_empty() && err.contains("failed"), "{err}");
    assert!(folder_entries(tmp.path()).is_empty(), "left behind: {:?}", folder_entries(tmp.path()));
    // A good file already in place is not touched by a failed run.
    fs::write(&out_path, b"keep me").expect("seed");
    let out = Command::new("sh").args(["-c", &script]).output().expect("run sh");
    assert_eq!(out.status.code(), Some(2), "{}", stderr(&out));
    assert_eq!(fs::read(&out_path).expect("read"), b"keep me");
    assert_eq!(folder_entries(tmp.path()), vec!["cut.glidem-q8".to_string()]);
    println!("a failed pack leaves no partial q8 file");
}

#[test]
fn no_model_file_is_tracked_in_git() {
    let files = git_lines(&["ls-files"]);
    assert!(files.len() > 100, "git ls-files looks wrong: {} files", files.len());
    for f in &files {
        let ext = Path::new(f).extension().and_then(|e| e.to_str()).unwrap_or("");
        assert!(!MODEL_EXTENSIONS.contains(&ext), "{f} is a tracked model file");
        if let Ok(meta) = fs::metadata(repo().join(f)) {
            assert!(meta.len() <= LIMIT_BYTES, "{f} is tracked and {} bytes, over {LIMIT_BYTES}", meta.len());
        }
    }
    for name in ["a.glidem", "a.glidem-q8", "a.krokom", "a.onnx", "a.alk"] {
        let out = git(&["check-ignore", "-q", name]);
        assert!(out.status.success(), "{name} is not ignored by .gitignore");
    }
    println!("no model file is tracked in git");
}

#[test]
fn pack_q8_refuses_the_live_model_folder() {
    // A practice home folder stands in for the real one, so no live file is needed or at risk.
    let tmp = tempfile::tempdir().expect("tempdir");
    let home = tmp.path().canonicalize().expect("practice home");
    let live = home.join("Library/Application Support/Leko/models");
    let live_fp16 = live.join("glide-0.4b-msi").join(FP16);
    fs::create_dir_all(live.join("glide-0.4b-msi")).expect("practice model folder");
    fs::write(&live_fp16, b"practice model bytes").expect("practice model file");
    let before = file_sha(&live_fp16);
    let input = live_fp16.to_str().unwrap();
    let link = tmp.path().join("into-live");
    std::os::unix::fs::symlink(live.join("glide-0.4b-msi"), &link).expect("link");
    let targets = [live.join("glide-0.4b-msi/refused.glidem-q8"), live.join("new-folder/refused.glidem-q8"), link.join("through-link.glidem-q8")];
    for target in &targets {
        for env_dir in [None, Some(live.join("glide-0.4b-msi"))] {
            let mut cmd = Command::new(BIN);
            cmd.env("HOME", &home).env_remove("LEKO_GLIDE_MSI_DIR");
            cmd.args(["pack-q8", "--input", input, "--output", target.to_str().unwrap()]);
            if let Some(d) = &env_dir {
                cmd.env("LEKO_GLIDE_MSI_DIR", d);
            }
            let out = cmd.output().expect("run");
            let err = stderr(&out);
            assert_eq!(out.status.code(), Some(2), "{}: {err}", target.display());
            assert!(out.stdout.is_empty() && err.contains("live Leko model folder"), "{err}");
            assert!(!target.exists(), "{} was created", target.display());
        }
    }
    assert!(!live.join("new-folder").exists(), "a folder was made in the live models folder");
    assert_eq!(file_sha(&live_fp16), before, "the live FP16 file changed");
    println!("pack q8 refuses the live model folder");
}

#[test]
fn the_fp16_path_keeps_its_parity() {
    let lab = lab();
    let dir = lab.join("parity-fp16");
    fs::create_dir_all(&dir).expect("make the parity folder");
    for name in [FP16, "tokenizer.json", "decision_config.json", "manifest.json"] {
        let link = dir.join(name);
        if link.symlink_metadata().is_err() {
            std::os::unix::fs::symlink(lab.join(name), &link).expect("link");
        }
    }
    let out = bench(&["parity", "--threads", "4", "--limit", "0.001", "--model-dir", dir.to_str().unwrap()]);
    assert!(out.status.success(), "stderr: {}", stderr(&out));
    let summary = stdout_json(&out);
    assert_eq!((&summary["limit"], &summary["pass"], &summary["within_limit"]), (&0.001.into(), &true.into(), &12.into()), "{summary}");
    println!("the fp16 path keeps its parity");
}

const BANNED: [&str; 12] = ["utils", "helpers", "misc", "common", "shared", "manager", "temp", "new", "old", "final", "copy", "v2"];
const CODE: [&str; 3] = ["rs", "py", "kt"];

fn is_code(p: &str) -> bool {
    Path::new(p).extension().and_then(|e| e.to_str()).is_some_and(|e| CODE.contains(&e))
}

fn is_test_file(p: &str) -> bool {
    let name = Path::new(p).file_name().and_then(|n| n.to_str()).unwrap_or("");
    p.split('/').any(|d| d == "tests") || name.contains("test") || name == "mod.rs"
}

#[test]
fn changed_glide_files_keep_the_layout_rules() {
    let mut changed: Vec<(String, bool)> = Vec::new();
    for line in git_lines(&["diff", "--name-status", "--no-renames", "main", "--", "glide"]) {
        let (status, path) = line.split_once('\t').expect("status and path");
        if !status.starts_with('D') {
            changed.push((path.to_string(), status.starts_with('A')));
        }
    }
    for path in git_lines(&["ls-files", "--others", "--exclude-standard", "glide"]) {
        changed.push((path, true));
    }
    let current: Vec<String> = git_lines(&["ls-files", "--cached", "--others", "--exclude-standard", "glide"]);
    for (path, added) in &changed {
        let full = repo().join(path);
        if !is_code(path) || !full.exists() {
            continue;
        }
        let text = fs::read_to_string(&full).expect("read");
        assert!(text.lines().count() <= 350, "{path} has {} lines", text.lines().count());
        assert!(!text.contains('\u{2014}') && !text.contains('\u{2013}'), "{path} has an em or en dash");
        if *added && path.ends_with(".rs") {
            let stem = Path::new(path).file_stem().and_then(|s| s.to_str()).unwrap_or("");
            assert!(stem.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_'), "{path} is not snake_case");
            assert!(!stem.split('_').any(|w| BANNED.contains(&w)), "{path} uses a catch-all word");
        }
        let folder = Path::new(path).parent().unwrap_or(Path::new(""));
        let count = current.iter().filter(|f| Path::new(f).parent() == Some(folder) && is_code(f) && !is_test_file(f)).count();
        assert!(count <= 8, "{} has {count} code files", folder.display());
    }
    println!("changed glide files keep the layout rules");
}
