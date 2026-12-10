//! `glide-cpu-bench bench`: warm `--ep cpu` speed on four fixed shapes, with the stage split.
//! With `--max-ms SHAPE=MS` it exits 1, after the normal lines, when that shape's median is over MS.

use std::io::Write;
use std::path::Path;
use std::time::Instant;

use leko_glide::msi::take_cpu_stage_ms;
use leko_glide::{
    custom_rule_request, resolve_model_dir, validate_model_dir, ChoiceRequest, GlideEngine,
    GlideTokenizer, Prompter, Scorer,
};
use serde_json::{json, Map, Value};

use crate::cpu_details::{cpu_json, Threads};
use crate::parity::{load_pages, open_cpu_engine};

// The same probes as `glide/tests/benchmark_smoke.rs`, so the numbers can be compared with it.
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
/// The four shapes, in run order; `--max-ms` accepts only these.
pub const SHAPE_NAMES: [&str; 4] = ["short", "long", "batch8", "pages12"];
/// Times kept per shape and pass: wall, GEMM, attention, norms and other, forward total.
const PARTS: [&str; 5] = ["ms", "gemm_ms", "attention_ms", "other_ms", "forward_ms"];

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

/// One fixed workload. `batched` shapes go through one forward call, the others one by one.
struct Shape {
    name: &'static str,
    reqs: Vec<ChoiceRequest>,
    batched: bool,
    tokens: Vec<usize>,
}

fn shapes(model_dir: Option<&Path>, pages_path: &Path) -> Result<Vec<Shape>, String> {
    let dir = resolve_model_dir(model_dir).map_err(|e| e.to_string())?;
    let (_, cfg, tok_path, _) = validate_model_dir(&dir, None, false).map_err(|e| e.to_string())?;
    let prompter = Prompter::from_config(&cfg).map_err(|e| e.to_string())?;
    let tokenizer = GlideTokenizer::from_file(&tok_path, Some(&cfg)).map_err(|e| e.to_string())?;
    let pages = load_pages(pages_path)?;
    let batch8: Vec<ChoiceRequest> = (0..8)
        .map(|i| if i % 2 == 1 { choice(LONG_STATE) } else { choice(&format!("{SHORT_STATE} {i}")) })
        .collect();
    let all = [
        ("short", vec![choice(SHORT_STATE)], false),
        ("long", vec![choice(LONG_STATE)], false),
        ("batch8", batch8, true),
        ("pages12", pages.iter().map(|p| custom_rule_request(&p.text, &p.rule)).collect(), false),
    ];
    let mut out = Vec::new();
    for (name, reqs, batched) in all {
        let mut tokens = Vec::with_capacity(reqs.len());
        for req in &reqs {
            let prompt = prompter.format_choice(req).map_err(|e| e.to_string())?;
            tokens.push(tokenizer.encode_single(&prompt).map_err(|e| e.to_string())?.len());
        }
        out.push(Shape { name, reqs, batched, tokens });
    }
    Ok(out)
}

/// Wall time of one shape plus the stage times the engine booked while it ran.
fn run_shape(engine: &GlideEngine, shape: &Shape) -> Result<[f64; 5], String> {
    let _ = take_cpu_stage_ms();
    let t0 = Instant::now();
    if shape.batched {
        engine.score_choice_batch(&shape.reqs).map_err(|e| e.to_string())?;
    } else {
        for req in &shape.reqs {
            engine.score_choice(req).map_err(|e| e.to_string())?;
        }
    }
    let ms = t0.elapsed().as_secs_f64() * 1000.0;
    let [gemm, attention, other, forward] = take_cpu_stage_ms();
    Ok([ms, gemm, attention, other, forward])
}

/// Nearest-rank percentile, the same rule as the speed-probe script.
fn pct(sorted: &[f64], p: f64) -> f64 {
    let i = ((p / 100.0) * sorted.len() as f64).ceil() as usize;
    sorted[i.clamp(1, sorted.len()) - 1]
}

fn round3(v: f64) -> f64 {
    (v * 1000.0).round() / 1000.0
}

fn emit(line: &Value) -> Result<(), String> {
    let mut out = std::io::stdout().lock();
    writeln!(out, "{line}").and_then(|_| out.flush()).map_err(|e| format!("could not write to stdout: {e}"))
}

/// 1 warm-up pass, then `runs` timed passes. One JSON line per pass is printed and flushed as
/// soon as the pass ends, so a run that is cut short still shows what it measured.
/// `Ok(false)` when a shape median is over its `max_ms` limit.
pub fn run(
    model_dir: Option<&Path>,
    pages_path: &Path,
    runs: usize,
    threads: &Threads,
    max_ms: &[(String, f64)],
) -> Result<bool, String> {
    let shapes = shapes(model_dir, pages_path)?;
    let engine = open_cpu_engine(model_dir)?;
    let load_ms = engine.ensure_loaded().map_err(|e| e.to_string())?;
    let mut timed: Vec<Vec<[f64; 5]>> = vec![Vec::with_capacity(runs); shapes.len()];
    for pass in 0..=runs {
        let mut fields = Map::new();
        for (s, shape) in shapes.iter().enumerate() {
            let parts = run_shape(&engine, shape)?;
            eprintln!("glide-cpu-bench: pass {pass} {} {:.0} ms", shape.name, parts[0]);
            if pass > 0 {
                timed[s].push(parts);
            }
            let entry: Map<String, Value> = PARTS.iter().zip(parts).map(|(k, v)| (k.to_string(), json!(round3(v)))).collect();
            fields.insert(shape.name.to_string(), Value::Object(entry));
        }
        emit(&json!({ "pass": pass, "warmup": pass == 0, "threads": threads.used, "shapes": fields }))?;
    }

    let mut summary = Map::new();
    for (shape, rows) in shapes.iter().zip(&timed) {
        let mut entry = Map::new();
        entry.insert("items".to_string(), json!(shape.reqs.len()));
        entry.insert("batched".to_string(), json!(shape.batched));
        entry.insert("max_tokens".to_string(), json!(shape.tokens.iter().max()));
        entry.insert("total_tokens".to_string(), json!(shape.tokens.iter().sum::<usize>()));
        for (i, part) in PARTS.iter().enumerate() {
            let mut xs: Vec<f64> = rows.iter().map(|r| r[i]).collect();
            xs.sort_by(|a, b| a.total_cmp(b));
            let key = part.trim_end_matches("_ms").trim_end_matches("ms");
            let prefix = if key.is_empty() { String::new() } else { format!("{key}_") };
            entry.insert(format!("{prefix}median_ms"), json!(round3(pct(&xs, 50.0))));
            if i == 0 {
                entry.insert("p95_ms".to_string(), json!(round3(pct(&xs, 95.0))));
                entry.insert("min_ms".to_string(), json!(round3(xs[0])));
            }
        }
        summary.insert(shape.name.to_string(), Value::Object(entry));
    }
    let over: Vec<(&str, f64, f64)> = max_ms
        .iter()
        .filter_map(|(name, limit)| {
            let median = summary.get(name)?.get("median_ms")?.as_f64()?;
            (median > *limit).then_some((name.as_str(), median, *limit))
        })
        .collect();
    let limits: Map<String, Value> = max_ms.iter().map(|(name, ms)| (name.clone(), json!(ms))).collect();
    emit(&json!({
        "command": "bench",
        "ep": "cpu",
        "weights": engine.msi_weights_kind(),
        "gemm_q8": if engine.msi_weights_kind() == Some("q8") { leko_glide::msi::gemm_q8::active_q8_kernel().name() } else { "none" },
        "runs": runs,
        "warmups": 1,
        "load_ms": round3(load_ms),
        "threads": threads.to_json(),
        "cpu": cpu_json(),
        "shapes": summary,
        "max_ms": limits,
        "pass": over.is_empty(),
    }))?;
    for (name, median, limit) in &over {
        eprintln!("glide-cpu-bench: {name} median {median:.3} ms is over the --max-ms limit of {limit} ms");
    }
    Ok(over.is_empty())
}
