//! Streaming, speed probe and gain gate checks for speaker isolation.

use std::fs;
use std::time::Instant;

use leko_voice::isolation::oneshot::isolate_and_verify_speaker;
use serde_json::{json, Value};

use crate::{git_head, median_p95, opt_dir, support_dir, tenth, turn_input, verdict_of, CLIPS, EXPECTED_VERDICTS};

const WARMUP: usize = 1;
const RUNS: usize = 5;

/// One clip: a cold first call reported apart, 1 warm-up discarded, then 5 timed calls.
fn probe_clip(name: &str) -> Value {
    let support = support_dir();
    let (input, gain) = turn_input(name);
    let mut cold_ms = 0.0;
    let mut times = Vec::new();
    let mut verdicts = Vec::new();
    for run in 0..1 + WARMUP + RUNS {
        let mut pcm = input.clone();
        let t = Instant::now();
        let ok = isolate_and_verify_speaker(&mut pcm, &support);
        let ms = t.elapsed().as_secs_f64() * 1000.0;
        verdicts.push(verdict_of(ok, &input, &pcm));
        if run == 0 {
            cold_ms = ms;
        } else if run > WARMUP {
            times.push(ms);
        }
    }
    assert!(verdicts.iter().all(|v| *v == verdicts[0]), "{name}: verdict changed between runs: {verdicts:?}");
    let (median, p95) = median_p95(&times);
    println!("{name}: {} gain {gain:.3} cold {cold_ms:.1} ms, warm median {median:.1} / p95 {p95:.1} ms", verdicts[0]);
    json!({
        "name": name,
        "samples": input.len(),
        "seconds": tenth(input.len() as f64 / 16_000.0),
        "gain": gain,
        "verdict": verdicts[0],
        "cold_ms": tenth(cold_ms),
        "runs_ms": times.iter().map(|t| tenth(*t)).collect::<Vec<_>>(),
        "median_ms": tenth(median),
        "p95_ms": tenth(p95),
    })
}

#[test]
#[ignore = "speed probe: real isolation on 4 clips with the user's voiceprint, about a minute"]
fn isolation_turn_speed_probe() {
    assert!(support_dir().join("voiceprint.json").is_file(), "needs the user's voiceprint.json");
    let clips: Vec<Value> = CLIPS.iter().map(|name| probe_clip(name)).collect();
    let verdicts: Vec<&str> = clips.iter().map(|c| c["verdict"].as_str().unwrap()).collect();
    assert_eq!(verdicts, EXPECTED_VERDICTS, "isolation verdicts changed");
    let doc = json!({
        "label": "before",
        "path": "isolate_and_verify_speaker after normalize_quiet_speech (talk-venv Python spawn)",
        "commit": git_head(),
        "warmup": WARMUP,
        "runs": RUNS,
        "clips": clips,
    });
    let out = opt_dir().join("isolation-turns-before.json");
    fs::write(&out, serde_json::to_string_pretty(&doc).unwrap() + "\n").unwrap();
    println!("wrote {}", out.display());
}
