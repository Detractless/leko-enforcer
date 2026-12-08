//! AVX2 + FMA 6x16 microkernel: 12 YMM sums (6 rows x 2 halves of 16 columns), 2 YMM for the
//! B values of one K step and a broadcast of each A value, so nothing spills. The kernel value
//! is only made after the CPU reports AVX2, FMA and F16C, so its `#[target_feature]` code can
//! never run on a CPU that lacks them.

use std::arch::x86_64::*;

use super::{panel_packing, Microkernel};

/// The AVX2 kernel, or `None` when the running CPU lacks AVX2, FMA or F16C.
pub(super) fn kernel() -> Option<Microkernel> {
    let ok = is_x86_feature_detected!("avx2") && is_x86_feature_detected!("fma") && is_x86_feature_detected!("f16c");
    ok.then_some(Microkernel { name: "avx2_fma_f16c", pack_b: panel_packing::pack_b_f16c, tile: tile_6x16 })
}

/// One 6x16 tile: `C = A_panel @ B_panel` (or `C +=` when `accumulate`), each cell summed with
/// one FMA per K step in K order.
///
/// # Safety
/// The CPU must support AVX2 and FMA. `a` must hold `kc * 6` values, `b` must hold `kc * 16`
/// values, and `c` must have 6 rows of 16 writable values, `ldc` apart. No alignment is needed.
#[target_feature(enable = "avx2,fma")]
unsafe fn tile_6x16(kc: usize, a: *const f32, b: *const f32, c: *mut f32, ldc: usize, accumulate: bool) {
    // SAFETY: every pointer stays inside the ranges the caller guarantees above.
    unsafe {
        let row = |r: usize| c.add(r * ldc);
        let (mut c00, mut c01, mut c10, mut c11, mut c20, mut c21);
        let (mut c30, mut c31, mut c40, mut c41, mut c50, mut c51);
        if accumulate {
            (c00, c01) = (_mm256_loadu_ps(row(0)), _mm256_loadu_ps(row(0).add(8)));
            (c10, c11) = (_mm256_loadu_ps(row(1)), _mm256_loadu_ps(row(1).add(8)));
            (c20, c21) = (_mm256_loadu_ps(row(2)), _mm256_loadu_ps(row(2).add(8)));
            (c30, c31) = (_mm256_loadu_ps(row(3)), _mm256_loadu_ps(row(3).add(8)));
            (c40, c41) = (_mm256_loadu_ps(row(4)), _mm256_loadu_ps(row(4).add(8)));
            (c50, c51) = (_mm256_loadu_ps(row(5)), _mm256_loadu_ps(row(5).add(8)));
        } else {
            let z = _mm256_setzero_ps();
            (c00, c01, c10, c11, c20, c21) = (z, z, z, z, z, z);
            (c30, c31, c40, c41, c50, c51) = (z, z, z, z, z, z);
        }
        let (mut ap, mut bp) = (a, b);
        for _ in 0..kc {
            let b0 = _mm256_loadu_ps(bp);
            let b1 = _mm256_loadu_ps(bp.add(8));
            let x = _mm256_broadcast_ss(&*ap);
            c00 = _mm256_fmadd_ps(x, b0, c00);
            c01 = _mm256_fmadd_ps(x, b1, c01);
            let x = _mm256_broadcast_ss(&*ap.add(1));
            c10 = _mm256_fmadd_ps(x, b0, c10);
            c11 = _mm256_fmadd_ps(x, b1, c11);
            let x = _mm256_broadcast_ss(&*ap.add(2));
            c20 = _mm256_fmadd_ps(x, b0, c20);
            c21 = _mm256_fmadd_ps(x, b1, c21);
            let x = _mm256_broadcast_ss(&*ap.add(3));
            c30 = _mm256_fmadd_ps(x, b0, c30);
            c31 = _mm256_fmadd_ps(x, b1, c31);
            let x = _mm256_broadcast_ss(&*ap.add(4));
            c40 = _mm256_fmadd_ps(x, b0, c40);
            c41 = _mm256_fmadd_ps(x, b1, c41);
            let x = _mm256_broadcast_ss(&*ap.add(5));
            c50 = _mm256_fmadd_ps(x, b0, c50);
            c51 = _mm256_fmadd_ps(x, b1, c51);
            ap = ap.add(6);
            bp = bp.add(16);
        }
        _mm256_storeu_ps(row(0), c00);
        _mm256_storeu_ps(row(0).add(8), c01);
        _mm256_storeu_ps(row(1), c10);
        _mm256_storeu_ps(row(1).add(8), c11);
        _mm256_storeu_ps(row(2), c20);
        _mm256_storeu_ps(row(2).add(8), c21);
        _mm256_storeu_ps(row(3), c30);
        _mm256_storeu_ps(row(3).add(8), c31);
        _mm256_storeu_ps(row(4), c40);
        _mm256_storeu_ps(row(4).add(8), c41);
        _mm256_storeu_ps(row(5), c50);
        _mm256_storeu_ps(row(5).add(8), c51);
    }
}
