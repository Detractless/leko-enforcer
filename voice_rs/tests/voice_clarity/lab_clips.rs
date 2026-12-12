//! Shared helpers: the lab clips read in place from `LEKO_V11_LAB_DIR`, the alkove models, a
//! product-seeded support folder and the lab's text matching. Nothing here writes outside a
//! temp folder, and a missing clip or model fails the test rather than skipping it.

use std::path::{Path, PathBuf};

use alkove_core::Models;
use leko_voice::audio::{quiet_speech_gain, read_wav_pcm};
use leko_voice::isolation::alkove_files::{load_models, models_dir};
use leko_voice::isolation::speaker_gate::gate::SpeakerGate;
use leko_voice::speaker_enrollment::refresh::{can_seed, seed};
use leko_voice::speaker_enrollment::ring::Ring;
use leko_voice::voice_resample::StreamResampler;
use serde_json::Value;

/// The three takes the lab's strong print was built from.
pub const PRINT_TAKES: [&str; 3] = ["07-what-does-target-mean-t1", "05-is-youtube-blocked-t4", "13-whole-computer-t2"];

pub fn lab_dir() -> PathBuf {
    std::env::var_os("LEKO_V11_LAB_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(std::env::var("HOME").expect("HOME")).join(".t3/scratch/leko-stt-lab"))
}

pub fn models() -> Models {
    load_models(&models_dir()).unwrap_or_else(|e| panic!("alkove models in {}: {e}", models_dir().display())).0
}

pub fn json(path: &Path) -> Value {
    let bytes = std::fs::read(path).unwrap_or_else(|e| panic!("{}: {e} (set LEKO_V11_LAB_DIR)", path.display()));
    serde_json::from_slice(&bytes).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

/// A wav at 16 kHz: read as is, or through the product resampler in 480-sample callbacks.
pub fn clip16(path: &Path) -> Vec<f32> {
    let (pcm, rate) = read_wav_pcm(path).unwrap_or_else(|e| panic!("{}: {e} (set LEKO_V11_LAB_DIR)", path.display()));
    if rate == 16_000 {
        return pcm;
    }
    let mut rs = StreamResampler::new(rate);
    pcm.chunks(480).flat_map(|c| rs.push(c)).collect()
}

/// One lab turn: its id, the 16 kHz recording and what was said ("" for another voice only).
pub struct Turn {
    pub id: String,
    pub pcm: Vec<f32>,
    pub expected: String,
    pub bucket: String,
}

pub fn take(id: &str) -> Vec<f32> {
    clip16(&lab_dir().join("clips/raw48k").join(format!("{id}.wav")))
}

/// The 80 solo takes (peak at least 0.03, not competing).
pub fn solo_turns() -> Vec<Turn> {
    let m = json(&lab_dir().join("clips/manifest.json"));
    m["takes"]
        .as_array()
        .expect("takes")
        .iter()
        .filter(|t| t["peak"].as_f64().unwrap_or(0.0) >= 0.03 && t["category"] != "competing")
        .map(|t| {
            let id = t["id"].as_str().expect("id").to_string();
            Turn { pcm: take(&id), id, expected: t["expected"].as_str().unwrap_or("").to_string(), bucket: "solo".into() }
        })
        .collect()
}

/// The 12 other-voice-only and 12 overlap turns.
pub fn competing_turns() -> Vec<Turn> {
    let dir = lab_dir().join("clips/synthetic_competing");
    let m = json(&dir.join("manifest.json"));
    m["clips"]
        .as_array()
        .expect("clips")
        .iter()
        .map(|c| {
            let id = c["id"].as_str().expect("id").to_string();
            Turn {
                pcm: clip16(&dir.join(format!("{id}.wav"))),
                expected: c["expected"].as_str().unwrap_or("").to_string(),
                bucket: c["bucket"].as_str().expect("bucket").to_string(),
                id,
            }
        })
        .collect()
}

/// A turn as the product hears it: the recording and its quiet speech gain.
pub fn gained(pcm: &[f32]) -> (Vec<f32>, f32) {
    let g = quiet_speech_gain(pcm);
    (pcm.iter().map(|&s| (s * g).clamp(-0.98, 0.98)).collect(), g)
}

/// Seed `dir` with a voice sample and voiceprint through the product's enrollment ring and
/// seeding code, from the lab's three print takes (the lab's own print came from all 4.65 s of
/// them, one of which is under the 1.5 s a live turn needs, so they go to the ring directly).
pub fn seed_support_dir(models: &Models, dir: &Path) {
    let mut gate = SpeakerGate::new(models.timbre.as_ref().expect("timbre")).expect("gate");
    let mut ring = Ring::default();
    for id in PRINT_TAKES {
        ring.push(&gained(&take(id)).0);
    }
    assert!(can_seed(&ring), "the three print takes must hold 3 s of speech");
    seed(dir, &mut gate, &ring, 3).expect("seed the pair");
}

pub fn rms(pcm: &[f32]) -> f32 {
    (pcm.iter().map(|&s| f64::from(s) * f64::from(s)).sum::<f64>() / pcm.len().max(1) as f64).sqrt() as f32
}

fn number_words(words: Vec<String>) -> Vec<String> {
    const UNITS: [&str; 20] = [
        "zero", "one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten", "eleven", "twelve", "thirteen",
        "fourteen", "fifteen", "sixteen", "seventeen", "eighteen", "nineteen",
    ];
    const TENS: [(&str, u32); 8] =
        [("twenty", 20), ("thirty", 30), ("forty", 40), ("fifty", 50), ("sixty", 60), ("seventy", 70), ("eighty", 80), ("ninety", 90)];
    let unit = |w: &str| UNITS.iter().position(|u| *u == w);
    let mut out = Vec::new();
    let mut i = 0;
    while i < words.len() {
        let w = words[i].as_str();
        if let Some((_, base)) = TENS.iter().find(|(t, _)| *t == w) {
            let mut value = *base;
            if let Some(n) = words.get(i + 1).and_then(|n| unit(n)).filter(|n| (1..10).contains(n)) {
                value += n as u32;
                i += 1;
            }
            out.push(value.to_string());
        } else if let Some(n) = unit(w) {
            out.push(n.to_string());
        } else {
            out.push(w.to_string());
        }
        i += 1;
    }
    out
}

/// The lab's `text_match.normalize`: lowercase, punctuation out, number words as digits.
pub fn normalize(text: &str) -> String {
    let lower: String = text.to_lowercase().chars().map(|c| if c.is_ascii_alphanumeric() || c == '\'' { c } else { ' ' }).collect();
    let words = number_words(lower.split_whitespace().map(String::from).collect());
    let mut joined = format!(" {} ", words.join(" "));
    for (spoken, written) in [("you tube", "youtube"), ("okay", "ok"), ("an hour", "1 hour"), ("a hour", "1 hour")] {
        joined = joined.replace(&format!(" {spoken} "), &format!(" {written} "));
    }
    joined.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The lab's pass rule: with nothing expected, dropped or empty passes; else the text matches.
pub fn turn_passes(dropped: bool, heard: &str, expected: &str) -> bool {
    if expected.is_empty() {
        return dropped || normalize(heard).is_empty();
    }
    !dropped && normalize(heard) == normalize(expected)
}
