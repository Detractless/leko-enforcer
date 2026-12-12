//! The audio Kroko hears: `0.75 * split + 0.25 * input` at the turn's one quiet speech gain,
//! clamped to plus or minus 0.98. Focus is fed the raw recording during the hold; the gain
//! goes on once, here, at release. `pre_gain` is the constant gain the recording was fed to
//! Focus at (1 for raw streaming); the split is scaled by `gain / pre_gain` to reconcile it.

pub const CLAMP: f32 = 0.98;
pub const SPLIT_WEIGHT: f32 = 0.75;

/// `input` at `gain`, clamped: what the gate verifies and the print is built from.
pub fn gained(input: &[f32], gain: f32) -> Vec<f32> {
    input.iter().map(|&s| (s * gain).clamp(-CLAMP, CLAMP)).collect()
}

/// The blend Kroko decodes. `split` and `input` are the same length.
pub fn blend(split: &[f32], input: &[f32], gain: f32, pre_gain: f32) -> Vec<f32> {
    let split_gain = gain / pre_gain;
    split
        .iter()
        .zip(input)
        .map(|(&s, &x)| (SPLIT_WEIGHT * s * split_gain + (1.0 - SPLIT_WEIGHT) * x * gain).clamp(-CLAMP, CLAMP))
        .collect()
}

/// Root mean square, 0 for no samples.
pub fn rms(pcm: &[f32]) -> f32 {
    if pcm.is_empty() {
        return 0.0;
    }
    (pcm.iter().map(|&s| f64::from(s) * f64::from(s)).sum::<f64>() / pcm.len() as f64).sqrt() as f32
}
