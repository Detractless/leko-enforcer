//! Streaming, speed probe, footprint probe and gain gate checks for speaker isolation.

use std::fs;
use std::io::{BufRead, BufReader};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use leko_voice::isolation::oneshot::isolate_and_verify_speaker;
use serde_json::{json, Value};

use crate::{git_head, median_p95, native_client, opt_dir, support_dir, tenth, turn_input, verdict_of, worker_bin, CLIPS, EXPECTED_VERDICTS};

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

/// Physical footprint of a process in MiB from `/usr/bin/footprint`; None once it is gone.
fn footprint_mib(pid: u32) -> Option<f64> {
    let out = Command::new("/usr/bin/footprint").args(["-f", "bytes", "-p", &pid.to_string()]).output().ok()?;
    let text = String::from_utf8_lossy(&out.stdout);
    let line = text.lines().find(|l| l.contains("Footprint:"))?;
    let bytes: f64 = line.split("Footprint:").nth(1)?.split_whitespace().next()?.parse().ok()?;
    Some(bytes / (1024.0 * 1024.0))
}

/// Worker footprint loaded and after the idle gate kills it, and `leko-voice --ui` idle (it links
/// the alkove code but never loads a model).
#[test]
#[ignore = "probe: real worker with the user's voiceprint, about 10 s"]
fn isolation_worker_footprint_probe() {
    let client = native_client().with_idle_timeout(Duration::from_secs(1));
    let mut pcm = turn_input("01-short").0;
    assert!(client.isolate(&mut pcm, &support_dir(), None), "01-short must MATCH: {}", client.last_reply());
    let pid = client.worker_pid().expect("worker loaded");
    let loaded = footprint_mib(pid).expect("footprint of the loaded worker");
    let deadline = Instant::now() + Duration::from_secs(5);
    while !client.maybe_unload_if_idle() {
        assert!(Instant::now() < deadline, "the idle worker was never unloaded");
        std::thread::sleep(Duration::from_millis(20));
    }
    let after_idle = footprint_mib(pid).unwrap_or(0.0);
    let mut ui = Command::new(worker_bin()).arg("--ui").stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().unwrap();
    let mut ready = String::new();
    BufReader::new(ui.stdout.take().unwrap()).read_line(&mut ready).unwrap();
    assert!(ready.contains("\"ready\""), "--ui ready line: {ready}");
    std::thread::sleep(Duration::from_secs(2));
    let ui_idle = footprint_mib(ui.id()).expect("footprint of leko-voice --ui");
    let _ = ui.kill();
    let _ = ui.wait();
    println!("worker loaded {loaded:.1} MiB, after idle kill {after_idle:.1} MiB, leko-voice --ui idle {ui_idle:.1} MiB");
    assert_eq!(after_idle, 0.0, "the idle worker must be gone");
    assert!(ui_idle < 20.0, "leko-voice --ui idle is {ui_idle:.1} MiB");
    let doc = json!({
        "commit": git_head(),
        "worker_loaded_mib": tenth(loaded),
        "worker_after_idle_kill_mib": tenth(after_idle),
        "ui_idle_mib": tenth(ui_idle),
        "idle_timeout_s": 1,
    });
    let out = opt_dir().join("isolation-footprint.json");
    fs::write(&out, serde_json::to_string_pretty(&doc).unwrap() + "\n").unwrap();
    println!("wrote {}", out.display());
}
