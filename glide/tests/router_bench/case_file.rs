//! The case files and the baseline file: their shape, and the checks that need no model.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::process::Command;

use serde::Deserialize;

pub const SLICES: [(&str, usize); 8] = [
    ("command", 30),
    ("term", 14),
    ("focus", 16),
    ("turn_off", 12),
    ("follow_up", 14),
    ("pronoun", 8),
    ("topic_switch", 10),
    ("guard", 16),
];
pub const UNCHANGED_AT: &str = "30292d7";
const PROMPTS: &str = "glide/src/pass_k/prompts.rs";

#[derive(Debug, Clone, Deserialize)]
pub struct Frame {
    pub summary: String,
    pub history: Vec<[String; 2]>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Case {
    pub id: String,
    pub slice: String,
    pub text: String,
    pub frame: Option<Frame>,
    #[serde(rename = "final")]
    pub final_label: String,
    pub sub: Option<String>,
    pub stage0: Option<String>,
    pub set: String,
}

pub fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).parent().expect("repo root").to_path_buf()
}

pub fn bench_dir() -> PathBuf {
    repo().join("glide/tests/router_bench")
}

pub fn baseline_path() -> PathBuf {
    bench_dir().join("baseline.json")
}

pub fn git(args: &[&str]) -> Option<String> {
    let out = Command::new("git").arg("-C").arg(repo()).args(args).output().ok()?;
    out.status.success().then(|| String::from_utf8_lossy(&out.stdout).into_owned())
}

/// Every case in `cases/*.jsonl`, in file and line order.
pub fn load_cases() -> Vec<Case> {
    let dir = bench_dir().join("cases");
    let mut files: Vec<PathBuf> = std::fs::read_dir(&dir)
        .unwrap_or_else(|e| panic!("list {}: {e}", dir.display()))
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x == "jsonl"))
        .collect();
    files.sort();
    let mut cases = Vec::new();
    for f in files {
        let text = std::fs::read_to_string(&f).expect("read a case file");
        for (n, line) in text.lines().enumerate().filter(|(_, l)| !l.trim().is_empty()) {
            let case: Case = serde_json::from_str(line).unwrap_or_else(|e| panic!("{}:{}: {e}", f.display(), n + 1));
            cases.push(case);
        }
    }
    cases
}

/// AC-001: "the case files hold at least 120 well formed cases in eight slices"
pub fn check_cases() {
    let cases = load_cases();
    assert!(cases.len() >= 120, "only {} cases", cases.len());
    let ids: BTreeSet<&str> = cases.iter().map(|c| c.id.as_str()).collect();
    assert_eq!(ids.len(), cases.len(), "case ids must be unique");
    let mut per: BTreeMap<&str, usize> = BTreeMap::new();
    for c in &cases {
        *per.entry(c.slice.as_str()).or_default() += 1;
        assert!(SLICES.iter().any(|(s, _)| *s == c.slice), "{}: unknown slice {}", c.id, c.slice);
        assert!(!c.text.trim().is_empty(), "{}: empty phrase", c.id);
        assert!(!c.final_label.is_empty(), "{}: no final label", c.id);
        assert!(matches!(c.set.as_str(), "tune" | "holdout"), "{}: set must be tune or holdout", c.id);
        match &c.frame {
            Some(f) => {
                assert!(!f.summary.is_empty() && f.summary.chars().count() <= 160, "{}: frame summary 1 to 160 chars", c.id);
                let s0 = c.stage0.as_deref().unwrap_or("");
                assert!(matches!(s0, "answers_question" | "changes_current" | "new_topic"), "{}: stage0 {s0:?}", c.id);
            }
            None => assert!(c.stage0.is_none(), "{}: a stage0 label needs an open frame", c.id),
        }
        if c.final_label == "change_state" || c.final_label == "inspect_state" {
            assert!(c.sub.is_some(), "{}: a {} case names its sub label", c.id, c.final_label);
        }
    }
    for (slice, min) in SLICES {
        let n = per.get(slice).copied().unwrap_or(0);
        assert!(n >= min, "slice {slice} has {n} cases, needs {min}");
    }
    let terms = ["target", "schedule", "seal", "pass", "policy pack", "custom rule", "pomodoro"];
    for t in terms {
        let n = cases.iter().filter(|c| c.slice == "term" && c.text.to_lowercase().contains(t)).count();
        assert!(n >= 2, "term {t} needs two phrasings, has {n}");
    }
    let holdout = cases.iter().filter(|c| c.set == "holdout").count();
    assert!(holdout >= 30, "only {holdout} holdout cases");
    println!("ROUTER BENCH CASES total={} holdout={holdout} slices={per:?}", cases.len());
}

/// AC-003: "the baseline was measured on the unchanged router"
pub fn check_baseline() {
    let text = std::fs::read_to_string(baseline_path()).expect("baseline.json is tracked next to the cases");
    let b: serde_json::Value = serde_json::from_str(&text).expect("baseline.json is JSON");
    let commit = b["commit"].as_str().expect("the baseline records its commit");
    let tracked = git(&["ls-files", "--error-unmatch", "glide/tests/router_bench/baseline.json"]);
    assert!(tracked.is_some(), "baseline.json must be tracked");
    assert!(git(&["merge-base", "--is-ancestor", commit, "HEAD"]).is_some(), "{commit} is on this branch");
    let at = git(&["show", &format!("{commit}:{PROMPTS}")]).expect("prompts.rs at the baseline commit");
    let base = git(&["show", &format!("{UNCHANGED_AT}:{PROMPTS}")]).expect("prompts.rs at 30292d7");
    assert_eq!(at, base, "prompts.rs at {commit} differs from {UNCHANGED_AT}: the baseline was not measured on the unchanged router");
    for f in ["glide/src/pass_k/stages.rs", "glide/src/pass_k/guards.rs", "glide/src/pass_k/pivot_route.rs"] {
        let a = git(&["show", &format!("{commit}:{f}")]).expect("router file at the baseline commit");
        let o = git(&["show", &format!("{UNCHANGED_AT}:{f}")]).expect("router file at 30292d7");
        assert_eq!(a, o, "{f} at {commit} differs from {UNCHANGED_AT}");
    }
    assert_eq!(b["history_state"].as_str(), Some("voice_rs/src/dialog/history.rs state_for"), "follow ups fed the raw chat log");
    let cases = load_cases();
    for (slice, _) in SLICES {
        let total = cases.iter().filter(|c| c.slice == slice).count() as u64;
        let s = &b["slices"][slice];
        assert_eq!(s["total"].as_u64(), Some(total), "baseline slice {slice} total");
        assert!(s["right"].as_u64().is_some(), "baseline slice {slice} right count");
    }
    println!("ROUTER BENCH BASELINE commit={commit} overall={} holdout={}", b["overall"], b["holdout"]);
}

/// AC-013: "no router test reads case data from outside the repo"
pub fn check_no_outside_data() {
    assert!(!repo().join("glide/tests/pass_k_parity.rs").exists(), "glide/tests/pass_k_parity.rs must be gone");
    let mut stack = vec![repo().join("glide/tests")];
    while let Some(d) = stack.pop() {
        for e in std::fs::read_dir(&d).expect("list tests").flatten() {
            let p = e.path();
            if p.is_dir() {
                stack.push(p);
            } else if p.extension().is_some_and(|x| x == "rs") {
                let text = std::fs::read_to_string(&p).unwrap_or_default();
                let bad = ["(\"/Users/", "(\"/home/", ".t3/scratch", "/glide-eval\""];
                for b in bad.iter().filter(|b| text.contains(*b) && !p.ends_with("case_file.rs")) {
                    panic!("{} names an outside data path ({b})", p.display());
                }
            }
        }
    }
}

/// AC-014: "no speed limit is set and the layout rules hold"; the runner prints times only.
pub fn check_no_speed_limit() {
    for f in ["bench_runner.rs", "model_run.rs"] {
        let text = std::fs::read_to_string(bench_dir().join(f)).expect("read runner");
        for bad in ["latency_ms <", "latency_ms >", "elapsed() <", "elapsed() >", "as_secs() <", "as_secs() >"] {
            assert!(!text.contains(bad), "{f} compares a time ({bad}): no speed gate is allowed");
        }
    }
}
