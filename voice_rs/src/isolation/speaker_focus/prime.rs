//! The prime that warms Focus before each turn: the loudest 300 ms of the user's voice sample
//! (at the quiet speech gain the turn would get), then 64 ms of noise at 1e-4, cut to whole
//! 256-sample hops. Focus steps it right after `reset()` and its output is thrown away.

use crate::audio::quiet_speech_gain;

/// One Focus hop.
pub const HOP: usize = 256;
/// 300 ms of voice at 16 kHz.
pub const VOICE_SAMPLES: usize = 4_800;
/// 64 ms of noise at 16 kHz.
pub const NOISE_SAMPLES: usize = 1_024;
/// Standard deviation of the noise.
pub const NOISE_LEVEL: f32 = 1e-4;

/// Standard normal noise from a fixed seed, so every prime is the same.
fn noise(n: usize) -> Vec<f32> {
    let mut state = 0x9E37_79B9_7F4A_7C15u64;
    let mut uniform = move || {
        state = state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        ((z ^ (z >> 31)) >> 11) as f64 / (1u64 << 53) as f64
    };
    (0..n)
        .map(|_| {
            let (a, b) = (uniform().max(1e-12), uniform());
            ((-2.0 * a.ln()).sqrt() * (2.0 * std::f64::consts::PI * b).cos()) as f32 * NOISE_LEVEL
        })
        .collect()
}

/// The start of the loudest `n` sample window of `pcm` (at least `n` long), found with a
/// running sum of squares.
pub fn loudest_start(pcm: &[f32], n: usize) -> usize {
    let sq = |s: f32| f64::from(s) * f64::from(s);
    let mut power: f64 = pcm[..n].iter().map(|&s| sq(s)).sum();
    let (mut best, mut at) = (power, 0);
    for i in n..pcm.len() {
        power += sq(pcm[i]) - sq(pcm[i - n]);
        if power > best {
            best = power;
            at = i + 1 - n;
        }
    }
    at
}

/// The prime for a voice sample, a whole number of hops long. A sample under 300 ms gives an
/// empty prime and the turn runs unprimed.
pub fn prime_audio(sample: &[f32]) -> Vec<f32> {
    if sample.len() < VOICE_SAMPLES {
        return Vec::new();
    }
    let gain = quiet_speech_gain(sample);
    let start = loudest_start(sample, VOICE_SAMPLES);
    let mut prime: Vec<f32> = sample[start..start + VOICE_SAMPLES].iter().map(|&s| (s * gain).clamp(-0.98, 0.98)).collect();
    prime.extend(noise(NOISE_SAMPLES));
    prime.truncate(prime.len() / HOP * HOP);
    prime
}
