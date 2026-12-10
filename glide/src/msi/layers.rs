use half::f16;
use half::slice::HalfFloatSliceExt;
use rayon::prelude::*;

use super::speed_ops::{self, active_ops_kernel, HeadView, OpsKernel};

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

/// Same math as `layer_norm_no_bias_inplace`, reading `src` and writing `dst` (the same op
/// order, so FP16 weights give the same bits). The weight is f16 (FP16 path) or f32 (smoothed q8).
pub fn layer_norm_no_bias_into<W: Copy + Into<f32> + Sync>(src: &[f32], dst: &mut [f32], weight: &[W], hidden: usize, eps: f32) {
    src.par_chunks_exact(hidden).zip(dst.par_chunks_exact_mut(hidden)).for_each(|(row, out)| {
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
        for ((o, &v), &w) in out.iter_mut().zip(row.iter()).zip(weight.iter()) {
            *o = (v - mean) * inv_std * w.into();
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

/// `(cos, sin)` of `pos * inv_freq[d]` for every position up to the largest in `pos_ids`. The
/// angle is the same f32 product the per-token loop used, so RoPE gives the same bits, but each
/// (position, d) pair is computed once per forward instead of per token, head, Q/K and layer.
pub struct RopeTable {
    half_d: usize,
    cos_sin: Vec<(f32, f32)>,
}

impl RopeTable {
    pub fn new(pos_ids: &[i64], head_dim: usize, theta: f32) -> Self {
        let mut table = RopeTable { half_d: head_dim / 2, cos_sin: Vec::new() };
        table.rebuild(pos_ids, head_dim, theta);
        table
    }

    /// Refills this table for new position ids, reusing its storage: the same values as `new`.
    pub fn rebuild(&mut self, pos_ids: &[i64], head_dim: usize, theta: f32) {
        let half_d = head_dim / 2;
        let inv_freq: Vec<f32> =
            (0..half_d).map(|d| 1.0_f32 / theta.powf((2 * d) as f32 / head_dim as f32)).collect();
        let positions = pos_ids.iter().map(|&p| usize::try_from(p).expect("position ids are >= 0") + 1).max();
        let cos_sin = &mut self.cos_sin;
        cos_sin.clear();
        cos_sin.resize(positions.unwrap_or(0) * half_d, (0.0_f32, 0.0_f32));
        cos_sin.par_chunks_exact_mut(half_d.max(1)).enumerate().for_each(|(pos, row)| {
            for (cs, &f) in row.iter_mut().zip(&inv_freq) {
                let (sin, cos) = (pos as f32 * f).sin_cos();
                *cs = (cos, sin);
            }
        });
        self.half_d = half_d;
    }

    /// Heap bytes held by the table.
    pub fn bytes(&self) -> usize {
        self.cos_sin.capacity() * std::mem::size_of::<(f32, f32)>()
    }
}

/// Apply ModernBERT RoPE (`rotate_half`) in place to Q and K inside fused QKV `[batch*seq, 3*H]`,
/// with a table built from the same `pos_ids` and `head_dim`.
pub fn rope_qkv_with_table(
    qkv: &mut [f32],
    num_heads: usize,
    head_dim: usize,
    pos_ids: &[i64],
    table: &RopeTable,
) {
    let hidden = num_heads * head_dim;
    let half_d = head_dim / 2;
    assert_eq!(table.half_d, half_d, "the RoPE table was built for another head size");
    assert_eq!(qkv.len(), pos_ids.len() * 3 * hidden, "one position id per token");
    qkv.par_chunks_exact_mut(3 * hidden).zip(pos_ids.par_iter()).for_each(|(row, &pos)| {
        let cs = &table.cos_sin[pos as usize * half_d..(pos as usize + 1) * half_d];
        for head in row[..2 * hidden].chunks_exact_mut(head_dim) {
            let (x0s, x1s) = head.split_at_mut(half_d);
            for ((x0, x1), &(cos, sin)) in x0s.iter_mut().zip(x1s.iter_mut()).zip(cs) {
                let (a, b) = (*x0, *x1);
                *x0 = a * cos - b * sin;
                *x1 = b * cos + a * sin;
            }
        }
    });
}

/// Bidirectional multi-head attention with optional sliding window (`window_half = None` for global),
/// using the ops kernel this process picked (`LEKO_GLIDE_OPS`).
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
    let kernel = active_ops_kernel();
    attention_bidirectional_with(kernel, qkv, mask, batch, seq_len, num_heads, head_dim, window_half, out);
}

/// Attention with a given ops kernel. Work is split over (batch, head) pairs, staged head-major,
/// then copied back to token-major `[batch*seq, H]`. Each pair reuses one `scores` buffer, so
/// nothing is allocated per query row.
#[allow(clippy::too_many_arguments)]
pub fn attention_bidirectional_with(
    kernel: OpsKernel,
    qkv: &[f32],
    mask: &[i64],
    batch: usize,
    seq_len: usize,
    num_heads: usize,
    head_dim: usize,
    window_half: Option<usize>,
    out: &mut [f32],
) {
    let mut staged = vec![0.0_f32; batch * num_heads * seq_len * head_dim];
    let mut scores = vec![0.0_f32; batch * num_heads * speed_ops::head_scratch_len(seq_len)];
    let shape = AttnShape { batch, seq_len, num_heads, head_dim, window_half };
    attention_bidirectional_into(kernel, qkv, mask, shape, &mut staged, &mut scores, out);
}

/// The sizes of one attention call.
#[derive(Clone, Copy)]
pub struct AttnShape {
    pub batch: usize,
    pub seq_len: usize,
    pub num_heads: usize,
    pub head_dim: usize,
    pub window_half: Option<usize>,
}

/// `attention_bidirectional_with` into caller buffers, so nothing is allocated: `staged` holds
/// at least `batch * heads * seq_len * head_dim` values and `scores` at least
/// `batch * heads * head_scratch_len(seq_len)`. Both are fully rewritten before they are read.
pub fn attention_bidirectional_into(
    kernel: OpsKernel,
    qkv: &[f32],
    mask: &[i64],
    shape: AttnShape,
    staged: &mut [f32],
    scores: &mut [f32],
    out: &mut [f32],
) {
    let AttnShape { batch, seq_len, num_heads, head_dim, window_half } = shape;
    let hidden = num_heads * head_dim;
    let (pairs, per_pair) = (batch * num_heads, speed_ops::head_scratch_len(seq_len));
    assert_eq!(out.len(), batch * seq_len * hidden, "attention output shape");
    let staged = &mut staged[..pairs * seq_len * head_dim];
    let scores = &mut scores[..pairs * per_pair];
    staged.par_chunks_exact_mut(seq_len * head_dim).zip(scores.par_chunks_exact_mut(per_pair)).enumerate().for_each(
        |(bh, (o_bh, pair_scores))| {
            let (b, h) = (bh / num_heads, bh % num_heads);
            let b_qkv = &qkv[b * seq_len * 3 * hidden..(b + 1) * seq_len * 3 * hidden];
            let b_mask = &mask[b * seq_len..(b + 1) * seq_len];
            let view = HeadView::new(b_qkv, b_mask, num_heads, h, head_dim, window_half);
            // attend_head adds into a zeroed output, and padded query rows stay 0.
            o_bh.fill(0.0);
            speed_ops::attend_head(kernel, &view, o_bh, pair_scores);
        },
    );

    let staged = &*staged;
    out.par_chunks_exact_mut(hidden).enumerate().for_each(|(t, out_tok)| {
        let (b, i) = (t / seq_len, t % seq_len);
        for (h, o_head) in out_tok.chunks_exact_mut(head_dim).enumerate() {
            let src = ((b * num_heads + h) * seq_len + i) * head_dim;
            o_head.copy_from_slice(&staged[src..src + head_dim]);
        }
    });
}

/// Apply ModernBERT GeGLU: `act[d] = gelu(wi[d]) * wi[d + inter]` across `[rows, 2*inter]`, with the
/// one shared `erf` on every OS.
pub fn geglu_exact_into(wi_out: &[f32], inter: usize, act: &mut [f32]) {
    speed_ops::geglu_rows(active_ops_kernel(), wi_out, inter, act);
}
