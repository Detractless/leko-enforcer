//! The 6 rows x 16 channels tile of lab branch d (69f8217), frozen: the driver widens a chunk of
//! weight panels once per work item into a cache-line aligned stack buffer (per K pair two ymm of 8 channels x 2 K), the tile broadcasts
//! one activation K pair from the plain i16 row and one `_mm256_madd_epi16` gives 8 channel sums.
//! The f32 accumulators live in the output tile.

use std::arch::x86_64::*;

use crate::msi::gemm_q8::{PanelRun, RowTile, KBLOCK, NR};

pub const MR: usize = 6;

/// Widens `panels` packed i8 panels into `dst`: per panel, per 64-K block, per K pair, 8 channels
/// x 2 K i16 for channels 0..8 then for channels 8..16.
///
/// # Safety
/// The CPU must support `avx2`; `src` covers `panels * 16 * k` i8 and `dst` as many i16.
#[target_feature(enable = "avx2,fma")]
pub unsafe fn widen_panels(src: *const i8, k: usize, panels: usize, dst: *mut i16) {
    let ext = |p: *const i8| _mm256_castsi256_ps(_mm256_cvtepi8_epi16(_mm_loadu_si128(p.cast())));
    for p in 0..panels {
        for b in 0..k / KBLOCK {
            let s = src.add(p * NR * k + b * KBLOCK * NR);
            let d = dst.add(p * NR * k + b * KBLOCK * NR);
            for g in 0..KBLOCK / 4 {
                for half in 0..2 {
                    let at = s.add(g * 64 + half * 32);
                    // Dwords of `a` / `c` are (channel, k pair); pick one k pair, fix channel order.
                    let (a, c) = (ext(at), ext(at.add(16)));
                    let t0 = _mm256_permute4x64_epi64::<0xD8>(_mm256_castps_si256(_mm256_shuffle_ps::<0x88>(a, c)));
                    let t1 = _mm256_permute4x64_epi64::<0xD8>(_mm256_castps_si256(_mm256_shuffle_ps::<0xDD>(a, c)));
                    let o = d.add((2 * g) * 32 + half * 16);
                    _mm256_storeu_si256(o.cast(), t0);
                    _mm256_storeu_si256(o.add(32).cast(), t1);
                }
            }
        }
    }
}

/// One K pair of the block sums: `s[r] += madd(w, broadcast(a[r][kp]))`; the first pair assigns.
#[inline(always)]
unsafe fn pair<const FIRST: bool>(s: &mut [[__m256i; 2]; MR], w: *const i16, a: &[*const i32; MR], kp: usize) {
    let w0 = _mm256_loadu_si256(w.add(kp * 32).cast());
    let w1 = _mm256_loadu_si256(w.add(kp * 32 + 16).cast());
    for r in 0..MR {
        let x = _mm256_set1_epi32(a[r].add(kp).read_unaligned());
        let (m0, m1) = (_mm256_madd_epi16(w0, x), _mm256_madd_epi16(w1, x));
        if FIRST {
            s[r] = [m0, m1];
        } else {
            s[r][0] = _mm256_add_epi32(s[r][0], m0);
            s[r][1] = _mm256_add_epi32(s[r][1], m1);
        }
    }
}

/// # Safety
/// The CPU must support `avx2,fma`; pointers as in `TileFn`; `rows.wide[r]` is the plain i16 row
/// and `run.codes` points at panels widened by `widen_panels` (i16, not i8).
#[target_feature(enable = "avx2,fma")]
pub unsafe fn tile(rows: &RowTile, run: &PanelRun, out: *mut f32, ldc: usize) {
    let nb = run.k / KBLOCK;
    let zero = _mm256_setzero_si256();
    for p in 0..run.panels {
        let wp = run.codes.cast::<i16>().add(p * NR * run.k);
        for b in 0..nb {
            let w = wp.add(b * KBLOCK * NR);
            let mut a = [std::ptr::null::<i32>(); MR];
            for r in 0..MR {
                a[r] = rows.wide[r].add(b * KBLOCK).cast();
            }
            let mut s = [[zero; 2]; MR];
            pair::<true>(&mut s, w, &a, 0);
            for kp in 1..KBLOCK / 2 {
                pair::<false>(&mut s, w, &a, kp);
            }
            let at = (p * nb + b) * NR;
            let (sw0, sw1) = (_mm256_loadu_ps(run.scales.add(at)), _mm256_loadu_ps(run.scales.add(at + 8)));
            for r in 0..rows.rows {
                let sa = _mm256_set1_ps(*rows.scales[r].add(b));
                let o = out.add(r * ldc + p * NR);
                let (c0, c1) = if b == 0 {
                    (_mm256_setzero_ps(), _mm256_setzero_ps())
                } else {
                    (_mm256_loadu_ps(o), _mm256_loadu_ps(o.add(8)))
                };
                let v0 = _mm256_fmadd_ps(_mm256_cvtepi32_ps(s[r][0]), _mm256_mul_ps(sa, sw0), c0);
                let v1 = _mm256_fmadd_ps(_mm256_cvtepi32_ps(s[r][1]), _mm256_mul_ps(sa, sw1), c1);
                _mm256_storeu_ps(o, v0);
                _mm256_storeu_ps(o.add(8), v1);
            }
        }
    }
}
