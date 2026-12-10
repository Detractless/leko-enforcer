// The same tile loop as gemm.rs on 8 lanes: one ymm per 8-column panel of b, chosen once at first use. Sums keep the k order of
// the 4-lane path, one sum per output. The default build multiplies then adds, so every bit is the 4-lane path's; the `fma` build
// fuses the two (one rounding where there were two), which is all that moves bits there.
#![allow(clippy::needless_range_loop)]

use core::arch::x86_64::*;
use std::sync::atomic::{AtomicU8, Ordering};

use super::{Out, Row, Source, NO_ROW, PANEL, SEGS};
use crate::simd::FUSED;

#[cfg(test)]
mod tests;

static STATE: AtomicU8 = AtomicU8::new(0);

pub fn available() -> bool {
    match STATE.load(Ordering::Relaxed) {
        0 => {
            let yes = detect();
            STATE.store(1 + yes as u8, Ordering::Relaxed);
            yes
        }
        s => s == 2,
    }
}

#[allow(unexpected_cfgs)]
fn detect() -> bool {
    if is_x86_feature_detected!("avx2") && is_x86_feature_detected!("fma") {
        return true;
    }
    // tests (and lab builds with --cfg alkove_cpuid_avx2) only: Rosetta runs AVX2 when asked to, but never sets OSXSAVE, so the
    // std check says no; read the cpuid bits
    #[cfg(any(test, alkove_cpuid_avx2))]
    {
        let leaf1 = __cpuid(1);
        let leaf7 = if __cpuid(0).eax >= 7 { __cpuid_count(7, 0) } else { leaf1 };
        return leaf1.ecx >> 28 & 1 == 1 && leaf1.ecx >> 12 & 1 == 1 && leaf7.ebx >> 5 & 1 == 1;
    }
    #[cfg(not(any(test, alkove_cpuid_avx2)))]
    false
}

// the one place the rounding is decided: a product then an add (the bits of the 4-lane path), or the two fused in the `fma` build
#[target_feature(enable = "avx2,fma")]
#[inline]
unsafe fn madd(a: __m256, b: __m256, c: __m256) -> __m256 {
    if FUSED {
        _mm256_fmadd_ps(a, b, c)
    } else {
        _mm256_add_ps(_mm256_mul_ps(a, b), c)
    }
}

// R rows by P panels, one ymm accumulator each
#[target_feature(enable = "avx2,fma")]
#[inline]
unsafe fn tile<const R: usize, const P: usize>(k: usize, rows: &[Row; R], b: [*const f32; P], acc: &mut [[__m256; P]; R]) {
    for kk in 0..k {
        let mut bv = [_mm256_setzero_ps(); P];
        for p in 0..P {
            bv[p] = _mm256_loadu_ps(b[p].add(kk * PANEL));
        }
        for r in 0..R {
            let a = _mm256_broadcast_ss(&*rows[r].p.offset(kk as isize * rows[r].s));
            for p in 0..P {
                acc[r][p] = madd(a, bv[p], acc[r][p]);
            }
        }
    }
}

#[target_feature(enable = "avx2,fma")]
#[inline]
unsafe fn panels<const R: usize, const P: usize>(segs: &[(usize, usize, [Row; R])], i0: usize, q0: usize, b: *const f32, k: usize, n: usize, out: &mut impl Out) {
    let mut acc = [[_mm256_setzero_ps(); P]; R];
    for (k0, len, rows) in segs {
        if *len == 0 {
            continue;
        }
        let mut bp = [b; P];
        for (p, x) in bp.iter_mut().enumerate() {
            *x = b.add(((q0 + p) * k + k0) * PANEL);
        }
        tile::<R, P>(*len, rows, bp, &mut acc);
    }
    let mut lanes = [0f32; PANEL];
    for r in 0..R {
        for p in 0..P {
            _mm256_storeu_ps(lanes.as_mut_ptr(), acc[r][p]);
            let j0 = (q0 + p) * PANEL;
            if j0 + PANEL <= n {
                for (l, &x) in lanes.iter().enumerate() {
                    out.one(i0 + r, j0 + l, x);
                }
            } else {
                for (l, &x) in lanes.iter().enumerate().take(n.saturating_sub(j0)) {
                    out.one(i0 + r, j0 + l, x);
                }
            }
        }
    }
}

// one row alone is the matvec of a recurrent step: eight chains, so the adds do not wait on each other
#[target_feature(enable = "avx2,fma")]
#[inline]
unsafe fn rows<const R: usize, S: Source>(src: &S, i0: usize, b: *const f32, k: usize, n: usize, out: &mut impl Out) {
    let count = src.segs();
    assert!(count <= SEGS, "more than {SEGS} segments");
    let mut segs = [(0usize, 0usize, [NO_ROW; R]); SEGS];
    for (s, seg) in segs.iter_mut().enumerate().take(count) {
        let (k0, len) = src.seg(s, i0, &mut seg.2);
        seg.0 = k0;
        seg.1 = len;
    }
    let segs = &segs[..count];
    let total = n.div_ceil(PANEL);
    let mut q = 0;
    if R == 1 {
        while q + 8 <= total {
            panels::<R, 8>(segs, i0, q, b, k, n, out);
            q += 8;
        }
    }
    if R <= 2 {
        while q + 4 <= total {
            panels::<R, 4>(segs, i0, q, b, k, n, out);
            q += 4;
        }
    }
    // 4 rows by 3 panels needs all 16 ymm and LLVM spills one; 4 by 2 keeps 8 chains in flight with room to spare
    if R == 3 {
        while q + 3 <= total {
            panels::<R, 3>(segs, i0, q, b, k, n, out);
            q += 3;
        }
    }
    while q + 2 <= total {
        panels::<R, 2>(segs, i0, q, b, k, n, out);
        q += 2;
    }
    while q < total {
        panels::<R, 1>(segs, i0, q, b, k, n, out);
        q += 1;
    }
}

// Safety: as gemm::run, and the CPU has AVX2 and FMA (`available`).
#[target_feature(enable = "avx2,fma")]
pub unsafe fn run<S: Source>(src: &S, m: usize, b: &[f32], k: usize, n: usize, out: &mut impl Out) {
    debug_assert_eq!(b.len(), n.div_ceil(PANEL) * k * PANEL);
    let mut i = 0;
    while i < m {
        match m - i {
            1 => rows::<1, S>(src, i, b.as_ptr(), k, n, out),
            2 => rows::<2, S>(src, i, b.as_ptr(), k, n, out),
            3 => rows::<3, S>(src, i, b.as_ptr(), k, n, out),
            _ => rows::<4, S>(src, i, b.as_ptr(), k, n, out),
        }
        i += (m - i).min(4);
    }
}
