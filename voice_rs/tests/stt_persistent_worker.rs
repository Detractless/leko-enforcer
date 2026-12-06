//! Kroko speech-to-text: speed harness and transcript checks on the dictation corpus.
//! The speed probe is ignored by default: `cargo test --release -p leko-voice --test stt_persistent_worker
//! -- --ignored --nocapture stt_turn_speed_probe`.

use std::fs;
use std::path::PathBuf;
use std::time::Instant;

use leko_voice::audio::read_wav_pcm;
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
