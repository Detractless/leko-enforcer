//! M3 parity: the Metal full forward must match the CPU full forward on the same prompts.
//! Skips (passes with a note) when the model files or a Metal GPU are missing.

use std::path::{Path, PathBuf};

use leko_glide::msi::{length_groups, row_spans, MsiSession, MAX_GROUP_PADDING};
use leko_glide::{
    resolve_model_dir, softmax_slice, validate_model_dir, ChoiceRequest, GlideTokenizer,
    NoulRequest, Prompter,
};

const PROB_TOL: f64 = 0.01;
const INSTR: &str = "Which broad outcome best matches the user's request?";
const SHORT_STATE: &str = "block youtube for one hour";
const LONG_STATE: &str = "I have a big exam on Thursday and I keep losing whole evenings to videos and feeds. \
Please block youtube, reddit, twitter and instagram on this laptop from six in the evening \
until midnight every weekday this week, but keep the university portal, the library site, \
google docs and my email open because I need them to study and to send drafts to my group. \
If I try to open one of the blocked sites, show me a short reminder about the exam instead of \
the page, and do not let me turn the block off from the menu bar unless I wait ten minutes. \
On Saturday and Sunday the block can stop at nine in the evening so I can relax a bit, and \
please also mute notifications from the chat apps during the same hours if that is possible.";

/// One formatted prompt plus how many leading logits are real options.
struct Case {
    label: String,
    prompt: String,
    num_options: usize,
}

struct Fixture {
    tok: GlideTokenizer,
    temperature: f64,
    weights: PathBuf,
    cases: Vec<Case>,
}

fn probe_choice(state: &str) -> ChoiceRequest {
    ChoiceRequest {
        state: state.to_string(),
        instructions: INSTR.to_string(),
        options: vec![
            ("change_state".to_string(), "Change rules".to_string()),
            ("inspect_state".to_string(), "Inspect rules".to_string()),
            ("conversation_or_help".to_string(), "Talk or explain".to_string()),
        ],
    }
}

fn reference_cases(prompter: &Prompter) -> Vec<Case> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .join("tools/glide-export/parity_reference.json");
    let Ok(raw) = std::fs::read_to_string(&path) else {
        return Vec::new();
    };
    let parsed: serde_json::Value = serde_json::from_str(&raw).expect("parse parity_reference");
    let mut out = Vec::new();
    for (i, case) in parsed["cases"].as_array().into_iter().flatten().enumerate() {
        let state = case["state"].as_str().unwrap().to_string();
        let instructions = case["instructions"].as_str().unwrap().to_string();
        match case["type"].as_str().unwrap() {
            "choice" => {
                let options: Vec<(String, String)> = case["options"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|p| (p[0].as_str().unwrap().to_string(), p[1].as_str().unwrap().to_string()))
                    .collect();
                let req = ChoiceRequest { state, instructions, options };
                let prompt = prompter.format_choice(&req).expect("format choice");
                out.push(Case { label: format!("ref{i}-choice"), prompt, num_options: req.options.len() });
            }
            "noul" => {
                let req = NoulRequest { state, instructions, true_label: None, false_label: None };
                let (prompt, keys) = prompter.format_noul(&req).expect("format noul");
                out.push(Case { label: format!("ref{i}-noul"), prompt, num_options: keys.len() });
            }
            other => panic!("unknown parity case type {other}"),
        }
    }
    out
}

fn fixture() -> Option<Fixture> {
    let dir = resolve_model_dir(None).ok()?;
    if !dir.join("manifest.json").is_file() {
        eprintln!("metal_parity: SKIP, no model at {}", dir.display());
        return None;
    }
    let (_, cfg, tok_path, weights) = validate_model_dir(&dir, None, false).expect("validate model dir");
    let prompter = Prompter::from_config(&cfg).expect("prompter");
    let tok = GlideTokenizer::from_file(&tok_path, Some(&cfg)).expect("tokenizer");
    let mut cases = reference_cases(&prompter);
    for (label, state) in [("probe-short", SHORT_STATE), ("probe-long", LONG_STATE)] {
        let prompt = prompter.format_choice(&probe_choice(state)).expect("format probe");
        cases.push(Case { label: label.to_string(), prompt, num_options: 3 });
    }
    Some(Fixture { tok, temperature: cfg.temperature, weights, cases })
}

/// Open a Metal session, or `None` (skip) when this machine has no Metal GPU.
fn open_metal(weights: &Path) -> Option<MsiSession> {
    if !cfg!(all(target_os = "macos", target_arch = "aarch64")) {
        eprintln!("metal_parity: SKIP, not Apple Silicon");
        return None;
    }
    match MsiSession::open(weights, true) {
        Ok(s) => Some(s),
        Err(e) if e.to_string().contains("no Metal GPU device") => {
            eprintln!("metal_parity: SKIP, Metal unavailable: {e}");
            None
        }
        Err(e) => panic!("Metal session failed: {e}"),
    }
}

fn forward(sess: &MsiSession, tok: &GlideTokenizer, prompts: &[&str]) -> Vec<Vec<f32>> {
    let (ids, mask) = tok.encode_batch_left_padded(prompts).expect("encode");
    let (batch, seq_len) = ids.dim();
    let ids: Vec<i64> = ids.iter().copied().collect();
    let mask: Vec<i64> = mask.iter().copied().collect();
    sess.forward_batch_ids(&ids, &mask, batch, seq_len).expect("forward")
}

fn argmax(xs: &[f64]) -> usize {
    xs.iter().enumerate().max_by(|a, b| a.1.total_cmp(b.1)).map(|(i, _)| i).unwrap()
}

fn max_abs(a: &[f32], b: &[f32]) -> f32 {
    assert_eq!(a.len(), b.len(), "logit row length differs");
    a.iter().zip(b).map(|(x, y)| (x - y).abs()).fold(0.0, f32::max)
}

/// Compare one CPU row with one Metal row; returns (logit max-abs, prob max-abs).
fn compare_row(fx: &Fixture, case: &Case, cpu: &[f32], gpu: &[f32], tag: &str) -> (f32, f64) {
    // Half-staged activations overflow past 65504 as inf or NaN, so check every logit first.
    assert!(gpu.iter().all(|x| x.is_finite()), "{tag} {}: non-finite Metal logit", case.label);
    let p_cpu = softmax_slice(cpu, case.num_options, fx.temperature).expect("softmax cpu");
    let p_gpu = softmax_slice(gpu, case.num_options, fx.temperature).expect("softmax gpu");
    let prob_diff = p_cpu.iter().zip(&p_gpu).map(|(a, b)| (a - b).abs()).fold(0.0, f64::max);
    let logit_diff = max_abs(cpu, gpu);
    println!(
        "{tag:<8} {:<14} logit max-abs {logit_diff:.6}  prob max-abs {prob_diff:.6}  top1 cpu {} metal {}",
        case.label,
        argmax(&p_cpu),
        argmax(&p_gpu)
    );
    assert_eq!(argmax(&p_cpu), argmax(&p_gpu), "{tag} {}: top-1 differs", case.label);
    assert!(prob_diff <= PROB_TOL, "{tag} {}: prob max-abs {prob_diff} > {PROB_TOL}", case.label);
    (logit_diff, prob_diff)
}

#[test]
fn metal_full_forward_matches_cpu_batch1_and_batch3() {
    let Some(fx) = fixture() else { return };
    let Some(metal) = open_metal(&fx.weights) else { return };
    let cpu = MsiSession::open(&fx.weights, false).expect("open cpu session");
    let (mut worst_logit, mut worst_prob) = (0.0_f32, 0.0_f64);

    for case in &fx.cases {
        let c = forward(&cpu, &fx.tok, &[&case.prompt]);
        let g = forward(&metal, &fx.tok, &[&case.prompt]);
        let (l, p) = compare_row(&fx, case, &c[0], &g[0], "batch1");
        worst_logit = worst_logit.max(l);
        worst_prob = worst_prob.max(p);
    }

    // Batch 3, left-padded: long and short prompts share one forward, so padding is exercised.
    let pick: Vec<&Case> = ["probe-short", "probe-long"]
        .iter()
        .filter_map(|l| fx.cases.iter().find(|c| c.label == *l))
        .chain(fx.cases.first())
        .collect();
    assert_eq!(pick.len(), 3, "need 3 prompts for the batch-3 check");
    let prompts: Vec<&str> = pick.iter().map(|c| c.prompt.as_str()).collect();
    let c = forward(&cpu, &fx.tok, &prompts);
    let g = forward(&metal, &fx.tok, &prompts);
    for (i, case) in pick.iter().enumerate() {
        let (l, p) = compare_row(&fx, case, &c[i], &g[i], "batch3");
        worst_logit = worst_logit.max(l);
        worst_prob = worst_prob.max(p);
    }
    println!(
        "metal_parity: {} prompts + batch3, worst logit max-abs {worst_logit:.6}, worst prob max-abs {worst_prob:.6}",
        fx.cases.len()
    );
}

/// MSM-02: one Metal session reused across shapes must give the same logit bits as a fresh
/// session for every call: short, long, short, a padded batch of 2 (kept buffers grow), a batch
/// of 8 long prompts (too big to keep, so one-off buffers), then short again on the kept buffers.
#[test]
fn reused_metal_scratch_is_bit_exact_with_fresh_runner() {
    let Some(fx) = fixture() else { return };
    let Some(reused) = open_metal(&fx.weights) else { return };
    let find = |l: &str| fx.cases.iter().find(|c| c.label == l).map(|c| c.prompt.as_str()).expect("probe case");
    let (short, long) = (find("probe-short"), find("probe-long"));
    let calls: [(&str, Vec<&str>); 6] = [
        ("short", vec![short]),
        ("long", vec![long]),
        ("short", vec![short]),
        ("batch2", vec![long, short]),
        ("batch8-long", vec![long; 8]),
        ("short", vec![short]),
    ];
    for (tag, prompts) in &calls {
        let got = forward(&reused, &fx.tok, prompts);
        let fresh = open_metal(&fx.weights).expect("fresh Metal session");
        let want = forward(&fresh, &fx.tok, prompts);
        drop(fresh);
        assert_eq!(got.len(), want.len(), "{tag}: row count differs");
        let worst = got.iter().zip(&want).map(|(g, w)| max_abs(g, w)).fold(0.0, f32::max);
        let same_bits = got.iter().zip(&want).all(|(g, w)| g.iter().zip(w).all(|(a, b)| a.to_bits() == b.to_bits()));
        println!("scratch_reuse {tag:<12} rows {} logit max-abs {worst}", got.len());
        assert!(same_bits && worst == 0.0, "{tag}: reused scratch differs from a fresh runner (max-abs {worst})");
    }
}

/// MSM-02 lock: two threads sharing one Metal session must still get exact per-call logits,
/// because the scratch lock is held until the GPU finishes and the logits are read back.
#[test]
fn concurrent_metal_calls_do_not_share_scratch() {
    let Some(fx) = fixture() else { return };
    let Some(sess) = open_metal(&fx.weights) else { return };
    let find = |l: &str| fx.cases.iter().find(|c| c.label == l).map(|c| c.prompt.as_str()).expect("probe case");
    let (short, long) = (find("probe-short"), find("probe-long"));
    let want_short = forward(&sess, &fx.tok, &[short]);
    let want_long = forward(&sess, &fx.tok, &[long]);
    std::thread::scope(|scope| {
        for t in 0..2 {
            let (sess, fx, want_short, want_long) = (&sess, &fx, &want_short, &want_long);
            scope.spawn(move || {
                for i in 0..6 {
                    let (prompt, want) = if (i + t) % 2 == 0 { (short, want_short) } else { (long, want_long) };
                    let got = forward(sess, &fx.tok, &[prompt]);
                    assert!(got[0].iter().zip(&want[0]).all(|(a, b)| a.to_bits() == b.to_bits()), "thread {t} call {i} differs");
                }
            });
        }
    });
    println!("scratch_reuse concurrent: 2 threads x 6 calls, all bit-exact");
}

fn engine_for(flag: &str) -> std::sync::Arc<leko_glide::GlideEngine> {
    leko_glide::GlideEngine::open(leko_glide::GlideConfig {
        model_dir: Some(resolve_model_dir(None).expect("resolve dir")),
        model_filename: None,
        execution_provider: leko_glide::ExecutionProvider::parse(flag).expect("parse flag"),
        idle_timeout: None,
        keep_model_warm: false,
        verify_sha256: false,
        intra_threads: 4,
    })
    .expect("open engine")
}

/// AC-007: clear facts-blob pages keep their custom-rule verdict on CPU and on Metal.
#[test]
fn facts_blob_custom_rule_regression_set_matches_on_cpu_and_metal() {
    let Some(_metal) = fixture().and_then(|fx| open_metal(&fx.weights)) else { return };
    let pages: Vec<serde_json::Value> =
        serde_json::from_str(include_str!("data/facts_blob_regression_pages.json")).expect("pages");
    let count = |want: &str| pages.iter().filter(|p| p["expected"] == want).count();
    assert_eq!((pages.len(), count("BLOCK"), count("ALLOW")), (12, 6, 6));
    for (flag, engine) in [("cpu", engine_for("cpu")), ("metal", engine_for("metal"))] {
        for p in &pages {
            let (text, rule) = (p["text"].as_str().expect("text"), p["rule"].as_str().expect("rule"));
            let out = leko_glide::evaluate_custom_rule_choice(&*engine, text, rule, None).expect("score");
            assert_eq!(out["verdict"], p["expected"], "{flag} {}: score {}", p["domain"], out["score"]);
        }
    }
}

/// MSM-05: the old `coreml` flag must run exactly the `metal` path (same probabilities, to the bit).
#[test]
fn coreml_flag_matches_metal_flag_exactly() {
    use leko_glide::{ExecutionProvider, Scorer};
    let Some(fx) = fixture() else { return };
    if open_metal(&fx.weights).is_none() {
        return;
    }
    for flag in ["coreml", "metal"] {
        let ep = ExecutionProvider::parse(flag).expect("parse flag");
        assert_eq!(ep.as_str(), "MsiMetal", "--ep {flag} must report MsiMetal");
    }
    let (coreml, metal) = (engine_for("coreml"), engine_for("metal"));
    for state in [SHORT_STATE, LONG_STATE] {
        let a = coreml.score_choice(&probe_choice(state)).expect("coreml score");
        let b = metal.score_choice(&probe_choice(state)).expect("metal score");
        assert_eq!(a.predicted, b.predicted);
        for (key, p) in &a.probabilities {
            assert_eq!(p.to_bits(), b.probabilities[key].to_bits(), "{key}: coreml and metal differ");
        }
    }
    println!("backend_flag: --ep coreml and --ep metal give identical probabilities");
}

fn spans_of(tok: &GlideTokenizer, prompts: &[&str]) -> Vec<usize> {
    let (_, mask) = tok.encode_batch_left_padded(prompts).expect("encode");
    let (batch, seq_len) = mask.dim();
    row_spans(&mask.iter().copied().collect::<Vec<_>>(), batch, seq_len)
}

/// Plan step 5 (AC-005): a mixed-length batch runs in length groups padded at most 10 percent,
/// and every item matches running it alone, in the original order.
#[test]
fn length_bucketed_batch_matches_one_by_one() {
    let Some(fx) = fixture() else { return };
    let Some(metal) = open_metal(&fx.weights) else { return };
    assert!(metal.forward_batch_ids(&[], &[], 0, 0).expect("empty batch").is_empty());

    // Every case, then the cases reversed: mixed lengths in no sorted order.
    let items: Vec<&Case> = fx.cases.iter().chain(fx.cases.iter().rev()).take(8).collect();
    let prompts: Vec<&str> = items.iter().map(|c| c.prompt.as_str()).collect();
    let spans = spans_of(&fx.tok, &prompts);
    let groups = length_groups(&spans);
    let mut seen = groups.concat();
    seen.sort_unstable();
    assert_eq!(seen, (0..items.len()).collect::<Vec<_>>(), "every item in exactly one group");
    assert!(groups.len() > 1, "a mixed batch should split, spans {spans:?}");
    for g in &groups {
        let len = g.iter().map(|&i| spans[i]).max().expect("non-empty group");
        let pad = g.iter().map(|&i| len - spans[i]).sum::<usize>() as f64 / (g.len() * len) as f64;
        println!("group {g:?} span {len} padding {:.2}%", pad * 100.0);
        assert!(pad <= MAX_GROUP_PADDING, "group {g:?} padding {pad} > {MAX_GROUP_PADDING}");
    }

    let batched = forward(&metal, &fx.tok, &prompts);
    assert_eq!(batched.len(), items.len(), "one result per item");
    let (mut worst_logit, mut worst_prob) = (0.0_f32, 0.0_f64);
    for (case, row) in items.iter().zip(&batched) {
        let alone = forward(&metal, &fx.tok, &[&case.prompt]);
        let (l, p) = compare_row(&fx, case, &alone[0], row, "bucket");
        worst_logit = worst_logit.max(l);
        worst_prob = worst_prob.max(p);
    }
    println!(
        "length_bucketed: {} items in {} groups, worst logit max-abs {worst_logit:.6}, worst prob max-abs {worst_prob:.6}",
        items.len(),
        groups.len()
    );

    let same = vec![items[0].prompt.as_str(); 8];
    assert_eq!(length_groups(&spans_of(&fx.tok, &same)).len(), 1, "8 equal prompts run as one group");
}
