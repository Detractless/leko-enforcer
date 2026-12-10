//! Finds a real v3 q8 model, opens it from a temporary folder of links, and runs the checks
//! that need the model: the limits, the guard slice, the anchors and the baseline writer.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Arc, OnceLock};

use leko_glide::types::{DecisionError, ExecutionProvider, GlideConfig};
use leko_glide::{q8_file_version, GlideEngine, Scorer, TurnRouteOutcome};

use crate::bench_runner::{run, score_all, trace, winning_path, Mode, Score};
use crate::case_file::{baseline_path, git, load_cases, repo, Frame, SLICES};

const ENV: &str = "LEKO_GLIDE_Q8_GATES_DIR";
const Q8: &str = "glide-0.4b-fp16.glidem-q8";
const SMALL: [&str; 2] = ["tokenizer.json", "decision_config.json"];
pub const NOT_RUN: &str = "ROUTER BENCH NOT RUN: no GLiDE model found";
const APPLIED: &str = "A block of YouTube for 2 hours was applied earlier in this thread. Maeve just said: Done. Blocking YouTube for 2 hours.";

pub struct Bench {
    pub engine: Arc<GlideEngine>,
    pub source: PathBuf,
    pub dir: PathBuf,
    before: Vec<(String, u64, Option<std::time::SystemTime>)>,
}

fn live_models() -> PathBuf {
    let live = Path::new(&std::env::var("HOME").expect("HOME")).join("Library/Application Support/Leko/models");
    live.canonicalize().unwrap_or(live)
}

fn is_v3(dir: &Path) -> bool {
    matches!(q8_file_version(&dir.join(Q8)), Ok(3))
}

/// The folder holding a v3 q8 file, in the contract's order. `None` only when none exists and
/// the variable is not set; a set variable with no usable model fails the test.
pub fn find_model() -> Option<PathBuf> {
    if let Some(var) = std::env::var_os(ENV).filter(|v| !v.is_empty()) {
        let dir = PathBuf::from(var);
        let found = [dir.clone(), dir.join("self-contained")].into_iter().find(|d| is_v3(d));
        return Some(found.unwrap_or_else(|| panic!("{ENV} is set to {} but no v3 {Q8} is there", dir.display())));
    }
    let lab = repo().join("target/glide-lab-model/self-contained");
    if is_v3(&lab) {
        return Some(lab);
    }
    let live = live_models().join("glide-0.4b-msi");
    is_v3(&live).then_some(live)
}

fn snapshot(dir: &Path) -> Vec<(String, u64, Option<std::time::SystemTime>)> {
    let mut v: Vec<_> = std::fs::read_dir(dir)
        .map(|r| r.flatten().filter_map(|e| e.path().symlink_metadata().ok().map(|m| (e.file_name().to_string_lossy().into_owned(), m.len(), m.modified().ok()))).collect())
        .unwrap_or_default();
    v.sort();
    v
}

/// A temporary folder with the q8 file linked, the small files and shader archives copied and
/// a fresh manifest written by `glide-cpu-bench`, so nothing is written next to the source.
fn temp_model(source: &Path) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("leko-router-bench-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("make the temp model folder");
    assert!(!dir.canonicalize().expect("temp").starts_with(live_models()), "the temp folder is inside the live folder");
    std::os::unix::fs::symlink(source.join(Q8), dir.join(Q8)).expect("link the q8 file");
    for name in SMALL {
        std::fs::copy(source.join(name), dir.join(name)).unwrap_or_else(|e| panic!("copy {name}: {e}"));
    }
    for e in std::fs::read_dir(source).expect("list the model folder").flatten() {
        if e.file_name().to_string_lossy().ends_with(".metallib_archive") {
            std::fs::copy(e.path(), dir.join(e.file_name())).expect("copy a shader archive");
        }
    }
    let out = Command::new(env!("CARGO_BIN_EXE_glide-cpu-bench")).args(["manifest", "--model-dir"]).arg(&dir).output().expect("run glide-cpu-bench");
    assert!(out.status.success(), "manifest: {}", String::from_utf8_lossy(&out.stderr));
    dir
}

fn open() -> Option<Bench> {
    let source = find_model()?;
    let before = snapshot(&source);
    let dir = temp_model(&source);
    let engine = GlideEngine::open(GlideConfig {
        model_dir: Some(dir.clone()),
        model_filename: None,
        execution_provider: ExecutionProvider::default_for_platform(),
        idle_timeout: None,
        keep_model_warm: false,
        verify_sha256: false,
        intra_threads: 4,
    })
    .unwrap_or_else(|e| panic!("open the q8 model from {}: {e}", source.display()));
    engine.ensure_loaded().expect("load the model");
    assert_eq!(engine.msi_weights_kind(), Some("q8"), "the bench must run on q8 weights");
    Some(Bench { engine, source, dir, before })
}

/// The opened model, shared by every test in this binary; `None` prints the NOT RUN line.
pub fn bench() -> Option<&'static Bench> {
    static B: OnceLock<Option<Bench>> = OnceLock::new();
    let b = B.get_or_init(open).as_ref();
    if b.is_none() {
        println!("{NOT_RUN}");
    }
    b
}

/// The router on this branch, given the open frame's summary.
pub fn route_final(scorer: &dyn Scorer, text: &str, frame: Option<&Frame>) -> Result<TurnRouteOutcome, DecisionError> {
    leko_glide::route_turn_in_frame(scorer, frame.map(|f| f.summary.as_str()), text)
}

fn final_score() -> Option<&'static Score> {
    static S: OnceLock<Option<Score>> = OnceLock::new();
    S.get_or_init(|| bench().map(|b| score_all(b.engine.as_ref(), &load_cases(), Mode::Final))).as_ref()
}

/// AC-002: "the bench runs on the real q8 model whenever one is found"
pub fn check_model_found() {
    let Some(b) = bench() else { return };
    let r = run(b.engine.as_ref(), "Block YouTube for an hour.", None, Mode::Baseline);
    assert!(!r.calls.is_empty(), "the router called the model");
    assert_eq!(snapshot(&b.source), b.before, "nothing may be written into {}", b.source.display());
    println!("ROUTER BENCH MODEL source={} weights=q8 v3 ep={:?}", b.source.display(), ExecutionProvider::default_for_platform());
}

fn baseline() -> serde_json::Value {
    serde_json::from_str(&std::fs::read_to_string(baseline_path()).expect("baseline.json")).expect("baseline json")
}

/// AC-004: "the router meets the overall slice and holdout limits on real q8"
pub fn check_limits() {
    let Some(s) = final_score() else { return };
    let base = baseline();
    for m in &s.misses {
        println!("{m}");
    }
    println!("ROUTER BENCH | slice | baseline | final |");
    let mut low = Vec::new();
    for (slice, _) in SLICES {
        let t = s.slices.get(slice).copied().unwrap_or_default();
        let b = &base["slices"][slice];
        let (br, bt) = (b["right"].as_u64().unwrap_or(0), b["total"].as_u64().unwrap_or(1).max(1));
        println!("ROUTER BENCH | {slice} | {br}/{bt} | {}/{} |", t.right, t.total);
        if t.share() < 0.80 {
            low.push(format!("{slice} {:.0}% < 80%", t.share() * 100.0));
        }
        if t.share() + 1e-9 < br as f64 / bt as f64 {
            low.push(format!("{slice} is below its baseline"));
        }
    }
    println!("ROUTER BENCH | overall | {} | {}/{} |", base["overall"], s.overall.right, s.overall.total);
    println!("ROUTER BENCH | holdout | {} | {}/{} |", base["holdout"], s.holdout.right, s.holdout.total);
    assert!(s.overall.share() >= 0.90, "overall {}/{} is under 90%", s.overall.right, s.overall.total);
    assert!(s.holdout.share() >= 0.80, "holdout {}/{} is under 80%", s.holdout.right, s.holdout.total);
    assert!(low.is_empty(), "slice limits: {low:?}");
}

/// AC-005: "no false positive guard case ends as a change"
pub fn check_guards() {
    let Some(s) = final_score() else { return };
    let changes: Vec<String> = load_cases()
        .iter()
        .filter(|c| c.slice == "guard")
        .filter(|c| matches!(s.per_case[&c.id].1.as_str(), "change_state" | "follow_up"))
        .map(|c| format!("{} {:?}: {}", c.id, c.text, trace(&s.runs[&c.id])))
        .collect();
    assert!(changes.is_empty(), "guard cases that end as a change:\n{}", changes.join("\n"));
}

/// AC-006: "the twelve anchor phrases route with healthy margins"
pub fn check_anchors() {
    let Some(b) = bench() else { return };
    let anchors: [(&str, &str, &str); 11] = [
        ("What does target mean?", "conversation_or_help", "explain_term"),
        ("What is a seal?", "conversation_or_help", "explain_term"),
        ("What's a policy pack?", "conversation_or_help", "explain_term"),
        ("What can you do?", "conversation_or_help", "ask_capability"),
        ("Can you help me focus?", "conversation_or_help", "practical_focus_help"),
        ("I keep getting distracted.", "conversation_or_help", "practical_focus_help"),
        ("I really want to watch YouTube right now.", "conversation_or_help", "coaching_or_venting"),
        ("Turn off YouTube.", "change_state", "edit_rule"),
        ("Block YouTube for an hour.", "change_state", "create_rule"),
        ("Is YouTube blocked?", "inspect_state", "check_blocked_status"),
        ("What rules do I have?", "inspect_state", "list_rules"),
    ];
    let applied = Frame { summary: APPLIED.to_string(), history: Vec::new() };
    let mut bad = Vec::new();
    let mut check = |label: String, frame: Option<&Frame>, want: (&str, &str, &str)| {
        let r = run(b.engine.as_ref(), want.0, frame, Mode::Final);
        let got = (r.outcome["predicted"].as_str().unwrap_or(""), r.outcome["sub_label"].as_str().unwrap_or(""), r.outcome["stage0"].as_str().unwrap_or(""));
        let path = winning_path(&r);
        let weak = path.iter().filter(|c| c.lead < 0.10).count();
        let last = path.last().map_or(0.0, |c| c.lead);
        let s0 = if frame.is_some() { "new_topic" } else { "" };
        if (got.0, got.1, got.2) != (want.1, want.2, s0) || weak > 0 || last < 0.15 {
            bad.push(format!("{label}: got {}/{}/{} | {}", got.0, got.1, got.2, trace(&r)));
        } else {
            println!("ANCHOR OK {label}: {}/{} final lead {last:.3}", got.0, got.1);
        }
    };
    for a in anchors {
        check(format!("{:?}", a.0), None, a);
    }
    check("\"Can you help me focus?\" after a block was applied".to_string(), Some(&applied), anchors[4]);
    assert!(bad.is_empty(), "anchor phrases:\n{}", bad.join("\n"));
}

/// Measures the router as it is and writes `baseline.json`, only when asked, and only when the
/// router files have no change against the commit it records.
pub fn write_baseline_when_asked() {
    if std::env::var("LEKO_ROUTER_BENCH_WRITE_BASELINE").as_deref() != Ok("1") {
        return;
    }
    let dirty = git(&["status", "--porcelain", "--", "glide/src", "glide/tests/router_bench/cases", "glide/tests/router_bench/bench_runner.rs"]).expect("git status");
    assert!(dirty.trim().is_empty(), "commit the router and bench first:\n{dirty}");
    let commit = git(&["rev-parse", "--short", "HEAD"]).expect("HEAD").trim().to_string();
    let b = bench().expect("a model is needed to write the baseline");
    let s = score_all(b.engine.as_ref(), &load_cases(), Mode::Baseline);
    for m in &s.misses {
        println!("{m}");
    }
    let tally = |t: &crate::bench_runner::Tally| serde_json::json!({"right": t.right, "total": t.total});
    let slices: serde_json::Map<String, serde_json::Value> = s.slices.iter().map(|(k, t)| (k.clone(), tally(t))).collect();
    let cases: serde_json::Map<String, serde_json::Value> =
        s.per_case.iter().map(|(id, (ok, f, sub))| (id.clone(), serde_json::json!({"ok": ok, "final": f, "sub": sub}))).collect();
    let doc = serde_json::json!({
        "commit": commit,
        "router_unchanged_from": crate::case_file::UNCHANGED_AT,
        "model": "glide-0.4b q8 v3",
        "execution_provider": format!("{:?}", ExecutionProvider::default_for_platform()),
        "history_state": "voice_rs/src/dialog/history.rs state_for",
        "overall": tally(&s.overall),
        "holdout": tally(&s.holdout),
        "slices": slices,
        "cases": cases,
    });
    std::fs::write(baseline_path(), serde_json::to_string_pretty(&doc).expect("json") + "\n").expect("write baseline.json");
    println!("ROUTER BENCH BASELINE WRITTEN commit={commit} overall={}/{}", s.overall.right, s.overall.total);
}
