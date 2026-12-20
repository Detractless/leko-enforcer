//! The q8 file tools. `pack-q8 --input FP16_PATH --output Q8_PATH [--stats FILE] [--self-contained]`
//! packs an FP16 `.glidem` into a `.glidem-q8` (v3 with `--self-contained`, which also stores the
//! FP16 tensors the q8 path reads). It refuses to write into the live Leko model folder. `calib-stats --model-dir DIR --output FILE ...` measures the
//! SmoothQuant statistics file on the FP16 forward. Each prints one JSON line on success; any bad
//! argument or failure prints a plain message on stderr and exits 2, and never leaves a partial file.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::Instant;

use leko_glide::msi::q8_cpu::q8_pack::patch_wi_gptq_file;
use leko_glide::msi::q8_cpu::q8_weights::{hex, sha256, Dims};
use leko_glide::msi::q8_cpu::{calib_observer, pack_q8_file_with, wi_gptq, SmoothStats, DEFAULT_ALPHA};
use leko_glide::msi::packed_weights::PackedWeights;
use serde::Deserialize;

use crate::cpu_details::{apply_threads, ThreadChoice};
use crate::parity::{open_cpu_engine, page_score, Page};

const FP16_FILE: &str = "glide-0.4b-fp16.glidem";

fn default_stats() -> PathBuf {
    PathBuf::from(crate::DATA_DIR).join("q8/q8_smooth_stats.bin")
}

/// Each flag at most once, every flag needs a value, and only the `known` flags are allowed.
fn parse(args: &[String], known: &[&str]) -> Result<HashMap<String, String>, String> {
    let (mut out, mut it) = (HashMap::new(), args.iter());
    while let Some(flag) = it.next() {
        if !known.contains(&flag.as_str()) {
            return Err(format!("unknown argument: {flag}"));
        }
        let value = it.next().filter(|v| !v.is_empty()).ok_or_else(|| format!("{flag} needs a value"))?;
        if out.insert(flag.clone(), value.clone()).is_some() {
            return Err(format!("{flag} given twice"));
        }
    }
    Ok(out)
}

fn secs(started: Instant) -> f64 {
    (started.elapsed().as_secs_f64() * 100.0).round() / 100.0
}

fn finish(command: &str, usage: &str, result: Result<serde_json::Value, String>) -> u8 {
    match result {
        Ok(line) => {
            println!("{line}");
            0
        }
        Err(message) => {
            if message.starts_with("bad arguments") {
                eprintln!("glide-cpu-bench: {command} failed: {message}\n{usage}");
            } else {
                eprintln!("glide-cpu-bench: {command} failed: {message}");
            }
            2
        }
    }
}

/// The live Leko model folder, as the file system names it.
fn live_models_dir() -> Option<PathBuf> {
    let home = std::env::var_os("HOME")?;
    let live = PathBuf::from(home).join("Library/Application Support/Leko/models");
    Some(live.canonicalize().unwrap_or(live))
}

/// The folder `output` would be written into, with links resolved as far as the folder exists.
fn target_folder(output: &Path) -> PathBuf {
    let parent = output.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or(Path::new("."));
    let abs = std::path::absolute(parent).unwrap_or_else(|_| parent.to_path_buf());
    let mut tail = Vec::new();
    let mut cur = abs.as_path();
    loop {
        if let Ok(real) = cur.canonicalize() {
            return tail.iter().rev().fold(real, |p, part| p.join(part));
        }
        match (cur.parent(), cur.file_name()) {
            (Some(up), Some(name)) => {
                tail.push(name.to_os_string());
                cur = up;
            }
            _ => return abs,
        }
    }
}

/// Refuses an output inside the live model folder or any configured `LEKO_GLIDE_MSI_DIR`.
fn refuse_live_folder(output: &Path) -> Result<(), String> {
    let folder = target_folder(output);
    let mut live: Vec<PathBuf> = live_models_dir().into_iter().collect();
    if let Some(raw) = std::env::var_os("LEKO_GLIDE_MSI_DIR").filter(|v| !v.is_empty()) {
        let p = PathBuf::from(raw);
        let resolved = p.canonicalize().unwrap_or_else(|_| target_folder(&p.join("x")));
        live.push(resolved);
    }
    match live.iter().find(|l| folder.starts_with(l)) {
        Some(l) => Err(format!("refusing to write {} into the live Leko model folder {}; pack into another folder", output.display(), l.display())),
        None => Ok(()),
    }
}

/// The two commands that read FP16 tensors say so in one line when the FP16 file is not there.
fn need_fp16(path: &Path) -> Result<(), String> {
    if path.is_file() {
        return Ok(());
    }
    Err(format!("the FP16 file {} is needed for this command and is missing (a v3 q8 file cannot stand in for it)", path.display()))
}

#[derive(Deserialize)]
struct CalibLine {
    #[serde(default)]
    domain: String,
    #[serde(default)]
    rule: String,
    #[serde(default)]
    text: String,
}

fn capture_wi_grams_on_q8(q8_file: &Path, fp16_file: &Path, calib_path: &Path) -> Result<(wi_gptq::WiGrams, usize), String> {
    let raw_calib = std::fs::read_to_string(calib_path).map_err(|e| format!("could not read {}: {e}", calib_path.display()))?;
    let mut lines = Vec::new();
    for l in raw_calib.lines().filter(|s| !s.trim().is_empty()) {
        let item: CalibLine = serde_json::from_str(l).map_err(|e| format!("invalid calibration JSONL line: {e}"))?;
        lines.push(item);
    }
    if lines.is_empty() {
        return Err("calibration file produced 0 items".to_string());
    }
    let fp16_dir = fp16_file.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or(Path::new("."));
    let assets_dir = if fp16_dir.join("manifest.json").is_file() {
        fp16_dir.to_path_buf()
    } else if let Some(live) = live_models_dir() {
        live.join("glide-0.4b-msi")
    } else {
        fp16_dir.to_path_buf()
    };
    let tmp_dir = std::env::temp_dir().join(format!("leko-wi-calib-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&tmp_dir);
    std::fs::create_dir_all(&tmp_dir).map_err(|e| format!("create temp calib dir failed: {e}"))?;
    let cleanup = || { let _ = std::fs::remove_dir_all(&tmp_dir); };
    for name in ["decision_config.json", "manifest.json", "tokenizer.json"] {
        let src = assets_dir.join(name);
        if src.is_file() {
            let _ = std::os::unix::fs::symlink(&src, tmp_dir.join(name));
        }
    }
    let q8_link = tmp_dir.join("glide-0.4b-fp16.glidem-q8");
    if let Err(e) = std::os::unix::fs::symlink(q8_file, &q8_link) {
        cleanup();
        return Err(format!("symlink staged q8 failed: {e}"));
    }
    let engine = match open_cpu_engine(Some(&tmp_dir)) {
        Ok(e) => e,
        Err(e) => { cleanup(); return Err(format!("open staged q8 engine failed: {e}")); }
    };
    let fp16 = PackedWeights::open(fp16_file).map_err(|e| { cleanup(); e.to_string() })?;
    let (layers, k) = (fp16.header.num_layers as usize, fp16.header.hidden_size as usize);
    wi_gptq::start_capture(layers, k);
    for (idx, item) in lines.iter().enumerate() {
        let page = Page { domain: item.domain.clone(), rule: item.rule.clone(), expected: String::new(), text: item.text.clone() };
        if let Err(e) = page_score(&engine, &page) {
            let _ = wi_gptq::take_capture();
            cleanup();
            return Err(format!("calibration forward failed: {e}"));
        }
        if idx == 0 && engine.msi_weights_kind() != Some("q8") {
            let _ = wi_gptq::take_capture();
            cleanup();
            return Err(format!("staged engine loaded {:?} instead of q8 weights", engine.msi_weights_kind()));
        }
    }
    drop(engine);
    cleanup();
    let grams = wi_gptq::take_capture().map_err(|e| e.to_string())?;
    Ok((grams, lines.len()))
}

fn run_pack(args: &[String]) -> Result<serde_json::Value, String> {
    let self_contained = args.iter().any(|a| a == "--self-contained");
    let use_wi_gptq = args.iter().any(|a| a == "--wi-gptq");
    if args.iter().filter(|a| *a == "--self-contained").count() > 1 {
        return Err("bad arguments: --self-contained given twice".to_string());
    }
    if args.iter().filter(|a| *a == "--wi-gptq").count() > 1 {
        return Err("bad arguments: --wi-gptq given twice".to_string());
    }
    let rest: Vec<String> = args.iter().filter(|a| *a != "--self-contained" && *a != "--wi-gptq").cloned().collect();
    let a = parse(&rest, &["--input", "--output", "--stats", "--calib"]).map_err(|m| format!("bad arguments: {m}"))?;
    let (Some(input), Some(output)) = (a.get("--input"), a.get("--output")) else {
        return Err("bad arguments: pack-q8 needs --input FP16_PATH and --output Q8_PATH".to_string());
    };
    let stats = a.get("--stats").map_or_else(default_stats, PathBuf::from);
    need_fp16(Path::new(input))?;
    refuse_live_folder(Path::new(output))?;
    let started = Instant::now();
    let out_path = Path::new(output);
    let mut s = pack_q8_file_with(Path::new(input), out_path, &stats, self_contained).map_err(|e| e.to_string())?;
    let mut line = serde_json::json!({
        "command": "pack-q8", "path": output, "version": if self_contained { 3 } else { 2 }, "tensors": s.tensors, "quantized": s.quantized, "bytes": s.bytes,
        "fp16_sha256": s.fp16_sha256, "stats_sha256": s.stats_sha256, "wi_gptq": use_wi_gptq,
    });
    if use_wi_gptq {
        let Some(calib) = a.get("--calib").map(PathBuf::from) else {
            let _ = std::fs::remove_file(out_path);
            return Err("bad arguments: --wi-gptq requires --calib FILE".to_string());
        };
        let t_cap = Instant::now();
        let (grams, calib_items) = match capture_wi_grams_on_q8(out_path, Path::new(input), &calib) {
            Ok(v) => v,
            Err(e) => { let _ = std::fs::remove_file(out_path); return Err(e); }
        };
        let capture_s = secs(t_cap);
        let t_solve = Instant::now();
        let (new_sha, expand_s, solve_s) = match patch_wi_gptq_file(Path::new(input), out_path, &stats, &grams) {
            Ok(v) => v,
            Err(e) => { let _ = std::fs::remove_file(out_path); return Err(e.to_string()); }
        };
        s.sha256 = new_sha;
        line["calib_items"] = serde_json::json!(calib_items);
        line["wi_rows"] = serde_json::json!(grams.rows[0]);
        line["capture_seconds"] = serde_json::json!(capture_s);
        line["expand_seconds"] = serde_json::json!((expand_s * 100.0).round() / 100.0);
        line["solve_seconds"] = serde_json::json!((solve_s * 100.0).round() / 100.0);
        line["patch_seconds"] = serde_json::json!(secs(t_solve));
    }
    line["sha256"] = serde_json::json!(s.sha256);
    line["seconds"] = serde_json::json!(secs(started));
    Ok(line)
}

/// Runs `pack-q8` and returns the process exit code.
pub fn run(args: &[String], usage: &str) -> u8 {
    finish("pack-q8", usage, run_pack(args))
}

#[derive(Deserialize)]
struct Item {
    domain: String,
    rule: String,
    text: String,
}

/// Scores every calibration item on the FP16 forward, one at a time, and returns the maxima.
fn observe_items(model_dir: &Path, items: &[Item]) -> Result<Vec<Vec<f32>>, String> {
    let engine = open_cpu_engine(Some(model_dir))?;
    if engine.msi_weights_kind() == Some("q8") {
        return Err("the engine loaded q8 weights; set LEKO_GLIDE_Q8=off to measure on FP16".to_string());
    }
    calib_observer::start();
    for item in items {
        let page = Page { domain: item.domain.clone(), rule: item.rule.clone(), expected: String::new(), text: item.text.clone() };
        if let Err(e) = page_score(&engine, &page) {
            calib_observer::take();
            return Err(e);
        }
    }
    Ok(calib_observer::take())
}

/// Counts values that differ from B's JSON and the largest relative difference.
fn compare_expected(path: &str, x_max: &SmoothStats, d: &Dims) -> Result<serde_json::Value, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("could not read {path}: {e}"))?;
    let want: Vec<Vec<f32>> = serde_json::from_str(&text).map_err(|e| format!("invalid {path}: {e}"))?;
    let (mut values, mut diffs, mut max_rel) = (0usize, 0usize, 0.0f64);
    for (i, row) in want.iter().enumerate() {
        let (layer, mat) = (i / 4, i % 4);
        let got = x_max.x(d, layer, mat);
        if got.len() != row.len() {
            return Err(format!("{path} vector {i} has {} values, expected {}", row.len(), got.len()));
        }
        for (g, w) in got.iter().zip(row) {
            values += 1;
            if g.to_bits() != w.to_bits() {
                diffs += 1;
                max_rel = max_rel.max(f64::from((g - w).abs()) / f64::from(w.abs()).max(1e-30));
            }
        }
    }
    Ok(serde_json::json!({ "expect_values": values, "expect_diffs": diffs, "max_rel_diff": max_rel }))
}

fn run_calib(args: &[String]) -> Result<serde_json::Value, String> {
    let known = ["--model-dir", "--calib", "--alpha", "--output", "--threads", "--expect-json", "--from-json"];
    let a = parse(args, &known).map_err(|m| format!("bad arguments: {m}"))?;
    let (Some(dir), Some(output)) = (a.get("--model-dir"), a.get("--output")) else {
        return Err("bad arguments: calib-stats needs --model-dir DIR and --output FILE".to_string());
    };
    let alpha = a.get("--alpha").map_or(Ok(DEFAULT_ALPHA), |v| v.parse::<f32>().ok().filter(|x| x.is_finite() && (0.0..=1.0).contains(x)).ok_or(format!("bad arguments: --alpha needs a number from 0 to 1, got {v}")))?;
    let choice = a.get("--threads").map_or(Some(ThreadChoice::All), |v| ThreadChoice::parse(v)).ok_or("bad arguments: --threads is wrong")?;
    let model_dir = PathBuf::from(dir);
    need_fp16(&model_dir.join(FP16_FILE))?;
    let started = Instant::now();
    apply_threads(choice)?;
    let calib_path = a.get("--calib").map_or_else(|| PathBuf::from(crate::DATA_DIR).join("neutral_calibration.json"), PathBuf::from);
    let calib_bytes = std::fs::read(&calib_path).map_err(|e| format!("could not read {}: {e}", calib_path.display()))?;
    let mut items_count = 0usize;
    let observed = if let Some(path) = a.get("--from-json") {
        let text = std::fs::read_to_string(path).map_err(|e| format!("could not read {path}: {e}"))?;
        serde_json::from_str::<Vec<Vec<f32>>>(&text).map_err(|e| format!("invalid {path}: {e}"))?
    } else {
        let items: Vec<Item> = serde_json::from_slice(&calib_bytes).map_err(|e| format!("invalid {}: {e}", calib_path.display()))?;
        items_count = items.len();
        observe_items(&model_dir, &items)?
    };
    let fp16 = PackedWeights::open(&model_dir.join(FP16_FILE)).map_err(|e| e.to_string())?;
    let h = &fp16.header;
    let d = Dims { layers: h.num_layers as usize, hidden: h.hidden_size as usize, inter: h.intermediate_size as usize };
    let stats = SmoothStats::compute(&fp16, &observed, alpha, sha256([calib_bytes.as_slice()])).map_err(|e| e.to_string())?;
    let bytes = stats.encode(&d);
    let tmp = format!("{output}.tmp-{}", std::process::id());
    std::fs::write(&tmp, &bytes).and_then(|()| std::fs::rename(&tmp, output)).map_err(|e| {
        let _ = std::fs::remove_file(&tmp);
        format!("could not write {output}: {e}")
    })?;
    let range = |v: &[f32]| v.iter().fold((f32::INFINITY, 0.0f32), |(lo, hi), &x| (lo.min(x), hi.max(x)));
    let ((x_min, x_max), (s_min, s_max)) = (range(&stats.x_max), range(&stats.s));
    let mut line = serde_json::json!({
        "command": "calib-stats", "items": items_count, "vectors": observed.len(), "alpha": alpha, "x_min": x_min, "x_max": x_max,
        "s_min": s_min, "s_max": s_max, "sha256": hex(&sha256([bytes.as_slice()])), "bytes": bytes.len(),
    });
    if let Some(path) = a.get("--expect-json") {
        let cmp = compare_expected(path, &stats, &d)?;
        line.as_object_mut().expect("object").extend(cmp.as_object().expect("object").clone());
    }
    line["seconds"] = serde_json::json!(secs(started));
    Ok(line)
}

/// Runs `calib-stats` and returns the process exit code.
pub fn run_calib_stats(args: &[String], usage: &str) -> u8 {
    finish("calib-stats", usage, run_calib(args))
}
