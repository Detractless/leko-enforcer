//! AC-005 benchmark report, held to the speed-probe standard: cold apart from warm, 3 discarded
//! warm-ups, median and p95, short vs long prompt, batch of 8 vs the same 8 one by one, and
//! memory footprint before load, while active, after warm runs, and after unload.
//! Prints one `GLIDE_BENCHMARK_JSON=` line. Skips (passes) when the model files are missing.

use std::time::Instant;

use leko_glide::{
    evaluate_custom_rule_choice, evaluate_website, process_phys_footprint_bytes, resolve_model_dir, warm_model_file, ChoiceRequest,
    ExecutionProvider, GlideConfig, GlideEngine, Scorer,
};

const WARMUPS: usize = 3;
const SHORT_RUNS: usize = 15;
const LONG_RUNS: usize = 8;
const BATCH_REPS: usize = 3;
/// Contract AC-006: the Metal warm short-prompt median after the plan step 4 GEMM.
#[cfg(target_os = "macos")]
const METAL_SHORT_MAX_MS: f64 = 60.0;
/// Contract facts-blob-glide-verdict AC-005: warm Metal bounds on the fixed regression pages.
/// The user raised the median limits from 400 and 250 ms on 2026-12-07 to fit these longer pages.
const WEBSITE_MEDIAN_MAX_MS: f64 = 520.0;
const WEBSITE_P95_MAX_MS: f64 = 900.0;
const CUSTOM_RULE_MEDIAN_MAX_MS: f64 = 300.0;
const PAGE_PASSES: usize = 3;
/// The timing tests take this lock so one never slows the other.
static BENCH_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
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

fn choice(state: &str) -> ChoiceRequest {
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

fn mb(bytes: u64) -> f64 {
    bytes as f64 / (1024.0 * 1024.0)
}

/// Nearest-rank percentile, the same rule as the speed-probe script.
fn pct(sorted: &[f64], p: f64) -> f64 {
    let i = ((p / 100.0) * sorted.len() as f64).ceil() as usize;
    sorted[i.clamp(1, sorted.len()) - 1]
}

fn stats(mut xs: Vec<f64>) -> serde_json::Value {
    xs.sort_by(|a, b| a.total_cmp(b));
    serde_json::json!({ "n": xs.len(), "median": pct(&xs, 50.0), "p95": pct(&xs, 95.0), "min": xs[0] })
}

fn time_ms<T>(f: impl FnOnce() -> T) -> f64 {
    let t0 = Instant::now();
    let _ = f();
    t0.elapsed().as_secs_f64() * 1000.0
}

fn timed_runs(engine: &GlideEngine, req: &ChoiceRequest, n: usize) -> Vec<f64> {
    (0..n).map(|_| time_ms(|| engine.score_choice(req).expect("infer"))).collect()
}

fn bench_ep(model_dir: std::path::PathBuf, ep: ExecutionProvider) -> serde_json::Value {
    let baseline = process_phys_footprint_bytes();
    let engine = GlideEngine::open(GlideConfig {
        model_dir: Some(model_dir),
        model_filename: None,
        execution_provider: ep,
        idle_timeout: None,
        keep_model_warm: false,
        verify_sha256: false,
        intra_threads: 4,
    })
    .expect("open engine");

    // Cold: load, then the first request, kept apart from the warm numbers.
    let cold_load_ms = engine.ensure_loaded().expect("cold load");
    let active = process_phys_footprint_bytes();
    let (short, long) = (choice(SHORT_STATE), choice(LONG_STATE));
    let first_request_ms = time_ms(|| engine.score_choice(&short).expect("first request"));

    let _ = timed_runs(&engine, &short, WARMUPS);
    let short_ms = timed_runs(&engine, &short, SHORT_RUNS);
    let _ = timed_runs(&engine, &long, 1);
    let long_ms = timed_runs(&engine, &long, LONG_RUNS);

    let items: Vec<ChoiceRequest> = (0..8)
        .map(|i| if i % 2 == 1 { choice(LONG_STATE) } else { choice(&format!("{SHORT_STATE} {i}")) })
        .collect();
    let mut batch_ms = Vec::new();
    let mut one_by_one_ms = Vec::new();
    for rep in 0..=BATCH_REPS {
        let b = time_ms(|| engine.score_choice_batch(&items).expect("batch"));
        let s: f64 = items.iter().map(|it| time_ms(|| engine.score_choice(it).expect("one"))).sum();
        if rep > 0 {
            batch_ms.push(b);
            one_by_one_ms.push(s);
        }
    }
    let after_warm = process_phys_footprint_bytes();

    engine.unload();
    let idle = process_phys_footprint_bytes();
    let _ = warm_model_file(engine.model_path().to_path_buf()).join();
    let warm_reload_ms = engine.ensure_loaded().expect("warm reload");
    engine.unload();

    let short_stats = stats(short_ms);
    serde_json::json!({
        "ep": ep.as_str(),
        "verify_sha256": false,
        "baseline_mb": mb(baseline),
        "active_mb": mb(active),
        "after_warm_mb": mb(after_warm),
        "idle_mb": mb(idle),
        "cold_load_ms": cold_load_ms,
        "first_request_ms": first_request_ms,
        "warm_reload_ms": warm_reload_ms,
        "warm_infer_median_ms": short_stats["median"],
        "warm_short_ms": short_stats,
        "warm_long_ms": stats(long_ms),
        "batch8_ms": stats(batch_ms),
        "one_by_one8_ms": stats(one_by_one_ms),
    })
}

#[test]
fn benchmark_runner_emits_rss_load_and_ep_latencies() {
    let _guard = BENCH_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let model_dir = resolve_model_dir(None).expect("resolve dir");
    if !model_dir.join("manifest.json").is_file() {
        let dry = serde_json::json!({"mode": "headless_skip", "reason": "no local model"});
        assert_eq!(dry["mode"], "headless_skip");
        return;
    }

    let cpu_report = bench_ep(model_dir.clone(), ExecutionProvider::Cpu);
    assert!(cpu_report["warm_infer_median_ms"].as_f64().unwrap() > 0.0);

    #[cfg(target_os = "macos")]
    let metal_report = bench_ep(model_dir, ExecutionProvider::MsiMetal);
    #[cfg(not(target_os = "macos"))]
    let metal_report = serde_json::json!({"ep": "skipped_non_macos"});

    let combined = serde_json::json!({
        "cpu": cpu_report,
        "metal": metal_report,
    });
    println!("GLIDE_BENCHMARK_JSON={combined}");

    #[cfg(target_os = "macos")]
    {
        let short = combined["metal"]["warm_short_ms"]["median"].as_f64().expect("metal short median");
        assert!(short <= METAL_SHORT_MAX_MS, "Metal warm short median {short:.2} ms > {METAL_SHORT_MAX_MS} ms");
        // AC-006: length-bucketed batches (plan step 5) make a mixed batch of 8 no slower.
        let batch8 = combined["metal"]["batch8_ms"]["median"].as_f64().expect("metal batch8 median");
        let one_by_one = combined["metal"]["one_by_one8_ms"]["median"].as_f64().expect("metal 1x8 median");
        assert!(batch8 <= one_by_one, "Metal batch of 8 {batch8:.1} ms > one by one {one_by_one:.1} ms");
    }
}

#[test]
fn facts_blob_website_and_custom_rule_latency_stays_under_bound() {
    let _guard = BENCH_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let model_dir = resolve_model_dir(None).expect("resolve dir");
    if !model_dir.join("manifest.json").is_file() || !cfg!(all(target_os = "macos", target_arch = "aarch64")) {
        eprintln!("facts_blob_latency: SKIP, no local model or not Apple Silicon");
        return;
    }
    let engine = GlideEngine::open(GlideConfig {
        model_dir: Some(model_dir),
        model_filename: None,
        execution_provider: ExecutionProvider::parse("metal").expect("parse flag"),
        idle_timeout: None,
        keep_model_warm: false,
        verify_sha256: false,
        intra_threads: 4,
    })
    .expect("open engine");
    if let Err(e) = engine.ensure_loaded() {
        assert!(e.to_string().contains("no Metal GPU device"), "Metal load failed: {e}");
        eprintln!("facts_blob_latency: SKIP, Metal unavailable: {e}");
        return;
    }

    let pages: Vec<serde_json::Value> =
        serde_json::from_str(include_str!("data/facts_blob_regression_pages.json")).expect("regression pages");
    assert_eq!(pages.len(), 12, "the fixed regression set has 12 pages");
    let (mut website_ms, mut rule_ms) = (Vec::new(), Vec::new());
    // Pass 0 is the discarded warm-up; the model is real, never a mock. The website check and the
    // custom rule are timed in separate sweeps, the way the contract numbers were measured.
    for pass in 0..=PAGE_PASSES {
        for page in &pages {
            let text = page["text"].as_str().expect("text");
            let w = time_ms(|| evaluate_website(&*engine, text).expect("website check"));
            if pass > 0 {
                website_ms.push(w);
            }
        }
        for page in &pages {
            let (text, rule) = (page["text"].as_str().expect("text"), page["rule"].as_str().expect("rule"));
            let r = time_ms(|| evaluate_custom_rule_choice(&*engine, text, rule, None).expect("custom rule"));
            if pass > 0 {
                rule_ms.push(r);
            }
        }
    }
    let (website, rule) = (stats(website_ms), stats(rule_ms));
    println!("FACTS_BLOB_LATENCY_JSON={}", serde_json::json!({ "website_ms": website, "custom_rule_ms": rule }));
    let ms = |v: &serde_json::Value, key: &str| v[key].as_f64().expect("latency number");
    assert!(ms(&website, "median") <= WEBSITE_MEDIAN_MAX_MS, "website median {} ms", website["median"]);
    assert!(ms(&website, "p95") <= WEBSITE_P95_MAX_MS, "website p95 {} ms", website["p95"]);
    assert!(ms(&rule, "median") <= CUSTOM_RULE_MEDIAN_MAX_MS, "custom rule median {} ms", rule["median"]);
}

/// Contract x86-parity-bench-baseline AC-005: the CPU stage timers are off unless asked for,
/// never change a logit, and their three parts add up to the whole forward pass.
#[test]
fn cpu_stage_timers_add_up_and_do_not_change_logits() {
    use leko_glide::msi::{take_cpu_stage_ms, MsiSession, CPU_STAGES_ENV};
    let _guard = BENCH_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let model_dir = resolve_model_dir(None).expect("resolve dir");
    if !model_dir.join("manifest.json").is_file() {
        return;
    }
    let (_, cfg, tok_path, model_path) = leko_glide::validate_model_dir(&model_dir, None, false).expect("model folder");
    let prompt = leko_glide::Prompter::from_config(&cfg).expect("prompter").format_choice(&choice(LONG_STATE)).expect("prompt");
    let tokenizer = leko_glide::GlideTokenizer::from_file(&tok_path, Some(&cfg)).expect("tokenizer");
    let (ids, mask) = tokenizer.encode_batch_left_padded(&[prompt.as_str()]).expect("encode");
    let seq_len = ids.ncols();
    let (ids, mask): (Vec<i64>, Vec<i64>) = (ids.iter().copied().collect(), mask.iter().copied().collect());
    let session = MsiSession::open(&model_path, false).expect("open cpu session");
    let bits = |rows: Vec<Vec<f32>>| rows.concat().iter().map(|v| v.to_bits()).collect::<Vec<u32>>();

    std::env::remove_var(CPU_STAGES_ENV);
    let _ = take_cpu_stage_ms();
    let plain = bits(session.forward_batch_ids(&ids, &mask, 1, seq_len).expect("plain forward"));
    assert_eq!(take_cpu_stage_ms(), [0.0; 4], "timers must stay off without {CPU_STAGES_ENV}=1");

    std::env::set_var(CPU_STAGES_ENV, "1");
    let timed = session.forward_batch_ids(&ids, &mask, 1, seq_len);
    std::env::remove_var(CPU_STAGES_ENV);
    let [gemm, attention, other, whole] = take_cpu_stage_ms();
    assert_eq!(bits(timed.expect("timed forward")), plain, "timing changed a logit");
    assert!(!plain.is_empty() && gemm > 0.0 && attention > 0.0 && other > 0.0, "stages: {gemm} {attention} {other}");
    let parts = gemm + attention + other;
    println!("CPU_STAGE_MS={}", serde_json::json!({ "gemm": gemm, "attention": attention, "other": other, "whole": whole }));
    assert!(parts <= whole * 1.0001 && parts >= whole * 0.95, "parts {parts} ms vs whole {whole} ms");
    assert_eq!(take_cpu_stage_ms(), [0.0; 4], "reading the timers must reset them");
}
