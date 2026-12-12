//! Mic audio to 16 kHz without aliasing. A 127-tap Blackman windowed sinc (7.5 kHz cutoff at the
//! input rate, unity DC gain) low-passes the audio at its own rate. Each 16 kHz output sample is
//! then read at its exact position in the filtered audio, linearly interpolated between the two
//! neighbours. At 48 kHz the position is always a whole sample, so this is the sinc followed by
//! every 3rd sample; 44.1 kHz and other rates interpolate. A 16 kHz input passes unchanged.
//!
//! The 126 samples of filter history, the filtered samples not yet read and the output counter
//! carry across `push` calls, and every output sample is computed from the same inputs in the
//! same order, so the audio does not depend on how the cpal callbacks cut it. The filter is
//! causal: the output runs 63 input samples (1.3 ms at 48 kHz) behind the input, and the output
//! length is within 1 sample of `len * 16000 / rate`.

use std::f64::consts::PI;

/// The rate every consumer wants.
pub const TARGET_RATE: u32 = 16_000;
const TAPS: usize = 127;
const CUTOFF_HZ: f64 = 7_500.0;

fn sinc(x: f64) -> f64 {
    if x == 0.0 {
        1.0
    } else {
        (PI * x).sin() / (PI * x)
    }
}

/// The low-pass taps for audio at `rate`: `2 fc sinc(2 fc n)` under a Blackman window, scaled to
/// sum to 1, with `fc = cutoff / rate` (the cutoff stays under the Nyquist for low rates).
pub fn lowpass_taps(rate: u32) -> Vec<f64> {
    let fc = CUTOFF_HZ.min(0.46 * f64::from(rate)) / f64::from(rate);
    let mid = (TAPS - 1) as f64 / 2.0;
    let m = (TAPS - 1) as f64;
    let mut taps: Vec<f64> = (0..TAPS)
        .map(|i| {
            let n = i as f64 - mid;
            let window = 0.42 - 0.5 * (2.0 * PI * i as f64 / m).cos() + 0.08 * (4.0 * PI * i as f64 / m).cos();
            2.0 * fc * sinc(2.0 * fc * n) * window
        })
        .collect();
    let sum: f64 = taps.iter().sum();
    taps.iter_mut().for_each(|t| *t /= sum);
    taps
}

/// One mono stream at `rate`, resampled to 16 kHz a callback at a time.
pub struct StreamResampler {
    rate: u32,
    taps: Vec<f64>,
    /// The last 126 input samples.
    history: Vec<f32>,
    /// Filtered samples from absolute index `base` on, not yet read out.
    filtered: Vec<f32>,
    base: u64,
    /// Filtered samples made so far.
    total: u64,
    /// Output samples made so far.
    made: u64,
}

impl StreamResampler {
    pub fn new(rate: u32) -> StreamResampler {
        let rate = if rate == 0 { TARGET_RATE } else { rate };
        let taps = if rate == TARGET_RATE { Vec::new() } else { lowpass_taps(rate) };
        StreamResampler { rate, taps, history: vec![0.0; TAPS - 1], filtered: Vec::new(), base: 0, total: 0, made: 0 }
    }

    /// The input rate this stream was made for.
    pub fn rate(&self) -> u32 {
        self.rate
    }

    /// Resample the next block of input; returns the 16 kHz samples that are ready.
    pub fn push(&mut self, input: &[f32]) -> Vec<f32> {
        if self.rate == TARGET_RATE {
            return input.to_vec();
        }
        let mut block = Vec::with_capacity(self.history.len() + input.len());
        block.extend_from_slice(&self.history);
        block.extend_from_slice(input);
        for n in 0..input.len() {
            let window = &block[n..n + TAPS];
            let sum: f64 = self.taps.iter().zip(window).map(|(t, &x)| t * f64::from(x)).sum();
            self.filtered.push(sum as f32);
        }
        self.total += input.len() as u64;
        self.history.copy_from_slice(&block[block.len() - (TAPS - 1)..]);
        self.read_out()
    }

    /// Every 16 kHz sample whose position and right neighbour are already filtered.
    fn read_out(&mut self) -> Vec<f32> {
        let rate = u64::from(self.rate);
        let grid = u64::from(TARGET_RATE);
        let mut out = Vec::new();
        self.trim();
        loop {
            let pos = self.made * rate;
            let (index, rem) = (pos / grid, pos % grid);
            let last = if rem == 0 { index } else { index + 1 };
            if last >= self.total {
                break;
            }
            let at = |i: u64| f64::from(self.filtered[(i - self.base) as usize]);
            let a = at(index);
            let value = if rem == 0 { a } else { a + (at(index + 1) - a) * rem as f64 / grid as f64 };
            out.push(value as f32);
            self.made += 1;
        }
        self.trim();
        out
    }

    /// Drop the filtered samples before the next output's position. When that position has not
    /// arrived yet (one-sample callbacks at 48 kHz), only what is held is dropped and the rest is
    /// dropped by the next call, so `base` always stays the index of `filtered[0]`.
    fn trim(&mut self) {
        let keep = self.made * u64::from(self.rate) / u64::from(TARGET_RATE);
        let drop = (keep.saturating_sub(self.base) as usize).min(self.filtered.len());
        self.filtered.drain(..drop);
        self.base += drop as u64;
    }
}
