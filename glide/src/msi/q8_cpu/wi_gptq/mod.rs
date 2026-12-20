//! Packed upper-triangle `Wi` Gram capture, validation, and batched GPTQ entry points.

pub mod solver;
#[cfg(test)]
mod tests;

use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::Mutex;

use half::f16;

use crate::types::DecisionError;

pub const WI_GRAM_MAGIC: &[u8; 8] = b"GLIDGR01";
pub const WI_GRAM_HEADER_BYTES: usize = 16;
pub const WI_K: usize = 1024;
pub const WI_LAYERS: usize = 28;
pub const DEFAULT_BLOCK: usize = 128;
pub const DEFAULT_DAMP: f32 = 0.01;

#[cfg(target_os = "macos")]
#[link(name = "Accelerate", kind = "framework")]
extern "C" {
    fn cblas_ssyrk(
        layout: i32,
        uplo: i32,
        trans: i32,
        n: i32,
        k: i32,
        alpha: f32,
        x: *const f32,
        ldx: i32,
        beta: f32,
        gram: *mut f32,
        ldg: i32,
    );
}

/// Number of f32 entries in an upper-triangle `k x k` matrix.
pub const fn tri_len(k: usize) -> usize {
    k * (k + 1) / 2
}

/// Captured upper-triangle `X^T X` Gram matrices for `Wi` across all layers.
#[derive(Debug, Clone)]
pub struct WiGrams {
    pub layers: usize,
    pub k: usize,
    pub rows: Vec<u64>,
    /// Each element has length `tri_len(k)`, stored row-major upper triangle `r <= c`.
    pub upper: Vec<Vec<f32>>,
}

impl WiGrams {
    /// Expands one layer's packed upper triangle into a symmetric `k x k` row-major buffer.
    pub fn expand_layer(&self, layer: usize) -> Result<Vec<f32>, DecisionError> {
        if layer >= self.layers {
            return Err(err(format!("Wi Gram layer {layer} out of range (layers={})", self.layers)));
        }
        let k = self.k;
        let tri = &self.upper[layer];
        if tri.len() != tri_len(k) {
            return Err(err(format!("Wi Gram layer {layer} has invalid packed length {}", tri.len())));
        }
        let mut out = vec![0.0f32; k * k];
        let mut off = 0usize;
        for r in 0..k {
            for c in r..k {
                let v = tri[off];
                off += 1;
                out[r * k + c] = v;
                out[c * k + r] = v;
            }
        }
        Ok(out)
    }

    /// Encodes `WiGrams` into the versioned `GLIDGR01` packed upper-triangle binary format.
    pub fn encode(&self) -> Vec<u8> {
        let tri_bytes = tri_len(self.k) * 4;
        let mut out = Vec::with_capacity(WI_GRAM_HEADER_BYTES + self.layers * (8 + tri_bytes));
        out.extend_from_slice(WI_GRAM_MAGIC);
        out.extend_from_slice(&(self.layers as u32).to_le_bytes());
        out.extend_from_slice(&(self.k as u32).to_le_bytes());
        for l in 0..self.layers {
            out.extend_from_slice(&self.rows[l].to_le_bytes());
            for &v in &self.upper[l] {
                out.extend_from_slice(&v.to_le_bytes());
            }
        }
        out
    }

    /// Validates header, layer count, `k`, and exact payload length, then decodes `GLIDGR01`.
    pub fn decode(bytes: &[u8], expected_layers: usize, expected_k: usize) -> Result<Self, DecisionError> {
        if bytes.len() < WI_GRAM_HEADER_BYTES || &bytes[0..8] != WI_GRAM_MAGIC {
            return Err(err("invalid Wi Gram header magic or truncated file"));
        }
        let layers = u32::from_le_bytes(bytes[8..12].try_into().unwrap()) as usize;
        let k = u32::from_le_bytes(bytes[12..16].try_into().unwrap()) as usize;
        if layers != expected_layers || k != expected_k {
            return Err(err(format!("Wi Gram dimensions mismatch: got layers={layers} k={k}, expected layers={expected_layers} k={expected_k}")));
        }
        let tlen = tri_len(k);
        let per_layer = 8 + tlen * 4;
        let expected_len = WI_GRAM_HEADER_BYTES + layers * per_layer;
        if bytes.len() != expected_len {
            return Err(err(format!("Wi Gram payload size mismatch: got {}, expected {expected_len}", bytes.len())));
        }
        let mut rows = Vec::with_capacity(layers);
        let mut upper = Vec::with_capacity(layers);
        let mut off = WI_GRAM_HEADER_BYTES;
        for l in 0..layers {
            let r = u64::from_le_bytes(bytes[off..off + 8].try_into().unwrap());
            off += 8;
            let mut tri = Vec::with_capacity(tlen);
            for _ in 0..tlen {
                let v = f32::from_le_bytes(bytes[off..off + 4].try_into().unwrap());
                if !v.is_finite() {
                    return Err(err(format!("Wi Gram layer {l} contains non-finite value")));
                }
                tri.push(v);
                off += 4;
            }
            rows.push(r);
            upper.push(tri);
        }
        Ok(Self { layers, k, rows, upper })
    }
}

struct CaptureState {
    layers: usize,
    k: usize,
    rows: Vec<u64>,
    squares: Vec<Vec<f32>>,
}

static ON: AtomicBool = AtomicBool::new(false);
static STATE: Mutex<Option<CaptureState>> = Mutex::new(None);

/// Starts capturing smoothed `Wi` (`mat == 2`) GEMM-input Grams in memory.
pub fn start_capture(layers: usize, k: usize) {
    let mut guard = STATE.lock().unwrap_or_else(|e| e.into_inner());
    *guard = Some(CaptureState {
        layers,
        k,
        rows: vec![0; layers],
        squares: (0..layers).map(|_| Vec::new()).collect(),
    });
    ON.store(true, Relaxed);
}

/// Returns whether `Wi` Gram capture is currently active (single relaxed atomic load).
#[inline]
pub fn is_capturing() -> bool {
    ON.load(Relaxed)
}

/// Accumulates `X^T X` for `Wi` (`mat == 2`) into `layer`'s Gram matrix.
#[inline]
pub fn observe_wi(layer: usize, x: &[f32], k: usize) {
    if !ON.load(Relaxed) {
        return;
    }
    let mut guard = STATE.lock().unwrap_or_else(|e| e.into_inner());
    let Some(st) = guard.as_mut() else { return };
    if layer >= st.layers || k != st.k {
        return;
    }
    let rows = x.len() / k;
    if rows == 0 || rows * k != x.len() {
        return;
    }
    let gram = &mut st.squares[layer];
    if gram.is_empty() {
        gram.resize(k * k, 0.0);
    }
    accumulate_syrk(gram, x, rows, k);
    st.rows[layer] += rows as u64;
}

/// Stops capture, packs all upper triangles (56.1 MiB for 28x1024), and releases square buffers.
pub fn take_capture() -> Result<WiGrams, DecisionError> {
    ON.store(false, Relaxed);
    let mut guard = STATE.lock().unwrap_or_else(|e| e.into_inner());
    let st = guard.take().ok_or_else(|| err("Wi Gram capture was not started"))?;
    let tlen = tri_len(st.k);
    let mut upper = Vec::with_capacity(st.layers);
    for (l, sq) in st.squares.into_iter().enumerate() {
        if sq.len() != st.k * st.k || st.rows[l] == 0 {
            return Err(err(format!("Wi Gram capture missing observations for layer {l}")));
        }
        let mut tri = Vec::with_capacity(tlen);
        for r in 0..st.k {
            tri.extend_from_slice(&sq[r * st.k + r..r * st.k + st.k]);
        }
        upper.push(tri);
    }
    Ok(WiGrams { layers: st.layers, k: st.k, rows: st.rows, upper })
}

#[cfg(target_os = "macos")]
fn accumulate_syrk(gram: &mut [f32], x: &[f32], rows: usize, k: usize) {
    // CblasRowMajor=101, CblasUpper=121, CblasTrans=112
    unsafe {
        cblas_ssyrk(101, 121, 112, k as i32, rows as i32, 1.0, x.as_ptr(), k as i32, 1.0, gram.as_mut_ptr(), k as i32);
    }
}

#[cfg(not(target_os = "macos"))]
fn accumulate_syrk(gram: &mut [f32], x: &[f32], rows: usize, k: usize) {
    for row in x.chunks_exact(k) {
        for r in 0..k {
            let xr = row[r];
            if xr == 0.0 {
                continue;
            }
            let dst = &mut gram[r * k + r..r * k + k];
            for (d, &xc) in dst.iter_mut().zip(&row[r..]) {
                *d += xr * xc;
            }
        }
    }
}

/// Folds SmoothQuant factors, runs batched GPTQ, and packs `Wi` (`n x k`) with exact `colsums`.
#[allow(clippy::too_many_arguments)]
pub fn solve_and_pack_wi(
    w_fp16: &[f16],
    n: usize,
    k: usize,
    s_in: &[f32],
    rows_from: usize,
    s_rows: &[f32],
    gram_square: &[f32],
    block: usize,
    damp: f32,
    out: &mut [u8],
) -> Result<(), DecisionError> {
    let mut w = vec![0.0f32; n * k];
    for r in 0..n {
        let do_div = r >= rows_from;
        for c in 0..k {
            let mut v = w_fp16[r * k + c].to_f32() * s_in[c];
            if do_div {
                v /= s_rows[r - rows_from];
            }
            w[r * k + c] = v;
        }
    }
    let u = solver::hinv_chol(gram_square, k, damp)?;
    let (codes, scales) = solver::quantize_gptq(&w, n, k, &u, block);
    solver::pack_quantized(&codes, &scales, n, k, out)
}

fn err(msg: impl Into<String>) -> DecisionError {
    DecisionError::Runtime(msg.into())
}
