//! AC-005..AC-008: the warm Focus matches a fresh one, the prime never reaches the output,
//! uneven pushes give the same turn, and changed files are picked up between turns.

use std::path::Path;

use leko_voice::isolation::speaker_focus::prime::{prime_audio, HOP, NOISE_SAMPLES, VOICE_SAMPLES};
use leko_voice::isolation::speaker_focus::WarmFocus;
use leko_voice::isolation::speaker_gate::focus_files::{load_pair, Pair};
use leko_voice::isolation::speaker_gate::gate::SpeakerGate;
use leko_voice::isolation::speaker_gate::turn_engine::TurnEngine;
use leko_voice::speaker_enrollment::store::{print_json, replace_pair};

use crate::lab_clips::{competing_turns, models, seed_support_dir, solo_turns, Turn};

fn first_secs(turn: &Turn, secs: usize) -> Vec<f32> {
    turn.pcm[..turn.pcm.len().min(secs * 16_000)].to_vec()
}

fn warm(models: &alkove_core::Models, pair: &Pair) -> WarmFocus {
    let print = pair.print.as_ref().expect("print").embedding();
    WarmFocus::new(models.focus.as_ref().expect("focus"), Some(print), pair.sample.as_deref()).expect("focus")
}

fn same_bits(a: &[f32], b: &[f32]) -> bool {
    a.len() == b.len() && a.iter().zip(b).all(|(x, y)| x.to_bits() == y.to_bits())
}

fn seeded() -> (alkove_core::Models, tempfile::TempDir, Pair) {
    let models = models();
    let dir = tempfile::tempdir().unwrap();
    seed_support_dir(&models, dir.path());
    let pair = load_pair(dir.path());
    assert!(pair.print.is_some() && pair.sample.is_some(), "seeding must write both files");
    (models, dir, pair)
}

#[test]
fn a_reset_warm_focus_matches_a_fresh_focus_on_every_turn() {
    let (models, _dir, pair) = seeded();
    let user = solo_turns();
    let other = competing_turns().into_iter().find(|t| t.bucket == "other_only").expect("other voice clip");
    let turns = [first_secs(&user[0], 3), first_secs(&other, 3), first_secs(&user[1], 3)];
    let mut kept = warm(&models, &pair);
    assert!(kept.has_sample(), "Focus must take the voice sample");
    for (i, turn) in turns.iter().enumerate() {
        let got = kept.process(turn);
        let fresh = warm(&models, &pair).process(turn);
        assert!(same_bits(&got, &fresh), "turn {i}: the warm focus differs from a fresh focus");
    }
    println!("a reset warm focus matches a fresh focus on every turn: ok");
}

#[test]
fn the_prime_warms_focus_and_never_reaches_the_turn_output() {
    let (models, _dir, pair) = seeded();
    let sample = pair.sample.clone().expect("sample");
    let prime = prime_audio(&sample);
    assert_eq!(VOICE_SAMPLES, 4_800, "300 ms of voice");
    assert_eq!(NOISE_SAMPLES, 1_024, "64 ms of noise");
    assert_eq!(prime.len() % HOP, 0, "whole hops only");
    assert_eq!(prime.len(), (VOICE_SAMPLES + NOISE_SAMPLES) / HOP * HOP);
    assert!(prime[VOICE_SAMPLES..].iter().all(|s| s.abs() < 1e-3), "the tail is noise at 1e-4");
    let turn = &solo_turns()[2].pcm;
    let mut focus = warm(&models, &pair);
    for len in [1usize, 255, 256, 257, 5_000, turn.len().min(20_000)] {
        let out = focus.process(&turn[..len]);
        assert_eq!(out.len(), len, "the output is exactly as long as the input ({len})");
    }
    assert!(focus.process(&[]).is_empty());
    println!("the prime warms focus and never reaches the turn output: ok");
}

#[test]
fn uneven_pushes_and_the_lag_flush_give_the_same_turn_output() {
    let (models, _dir, pair) = seeded();
    let turn: Vec<f32> = solo_turns()[3].pcm.iter().cycle().take(17_042).copied().collect();
    let whole = warm(&models, &pair).process(&turn);
    let mut focus = warm(&models, &pair);
    focus.begin_turn();
    let mut at = 0;
    for n in [1_000, 37, 16_000, 5] {
        focus.push(&turn[at..at + n]);
        at += n;
    }
    assert_eq!(at, turn.len());
    let pieces = focus.finish();
    assert_eq!(pieces.len(), turn.len(), "the lag is dropped and the last partial hop kept");
    assert!(same_bits(&pieces, &whole), "uneven pushes changed the output");
    println!("uneven pushes and the lag flush give the same turn output: ok");
}

/// A pair made from other clips, written into `dir` the way enrollment writes it.
fn replace_with_other_voice(models: &alkove_core::Models, dir: &Path) {
    let speech: Vec<f32> = solo_turns().iter().skip(20).take(4).flat_map(|t| t.pcm.iter().take(16_000).copied()).collect();
    let mut gate = SpeakerGate::new(models.timbre.as_ref().unwrap()).unwrap();
    let print = gate.embed(&speech).expect("embed");
    replace_pair(dir, &speech[speech.len() - 48_000..], &print_json(&print, 9)).expect("replace pair");
}

#[test]
fn a_new_print_or_sample_is_picked_up_between_turns() {
    let (models, dir, _pair) = seeded();
    let mut engine = TurnEngine::new(&models, dir.path().to_path_buf()).expect("engine");
    let turn = first_secs(&solo_turns()[4], 3);
    let line = |e: &mut TurnEngine| {
        e.begin();
        e.end(&turn, 1.0).line
    };
    assert!(line(&mut engine).contains("rebuilds=1"));
    assert!(line(&mut engine).contains("rebuilds=1"), "unchanged files are not read again");
    let before = engine.print().expect("print").centers[0].embedding.clone();
    replace_with_other_voice(&models, dir.path());
    let after = line(&mut engine);
    assert!(after.contains("rebuilds=2"), "the new pair was not picked up: {after}");
    assert_ne!(engine.print().expect("print").centers[0].embedding, before, "the print did not change");
    let ms = |l: &str, key: &str| -> f64 { l.split(key).nth(1).unwrap().split_whitespace().next().unwrap().parse().unwrap() };
    let compute = ms(&after, "compute_ms=");
    let release = ms(&after, "release_ms=");
    assert!(release <= compute, "release time {release} ms must not count the rebuild");
    println!("a new print or sample is picked up between turns: ok");
}
