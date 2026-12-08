use half::f16;
use half::slice::HalfFloatSliceExt;
use rayon::prelude::*;

#[cfg(target_os = "macos")]
#[link(name = "Accelerate", kind = "framework")]
extern "C" {
    fn cblas_sgemm(
        order: i32,
        trans_a: i32,
        trans_b: i32,
        m: i32,
        n: i32,
        k: i32,
        alpha: f32,
        a: *const f32,
        lda: i32,
        b: *const f32,
        ldb: i32,
        beta: f32,
        c: *mut f32,
        ldc: i32,
    );
}

#[cfg(unix)]
extern "C" {
    fn erff(x: f32) -> f32;
}

/// Apply LayerNorm without bias (`eps = 1e-5`) in-place across `[rows, hidden]`.
pub fn layer_norm_no_bias_inplace(x: &mut [f32], weight: &[f16], hidden: usize, eps: f32) {
    x.par_chunks_exact_mut(hidden).for_each(|row| {
        let mut sum = 0.0_f32;
        for &v in row.iter() {
            sum += v;
        }
        let mean = sum / (hidden as f32);
        let mut var_sum = 0.0_f32;
        for &v in row.iter() {
            let d = v - mean;
            var_sum += d * d;
        }
        let inv_std = 1.0_f32 / (var_sum / (hidden as f32) + eps).sqrt();
        for (v, &w) in row.iter_mut().zip(weight.iter()) {
            *v = (*v - mean) * inv_std * w.to_f32();
        }
    });
}

/// f32 values of B each worker converts per N-tile: 512 KB, small enough to stay in cache.
pub const GEMM_TILE_ELEMS: usize = 1 << 17;

/// Output pointer shared by the GEMM workers; each worker writes only its own columns of C.
#[derive(Clone, Copy)]
struct OutPtr(*mut f32);
unsafe impl Send for OutPtr {}
unsafe impl Sync for OutPtr {}

impl OutPtr {
    fn get(self) -> *mut f32 {
        self.0
    }
}

/// Compute `C[m, n] = A[m, k] @ B[n, k]^T` where `B` is stored row-major FP16.
/// B is split into N-tiles of about `GEMM_TILE_ELEMS` values. Each rayon worker owns one
/// tile-sized slot of `scratch_b` (so it holds at most workers x 512 KB), converts its tiles
/// there with NEON, and runs one `cblas_sgemm` per tile into columns `n0..n0 + nt` of C.
/// No full f32 copy of B is ever made.
pub fn gemm_nt_f16(
    m: usize,
    n: usize,
    k: usize,
    a: &[f32],
    b_f16: &[f16],
    scratch_b: &mut Vec<f32>,
    c: &mut [f32],
) {
    assert!(a.len() >= m * k && b_f16.len() >= n * k && c.len() >= m * n, "gemm_nt_f16 shape");
    if m == 0 || n == 0 || k == 0 {
        c[..m * n].fill(0.0);
        return;
    }
    #[cfg(not(target_os = "macos"))]
    if let Some(kernel) = super::gemm_blocked::active_microkernel() {
        super::gemm_blocked::gemm_blocked(kernel, m, n, k, a, b_f16, scratch_b, c);
        return;
    }
    let rows = (GEMM_TILE_ELEMS / k).clamp(1, n);
    let tiles = n.div_ceil(rows);
    let workers = rayon::current_num_threads().clamp(1, tiles);
    let slot = rows * k;
    if scratch_b.len() < workers * slot {
        scratch_b.resize(workers * slot, 0.0);
    }
    let out = OutPtr(c.as_mut_ptr());
    scratch_b[..workers * slot].par_chunks_mut(slot).enumerate().for_each(|(w, slot_buf)| {
        for t in (w..tiles).step_by(workers) {
            let n0 = t * rows;
            let nt = rows.min(n - n0);
            let tile = &mut slot_buf[..nt * k];
            b_f16[n0 * k..(n0 + nt) * k].convert_to_f32_slice(tile);
            // SAFETY: tiles cover disjoint column ranges of C, and C holds at least m * n values.
            unsafe { gemm_tile(m, nt, k, a, tile, out.get().add(n0), n) };
        }
    });
}

/// One tile: `C[:, n0..n0 + nt] = A @ tile^T`, with `c` at column n0 and row stride `ldc`.
unsafe fn gemm_tile(m: usize, nt: usize, k: usize, a: &[f32], tile: &[f32], c: *mut f32, ldc: usize) {
    #[cfg(target_os = "macos")]
    unsafe {
        // CblasRowMajor=101, CblasNoTrans=111, CblasTrans=112.
        cblas_sgemm(
            101,
            111,
            112,
            m as i32,
            nt as i32,
            k as i32,
            1.0,
            a.as_ptr(),
            k as i32,
            tile.as_ptr(),
            k as i32,
            0.0,
            c,
            ldc as i32,
        );
    }

    #[cfg(not(target_os = "macos"))]
    for row in 0..m {
        let a_row = &a[row * k..(row + 1) * k];
        for col in 0..nt {
            let b_row = &tile[col * k..(col + 1) * k];
            let acc: f32 = a_row.iter().zip(b_row).fold(0.0, |s, (x, y)| s + x * y);
            unsafe { *c.add(row * ldc + col) = acc };
        }
    }
}

/// Apply ModernBERT RoPE (`rotate_half`) in-place to Q and K inside fused QKV `[batch*seq, 3*H]`.
pub fn rope_qkv_inplace(
    qkv: &mut [f32],
    batch: usize,
    seq_len: usize,
    num_heads: usize,
    head_dim: usize,
    pos_ids: &[i64],
    theta: f32,
) {
    let hidden = num_heads * head_dim;
    let half_d = head_dim / 2;
    let mut inv_freq = Vec::with_capacity(half_d);
    for d in 0..half_d {
        inv_freq.push(1.0_f32 / theta.powf((2 * d) as f32 / head_dim as f32));
    }

    qkv.par_chunks_exact_mut(3 * hidden)
        .enumerate()
        .for_each(|(tok_idx, row)| {
            let pos = pos_ids[tok_idx] as f32;
            debug_assert!(tok_idx < batch * seq_len);
            for offset in [0usize, hidden] {
                let q_or_k = &mut row[offset..offset + hidden];
                for h in 0..num_heads {
                    let head = &mut q_or_k[h * head_dim..(h + 1) * head_dim];
                    for d in 0..half_d {
                        let angle = pos * inv_freq[d];
                        let (sin, cos) = angle.sin_cos();
                        let x0 = head[d];
                        let x1 = head[d + half_d];
                        head[d] = x0 * cos - x1 * sin;
                        head[d + half_d] = x1 * cos + x0 * sin;
                    }
                }
            }
        });
}

/// Bidirectional multi-head attention with optional sliding window (`window_half = None` for global).
/// Work is split over (batch, head) pairs. Each pair keeps the same loop order as the old
/// batch-only split, so the output is bit-identical; heads are staged head-major, then copied
/// back to token-major `[batch*seq, H]`.
pub fn attention_bidirectional(
    qkv: &[f32],
    mask: &[i64],
    batch: usize,
    seq_len: usize,
    num_heads: usize,
    head_dim: usize,
    window_half: Option<usize>,
    out: &mut [f32],
) {
    let hidden = num_heads * head_dim;
    let scale = 1.0_f32 / (head_dim as f32).sqrt();
    debug_assert_eq!(out.len(), batch * seq_len * hidden);

    let mut staged = vec![0.0_f32; batch * num_heads * seq_len * head_dim];
    staged
        .par_chunks_exact_mut(seq_len * head_dim)
        .enumerate()
        .for_each(|(bh, o_bh)| {
            let (b, h) = (bh / num_heads, bh % num_heads);
            let b_qkv = &qkv[b * seq_len * 3 * hidden..(b + 1) * seq_len * 3 * hidden];
            let b_mask = &mask[b * seq_len..(b + 1) * seq_len];
            let mut scores = vec![0.0_f32; seq_len];

            for i in 0..seq_len {
                if b_mask[i] == 0 {
                    continue; // padded query: its output stays 0.0
                }
                let (j_start, j_end) = match window_half {
                    Some(hw) => (i.saturating_sub(hw), (i + hw + 1).min(seq_len)),
                    None => (0, seq_len),
                };
                let q_vec = &b_qkv[i * 3 * hidden + h * head_dim..i * 3 * hidden + (h + 1) * head_dim];
                let mut max_s = f32::NEG_INFINITY;
                for j in j_start..j_end {
                    if b_mask[j] == 0 {
                        scores[j] = f32::NEG_INFINITY;
                        continue;
                    }
                    let k_base = j * 3 * hidden + hidden + h * head_dim;
                    let k_vec = &b_qkv[k_base..k_base + head_dim];
                    let mut dot = 0.0_f32;
                    for d in 0..head_dim {
                        dot += q_vec[d] * k_vec[d];
                    }
                    let s = dot * scale;
                    scores[j] = s;
                    if s > max_s {
                        max_s = s;
                    }
                }

                let mut sum_exp = 0.0_f32;
                for j in j_start..j_end {
                    if b_mask[j] == 0 {
                        scores[j] = 0.0;
                    } else {
                        let e = (scores[j] - max_s).exp();
                        scores[j] = e;
                        sum_exp += e;
                    }
                }
                let inv_sum = if sum_exp > 0.0 { 1.0 / sum_exp } else { 0.0 };

                let o_head = &mut o_bh[i * head_dim..(i + 1) * head_dim];
                for j in j_start..j_end {
                    let w = scores[j] * inv_sum;
                    if w == 0.0 {
                        continue;
                    }
                    let v_base = j * 3 * hidden + 2 * hidden + h * head_dim;
                    let v_vec = &b_qkv[v_base..v_base + head_dim];
                    for d in 0..head_dim {
                        o_head[d] += w * v_vec[d];
                    }
                }
            }
        });

    out.par_chunks_exact_mut(hidden).enumerate().for_each(|(t, out_tok)| {
        let (b, i) = (t / seq_len, t % seq_len);
        for (h, o_head) in out_tok.chunks_exact_mut(head_dim).enumerate() {
            let src = ((b * num_heads + h) * seq_len + i) * head_dim;
            o_head.copy_from_slice(&staged[src..src + head_dim]);
        }
    });
}

#[inline]
fn gelu_exact(x: f32) -> f32 {
    const INV_SQRT_2: f32 = std::f32::consts::FRAC_1_SQRT_2;
    #[cfg(unix)]
    let erf_val = unsafe { erff(x * INV_SQRT_2) };
    #[cfg(not(unix))]
    let erf_val = {
        let t = 1.0 / (1.0 + 0.3275911 * (x * INV_SQRT_2).abs());
        let poly = t * (0.254829592 + t * (-0.284496736 + t * (1.421413741 + t * (-1.453152027 + t * 1.061405429))));
        let y = 1.0 - poly * (-(x * INV_SQRT_2) * (x * INV_SQRT_2)).exp();
        if x >= 0.0 { y } else { -y }
    };
    0.5 * x * (1.0 + erf_val)
}

/// Apply ModernBERT GeGLU: `act[d] = gelu(wi[d]) * wi[d + inter]` across `[rows, 2*inter]`.
pub fn geglu_exact_into(wi_out: &[f32], inter: usize, act: &mut [f32]) {
    wi_out
        .par_chunks_exact(2 * inter)
        .zip(act.par_chunks_exact_mut(inter))
        .for_each(|(src, dst)| {
            let (gate, up) = src.split_at(inter);
            for d in 0..inter {
                dst[d] = gelu_exact(gate[d]) * up[d];
            }
        });
}
