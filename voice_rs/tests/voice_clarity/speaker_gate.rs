//! AC-009..AC-012: the timbre gate, short turns, quiet opening consonants and the single gain.

use leko_voice::isolation::oneshot::ISOLATION_SCRIPT;
use leko_voice::isolation::speaker_gate::turn_blend::{blend, gained};
use leko_voice::isolation::speaker_gate::turn_engine::{Reply, TurnEngine};
use leko_voice::isolation::verdict::to_f32;

use crate::lab_clips::{competing_turns, models, rms, seed_support_dir, solo_turns};

fn engine(seeded: bool) -> (TurnEngine, tempfile::TempDir) {
    let models = models();
    let dir = tempfile::tempdir().unwrap();
    if seeded {
        seed_support_dir(&models, dir.path());
    }
    (TurnEngine::new(&models, dir.path().to_path_buf()).expect("engine"), dir)
}

fn turn(engine: &mut TurnEngine, pcm: &[f32], gain: f32) -> Reply {
    engine.begin();
    engine.end(pcm, gain)
}

#[test]
fn the_timbre_gate_drops_other_voices_before_stt_and_logs_the_score() {
    let (mut e, _dir) = engine(true);
    let other: Vec<_> = competing_turns().into_iter().filter(|t| t.bucket == "other_only").collect();
    let mut dropped = 0;
    for t in &other {
        let r = turn(&mut e, &t.pcm, 1.0);
        if r.line.starts_with("REJECT ") {
            dropped += 1;
            assert!(r.audio.is_empty(), "{}: a rejected turn carries no audio for STT", t.id);
            assert!(r.line.contains("gate=other score="), "{}: {}", t.id, r.line);
            assert!(r.line.contains(&format!("turn={}", t.pcm.len())), "{}: {}", t.id, r.line);
        }
    }
    assert!(dropped >= 10, "only {dropped} of {} other voices were dropped", other.len());
    let solo = solo_turns();
    let kept = solo.iter().take(10).filter(|t| turn(&mut e, &t.pcm, 1.0).line.starts_with("MATCH gate=same score=")).count();
    assert!(kept >= 8, "only {kept} of 10 solo turns passed the gate");
    let src = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/src/isolation/speaker_gate/turn_engine.rs")).unwrap();
    assert!(!src.contains("judge("), "the RMS ratio verdict must not decide");
    println!("the timbre gate drops other voices before STT and logs the score: ok");
}

#[test]
fn a_quiet_turn_is_dropped_before_the_gain_and_every_solo_take_goes_on() {
    use leko_voice::isolation::verdict::{has_speech, speech_ms, MIN_SPEECH_MS};
    let solo = solo_turns();
    let least = solo.iter().map(|t| (speech_ms(&t.pcm), &t.id)).min().expect("solo takes");
    println!("least speech in {} solo takes: {} ms ({})", solo.len(), least.0, least.1);
    for t in &solo {
        assert!(has_speech(&t.pcm), "{}: {} ms of speech, under {MIN_SPEECH_MS}", t.id, speech_ms(&t.pcm));
    }
    // A silent hold as the live log shows it: the room at the take's own noise level, no words.
    let room: Vec<f32> = solo[0].pcm.iter().map(|&s| s * 0.0036 / solo[0].pcm.iter().fold(0.0f32, |m, v| m.max(v.abs()))).collect();
    assert!(!has_speech(&room), "a hold that peaks at 0.0036 has {} ms of speech", speech_ms(&room));
    let src = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/src/replies.rs")).unwrap();
    let floor = src.find("verdict::speech_ms(&req.pcm)").expect("run_turn measures the raw recording");
    let gain = src.find("normalize_quiet_speech(&mut pcm)").expect("the quiet speech gain");
    assert!(floor < gain, "the speech floor must run before the gain");
    println!("a quiet turn is dropped before the gain and every solo take goes on: ok");
}

#[test]
fn turns_shorter_than_the_timbre_minimum_follow_the_short_turn_rule() {
    let (mut e, _dir) = engine(true);
    let min = e.gate_min();
    println!("timbre.min() = {min} samples ({:.3} s)", min as f32 / 16_000.0);
    assert!(min <= 12_032, "timbre.min() is {min}, over 12032");
    let solo = solo_turns();
    let short = &solo[0].pcm[..min - 1];
    let r = turn(&mut e, short, 1.0);
    assert!(r.line.starts_with("MATCH gate=short score=none"), "{}", r.line);
    assert_eq!(r.audio.len(), short.len(), "a short turn goes on to STT whole");
    let long = &solo[0].pcm[..solo[0].pcm.len().max(min + 1)];
    assert!(!turn(&mut e, long, 1.0).line.contains("gate=short"), "a turn over the minimum is gated");
    println!("turns shorter than the timbre minimum follow the short turn rule: ok");
}

#[test]
fn quiet_opening_consonants_are_no_longer_zeroed() {
    let amp = 0.002 * std::f32::consts::SQRT_2;
    let mut input: Vec<f32> = (0..640).map(|n| amp * (n as f32 * 0.9).sin()).collect();
    assert!((rms(&input) - 0.002).abs() < 2e-4);
    input.extend_from_slice(&solo_turns()[1].pcm);
    for seeded in [false, true] {
        let (mut e, _dir) = engine(seeded);
        let r = turn(&mut e, &input, 1.0);
        assert!(r.line.starts_with("MATCH"), "{}", r.line);
        let opening = &r.audio[..640];
        let live = opening.iter().filter(|&&s| s != 0).count();
        assert!(live >= 600, "seeded={seeded}: only {live} of the first 640 samples survive");
    }
    for old in ["GATE_RMS", "MIN_RMS", "MIN_RATIO", "[:640]", "640"] {
        assert!(!ISOLATION_SCRIPT.contains(old), "the Python fallback still has {old}");
    }
    println!("quiet opening consonants are no longer zeroed: ok");
}

#[test]
fn the_blend_gets_the_quiet_speech_gain_exactly_once() {
    let solo = solo_turns();
    let raw = &solo[2].pcm;
    let scale = 0.01 / rms(raw);
    let input: Vec<f32> = raw.iter().map(|&s| s * scale).collect();
    assert!((rms(&input) - 0.01).abs() < 1e-4);
    let (mut e, _d2) = engine(false);
    let out = to_f32(&turn(&mut e, &input, 8.0).audio);
    let ratio = rms(&out) / rms(&input);
    assert!((ratio - 8.0).abs() < 0.16, "an RMS 0.01 turn at gain 8 reached Kroko at {ratio:.2}x, not 8x");
    assert!(ratio < 60.0);
    let (mut s, _d3) = engine(true);
    let seeded = to_f32(&turn(&mut s, &input, 8.0).audio);
    let ratio = rms(&seeded) / rms(&input);
    assert!(ratio > 1.5 && ratio <= 8.2, "seeded blend at {ratio:.2}x, expected at most 8x");
    let split = vec![0.5f32, -0.4, 0.2, 0.9];
    let said = vec![0.1f32, -0.1, 0.05, 0.2];
    let mixed = blend(&split, &said, 8.0, 1.0);
    for i in 0..4 {
        let want = (0.75 * split[i] * 8.0 + 0.25 * said[i] * 8.0).clamp(-0.98, 0.98);
        assert!((mixed[i] - want).abs() < 1e-6, "blend {i}: {} vs {want}", mixed[i]);
    }
    let pre = blend(&split, &said, 8.0, 2.0);
    assert!((pre[2] - (0.75 * 0.2 * 4.0 + 0.25 * 0.05 * 8.0)).abs() < 1e-6, "a pre-gain is reconciled by g / g_pre");
    assert_eq!(gained(&said, 8.0), vec![0.8, -0.8, 0.4, 0.98], "the gate hears the input at the gain, clamped");
    println!("the blend gets the quiet speech gain exactly once: ok");
}
