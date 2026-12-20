//! The q8 CPU path: the `.glidem-q8` loader and packer, the forward workspace and the CPU
//! forward that runs FP16 or q8 weights in it, and the SmoothQuant statistics file
//! (`q8_smooth_stats.bin`): per input channel activation maxima `x_max` and the smoothing factors
//! `s`, bound to the FP16 tensors they were measured on. `s` is stored because `powf` differs
//! between platform libms, so packing uses only IEEE mul, div and round and is the same bytes
//! everywhere.

pub mod forward_pass;
pub mod q8_container;
pub mod q8_pack;
pub mod q8_select;
pub mod q8_source;
pub mod q8_weights;
pub mod workspace;

use std::ops::Range;

use half::f16;
use rayon::prelude::*;

pub use q8_pack::{pack_q8_file, pack_q8_file_with, PackSummary};
pub use q8_weights::Q8Weights;
pub use workspace::{CallSizes, Workspace, MLP_CHUNK_ROWS, TRIM_BYTES};

use crate::msi::packed_weights::{PackedWeights, TensorKind};
use crate::types::DecisionError;
use q8_weights::{bad, fp16_tensor_sha, fp16_toc, sha256, Dims, Sha};

pub const STATS_MAGIC: &[u8; 8] = b"GLQ8STAT";
pub const STATS_HEADER_BYTES: usize = 128;
pub const DEFAULT_ALPHA: f32 = 0.65;

/// Matrix index used in the statistics: Wqkv 0, Wo 1, Wi 2, MlpWo 3.
pub fn mat_index(kind: TensorKind) -> usize {
    match kind {
        TensorKind::Wqkv => 0,
        TensorKind::Wo => 1,
        TensorKind::Wi => 2,
        _ => 3,
    }
}

/// max |W[n][c]| over all output rows n, for every input channel c (rows of `k` values).
pub fn col_absmax(w: &[f16], k: usize) -> Vec<f32> {
    w.par_chunks(k * 64)
        .map(|rows| {
            let mut m = vec![0.0_f32; k];
            for row in rows.chunks_exact(k) {
                for (a, v) in m.iter_mut().zip(row) {
                    *a = a.max(v.to_f32().abs());
                }
            }
            m
        })
        .reduce(
            || vec![0.0_f32; k],
            |mut a, b| {
                a.iter_mut().zip(&b).for_each(|(x, y)| *x = x.max(*y));
                a
            },
        )
}

/// `s_c = max|X_c|^alpha / max|W_c|^(1 - alpha)`, 1 for a dead channel (B's `factors`, verbatim).
pub fn factors(xmax: &[f32], wmax: &[f32], alpha: f32) -> Vec<f32> {
    xmax.iter()
        .zip(wmax)
        .map(|(&x, &w)| if x < 1e-5 || w < 1e-8 { 1.0 } else { (x.powf(alpha) / w.powf(1.0 - alpha)).clamp(1e-3, 1e3) })
        .collect()
}

/// The statistics file in memory.
#[derive(Debug, Clone, PartialEq)]
pub struct SmoothStats {
    pub alpha: f32,
    pub fp16_tensor_sha: Sha,
    pub calib_sha: Sha,
    pub x_max: Vec<f32>,
    pub s: Vec<f32>,
}

impl SmoothStats {
    pub fn per_layer(d: &Dims) -> usize {
        3 * d.hidden + d.inter
    }

    pub fn file_bytes(d: &Dims) -> usize {
        STATS_HEADER_BYTES + 2 * 4 * d.layers * Self::per_layer(d)
    }

    fn range(d: &Dims, layer: usize, mat: usize) -> Range<usize> {
        let start = layer * Self::per_layer(d) + mat.min(3) * d.hidden;
        start..start + if mat == 3 { d.inter } else { d.hidden }
    }

    pub fn x(&self, d: &Dims, layer: usize, mat: usize) -> &[f32] {
        &self.x_max[Self::range(d, layer, mat)]
    }

    pub fn s(&self, d: &Dims, layer: usize, mat: usize) -> &[f32] {
        &self.s[Self::range(d, layer, mat)]
    }

    /// Builds the file from observed maxima (`layer * 4 + mat` vectors) and the FP16 weights.
    pub fn compute(w: &PackedWeights, observed: &[Vec<f32>], alpha: f32, calib_sha: Sha) -> Result<Self, DecisionError> {
        let h = &w.header;
        let d = Dims { layers: h.num_layers as usize, hidden: h.hidden_size as usize, inter: h.intermediate_size as usize };
        if observed.len() != d.layers * 4 {
            return Err(bad(format!("expected {} statistic vectors, got {}", d.layers * 4, observed.len())));
        }
        let (mut x_max, mut s) = (Vec::with_capacity(Self::per_layer(&d) * d.layers), Vec::new());
        for (layer, per) in observed.chunks_exact(4).enumerate() {
            for (mat, (x, kind)) in per.iter().zip([TensorKind::Wqkv, TensorKind::Wo, TensorKind::Wi, TensorKind::MlpWo]).enumerate() {
                let (meta, data) = w.tensor(layer as i32, kind)?;
                if x.len() != meta.cols {
                    return Err(bad(format!("statistic vector {} has {} values, expected {}", layer * 4 + mat, x.len(), meta.cols)));
                }
                x_max.extend_from_slice(x);
                if mat == 0 && layer == 0 {
                    s.extend(std::iter::repeat(1.0f32).take(meta.cols));
                } else {
                    s.extend(factors(x, &col_absmax(data, meta.cols), alpha));
                }
            }
        }
        let raw = w.raw_bytes();
        let fp16_tensor_sha = fp16_tensor_sha(raw, &fp16_toc(raw)?, |_| true);
        Ok(Self { alpha, fp16_tensor_sha, calib_sha, x_max, s })
    }

    pub fn encode(&self, d: &Dims) -> Vec<u8> {
        let mut payload = Vec::with_capacity(self.x_max.len() * 8);
        for v in self.x_max.iter().chain(&self.s) {
            payload.extend_from_slice(&v.to_le_bytes());
        }
        let mut b = Vec::with_capacity(STATS_HEADER_BYTES + payload.len());
        b.extend_from_slice(STATS_MAGIC);
        for v in [1u32, d.layers as u32, d.hidden as u32, d.inter as u32] {
            b.extend_from_slice(&v.to_le_bytes());
        }
        b.extend_from_slice(&self.alpha.to_le_bytes());
        b.extend_from_slice(&2u32.to_le_bytes());
        b.extend_from_slice(&self.fp16_tensor_sha);
        b.extend_from_slice(&self.calib_sha);
        b.extend_from_slice(&sha256([payload.as_slice()]));
        b.extend_from_slice(&payload);
        b
    }

    /// Validates and reads a statistics file for a model of `d` whose FP16 tensor hash is `fp16_sha`.
    pub fn decode(b: &[u8], d: &Dims, fp16_sha: &Sha) -> Result<Self, DecisionError> {
        let word = |o: usize| u32::from_le_bytes(b[o..o + 4].try_into().expect("4 bytes"));
        if b.len() != Self::file_bytes(d) || &b[0..8] != STATS_MAGIC {
            return Err(bad("q8 statistics file has the wrong size or magic"));
        }
        if word(8) != 1 || word(12) as usize != d.layers || word(16) as usize != d.hidden || word(20) as usize != d.inter || word(28) != 2 {
            return Err(bad("q8 statistics file has other dimensions or version"));
        }
        let sha_at = |o: usize| -> Sha { b[o..o + 32].try_into().expect("32 bytes") };
        if &sha_at(32) != fp16_sha {
            return Err(bad("q8 statistics file was measured on other FP16 tensors"));
        }
        if sha_at(96) != sha256([&b[STATS_HEADER_BYTES..]]) {
            return Err(bad("q8 statistics file payload hash differs"));
        }
        let all: Vec<f32> = b[STATS_HEADER_BYTES..].chunks_exact(4).map(|c| f32::from_le_bytes(c.try_into().expect("4 bytes"))).collect();
        let (x_max, s) = all.split_at(all.len() / 2);
        let alpha = f32::from_le_bytes(b[24..28].try_into().expect("4 bytes"));
        let out = Self { alpha, fp16_tensor_sha: sha_at(32), calib_sha: sha_at(64), x_max: x_max.to_vec(), s: s.to_vec() };
        let finite = alpha.is_finite() && x_max.iter().all(|v| v.is_finite() && *v >= 0.0);
        if !finite || !s.iter().all(|v| v.is_finite() && (1e-3..=1e3).contains(v)) {
            return Err(bad("q8 statistics file has a value out of range"));
        }
        if out.s(d, 0, 0).iter().any(|&v| v != 1.0) {
            return Err(bad("q8 statistics file layer 0 Wqkv factors must be 1"));
        }
        Ok(out)
    }
}

pub mod wi_gptq;

/// Records the per channel maximum of the four GEMM inputs of every layer while `calib-stats`
/// runs the FP16 forward single threaded. Off, it is one relaxed load per call.
pub mod calib_observer {
    use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
    use std::sync::Mutex;

    static ON: AtomicBool = AtomicBool::new(false);
    static MAXIMA: Mutex<Vec<Vec<f32>>> = Mutex::new(Vec::new());

    pub fn start() {
        MAXIMA.lock().unwrap_or_else(|e| e.into_inner()).clear();
        ON.store(true, Relaxed);
    }

    /// Stops observing and returns the `layer * 4 + mat` vectors.
    pub fn take() -> Vec<Vec<f32>> {
        ON.store(false, Relaxed);
        std::mem::take(&mut *MAXIMA.lock().unwrap_or_else(|e| e.into_inner()))
    }

    /// `x` is rows of `k` values that feed matrix `mat` (0 Wqkv, 1 Wo, 2 Wi, 3 MlpWo) of `layer`.
    #[inline]
    pub fn observe(layer: usize, mat: usize, x: &[f32], k: usize) {
        if !ON.load(Relaxed) {
            if mat == 2 && super::wi_gptq::is_capturing() {
                super::wi_gptq::observe_wi(layer, x, k);
            }
            return;
        }
        let mut g = MAXIMA.lock().unwrap_or_else(|e| e.into_inner());
        let i = layer * 4 + mat;
        if g.len() <= i {
            g.resize(i + 1, Vec::new());
        }
        if g[i].len() != k {
            g[i] = vec![0.0; k];
        }
        for row in x.chunks_exact(k) {
            for (m, v) in g[i].iter_mut().zip(row) {
                *m = m.max(v.abs());
            }
        }
    }
}
