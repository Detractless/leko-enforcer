//! Streaming, speed probe, footprint probe and gain gate checks for speaker isolation.

use std::fs;
use std::io::{BufRead, BufReader};
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::time::{Duration, Instant};

use leko_voice::audio::normalize_quiet_speech;
use leko_voice::isolation::stream_feed::{self, gain_first_enabled, isolate_streamed};
use leko_voice::isolation::worker_client::IsolationClient;
use leko_voice::workers::{SherpaOnnxSttWorker, SttBackend};
use serde_json::{json, Value};

use crate::stream_fixtures::{batch_result, hold, hold_bytes, raw_reply, raw_stream, turn_result, wait_fed, FakeMic, BACKLOG, BLOCK};
use crate::turn_timing::{after_clip, python_clip, stt_worker, RUNS, WARMUP};
use crate::{clip, git_head, native_client, opt_dir, repo_root, support_dir, tenth, turn_input, verdict_of, worker_bin, CLIPS, EXPECTED_VERDICTS};

/// Appends during a test hold come every 1 ms, so the feeder sends mixed push sizes.
const FAST: Duration = Duration::from_millis(1);

/// A gain-1 turn streamed during the hold gives step 2's batch output and verdict: fed in 50 ms
/// blocks, after a 1.5 s cold-start backlog, and through the client's own feeder from cold.
#[test]
fn streamed_isolation_matches_batch() {
    for name in ["01-short", "03-long"] {
        let (pcm, gain) = turn_input(name);
        assert!(gain == 1.0 && pcm == clip(name), "{name} must be a gain-1 turn, the recording itself");
        let want = batch_result(name);
        for first in [BLOCK, BACKLOG] {
            let (verdict, sha, line) = raw_stream(&pcm, first);
            println!("{name} raw stream, first push {first} samples: {line}");
            assert!(line.contains(" stream=1 "), "{name}: not a stream reply: {line}");
            assert_eq!((verdict, sha), want, "{name}, first push {first} samples");
        }
        let client = Arc::new(native_client());
        let feed = hold(&client, &pcm, BACKLOG, FAST, Duration::ZERO).expect("the feeder must start");
        let mut turn = pcm.clone();
        let got = isolate_streamed(&client, feed, &mut turn, &pcm, 1.0, true, None);
        println!("{name} client stream: {}", client.last_reply());
        assert!(client.last_reply().contains(" stream=1 "), "{name}: the stream was dropped: {}", client.last_reply());
        let got = got.expect("a streamed verdict");
        assert_eq!(turn_result(got, &pcm, &turn), want, "{name} through the client");
        assert_eq!(client.spawn_count(), 1, "{name}: one worker for the whole hold");
    }
}

/// A quiet turn with gain-first off, fed samples past the end of the recording, a cancelled hold
/// and a refused END drop the stream, and the batch request after each still gives step 2's
/// result; with gain-first on the quiet turn keeps its stream; a new press replaces the hold and
/// its stream is used.
#[test]
fn stream_falls_back_on_gain_or_prefix_mismatch() {
    let pcm = turn_input("01-short").0;
    let want = batch_result("01-short");
    let client = Arc::new(native_client());
    let batch = |what: &str| {
        let mut turn = pcm.clone();
        let ok = client.isolate(&mut turn, &support_dir(), None);
        assert_eq!(turn_result(ok, &pcm, &turn), want, "batch request after {what}");
    };
    let feed = hold(&client, &pcm, BACKLOG, FAST, Duration::ZERO).expect("the feeder must start");
    assert_eq!(isolate_streamed(&client, feed, &mut pcm.clone(), &pcm, 1.5, false, None), None, "gain 1.5 with gain-first off must drop the stream");
    batch("a quiet turn");
    let feed = hold(&client, &pcm, BACKLOG, FAST, Duration::ZERO).expect("the feeder must start");
    let quiet = isolate_streamed(&client, feed, &mut pcm.clone(), &pcm, 1.5, true, None);
    assert_eq!(quiet, Some(true), "gain-first keeps a quiet turn's stream: {}", client.last_reply());
    assert!(client.last_reply().contains(" stream=1 ") && client.last_reply().ends_with(" gain=1.5000"), "{}", client.last_reply());
    let feed = hold(&client, &pcm, BACKLOG, FAST, Duration::ZERO).expect("the feeder must start");
    wait_fed(&feed, pcm.len(), "the whole recording");
    let mut short = pcm[..pcm.len() - 2 * BLOCK].to_vec();
    let raw = short.clone();
    assert_eq!(isolate_streamed(&client, feed, &mut short, &raw, 1.0, true, None), None, "samples fed past the end must drop the stream");
    batch("samples fed past the end");
    drop(hold(&client, &pcm, BACKLOG, FAST, Duration::ZERO).expect("the feeder must start"));
    batch("a cancelled hold");
    let first = hold(&client, &pcm[..48_000], 0, FAST, Duration::ZERO).expect("the feeder must start");
    let mic = FakeMic::with(&pcm);
    let second = stream_feed::start(&client, mic.samples(), &support_dir()).expect("the second feeder must start");
    drop(first);
    wait_fed(&second, pcm.len(), "the new press");
    let mut turn = pcm.clone();
    let got = isolate_streamed(&client, second, &mut turn, &pcm, 1.0, true, None).expect("the new press's stream must be used");
    assert!(client.last_reply().contains(" stream=1 "), "new press: {}", client.last_reply());
    assert_eq!(turn_result(got, &pcm, &turn), want, "the new press");
    let no_stream = raw_reply(&hold_bytes(&pcm[..BLOCK], 0)[4..]);
    assert_eq!(no_stream.err().as_deref(), Some("no open stream"), "END without START must be refused");
    assert_eq!(client.spawn_count(), 1, "no fallback may stop the worker");
}

/// Today's Python spawn, written to `isolation-turns-before.json` (`ISOLATION_PROBE_PATH=python`).
fn write_before() {
    let clips: Vec<Value> = CLIPS.iter().map(|name| python_clip(name)).collect();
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

/// Native batch and streamed turns against `isolation-turns-before.json`, plus release-to-text
/// with the STT worker, written to `isolation-turns-after.json`.
#[test]
#[ignore = "speed probe: real isolation and STT on 4 clips with the user's voiceprint, about 5 minutes"]
fn isolation_turn_speed_probe() {
    assert!(support_dir().join("voiceprint.json").is_file(), "needs the user's voiceprint.json");
    if std::env::var("ISOLATION_PROBE_PATH").as_deref() == Ok("python") {
        return write_before();
    }
    let before: Value = serde_json::from_slice(&fs::read(opt_dir().join("isolation-turns-before.json")).unwrap()).unwrap();
    let stt = stt_worker();
    let clips: Vec<Value> = CLIPS.iter().map(|name| after_clip(name, &stt)).collect();
    let verdicts: Vec<&str> = clips.iter().map(|c| c["verdict"].as_str().unwrap()).collect();
    assert_eq!(verdicts, EXPECTED_VERDICTS, "isolation verdicts changed");
    for (c, b) in clips.iter().zip(before["clips"].as_array().unwrap()) {
        let r = &c["release_to_text"];
        println!(
            "{:<9} gain {:.3} {:<6} python {} ms | batch cold {} warm {} | stream used {} warm {} p95 {} cold press {} | text python {} stream {} cold {}",
            c["name"].as_str().unwrap(), c["gain"].as_f64().unwrap(), c["verdict"].as_str().unwrap(), b["median_ms"],
            c["batch"]["cold_ms"], c["batch"]["warm"]["median_ms"], c["stream"]["used"], c["stream"]["warm"]["median_ms"],
            c["stream"]["warm"]["p95_ms"], c["stream"]["cold_press_ms"], r["python_then_stt"]["median_ms"],
            r["stream_then_stt"]["median_ms"], r["stream_cold_press_ms"],
        );
    }
    let short = &clips[1];
    assert!(short["stream"]["used"] == true, "01-short (gain 1) must use the stream");
    for c in clips.iter().filter(|_| gain_first_enabled()) {
        assert!(c["stream"]["used"] == true, "{}: with gain-first on every turn must use the stream", c["name"]);
    }
    let median = short["stream"]["warm"]["median_ms"].as_f64().unwrap();
    assert!(median <= 50.0, "01-short release-to-isolated warm median is {median} ms, over 50");
    let doc = json!({
        "label": "after",
        "path": "native worker: batch request, and the stream during the hold (tail and end() after release)",
        "gain_first": gain_first_enabled(),
        "commit": git_head(),
        "warmup": WARMUP,
        "runs": RUNS,
        "before_median_ms": before["clips"].as_array().unwrap().iter().map(|b| (b["name"].as_str().unwrap().to_string(), b["median_ms"].clone())).collect::<serde_json::Map<_, _>>(),
        "clips": clips,
    });
    let out = opt_dir().join("isolation-turns-after.json");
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

/// Lowercase words with everything but letters, digits and apostrophes turned into spaces, as
/// the STT WER test counts them.
fn words(text: &str) -> Vec<String> {
    let keep = |c: char| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '\'' || c == ' ';
    let cleaned: String = text.to_lowercase().chars().map(|c| if keep(c) { c } else { ' ' }).collect();
    cleaned.split_whitespace().map(str::to_string).collect()
}

/// Word error rate: word-level edit distance over the reference length.
fn wer(reference: &[String], hypothesis: &[String]) -> f64 {
    let mut prev: Vec<usize> = (0..=hypothesis.len()).collect();
    for (i, r) in reference.iter().enumerate() {
        let mut cur = vec![i + 1; hypothesis.len() + 1];
        for (j, h) in hypothesis.iter().enumerate() {
            cur[j + 1] = (prev[j] + usize::from(r != h)).min(prev[j + 1] + 1).min(cur[j] + 1);
        }
        prev = cur;
    }
    prev[hypothesis.len()] as f64 / reference.len().max(1) as f64
}

/// One quiet-turn case on a raw recording: the gain, then verdict and text today (gain, then the
/// batch request) and gain-first (the raw stream, gain after isolation); text only on MATCH.
fn gate_case(client: &Arc<IsolationClient>, stt: &Arc<SherpaOnnxSttWorker>, raw: &[f32]) -> (f32, [(String, String); 2]) {
    let mut today = raw.to_vec();
    let gain = normalize_quiet_speech(&mut today);
    let input = today.clone();
    let ok = client.isolate(&mut today, &support_dir(), None);
    let feed = hold(client, raw, raw.len(), Duration::ZERO, Duration::ZERO).expect("the feeder must start");
    let mut first = input.clone();
    let got = isolate_streamed(client, feed, &mut first, raw, gain, true, None).expect("gain-first must keep the stream");
    assert!(client.last_reply().contains(" stream=1 "), "the stream was dropped: {}", client.last_reply());
    let result = |ok: bool, turn: &[f32]| {
        let verdict = verdict_of(ok, &input, turn).to_string();
        let text = if verdict == "MATCH" { stt.transcribe_primary(turn).expect("transcribe_primary") } else { String::new() };
        (verdict, text)
    };
    (gain, [result(ok, &today), result(got, &first)])
}

/// Step 5 gate: the 4 clips at input scales 1, 0.5 and 0.25. Gain-first must give the same verdict
/// in 12 of 12 and a normalized-word WER (fixture text as reference; the 3 s cut has none) not
/// above today's on any row. Every text difference is printed.
#[test]
#[ignore = "gain gate: real isolation and STT on 12 cases with the user's voiceprint, about 2 minutes"]
fn gain_first_gate() {
    assert!(support_dir().join("voiceprint.json").is_file(), "needs the user's voiceprint.json");
    let (client, stt) = (Arc::new(native_client()), stt_worker());
    let (mut rows, mut failed) = (Vec::new(), Vec::new());
    for name in CLIPS {
        let text_file = repo_root().join(format!("tests/fixtures/dictation-corpus/{name}.txt"));
        let reference = (name != "3s").then(|| words(&fs::read_to_string(&text_file).expect("fixture text")));
        for scale in [1.0f32, 0.5, 0.25] {
            let raw: Vec<f32> = clip(name).iter().map(|s| s * scale).collect();
            let (gain, [(v_today, t_today), (v_first, t_first)]) = gate_case(&client, &stt, &raw);
            let wer_of = |v: &str, t: &str| reference.as_ref().filter(|_| v == "MATCH").map(|r| wer(r, &words(t)));
            let (w_today, w_first) = (wer_of(&v_today, &t_today), wer_of(&v_first, &t_first));
            println!("{name:<9} scale {scale:<4} gain {gain:.3} verdict {v_today} / {v_first} wer {w_today:?} / {w_first:?}");
            let same = t_today == t_first;
            if !same {
                println!("  today:      {t_today}\n  gain-first: {t_first}");
            }
            if v_today != v_first {
                failed.push(format!("{name} x{scale}: verdict {v_today} today, {v_first} gain-first"));
            }
            if let (Some(a), Some(b)) = (w_today, w_first) {
                if b > a {
                    failed.push(format!("{name} x{scale}: WER {b:.4} gain-first over {a:.4} today"));
                }
            }
            let mut row = json!({
                "clip": name, "scale": scale, "gain": (f64::from(gain) * 1000.0).round() / 1000.0,
                "verdict_today": v_today, "verdict_gain_first": v_first, "transcripts_identical": same,
                "wer_today": w_today.map(|w| (w * 10_000.0).round() / 10_000.0),
                "wer_gain_first": w_first.map(|w| (w * 10_000.0).round() / 10_000.0),
            });
            if !same {
                row["today"] = json!(t_today);
                row["gain_first"] = json!(t_first);
            }
            rows.push(row);
        }
    }
    let doc = json!({"commit": git_head(), "passed": failed.is_empty(), "failures": failed, "rows": rows});
    let out = opt_dir().join("isolation-gain-first-gate.json");
    fs::write(&out, serde_json::to_string_pretty(&doc).unwrap() + "\n").unwrap();
    println!("wrote {}", out.display());
    assert!(failed.is_empty(), "gain-first gate failed: {failed:?}");
}
