//! Packing into the panel layouts the 6x16 microkernels read.
//!
//! A block of A becomes MR=6 wide panels laid out `[tile][p][MR]`. A block of FP16 B becomes
//! NR=16 wide `f32` panels laid out `[panel][p][NR]`. Rows past the end of the matrix are
//! written as +0.0, so the microkernel never needs a bounds branch and old scratch data never
//! reaches the output. Every read of A and B goes through a checked slice.

use half::f16;

use super::{MR, NR};

/// Pack rows `i0..i0 + mc` and columns `p0..p0 + kc` of row-major `a` (row length `k`).
pub(super) fn pack_a(a: &[f32], k: usize, i0: usize, mc: usize, p0: usize, kc: usize, dst: &mut [f32]) {
    let tiles = mc.div_ceil(MR);
    for (t, panel) in dst[..tiles * MR * kc].chunks_exact_mut(MR * kc).enumerate() {
        let live = MR.min(mc - t * MR);
        for r in 0..MR {
            if r < live {
                let row = i0 + t * MR + r;
                let src = &a[row * k + p0..row * k + p0 + kc];
                for (slot, &v) in panel[r..].iter_mut().step_by(MR).zip(src) {
                    *slot = v;
                }
            } else {
                panel[r..].iter_mut().step_by(MR).for_each(|slot| *slot = 0.0);
            }
        }
    }
}

/// Pack rows `n0..n0 + nc` and columns `p0..p0 + kc` of row-major FP16 `b` with the `half`
/// crate conversion. This is the reference the F16C packing must match bit for bit.
pub(super) fn pack_b_software(
    b: &[f16],
    k: usize,
    n0: usize,
    nc: usize,
    p0: usize,
    kc: usize,
    dst: &mut [f32],
) {
    let panels = nc.div_ceil(NR);
    for (jr, panel) in dst[..panels * NR * kc].chunks_exact_mut(NR * kc).enumerate() {
        let live = NR.min(nc - jr * NR);
        for j in 0..NR {
            if j < live {
                let row = n0 + jr * NR + j;
                let src = &b[row * k + p0..row * k + p0 + kc];
                for (slot, v) in panel[j..].iter_mut().step_by(NR).zip(src) {
                    *slot = v.to_f32();
                }
            } else {
                panel[j..].iter_mut().step_by(NR).for_each(|slot| *slot = 0.0);
            }
        }
    }
}

#[cfg(target_arch = "x86_64")]
pub(super) use f16c::pack_b_f16c;

#[cfg(target_arch = "x86_64")]
mod f16c {
    use std::arch::x86_64::*;

    use half::f16;

    use super::NR;

    /// Same result as `pack_b_software`, converting 8 FP16 values at a time with
    /// `_mm256_cvtph_ps` and turning each 8x8 block from row order to panel order in registers.
    ///
    /// # Safety
    /// The CPU must support AVX2 and F16C. `p0 + kc <= k`, `(n0 + nc) * k <= b.len()` and
    /// `dst.len() >= ceil(nc / 16) * 16 * kc` must hold (the slices also check this).
    #[target_feature(enable = "avx2,f16c")]
    pub unsafe fn pack_b_f16c(b: &[f16], k: usize, n0: usize, nc: usize, p0: usize, kc: usize, dst: &mut [f32]) {
        let panels = nc.div_ceil(NR);
        let full = kc / 8 * 8;
        for (jr, panel) in dst[..panels * NR * kc].chunks_exact_mut(NR * kc).enumerate() {
            let live = NR.min(nc - jr * NR);
            let row = |j: usize| {
                let r = n0 + jr * NR + j;
                &b[r * k + p0..r * k + p0 + kc]
            };
            for half_panel in 0..2 {
                let first = half_panel * 8;
                let rows_here = live.saturating_sub(first).min(8);
                for p in (0..full).step_by(8) {
                    let mut v = [_mm256_setzero_ps(); 8];
                    for (i, slot) in v.iter_mut().enumerate().take(rows_here) {
                        let src = &row(first + i)[p..p + 8];
                        // SAFETY: `src` is a checked slice of exactly 8 FP16 values (16 bytes).
                        *slot = unsafe { _mm256_cvtph_ps(_mm_loadu_si128(src.as_ptr().cast())) };
                    }
                    // SAFETY: AVX is part of AVX2, which the caller guarantees.
                    let cols = unsafe { transpose_8x8(v) };
                    for (q, col) in cols.iter().enumerate() {
                        let out = &mut panel[(p + q) * NR + first..(p + q) * NR + first + 8];
                        // SAFETY: `out` is a checked slice of exactly 8 values.
                        unsafe { _mm256_storeu_ps(out.as_mut_ptr(), *col) };
                    }
                }
                if full < kc {
                    let rem = kc - full;
                    let mut v = [_mm256_setzero_ps(); 8];
                    for (i, slot) in v.iter_mut().enumerate().take(rows_here) {
                        let mut tail = [f16::ZERO; 8];
                        tail[..rem].copy_from_slice(&row(first + i)[full..kc]);
                        // SAFETY: `tail` holds exactly 8 FP16 values on the stack.
                        *slot = unsafe { _mm256_cvtph_ps(_mm_loadu_si128(tail.as_ptr().cast())) };
                    }
                    // SAFETY: AVX is part of AVX2, which the caller guarantees.
                    let cols = unsafe { transpose_8x8(v) };
                    for (q, col) in cols.iter().enumerate().take(rem) {
                        let out = &mut panel[(full + q) * NR + first..(full + q) * NR + first + 8];
                        // SAFETY: `out` is a checked slice of exactly 8 values.
                        unsafe { _mm256_storeu_ps(out.as_mut_ptr(), *col) };
                    }
                }
            }
        }
    }

    /// Rows `r[i] = [x(i, 0) .. x(i, 7)]` in, columns `c[q] = [x(0, q) .. x(7, q)]` out.
    ///
    /// # Safety
    /// The CPU must support AVX.
    #[inline]
    #[target_feature(enable = "avx")]
    unsafe fn transpose_8x8(r: [__m256; 8]) -> [__m256; 8] {
        let t0 = _mm256_unpacklo_ps(r[0], r[1]);
        let t1 = _mm256_unpackhi_ps(r[0], r[1]);
        let t2 = _mm256_unpacklo_ps(r[2], r[3]);
        let t3 = _mm256_unpackhi_ps(r[2], r[3]);
        let t4 = _mm256_unpacklo_ps(r[4], r[5]);
        let t5 = _mm256_unpackhi_ps(r[4], r[5]);
        let t6 = _mm256_unpacklo_ps(r[6], r[7]);
        let t7 = _mm256_unpackhi_ps(r[6], r[7]);
        let u0 = _mm256_shuffle_ps::<0x44>(t0, t2);
        let u1 = _mm256_shuffle_ps::<0xEE>(t0, t2);
        let u2 = _mm256_shuffle_ps::<0x44>(t1, t3);
        let u3 = _mm256_shuffle_ps::<0xEE>(t1, t3);
        let u4 = _mm256_shuffle_ps::<0x44>(t4, t6);
        let u5 = _mm256_shuffle_ps::<0xEE>(t4, t6);
        let u6 = _mm256_shuffle_ps::<0x44>(t5, t7);
        let u7 = _mm256_shuffle_ps::<0xEE>(t5, t7);
        [
            _mm256_permute2f128_ps::<0x20>(u0, u4),
            _mm256_permute2f128_ps::<0x20>(u1, u5),
            _mm256_permute2f128_ps::<0x20>(u2, u6),
            _mm256_permute2f128_ps::<0x20>(u3, u7),
            _mm256_permute2f128_ps::<0x31>(u0, u4),
            _mm256_permute2f128_ps::<0x31>(u1, u5),
            _mm256_permute2f128_ps::<0x31>(u2, u6),
            _mm256_permute2f128_ps::<0x31>(u3, u7),
        ]
    }
}
