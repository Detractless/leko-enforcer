//! AC-001..AC-004: the product resampler and the Kroko hand off pad.

use std::f32::consts::PI;

use leko_voice::isolation::speaker_gate::turn_engine::TurnEngine;
use leko_voice::voice_resample::{pad_for_kroko, StreamResampler, PAD_SAMPLES};

use crate::lab_clips::{models, rms};

fn sine(rate: u32, hz: f32, secs: f32) -> Vec<f32> {
    (0..(rate as f32 * secs) as usize).map(|n| 0.5 * (2.0 * PI * hz * n as f32 / rate as f32).sin()).collect()
}

fn db(ratio: f32) -> f32 {
    20.0 * ratio.max(1e-12).log10()
}

fn run(rate: u32, input: &[f32], block: usize) -> Vec<f32> {
    let mut rs = StreamResampler::new(rate);
    input.chunks(block).flat_map(|c| rs.push(c)).collect()
}

/// RMS once the filter has settled.
fn settled_rms(out: &[f32]) -> f32 {
    rms(&out[400..])
}

#[test]
fn the_resampler_passes_1_khz_and_removes_the_9_khz_alias() {
    let tone = sine(48_000, 1_000.0, 1.0);
    let pass = db(settled_rms(&run(48_000, &tone, 480)) / rms(&tone));
    assert!(pass.abs() <= 0.1, "1 kHz changed by {pass:.3} dB");
    let hiss = sine(48_000, 9_000.0, 1.0);
    let out = run(48_000, &hiss, 480);
    let down = db(settled_rms(&out) / rms(&hiss));
    assert!(down <= -60.0, "9 kHz is only {down:.1} dB down, so it folds to 7 kHz");
    println!("the resampler passes 1 kHz and removes the 9 kHz alias: ok");
}

#[test]
fn callback_sizes_do_not_change_the_resampled_audio() {
    let mut input = sine(48_000, 700.0, 0.5);
    for (i, s) in input.iter_mut().enumerate() {
        *s += 0.2 * ((i * 7919 % 1000) as f32 / 1000.0 - 0.5);
    }
    let whole = run(48_000, &input, input.len());
    for block in [480, 441, 1] {
        let cut = run(48_000, &input, block);
        assert_eq!(cut.len(), whole.len(), "block {block}: length differs");
        assert!(cut.iter().zip(&whole).all(|(a, b)| a.to_bits() == b.to_bits()), "block {block}: output is not bit identical");
    }
    assert_eq!(whole.len(), input.len() / 3, "48 kHz keeps every 3rd sample");
    println!("callback sizes do not change the resampled audio: ok");
}

#[test]
fn other_device_rates_are_filtered_then_interpolated_to_16_khz() {
    for rate in [44_100u32, 16_000] {
        let tone = sine(rate, 440.0, 1.0);
        let out = run(rate, &tone, 441);
        let want = tone.len() as i64 * 16_000 / i64::from(rate);
        assert!((out.len() as i64 - want).abs() <= 1, "{rate} Hz: {} samples, want {want}", out.len());
        let level = db(settled_rms(&out[..out.len().min(15_000)]) / rms(&tone));
        assert!(level.abs() <= 0.5, "{rate} Hz: 440 Hz changed by {level:.2} dB");
    }
    let same = sine(16_000, 440.0, 0.25);
    assert_eq!(run(16_000, &same, 100).len(), same.len(), "16 kHz input is not resampled");
    let hiss = sine(44_100, 9_000.0, 1.0);
    let down = db(settled_rms(&run(44_100, &hiss, 441)) / rms(&hiss));
    assert!(down <= -40.0, "44.1 kHz: 9 kHz is only {down:.1} dB down, so it is not filtered before interpolating");
    println!("other device rates are filtered then interpolated to 16 kHz: ok");
}

#[test]
fn only_the_kroko_hand_off_is_padded_with_250_ms_of_silence() {
    let turn = sine(16_000, 300.0, 0.5);
    let padded = pad_for_kroko(&turn);
    assert_eq!(PAD_SAMPLES, 4_000);
    assert_eq!(padded.len(), turn.len() + 8_000);
    assert!(padded[..4_000].iter().all(|&s| s == 0.0) && padded[padded.len() - 4_000..].iter().all(|&s| s == 0.0));
    assert_eq!(&padded[4_000..4_000 + turn.len()], &turn[..]);
    assert!(pad_for_kroko(&[]).is_empty());
    let dir = tempfile::tempdir().unwrap();
    let mut engine = TurnEngine::new(&models(), dir.path().to_path_buf()).expect("engine");
    let reply = engine.batch(&turn);
    assert_eq!(reply.audio.len(), turn.len(), "the split and the gate get the turn with no added samples");
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    for file in ["isolation/worker_main.rs", "isolation/speaker_gate/turn_engine.rs", "isolation/speaker_focus/warm_focus.rs", "isolation/speaker_gate/gate.rs"] {
        let text = std::fs::read_to_string(root.join(file)).unwrap();
        assert!(!text.contains("pad_for_kroko"), "{file} must not pad");
    }
    let persistent = std::fs::read_to_string(root.join("dictation/persistent.rs")).unwrap();
    assert!(persistent.contains("pad_for_kroko"), "the Kroko hand off must pad");
    println!("only the Kroko hand off is padded with 250 ms of silence: ok");
}
