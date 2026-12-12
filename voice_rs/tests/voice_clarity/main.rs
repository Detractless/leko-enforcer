//! The v11 voice clarity and speaker gate contract. `resample_and_pad.rs` holds AC-001..004,
//! `warm_focus.rs` AC-005..008, `speaker_gate.rs` AC-009..012, `lab_bench.rs` AC-013..014 and
//! `enrollment.rs` AC-015..021; `lab_clips.rs` has the shared lab clip and enrollment helpers.
//! Lab clips are read in place from `LEKO_V11_LAB_DIR` (default `~/.t3/scratch/leko-stt-lab`).

mod enrollment;
mod lab_bench;
mod lab_clips;
mod resample_and_pad;
mod speaker_gate;
mod warm_focus;

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap().to_path_buf()
}

fn run(program: &str, args: &[&str]) -> (bool, String) {
    let out = Command::new(program).args(args).current_dir(repo()).output().unwrap_or_else(|e| panic!("{program}: {e}"));
    (out.status.success(), format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr)))
}

fn packages(lock: &str) -> usize {
    lock.matches("[[package]]").count()
}

fn files_in(dir: &Path) -> Vec<PathBuf> {
    fs::read_dir(dir).unwrap().map(|e| e.unwrap().path()).filter(|p| p.is_file()).collect()
}

#[test]
fn layout_lock_file_and_repo_rules_hold_for_the_voice_clarity_work() {
    let root = repo();
    let live = Path::new(&std::env::var("HOME").unwrap()).join("Library/Application Support/Leko/voiceprint.json");
    let live_before = fs::read(&live).ok();
    let (ok, out) = run("python3", &["tools/contract-runtime/check_structure.py"]);
    assert!(ok, "check_structure.py failed:\n{out}");
    let main_lines = fs::read_to_string(root.join("voice_rs/src/main.rs")).unwrap().lines().count();
    assert!(main_lines <= 348, "voice_rs/src/main.rs grew to {main_lines} lines");
    assert_eq!(files_in(&root.join("voice_rs/src")).len(), 8, "voice_rs/src must keep 8 files");
    let mut code = Vec::new();
    for dir in ["voice_rs/src", "voice_rs/tests/voice_clarity"] {
        let mut stack = vec![root.join(dir)];
        while let Some(d) = stack.pop() {
            for entry in fs::read_dir(&d).unwrap() {
                let p = entry.unwrap().path();
                if p.is_dir() {
                    stack.push(p);
                } else if p.extension().is_some_and(|e| e == "rs") {
                    code.push(p);
                }
            }
        }
    }
    for p in &code {
        let lines = fs::read_to_string(p).unwrap().lines().count();
        assert!(lines < 350, "{} has {lines} lines", p.display());
    }
    let (_, head_lock) = run("git", &["show", "HEAD:Cargo.lock"]);
    let now = fs::read_to_string(root.join("Cargo.lock")).unwrap();
    assert_eq!(packages(&now), packages(&head_lock), "Cargo.lock gained or lost a package");
    let (_, status) = run("git", &["status", "--porcelain", "--untracked-files=all"]);
    let wavs: Vec<_> = status.lines().filter(|l| l.trim_end().ends_with(".wav")).collect();
    assert!(wavs.is_empty(), "wav files were added to the repo: {wavs:?}");
    for p in files_in(&root.join("voice_rs/tests/voice_clarity")) {
        let text = fs::read_to_string(&p).unwrap();
        let writes = text.lines().filter(|l| l.contains("Application Support") && !l.contains("read")).count();
        let reads_only = p.file_name().is_some_and(|n| n == "enrollment.rs" || n == "main.rs");
        assert!(writes == 0 || reads_only,"{} names the real Leko folder", p.display());
    }
    let (ok, out) = run("cargo", &["test", "-p", "leko-core", "--test", "banned_words"]);
    assert!(ok, "banned_words failed:\n{out}");
    assert_eq!(fs::read(&live).ok(), live_before, "the live voiceprint.json changed during the tests");
    println!("layout lock file and repo rules hold for the voice clarity work: ok");
}
