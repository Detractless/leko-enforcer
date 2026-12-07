//! Kroko speech-to-text: speed harness and transcript checks on the dictation corpus.
//! The speed probe is ignored by default: `cargo test --release -p leko-voice --test stt_persistent_worker
//! -- --ignored --nocapture stt_turn_speed_probe`.

use std::fs;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

use leko_voice::audio::read_wav_pcm;
use leko_voice::dictation::oneshot::run_sherpa_offline;
use leko_voice::workers::{SherpaOnnxSttWorker, SttBackend};
use serde_json::{json, Value};

const RUNS: usize = 11;
const BASELINE_SHORT_MEDIAN_MS: f64 = 1441.0;
const BASELINE_WER: [(&str, f64); 3] = [("01-short.wav", 0.0385), ("02-medium.wav", 0.0), ("03-long.wav", 0.0)];

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).parent().unwrap().to_path_buf()
}

fn plan_dir() -> PathBuf {
    repo_root().join(".agent/opt/leko-enforcer/voice_rs")
}

struct Clip {
    name: String,
    pcm: Vec<f32>,
    reference: Option<String>,
}

/// The 3 s cut (first 48000 samples of 01-short) and the 3 corpus fixtures.
fn clips() -> Vec<Clip> {
    let corpus = repo_root().join("tests/fixtures/dictation-corpus");
    let (short, _) = read_wav_pcm(&corpus.join("01-short.wav")).expect("01-short.wav");
    let mut out = vec![Clip { name: "clip-03s.wav".into(), pcm: short[..48_000].to_vec(), reference: None }];
    for stem in ["01-short", "02-medium", "03-long"] {
        let (pcm, rate) = read_wav_pcm(&corpus.join(format!("{stem}.wav"))).expect("fixture wav");
        assert_eq!(rate, 16_000, "{stem} must be 16 kHz");
        let reference = fs::read_to_string(corpus.join(format!("{stem}.txt"))).ok();
        out.push(Clip { name: format!("{stem}.wav"), pcm, reference });
    }
    out
}

/// Lowercase words with everything but letters, digits and apostrophes turned into spaces.
fn words(text: &str) -> Vec<String> {
    let cleaned: String = text
        .to_lowercase()
        .chars()
        .map(|c| if c.is_ascii_lowercase() || c.is_ascii_digit() || c == '\'' || c == ' ' { c } else { ' ' })
        .collect();
    cleaned.split_whitespace().map(str::to_string).collect()
}

/// Word error rate: word-level edit distance over the reference length.
fn wer(reference: &[String], hypothesis: &[String]) -> f64 {
    let mut prev: Vec<usize> = (0..=hypothesis.len()).collect();
    for (i, r) in reference.iter().enumerate() {
        let mut cur = vec![i + 1; hypothesis.len() + 1];
        for (j, h) in hypothesis.iter().enumerate() {
            let sub = prev[j] + usize::from(r != h);
            cur[j + 1] = sub.min(prev[j + 1] + 1).min(cur[j] + 1);
        }
        prev = cur;
    }
    prev[hypothesis.len()] as f64 / reference.len().max(1) as f64
}

/// Median (mean of the middle two for even counts) and nearest-rank p95.
fn median_p95(values: &[f64]) -> (f64, f64) {
    let mut v = values.to_vec();
    v.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let n = v.len();
    let median = if n % 2 == 0 { (v[n / 2 - 1] + v[n / 2]) / 2.0 } else { v[n / 2] };
    let rank = ((0.95 * n as f64).ceil() as usize).clamp(1, n);
    (median, v[rank - 1])
}

fn baseline_transcripts() -> Value {
    let text = fs::read_to_string(plan_dir().join("baseline-transcripts.json")).expect("baseline-transcripts.json");
    serde_json::from_str(&text).expect("baseline json")
}

/// Persistent worker command for tests: the freshly built `leko-voice` binary.
fn use_built_worker() {
    std::env::set_var("LEKO_STT_WORKER_CMD", env!("CARGO_BIN_EXE_leko-voice"));
}

#[test]
#[ignore = "speed probe: needs the Kroko model and takes about a minute"]
fn stt_turn_speed_probe() {
    use_built_worker();
    let stt = SherpaOnnxSttWorker::default();
    let baseline = baseline_transcripts();
    let mut rows = Vec::new();
    let mut short_median = f64::NAN;
    for clip in clips() {
        let mut wall_ms = Vec::with_capacity(RUNS);
        let mut text = String::new();
        for _ in 0..RUNS {
            let t0 = Instant::now();
            text = stt.transcribe_primary(&clip.pcm).expect("transcribe_primary");
            wall_ms.push(t0.elapsed().as_secs_f64() * 1000.0);
        }
        assert!(!text.is_empty(), "{} gave empty text", clip.name);
        let (median, p95) = median_p95(&wall_ms[1..]);
        let identical = baseline.get(&clip.name).and_then(Value::as_str) == Some(text.as_str());
        if !identical {
            println!("{} text differs from baseline:\n  baseline: {:?}\n  now:      {text:?}", clip.name, baseline.get(&clip.name));
        }
        let clip_wer = clip.reference.as_ref().map(|r| wer(&words(r), &words(&text)));
        if let (Some(w), Some((_, limit))) = (clip_wer, BASELINE_WER.iter().find(|(n, _)| *n == clip.name)) {
            assert!(w <= limit + 1e-4, "{} WER {w:.4} is worse than baseline {limit}", clip.name);
        }
        if clip.name == "01-short.wav" {
            short_median = median;
        }
        println!("{:<14} first {:>7.1} ms  warm median {:>7.1} ms  p95 {:>7.1} ms  identical {identical}  wer {:?}", clip.name, wall_ms[0], median, p95, clip_wer);
        rows.push(json!({
            "clip": clip.name, "runs": RUNS, "first_ms": wall_ms[0], "warm_median_ms": median,
            "warm_p95_ms": p95, "wall_ms": wall_ms, "text": text,
            "identical_to_baseline": identical, "wer": clip_wer,
        }));
    }
    let name = std::env::var("STT_PROBE_OUT").unwrap_or_else(|_| {
        let before = plan_dir().join("stt-turns-before.json");
        if before.exists() { "stt-turns-after.json".into() } else { "stt-turns-before.json".into() }
    });
    let report = json!({
        "harness": "SttBackend::transcribe_primary, 11 runs, run 1 apart, median and p95 of runs 2 to 11",
        "persistent": std::env::var("LEKO_STT_PERSISTENT").as_deref() != Ok("0"),
        "loaded_after": stt.is_loaded(),
        "clips": rows,
    });
    fs::write(plan_dir().join(&name), serde_json::to_string_pretty(&report).unwrap()).expect("write probe json");
    println!("wrote {name}");
    stt.unload();
    assert!(
        short_median <= BASELINE_SHORT_MEDIAN_MS * 1.10,
        "01-short warm median {short_median:.1} ms is more than 10 percent above {BASELINE_SHORT_MEDIAN_MS} ms"
    );
}

#[test]
fn speed_probe_statistics_match_the_baseline_method() {
    let (median, p95) = median_p95(&[1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0, 9.0, 10.0]);
    assert_eq!((median, p95), (5.5, 10.0));
    let r = words("Because you were sleeping, a cooing dove.");
    assert_eq!(wer(&r, &words("because you are sleeping a cooing dove")), 1.0 / 7.0);
}

/// Sherpa prints the config it parsed when `debug=1`. Non-default values make a wrong offset show
/// up as a default. Bad model paths make sherpa stop before loading anything.
#[test]
fn ffi_config_layout_matches_debug_print() {
    let dir = "/nonexistent/leko-layout-check";
    let out = Command::new(env!("CARGO_BIN_EXE_leko-voice"))
        .args(["--stt-worker", "--model-dir", dir, "--threads", "3", "--decoding-method", "modified_beam_search"])
        .args(["--max-active-paths", "3", "--debug"])
        .stdin(Stdio::null())
        .output()
        .expect("run stt worker");
    let ready = String::from_utf8_lossy(&out.stdout);
    let printed = String::from_utf8_lossy(&out.stderr);
    assert!(ready.contains("\"ready\":false"), "bad model paths must fail the ready line: {ready}");
    let expected = [
        "sampling_rate=16000".to_string(),
        "feature_dim=80".to_string(),
        format!("encoder_filename=\"{dir}/encoder.onnx\""),
        format!("decoder_filename=\"{dir}/decoder.onnx\""),
        format!("joiner_filename=\"{dir}/joiner.onnx\""),
        format!("tokens=\"{dir}/tokens.txt\""),
        "num_threads=3".to_string(),
        "debug=True".to_string(),
        "provider=\"cpu\"".to_string(),
        "decoding_method=\"modified_beam_search\"".to_string(),
        "max_active_paths=3".to_string(),
    ];
    for field in &expected {
        assert!(printed.contains(field.as_str()), "sherpa did not print {field}:\n{printed}");
    }
}

#[test]
fn persistent_worker_matches_oneshot_transcripts() {
    use_built_worker();
    let stt = SherpaOnnxSttWorker::default();
    for clip in clips() {
        let oneshot = run_sherpa_offline(&stt.kroko_model_dir, &clip.pcm, 7).expect("one-shot decode");
        let persistent = stt.transcribe_primary(&clip.pcm).expect("persistent decode");
        assert!(stt.is_loaded(), "{}: the persistent worker fell back to one-shot", clip.name);
        assert_eq!(persistent, oneshot, "{}: persistent text differs from one-shot", clip.name);
    }
    stt.unload();
    assert!(!stt.is_loaded());
}

/// `ps` state of a process; empty once it has been reaped.
fn process_state(pid: u32) -> String {
    let out = Command::new("ps").args(["-o", "stat=", "-p", &pid.to_string()]).output().expect("ps");
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

#[test]
fn worker_children_are_reaped_after_cancel_and_kill() {
    use_built_worker();
    let all = clips();
    let (short, long) = (&all[0].pcm, &all[3].pcm);
    let stt = SherpaOnnxSttWorker::default();
    stt.transcribe_primary(short).expect("first decode");
    let first = stt.worker_pid().expect("worker loaded");
    let cancel = Arc::new(AtomicBool::new(false));
    let flag = Arc::clone(&cancel);
    let timer = thread::spawn(move || {
        thread::sleep(Duration::from_millis(200));
        flag.store(true, Ordering::Relaxed);
    });
    assert!(stt.transcribe_primary_cancellable(long, &cancel).is_err(), "a cancel mid-decode must fail the turn");
    timer.join().unwrap();
    assert!(!stt.is_loaded(), "cancel must drop the worker");
    assert_eq!(process_state(first), "", "cancelled worker {first} was not reaped");
    stt.transcribe_primary(short).expect("respawn");
    let second = stt.worker_pid().expect("worker respawned");
    assert_ne!(first, second);
    Command::new("kill").args(["-9", &second.to_string()]).status().expect("kill");
    thread::sleep(Duration::from_millis(100));
    let text = stt.transcribe_primary(short).expect("one-shot fallback after the worker died");
    assert!(!text.is_empty());
    assert!(!stt.is_loaded());
    assert_eq!(process_state(second), "", "killed worker {second} was not reaped");
}

/// Physical footprint of a process in MiB from `/usr/bin/footprint`; None once it is gone.
fn footprint_mib(pid: u32) -> Option<f64> {
    let out = Command::new("/usr/bin/footprint").args(["-f", "bytes", "-p", &pid.to_string()]).output().ok()?;
    let text = String::from_utf8_lossy(&out.stdout);
    let line = text.lines().find(|l| l.contains("Footprint:"))?;
    let bytes: f64 = line.split("Footprint:").nth(1)?.split_whitespace().next()?.parse().ok()?;
    Some(bytes / (1024.0 * 1024.0))
}

/// Cold release-to-text for 0.5, 1 and 2 s holds of 01-short, with and without the push-to-talk
/// prespawn, then the worker footprint loaded and after the idle gate kills it.
#[test]
#[ignore = "probe: needs the Kroko model, about a minute"]
fn stt_cold_start_and_footprint_probe() {
    use_built_worker();
    let all = clips();
    let mut rows = Vec::new();
    for hold_s in [0.5_f64, 1.0, 2.0] {
        let speech = &all[1].pcm[..(hold_s * 16_000.0) as usize];
        for prespawn in [false, true] {
            let mut ms = Vec::new();
            for _ in 0..3 {
                let stt = Arc::new(SherpaOnnxSttWorker::default().with_idle_timeout(Duration::ZERO));
                if prespawn {
                    stt.prespawn_on_ptt_start();
                }
                thread::sleep(Duration::from_secs_f64(hold_s));
                let release = Instant::now();
                stt.transcribe_primary(speech).expect("cold decode");
                ms.push(release.elapsed().as_secs_f64() * 1000.0);
                assert!(stt.is_loaded(), "cold decode fell back to one-shot");
                stt.unload();
            }
            let (median, _) = median_p95(&ms);
            println!("hold {hold_s:.1} s  prespawn {prespawn:<5}  release-to-text median {median:>7.1} ms  runs {ms:.1?}");
            rows.push(json!({"hold_s": hold_s, "prespawn": prespawn, "release_to_text_ms": ms, "median_ms": median}));
        }
    }
    let stt = SherpaOnnxSttWorker::default().with_idle_timeout(Duration::from_millis(500));
    stt.transcribe_primary(&all[3].pcm).expect("decode 03-long");
    let pid = stt.worker_pid().expect("worker loaded");
    let loaded_mib = footprint_mib(pid).expect("footprint of the loaded worker");
    let t0 = Instant::now();
    while !stt.maybe_unload_if_idle() {
        assert!(t0.elapsed() < Duration::from_secs(5), "idle gate never fired");
        thread::sleep(Duration::from_millis(5));
    }
    let after = footprint_mib(pid);
    assert!(after.is_none() && process_state(pid).is_empty(), "worker {pid} still alive after the idle kill");
    println!("worker footprint loaded {loaded_mib:.1} MiB, after idle kill: process gone (0 MiB), idle unloads {}", stt.idle_unloads());
    let report = json!({
        "harness": "fresh client per run; prespawn at press, sleep the hold, release, transcribe the first hold seconds of 01-short",
        "cold_start": rows,
        "worker_footprint_loaded_mib": loaded_mib, "worker_footprint_after_idle_kill_mib": 0.0,
        "idle_timeout_ms": 500, "idle_unloads": stt.idle_unloads(),
    });
    fs::write(plan_dir().join("stt-cold-start-step3.json"), serde_json::to_string_pretty(&report).unwrap()).expect("write json");
}
