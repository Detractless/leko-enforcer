//! The 250 ms of silence Kroko decodes before and after a turn. It is added only at the Kroko
//! hand off (`dictation/persistent.rs`), never before the split or the speaker gate, which must
//! hear the turn with no added samples.

/// 250 ms at 16 kHz.
pub const PAD_SAMPLES: usize = 4_000;

/// The turn with [`PAD_SAMPLES`] zeros before and after it; an empty turn stays empty.
pub fn pad_for_kroko(pcm: &[f32]) -> Vec<f32> {
    if pcm.is_empty() {
        return Vec::new();
    }
    let mut padded = Vec::with_capacity(pcm.len() + 2 * PAD_SAMPLES);
    padded.resize(PAD_SAMPLES, 0.0);
    padded.extend_from_slice(pcm);
    padded.resize(pcm.len() + 2 * PAD_SAMPLES, 0.0);
    padded
}
