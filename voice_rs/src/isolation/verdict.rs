//! The isolation verdict, copied bit for bit from the inline Python script in `oneshot.rs`:
//! numpy 2.5.4 float32 mean (pairwise summation, 8 lanes, blocks of 128), float32 sqrt, the ratio
//! in f64 with a 1e-6 floor, MATCH at rms >= 0.008 and ratio >= 0.20, then on MATCH only every
//! 640-sample chunk under 0.003 RMS is zeroed. `quantize` is `(clip(x, -1, 1) * 32767.0).astype(i2)`.

/// numpy's `PW_BLOCKSIZE`.
const BLOCK: usize = 128;
/// RMS a turn's isolated audio needs to count as the user speaking.
pub const MIN_RMS: f32 = 0.008;
/// Share of the input's RMS the isolated audio must keep.
pub const MIN_RATIO: f64 = 0.20;
/// Gate chunk length (40 ms at 16 kHz) and the chunk RMS under which it is zeroed.
pub const GATE_CHUNK: usize = 640;
pub const GATE_RMS: f32 = 0.003;

/// numpy's `FLOAT_pairwise_sum` over a contiguous float32 slice.
pub fn pairwise_sum(x: &[f32]) -> f32 {
    let n = x.len();
    if n < 8 {
        let mut res = 0.0f32;
        for &v in x {
            res += v;
        }
        res
    } else if n <= BLOCK {
        let mut r = [0.0f32; 8];
        r.copy_from_slice(&x[..8]);
        let whole = n - n % 8;
        let mut i = 8;
        while i < whole {
            for (j, lane) in r.iter_mut().enumerate() {
                *lane += x[i + j];
            }
            i += 8;
        }
        let mut res = ((r[0] + r[1]) + (r[2] + r[3])) + ((r[4] + r[5]) + (r[6] + r[7]));
        for &v in &x[whole..] {
            res += v;
        }
        res
    } else {
        let mut n2 = n / 2;
        n2 -= n2 % 8;
        pairwise_sum(&x[..n2]) + pairwise_sum(&x[n2..])
    }
}

/// `np.sqrt(np.mean(x * x))` in float32. numpy adds the pairwise sum to the add identity 0, divides
/// by the item count as an `intp` (so in f64), casts back to float32, then takes the float32 root.
pub fn rms(x: &[f32]) -> f32 {
    if x.is_empty() {
        return 0.0;
    }
    let squares: Vec<f32> = x.iter().map(|v| v * v).collect();
    let sum = 0.0f32 + pairwise_sum(&squares);
    let mean = (f64::from(sum) / x.len() as f64) as f32;
    mean.sqrt()
}

/// What the script decided for one turn.
#[derive(Debug, Clone, PartialEq)]
pub struct Verdict {
    pub matched: bool,
    pub rms_in: f32,
    pub rms_out: f32,
    pub ratio: f64,
    /// Indexes of the 640-sample chunks that were zeroed (MATCH only).
    pub gated: Vec<usize>,
}

/// Judge the engine output `out` against the turn's input and, on MATCH, gate it in place.
pub fn judge(input: &[f32], out: &mut [f32]) -> Verdict {
    let rms_in = rms(input);
    let rms_out = rms(out);
    let ratio = f64::from(rms_out) / f64::from(rms_in).max(1e-6);
    let matched = rms_out >= MIN_RMS && ratio >= MIN_RATIO;
    let mut gated = Vec::new();
    if matched && !out.is_empty() {
        let end = out.len().min(input.len());
        for start in (0..end).step_by(GATE_CHUNK) {
            let stop = (start + GATE_CHUNK).min(out.len());
            if rms(&out[start..stop]) < GATE_RMS {
                out[start..stop].fill(0.0);
                gated.push(start / GATE_CHUNK);
            }
        }
    }
    Verdict { matched, rms_in, rms_out, ratio, gated }
}

/// `(np.clip(x, -1.0, 1.0) * 32767.0).astype("<i2")`: float32 multiply, then truncate.
pub fn quantize(x: &[f32]) -> Vec<i16> {
    x.iter().map(|v| (v.clamp(-1.0, 1.0) * 32767.0f32) as i16).collect()
}

/// The 16-bit samples back as float32, as the script reads a WAV: `i / 32768.0`.
pub fn to_f32(samples: &[i16]) -> Vec<f32> {
    samples.iter().map(|&s| f32::from(s) / 32768.0).collect()
}

/// The script's printed line: `MATCH rms=0.01234 ratio=0.567`.
pub fn line(v: &Verdict) -> String {
    let word = if v.matched { "MATCH" } else { "REJECT" };
    format!("{word} rms={:.5} ratio={:.3}", f64::from(v.rms_out), v.ratio)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_turn_is_reject_with_zero_rms() {
        let v = judge(&[], &mut []);
        assert!(!v.matched);
        assert_eq!((v.rms_in, v.rms_out), (0.0, 0.0));
        assert_eq!(line(&v), "REJECT rms=0.00000 ratio=0.000");
    }

    #[test]
    fn quiet_chunks_are_zeroed_only_on_match() {
        let input = vec![0.1f32; 1_920];
        let mut out = vec![0.1f32; 1_920];
        out[640..1_280].fill(0.001);
        let v = judge(&input, &mut out);
        assert!(v.matched);
        assert_eq!(v.gated, vec![1]);
        assert!(out[640..1_280].iter().all(|s| *s == 0.0));
        let mut quiet = vec![0.001f32; 1_920];
        let r = judge(&input, &mut quiet);
        assert!(!r.matched && r.gated.is_empty());
        assert!(quiet.iter().all(|s| *s == 0.001));
    }

    #[test]
    fn quantize_clips_and_truncates() {
        assert_eq!(quantize(&[-1.5, -0.5, 0.0, 0.3, 1.0, 1.5]), vec![-32767, -16383, 0, 9830, 32767, 32767]);
    }
}
