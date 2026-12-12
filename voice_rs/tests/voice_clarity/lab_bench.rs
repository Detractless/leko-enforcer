//! AC-013 and AC-014: the lab's 104 turns through capture, split, gate, blend, pad and Kroko,
//! run once and shared by both tests.

use std::sync::OnceLock;

use leko_voice::audio::quiet_speech_gain;
use leko_voice::isolation::speaker_gate::turn_engine::TurnEngine;
use leko_voice::isolation::verdict::to_f32;
use leko_voice::workers::{KrokoSttWorker, SttBackend};

use crate::lab_clips::{competing_turns, models, normalize, seed_support_dir, solo_turns, turn_passes};

struct Bench {
    /// (bucket, id, passed, heard)
    rows: Vec<(String, String, bool, String)>,
    release_ms: Vec<f64>,
    split_ms: Vec<f64>,
}

fn field(line: &str, key: &str) -> f64 {
    line.split(key).nth(1).and_then(|s| s.split_whitespace().next()).and_then(|v| v.parse().ok()).unwrap_or_else(|| panic!("{key} missing in {line}"))
}

fn median(v: &[f64]) -> f64 {
    let mut s = v.to_vec();
    s.sort_by(f64::total_cmp);
    s[s.len() / 2]
}

fn run() -> Bench {
    std::env::set_var("LEKO_STT_WORKER_CMD", env!("CARGO_BIN_EXE_leko-voice"));
    let models = models();
    let dir = tempfile::tempdir().unwrap();
    seed_support_dir(&models, dir.path());
    let mut engine = TurnEngine::new(&models, dir.path().to_path_buf()).expect("engine");
    let stt = KrokoSttWorker::default();
    assert!(
        stt.kroko_model_dir.join("kroko-asr-xl-en.krokom").is_file(),
        "set LEKO_KROKO_MODEL_DIR to the folder holding kroko-asr-xl-en.krokom (looked in {})",
        stt.kroko_model_dir.display()
    );
    let mut turns = solo_turns();
    turns.extend(competing_turns());
    assert_eq!(turns.len(), 104, "the lab has 80 solo, 12 other only and 12 overlap turns");
    let mut bench = Bench { rows: Vec::new(), release_ms: Vec::new(), split_ms: Vec::new() };
    for t in &turns {
        let gain = quiet_speech_gain(&t.pcm);
        engine.begin();
        let hold = t.pcm.len().saturating_sub(1_600);
        for chunk in t.pcm[..hold].chunks(1_600) {
            engine.push(chunk);
        }
        let reply = engine.end(&t.pcm[hold..], gain);
        bench.release_ms.push(field(&reply.line, "release_ms="));
        bench.split_ms.push(field(&reply.line, "split_ms="));
        let dropped = reply.line.starts_with("REJECT ");
        let heard = if dropped { String::new() } else { stt.transcribe_primary(&to_f32(&reply.audio)).unwrap_or_else(|e| panic!("{}: {e}", t.id)) };
        let passed = turn_passes(dropped, &heard, &t.expected);
        println!("{:8} {:34} {} dropped={dropped} heard={:?} want={:?}", t.bucket, t.id, if passed { "ok  " } else { "MISS" }, normalize(&heard), normalize(&t.expected));
        bench.rows.push((t.bucket.clone(), t.id.clone(), passed, heard));
    }
    stt.unload();
    bench
}

fn bench() -> &'static Bench {
    static BENCH: OnceLock<Bench> = OnceLock::new();
    BENCH.get_or_init(run)
}

fn count(b: &Bench, bucket: &str) -> (usize, usize) {
    let rows: Vec<_> = b.rows.iter().filter(|r| r.0 == bucket).collect();
    (rows.iter().filter(|r| r.2).count(), rows.len())
}

#[test]
fn the_lab_turns_pass_end_to_end_through_the_product_path() {
    let b = bench();
    let (solo, solo_n) = count(b, "solo");
    let (other, other_n) = count(b, "other_only");
    let (overlap, overlap_n) = count(b, "overlap");
    println!("bench: solo {solo}/{solo_n}, other-only rejected or empty {other}/{other_n}, overlap right {overlap}/{overlap_n}");
    assert_eq!((solo_n, other_n, overlap_n), (80, 12, 12));
    assert!(solo >= 77, "only {solo}/80 solo turns gave the right text");
    assert_eq!(other, 12, "{other}/12 other-only turns were rejected or empty");
    assert!(overlap >= 5, "only {overlap}/12 overlap turns gave the right text");
    println!("the lab turns pass end to end through the product path: ok");
}

#[test]
fn release_time_and_split_work_stay_inside_the_lab_budget() {
    let b = bench();
    let (release, split) = (median(&b.release_ms), median(&b.split_ms));
    println!("bench: median release {release:.1} ms, median split {split:.1} ms over {} turns", b.release_ms.len());
    assert!(release <= 15.0, "median release time {release:.1} ms is over 15 ms");
    assert!(split <= 180.0, "median split work {split:.1} ms is over 180 ms");
    println!("release time and split work stay inside the lab budget: ok");
}
