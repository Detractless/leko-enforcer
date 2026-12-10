//! `glide-cpu-bench compare --base A.json --new B.json --max-ratio SHAPE.STAGE=R ...`: reads two
//! saved `bench` outputs and checks the new/base median ratio of each named shape and stage.
//! One JSON line per ratio goes to stdout. Exit 0 when every ratio is at most its limit, 1 when
//! one is over, 2 (after the usage line) on a missing file, an unknown shape or stage, or a bad
//! number.

use std::path::{Path, PathBuf};

use serde_json::{json, Map, Value};

use crate::bench::SHAPE_NAMES;

/// Stage word and the median key it reads in a bench summary; `total` is the wall time.
const STAGES: [(&str, &str); 4] =
    [("gemm", "gemm_median_ms"), ("attention", "attention_median_ms"), ("other", "other_median_ms"), ("total", "median_ms")];

/// One `--max-ratio` limit.
#[derive(Debug, Clone, PartialEq)]
pub struct Limit {
    shape: String,
    stage: &'static str,
    key: &'static str,
    max: f64,
}

/// One checked ratio.
#[derive(Debug)]
pub struct Check {
    line: Value,
    over: bool,
}

/// `SHAPE.STAGE=R` with a known shape and stage and R a finite number above 0.
fn parse_limit(value: &str) -> Result<Limit, String> {
    let stages: Vec<&str> = STAGES.iter().map(|(s, _)| *s).collect();
    let bad = || {
        format!(
            "--max-ratio needs SHAPE.STAGE=R with SHAPE one of {}, STAGE one of {} and R above 0, got {value}",
            SHAPE_NAMES.join(", "),
            stages.join(", ")
        )
    };
    let (name, ratio) = value.split_once('=').ok_or_else(bad)?;
    let (shape, stage) = name.split_once('.').ok_or_else(bad)?;
    let max = ratio.trim().parse::<f64>().ok().filter(|r| r.is_finite() && *r > 0.0).ok_or_else(bad)?;
    let (stage, key) = *STAGES.iter().find(|(s, _)| *s == stage).ok_or_else(bad)?;
    if !SHAPE_NAMES.contains(&shape) {
        return Err(bad());
    }
    Ok(Limit { shape: shape.to_string(), stage, key, max })
}

/// The flags: `--base` and `--new` once each, `--max-ratio` at least once, no limit twice.
fn parse_args(args: &[String]) -> Result<(PathBuf, PathBuf, Vec<Limit>), String> {
    let (mut base, mut new, mut limits) = (None, None, Vec::<Limit>::new());
    let mut it = args.iter();
    while let Some(flag) = it.next() {
        let value = it.next().ok_or_else(|| format!("{flag} needs a value"))?;
        match flag.as_str() {
            "--base" | "--new" => {
                let slot = if flag == "--base" { &mut base } else { &mut new };
                if slot.replace(PathBuf::from(value)).is_some() {
                    return Err(format!("{flag} given twice"));
                }
            }
            "--max-ratio" => {
                let limit = parse_limit(value)?;
                if limits.iter().any(|l| l.shape == limit.shape && l.stage == limit.stage) {
                    return Err(format!("--max-ratio given twice for {}.{}", limit.shape, limit.stage));
                }
                limits.push(limit);
            }
            other => return Err(format!("unknown argument for compare: {other}")),
        }
    }
    let base = base.ok_or("compare needs --base A.json")?;
    let new = new.ok_or("compare needs --new B.json")?;
    if limits.is_empty() {
        return Err("compare needs at least one --max-ratio SHAPE.STAGE=R".to_string());
    }
    Ok((base, new, limits))
}

/// What a bench summary says about the run: the ops kernel, the weights kind and the q8 GEMM kernel.
struct Tags {
    ops: Value,
    weights: Value,
    gemm_q8: Value,
}

/// The `shapes` object and the tags (`cpu.ops`, `weights`, `cpu.gemm_q8`) of the `"command": "bench"`
/// summary in a saved bench output (JSON lines, the summary last), or of a file that holds only
/// that summary.
fn load_summary(path: &Path) -> Result<(Map<String, Value>, Tags), String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("could not read {}: {e}", path.display()))?;
    let summary = text
        .lines()
        .rev()
        .chain(std::iter::once(text.as_str()))
        .filter_map(|chunk| serde_json::from_str::<Value>(chunk.trim()).ok())
        .find(|v| v.get("command").and_then(Value::as_str) == Some("bench"))
        .ok_or_else(|| format!("{} holds no bench summary", path.display()))?;
    let shapes = summary.get("shapes").and_then(Value::as_object).cloned();
    let tag = |at: &str| summary.pointer(at).cloned().unwrap_or(Value::Null);
    let tags = Tags { ops: tag("/cpu/ops"), weights: tag("/weights"), gemm_q8: tag("/cpu/gemm_q8") };
    Ok((shapes.ok_or_else(|| format!("{} has no shapes in its bench summary", path.display()))?, tags))
}

fn median(shapes: &Map<String, Value>, limit: &Limit, path: &Path) -> Result<f64, String> {
    shapes
        .get(&limit.shape)
        .and_then(|s| s.get(limit.key))
        .and_then(Value::as_f64)
        .filter(|ms| ms.is_finite() && *ms > 0.0)
        .ok_or_else(|| format!("{} has no {} above 0 for {}", path.display(), limit.key, limit.shape))
}

/// Every check, or the reason the arguments or files are unusable (exit 2).
pub fn evaluate(args: &[String]) -> Result<Vec<Check>, String> {
    let (base_path, new_path, limits) = parse_args(args)?;
    let (base, base_tags) = load_summary(&base_path)?;
    let (new, new_tags) = load_summary(&new_path)?;
    let mut checks = Vec::with_capacity(limits.len());
    for limit in &limits {
        let (b, n) = (median(&base, limit, &base_path)?, median(&new, limit, &new_path)?);
        let ratio = n / b;
        let over = ratio > limit.max;
        let line = json!({
            "command": "compare",
            "shape": limit.shape,
            "stage": limit.stage,
            "base_ms": b,
            "new_ms": n,
            "ratio": (ratio * 10_000.0).round() / 10_000.0,
            "max_ratio": limit.max,
            "base_ops": base_tags.ops,
            "new_ops": new_tags.ops,
            "base_weights": base_tags.weights,
            "new_weights": new_tags.weights,
            "base_gemm_q8": base_tags.gemm_q8,
            "new_gemm_q8": new_tags.gemm_q8,
            "pass": !over,
        });
        checks.push(Check { line, over });
    }
    Ok(checks)
}

/// 0 when every ratio passed, 1 when one is over, 2 when the arguments or files are unusable.
pub fn exit_code(result: &Result<Vec<Check>, String>) -> u8 {
    match result {
        Err(_) => 2,
        Ok(checks) if checks.iter().any(|c| c.over) => 1,
        Ok(_) => 0,
    }
}

/// Runs `compare` and prints its lines; returns the exit code.
pub fn run(args: &[String], usage: &str) -> u8 {
    let result = evaluate(args);
    match &result {
        Err(message) => eprintln!("glide-cpu-bench: {message}\n{usage}"),
        Ok(checks) => {
            for check in checks {
                println!("{}", check.line);
                if check.over {
                    let (shape, stage) = (&check.line["shape"], &check.line["stage"]);
                    eprintln!("glide-cpu-bench: {shape}.{stage} ratio {} is over {}", check.line["ratio"], check.line["max_ratio"]);
                }
            }
        }
    }
    exit_code(&result)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bench_file(tag: &str, attention: f64, total: f64) -> PathBuf {
        let path = std::env::temp_dir().join(format!("glide-compare-{}-{tag}.json", std::process::id()));
        let entry = json!({ "median_ms": total, "gemm_median_ms": total / 2.0, "attention_median_ms": attention, "other_median_ms": 5.0 });
        let shapes: Map<String, Value> = SHAPE_NAMES.iter().map(|s| (s.to_string(), entry.clone())).collect();
        let pass_line = json!({ "pass": 1, "warmup": false, "shapes": {} });
        let summary = json!({ "command": "bench", "weights": tag, "cpu": { "ops": tag, "gemm_q8": "portable" }, "shapes": shapes });
        std::fs::write(&path, format!("{pass_line}\n{summary}\n")).expect("write a bench file");
        path
    }

    fn args(base: &Path, new: &Path, limits: &[&str]) -> Vec<String> {
        let mut out = vec!["--base".into(), base.display().to_string(), "--new".into(), new.display().to_string()];
        for l in limits {
            out.extend(["--max-ratio".to_string(), l.to_string()]);
        }
        out
    }

    #[test]
    fn compare_fails_when_a_ratio_is_over_and_rejects_bad_limits() {
        let scalar = bench_file("scalar", 100.0, 1000.0);
        let fast = bench_file("fast", 30.0, 800.0);
        let gates = ["pages12.attention=0.40", "pages12.total=0.85"];

        let ok = evaluate(&args(&scalar, &fast, &gates));
        assert_eq!(exit_code(&ok), 0, "{ok:?}");
        let checks = ok.unwrap();
        assert_eq!(checks.len(), 2, "one line per ratio");
        assert_eq!(checks[0].line["ratio"], json!(0.3));
        assert_eq!(checks[1].line["ratio"], json!(0.8));
        assert_eq!(checks[1].line["new_ops"], json!("fast"));
        assert_eq!(checks[1].line["base_weights"], json!("scalar"));
        assert_eq!(checks[1].line["new_weights"], json!("fast"));
        assert_eq!(checks[1].line["base_gemm_q8"], json!("portable"));
        assert_eq!(checks[1].line["new_gemm_q8"], json!("portable"));

        // A slower run, both ways round, and one limit over among several.
        let swapped = evaluate(&args(&fast, &scalar, &gates));
        assert_eq!(exit_code(&swapped), 1);
        assert!(swapped.unwrap().iter().all(|c| c.over && c.line["pass"] == json!(false)));
        let one_over = evaluate(&args(&scalar, &fast, &["pages12.attention=0.29", "short.total=0.85", "batch8.gemm=1"]));
        assert_eq!(exit_code(&one_over), 1);
        assert_eq!(one_over.unwrap().iter().filter(|c| c.over).count(), 1);
        assert_eq!(exit_code(&evaluate(&args(&scalar, &fast, &["pages12.attention=0.3"]))), 0, "equal to the limit passes");

        let bad_limits = [
            "pages12.attn=0.4", "page12.total=0.85", "pages12=0.85", "pages12.total", "pages12.total=",
            "pages12.total=abc", "pages12.total=0", "pages12.total=-1", "pages12.total=nan", "pages12.total=inf",
            ".total=0.85", "pages12.Total=0.85",
        ];
        for bad in bad_limits {
            let result = evaluate(&args(&scalar, &fast, &[bad]));
            assert_eq!(exit_code(&result), 2, "{bad} was accepted: {result:?}");
        }
        let missing = std::env::temp_dir().join("glide-compare-no-such-file.json");
        let dup = ["pages12.total=0.85", "pages12.total=0.9"];
        let mut flags_wrong: Vec<Vec<String>> = vec![
            args(&missing, &fast, &gates),
            args(&scalar, &missing, &gates),
            args(&scalar, &fast, &[]),
            args(&scalar, &fast, &dup),
            vec!["--new".into(), fast.display().to_string(), "--max-ratio".into(), gates[0].into()],
            vec!["--base".into()],
        ];
        let mut extra = args(&scalar, &fast, &gates);
        extra.extend(["--limit".to_string(), "1".to_string()]);
        flags_wrong.push(extra);
        let mut twice = args(&scalar, &fast, &gates);
        twice.extend(["--base".to_string(), scalar.display().to_string()]);
        flags_wrong.push(twice);
        for wrong in &flags_wrong {
            assert_eq!(exit_code(&evaluate(wrong)), 2, "{wrong:?} was accepted");
        }
        let not_bench = std::env::temp_dir().join(format!("glide-compare-{}-parity.json", std::process::id()));
        std::fs::write(&not_bench, "{\"command\": \"parity\", \"pass\": true}\n").expect("write a parity file");
        assert_eq!(exit_code(&evaluate(&args(&scalar, &not_bench, &gates))), 2, "a parity file was read as a bench");
        for path in [scalar, fast, not_bench] {
            let _ = std::fs::remove_file(path);
        }
    }
}
