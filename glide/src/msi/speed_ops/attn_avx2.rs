//! AVX2 + FMA attention for one (batch, head) pair. These functions are only reached through
//! `OpsKernel::Avx2Fma`, after `mod.rs` checked that the CPU reports AVX2 and FMA, so their
//! `#[target_feature]` code never runs on a CPU without them.
//!
//! QK runs 4 keys at a time (4 sums share each Q load), softmax runs the shared exp polynomial
//! 8 lanes wide with FMA, and PV keeps a 64-wide output row in 8 YMM sums. Other head sizes
//! take a plain loop over 8-wide chunks plus a scalar tail.

use std::arch::x86_64::*;

use super::exp_erf_poly::{EXP_HI, EXP_LO, EXP_POLY, LN2_HI, LN2_LO, LOG2E, ROUND_MAGIC, ROUND_MAGIC_BITS};
use super::HeadView;

/// # Safety
/// The CPU must support AVX2 and FMA. `out` is `[seq_len, head_dim]` and zeroed, and `scores`
/// holds at least `seq_len` values (checked by the caller).
#[target_feature(enable = "avx2,fma")]
pub(super) unsafe fn attend_head(view: &HeadView, out: &mut [f32], scores: &mut [f32]) {
    assert!(scores.len() >= view.seq_len() && out.len() == view.seq_len() * view.head_dim);
    // SAFETY: the CPU has AVX2 and FMA (caller), and every store below is inside `scores`
    // (j + 4 <= j1 <= seq_len) or inside one `head_dim` row of `out`.
    unsafe {
        let scale4 = _mm_set1_ps(view.scale);
        for (i, o_row) in out.chunks_exact_mut(view.head_dim).enumerate() {
            if view.mask[i] == 0 {
                continue;
            }
            let (j0, j1) = view.key_range(i);
            let q = view.q(i);
            let mut j = j0;
            while j + 4 <= j1 {
                let dots = dot4(q, [view.k(j), view.k(j + 1), view.k(j + 2), view.k(j + 3)]);
                _mm_storeu_ps(scores.as_mut_ptr().add(j), _mm_mul_ps(dots, scale4));
                j += 4;
            }
            for jt in j..j1 {
                scores[jt] = dot1(q, view.k(jt)) * view.scale;
            }
            let mut max_s = f32::NEG_INFINITY;
            for jm in j0..j1 {
                if view.mask[jm] == 0 {
                    scores[jm] = f32::NEG_INFINITY;
                } else {
                    max_s = max_s.max(scores[jm]);
                }
            }
            let row = &mut scores[j0..j1];
            // Key i is never padded here, so the row maximum gives exp(0) = 1 and the sum is >= 1.
            let inv_sum = 1.0 / exp_shift_sum(row, max_s);
            if view.head_dim == 64 {
                pv_64(view, j0, row, inv_sum, o_row);
            } else {
                pv_any(view, j0, row, inv_sum, o_row);
            }
        }
    }
}

/// Sum of the 8 lanes of `v`.
#[target_feature(enable = "avx2,fma")]
fn hsum8(v: __m256) -> f32 {
    let s = _mm_add_ps(_mm256_castps256_ps128(v), _mm256_extractf128_ps::<1>(v));
    let s = _mm_add_ps(s, _mm_movehl_ps(s, s));
    _mm_cvtss_f32(_mm_add_ss(s, _mm_shuffle_ps::<1>(s, s)))
}

/// Four dot products `q . k[n]` as the 4 lanes of one register.
#[target_feature(enable = "avx2,fma")]
unsafe fn dot4(q: &[f32], k: [&[f32]; 4]) -> __m128 {
    let n = q.len();
    assert!(k.iter().all(|kk| kk.len() == n));
    let full = n / 8 * 8;
    // SAFETY: every load reads 8 values starting below `full <= n`, inside each slice.
    unsafe {
        let mut acc = [_mm256_setzero_ps(); 4];
        let mut d = 0;
        while d < full {
            let qv = _mm256_loadu_ps(q.as_ptr().add(d));
            for (a, kk) in acc.iter_mut().zip(&k) {
                *a = _mm256_fmadd_ps(qv, _mm256_loadu_ps(kk.as_ptr().add(d)), *a);
            }
            d += 8;
        }
        // Lane-wise: [k0 sum, k1 sum, k2 sum, k3 sum] from the low and high halves.
        let t0 = _mm256_hadd_ps(acc[0], acc[1]);
        let t1 = _mm256_hadd_ps(acc[2], acc[3]);
        let t2 = _mm256_hadd_ps(t0, t1);
        let mut sums = _mm_add_ps(_mm256_castps256_ps128(t2), _mm256_extractf128_ps::<1>(t2));
        if full < n {
            let mut tail = [0.0_f32; 4];
            for (t, kk) in tail.iter_mut().zip(&k) {
                for dd in full..n {
                    *t += q[dd] * kk[dd];
                }
            }
            sums = _mm_add_ps(sums, _mm_loadu_ps(tail.as_ptr()));
        }
        sums
    }
}

/// One dot product `q . k`.
#[target_feature(enable = "avx2,fma")]
unsafe fn dot1(q: &[f32], k: &[f32]) -> f32 {
    let n = q.len();
    assert_eq!(k.len(), n);
    let full = n / 8 * 8;
    // SAFETY: every load reads 8 values starting below `full <= n`, inside both slices.
    unsafe {
        let mut acc = _mm256_setzero_ps();
        let mut d = 0;
        while d < full {
            acc = _mm256_fmadd_ps(_mm256_loadu_ps(q.as_ptr().add(d)), _mm256_loadu_ps(k.as_ptr().add(d)), acc);
            d += 8;
        }
        let mut sum = hsum8(acc);
        for dd in full..n {
            sum += q[dd] * k[dd];
        }
        sum
    }
}

/// The shared exp polynomial on 8 lanes with FMA. Lanes below -88 give exactly 0.
#[target_feature(enable = "avx2,fma")]
fn exp8(x: __m256) -> __m256 {
    let xc = _mm256_min_ps(_mm256_max_ps(x, _mm256_set1_ps(EXP_LO)), _mm256_set1_ps(EXP_HI));
    let t = _mm256_fmadd_ps(xc, _mm256_set1_ps(LOG2E), _mm256_set1_ps(ROUND_MAGIC));
    let n = _mm256_sub_ps(t, _mm256_set1_ps(ROUND_MAGIC));
    let r = _mm256_fnmadd_ps(n, _mm256_set1_ps(LN2_HI), xc);
    let r = _mm256_fnmadd_ps(n, _mm256_set1_ps(LN2_LO), r);
    let mut p = _mm256_set1_ps(EXP_POLY[0]);
    for c in &EXP_POLY[1..] {
        p = _mm256_fmadd_ps(p, r, _mm256_set1_ps(*c));
    }
    let y = _mm256_add_ps(_mm256_fmadd_ps(p, _mm256_mul_ps(r, r), r), _mm256_set1_ps(1.0));
    let n_int = _mm256_sub_epi32(_mm256_castps_si256(t), _mm256_set1_epi32(ROUND_MAGIC_BITS));
    let pow2 = _mm256_castsi256_ps(_mm256_slli_epi32::<23>(_mm256_add_epi32(n_int, _mm256_set1_epi32(127))));
    let below = _mm256_cmp_ps::<_CMP_LT_OQ>(x, _mm256_set1_ps(EXP_LO));
    _mm256_andnot_ps(below, _mm256_mul_ps(y, pow2))
}

/// Replaces each `x` with `exp(x - shift)` and returns their sum. The tail is run through a
/// `-inf`-padded block so every value uses the same 8-lane code.
#[target_feature(enable = "avx2,fma")]
unsafe fn exp_shift_sum(xs: &mut [f32], shift: f32) -> f32 {
    let n = xs.len();
    let full = n / 8 * 8;
    // SAFETY: every load and store covers 8 values starting below `full <= n`.
    unsafe {
        let sh = _mm256_set1_ps(shift);
        let p = xs.as_mut_ptr();
        let mut acc = _mm256_setzero_ps();
        let mut j = 0;
        while j < full {
            let e = exp8(_mm256_sub_ps(_mm256_loadu_ps(p.add(j)), sh));
            _mm256_storeu_ps(p.add(j), e);
            acc = _mm256_add_ps(acc, e);
            j += 8;
        }
        if full < n {
            let mut block = [f32::NEG_INFINITY; 8];
            block[..n - full].copy_from_slice(&xs[full..]);
            let e = exp8(_mm256_sub_ps(_mm256_loadu_ps(block.as_ptr()), sh));
            _mm256_storeu_ps(block.as_mut_ptr(), e);
            xs[full..].copy_from_slice(&block[..n - full]);
            acc = _mm256_add_ps(acc, e);
        }
        hsum8(acc)
    }
}

/// The shared exp over a slice with the 8-lane FMA code (for the error-bound tests).
///
/// # Safety
/// The CPU must support AVX2 and FMA.
#[target_feature(enable = "avx2,fma")]
pub(super) unsafe fn exp_slice(xs: &mut [f32]) {
    // SAFETY: the CPU has AVX2 and FMA (caller); a shift of 0 leaves the inputs as they are.
    unsafe {
        exp_shift_sum(xs, 0.0);
    }
}

/// PV for head_dim 64: 8 YMM sums for the whole output row, one FMA per 8 values per key.
#[target_feature(enable = "avx2,fma")]
unsafe fn pv_64(view: &HeadView, j0: usize, weights: &[f32], inv_sum: f32, o_row: &mut [f32]) {
    assert_eq!(o_row.len(), 64);
    // SAFETY: every V row and `o_row` hold exactly 64 values; loads and stores stay inside.
    unsafe {
        let mut acc = [_mm256_setzero_ps(); 8];
        for (jj, &e) in weights.iter().enumerate() {
            if e == 0.0 {
                continue;
            }
            let w = _mm256_set1_ps(e * inv_sum);
            let v = view.v(j0 + jj).as_ptr();
            for (c, a) in acc.iter_mut().enumerate() {
                *a = _mm256_fmadd_ps(w, _mm256_loadu_ps(v.add(8 * c)), *a);
            }
        }
        for (c, a) in acc.iter().enumerate() {
            let o = o_row.as_mut_ptr().add(8 * c);
            _mm256_storeu_ps(o, _mm256_add_ps(_mm256_loadu_ps(o), *a));
        }
    }
}

/// PV for any head size: 8-wide FMA into the output row in memory, then a scalar tail.
#[target_feature(enable = "avx2,fma")]
unsafe fn pv_any(view: &HeadView, j0: usize, weights: &[f32], inv_sum: f32, o_row: &mut [f32]) {
    let n = o_row.len();
    let full = n / 8 * 8;
    // SAFETY: every V row and `o_row` hold `n` values; vector loads and stores start below `full`.
    unsafe {
        for (jj, &e) in weights.iter().enumerate() {
            if e == 0.0 {
                continue;
            }
            let w = e * inv_sum;
            let wv = _mm256_set1_ps(w);
            let v = view.v(j0 + jj);
            let mut d = 0;
            while d < full {
                let o = o_row.as_mut_ptr().add(d);
                _mm256_storeu_ps(o, _mm256_fmadd_ps(wv, _mm256_loadu_ps(v.as_ptr().add(d)), _mm256_loadu_ps(o)));
                d += 8;
            }
            for dd in full..n {
                o_row[dd] += w * v[dd];
            }
        }
    }
}
