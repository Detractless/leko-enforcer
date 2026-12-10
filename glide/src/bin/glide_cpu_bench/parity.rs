//! `glide-cpu-bench parity`: the 12 regression pages on `--ep cpu` against the saved M4 scores.

use std::io::Write;
use std::path::Path;
use std::sync::Arc;

use leko_glide::{
    custom_rule_request, ExecutionProvider, GlideConfig, GlideEngine, Scorer,
    DEFAULT_CUSTOM_RULE_THRESHOLD,
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::cpu_details::{cpu_json, Threads};

/// Largest allowed absolute difference from the M4 reference probability (contract decision).
pub const PARITY_LIMIT: f64 = 0.02;

/// One regression page from `facts_blob_regression_pages.json`.
#[derive(Debug, Deserialize)]
pub struct Page {
    pub domain: String,
    pub rule: String,
    pub expected: String,
    pub text: String,
}

#[derive(Debug, Serialize, Deserialize)]
struct Reference {
    format_version: u32,
    source: String,
    threshold: f64,
    pages: Vec<ReferencePage>,
}

/// A page is known by its domain, its rule and the hash of its text (two pages share a domain).
#[derive(Debug, Serialize, Deserialize)]
struct ReferencePage {
    domain: String,
    rule: String,
    text_sha256: String,
    verdict: String,
    score: f64,
}

pub fn load_pages(path: &Path) -> Result<Vec<Page>, String> {
    let raw = std::fs::read_to_string(path).map_err(|e| format!("could not read pages file {}: {e}", path.display()))?;
    let pages: Vec<Page> = serde_json::from_str(&raw).map_err(|e| format!("invalid pages file {}: {e}", path.display()))?;
    if pages.is_empty() {
        return Err(format!("pages file {} has no pages", path.display()));
    }
    Ok(pages)
}

/// The engine every command but `parity --ep metal` uses: the CPU path only, sha256 check on, no unload.
pub fn open_cpu_engine(model_dir: Option<&Path>) -> Result<Arc<GlideEngine>, String> {
    open_engine(model_dir, ExecutionProvider::Cpu)
}

/// Same settings on the given execution provider (`parity --ep metal` checks the GPU path).
pub fn open_engine(model_dir: Option<&Path>, execution_provider: ExecutionProvider) -> Result<Arc<GlideEngine>, String> {
    GlideEngine::open(GlideConfig {
        model_dir: model_dir.map(Path::to_path_buf),
        model_filename: None,
        execution_provider,
        idle_timeout: None,
        keep_model_warm: true,
        verify_sha256: true,
        intra_threads: 4,
    })
    .map_err(|e| e.to_string())
}

fn text_sha256(text: &str) -> String {
    Sha256::digest(text.as_bytes()).iter().map(|b| format!("{b:02x}")).collect()
}

fn verdict_for(score: f64) -> &'static str {
    if score >= DEFAULT_CUSTOM_RULE_THRESHOLD {
        "BLOCK"
    } else {
        "ALLOW"
    }
}

/// Full-precision probability of `violates_rule` for one page, as the live custom-rule path asks it.
pub fn page_score(engine: &GlideEngine, page: &Page) -> Result<f64, String> {
    let res = engine.score_choice(&custom_rule_request(&page.text, &page.rule)).map_err(|e| e.to_string())?;
    res.probabilities
        .get("violates_rule")
        .copied()
        .ok_or_else(|| format!("no violates_rule score for {}", page.domain))
}

/// Score every page and save the scores as the reference. Refuses a score that is not a number
/// or a verdict that differs from the page's expected verdict.
pub fn write_reference(model_dir: Option<&Path>, pages_path: &Path, reference_path: &Path, threads: &Threads) -> Result<(), String> {
    let pages = load_pages(pages_path)?;
    let engine = open_cpu_engine(model_dir)?;
    let cpu = cpu_json();
    let mut out = Vec::with_capacity(pages.len());
    for page in &pages {
        let score = page_score(&engine, page)?;
        if !score.is_finite() {
            return Err(format!("score for {} is not a number", page.domain));
        }
        if verdict_for(score) != page.expected {
            return Err(format!("{} scored {score} ({}), expected {}", page.domain, verdict_for(score), page.expected));
        }
        out.push(ReferencePage {
            domain: page.domain.clone(),
            rule: page.rule.clone(),
            text_sha256: text_sha256(&page.text),
            verdict: verdict_for(score).to_string(),
            score,
        });
    }
    let reference = Reference {
        format_version: 1,
        source: format!("{} ep=cpu gemm={}", cpu["name"].as_str().unwrap_or("unknown"), cpu["gemm"].as_str().unwrap_or("")),
        threshold: DEFAULT_CUSTOM_RULE_THRESHOLD,
        pages: out,
    };
    let mut text = serde_json::to_string_pretty(&reference).map_err(|e| e.to_string())?;
    text.push('\n');
    std::fs::write(reference_path, text).map_err(|e| format!("could not write {}: {e}", reference_path.display()))?;
    println!(
        "{}",
        serde_json::json!({ "command": "parity", "wrote_reference": true, "pages": reference.pages.len(), "threads": threads.to_json() })
    );
    Ok(())
}

/// Print one JSON line per page and one summary line. `Ok(true)` only when every verdict matches
/// the reference and every absolute difference is at most `limit` (`PARITY_LIMIT` by default).
pub fn run(
    model_dir: Option<&Path>,
    pages_path: &Path,
    reference_path: &Path,
    threads: &Threads,
    limit: f64,
    ep: ExecutionProvider,
) -> Result<bool, String> {
    let pages = load_pages(pages_path)?;
    let raw = std::fs::read_to_string(reference_path)
        .map_err(|e| format!("could not read reference file {}: {e}", reference_path.display()))?;
    let reference: Reference =
        serde_json::from_str(&raw).map_err(|e| format!("invalid reference file {}: {e}", reference_path.display()))?;
    if reference.format_version != 1 {
        return Err(format!("unsupported reference format_version {}", reference.format_version));
    }
    if reference.pages.len() != pages.len() {
        return Err(format!("reference lists {} pages but the pages file has {}", reference.pages.len(), pages.len()));
    }
    // Pair every page with its reference entry before any scoring, so a mismatch fails fast.
    let mut used = vec![false; reference.pages.len()];
    let mut pairs = Vec::with_capacity(pages.len());
    for page in &pages {
        let hash = text_sha256(&page.text);
        let found = reference
            .pages
            .iter()
            .enumerate()
            .find(|(i, r)| !used[*i] && r.domain == page.domain && r.rule == page.rule && r.text_sha256 == hash);
        let Some((i, entry)) = found else {
            return Err(format!("page {} ({}) is not in the reference, or its text changed", page.domain, page.rule));
        };
        if !entry.score.is_finite() {
            return Err(format!("reference score for {} is not a number", entry.domain));
        }
        used[i] = true;
        pairs.push((page, entry));
    }

    let engine = open_engine(model_dir, ep)?;
    let stdout = std::io::stdout();
    let (mut matched, mut within, mut max_diff) = (0usize, 0usize, 0.0_f64);
    for (n, (page, entry)) in pairs.iter().enumerate() {
        let score = page_score(&engine, page)?;
        let diff = (score - entry.score).abs();
        let verdict_ok = score.is_finite() && verdict_for(score) == entry.verdict;
        let diff_ok = diff.is_finite() && diff <= limit;
        matched += verdict_ok as usize;
        within += diff_ok as usize;
        max_diff = if diff.is_finite() { max_diff.max(diff) } else { f64::INFINITY };
        if !score.is_finite() {
            eprintln!("glide-cpu-bench: score for {} is not a number", page.domain);
        }
        let line = serde_json::json!({
            "page": n + 1,
            "domain": page.domain,
            "rule": page.rule,
            "verdict": if score.is_finite() { verdict_for(score) } else { "NOT_A_NUMBER" },
            "reference_verdict": entry.verdict,
            "score": score,
            "reference_score": entry.score,
            "abs_diff": diff,
            "ok": verdict_ok && diff_ok,
        });
        let mut lock = stdout.lock();
        writeln!(lock, "{line}").and_then(|_| lock.flush()).map_err(|e| e.to_string())?;
    }
    let pass = matched == pairs.len() && within == pairs.len();
    println!(
        "{}",
        serde_json::json!({
            "command": "parity",
            "pages": pairs.len(),
            "weights": engine.msi_weights_kind(),
            "gemm_q8": if engine.msi_weights_kind() == Some("q8") { leko_glide::msi::gemm_q8::active_q8_kernel().name() } else { "none" },
            "verdicts_matched": matched,
            "within_limit": within,
            "max_abs_diff": if max_diff.is_finite() { serde_json::json!(max_diff) } else { serde_json::json!("not a number") },
            "limit": limit,
            "reference": reference.source,
            "threads": threads.to_json(),
            "cpu": cpu_json(),
            "pass": pass,
        })
    );
    Ok(pass)
}
