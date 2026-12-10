//! The plain AVX2 tile of the lab base (0b9e88c), frozen: 4 rows, weights widened in the hot
//! loop with `_mm256_cvtepi8_epi16`, plain i16 activation rows (`wide[r]` is row `r`, `k` values),
//! hadd epilogue. The probe times it next to the shipped tile in one job.

use std::arch::x86_64::*;

use crate::msi::gemm_q8::{PanelRun, RowTile, KBLOCK, NR};

pub const MR: usize = 4;

/// # Safety
/// The CPU must support `avx2,fma`; pointers as in `TileFn`; `rows.wide[r]` is the plain i16 row.
#[target_feature(enable = "avx2,fma")]
pub unsafe fn tile(rows: &RowTile, run: &PanelRun, out: *mut f32, ldc: usize) {
    let nb = run.k / KBLOCK;
    // The order hadd leaves; the swap 2 <-> 4, 3 <-> 5 is its own inverse.
    let order = _mm256_setr_epi32(0, 1, 4, 5, 2, 3, 6, 7);
    for p in 0..run.panels {
        for half in 0..2 {
            let mut acc = [_mm256_setzero_ps(); MR];
            for b in 0..nb {
                let at = (p * nb + b) * NR + half * 8;
                let w = run.codes.add(p * NR * run.k + b * KBLOCK * NR + half * 32);
                let zero = _mm256_setzero_si256();
                let mut sum = [[zero; 2]; MR];
                for g in 0..KBLOCK / 4 {
                    let w0 = _mm256_cvtepi8_epi16(_mm_loadu_si128(w.add(g * 64).cast()));
                    let w1 = _mm256_cvtepi8_epi16(_mm_loadu_si128(w.add(g * 64 + 16).cast()));
                    for r in 0..MR {
                        let a4 = rows.wide[r].add(b * KBLOCK + g * 4).cast::<i64>().read_unaligned();
                        let a = _mm256_set1_epi64x(a4);
                        sum[r][0] = _mm256_add_epi32(sum[r][0], _mm256_madd_epi16(w0, a));
                        sum[r][1] = _mm256_add_epi32(sum[r][1], _mm256_madd_epi16(w1, a));
                    }
                }
                let sw = _mm256_permutevar8x32_ps(_mm256_loadu_ps(run.scales.add(at)), order);
                for r in 0..MR {
                    let f = _mm256_cvtepi32_ps(_mm256_hadd_epi32(sum[r][0], sum[r][1]));
                    let s = _mm256_mul_ps(_mm256_set1_ps(*rows.scales[r].add(b)), sw);
                    acc[r] = _mm256_fmadd_ps(f, s, acc[r]);
                }
            }
            for r in 0..rows.rows {
                let v = _mm256_permutevar8x32_ps(acc[r], order);
                _mm256_storeu_ps(out.add(r * ldc + p * NR + half * 8), v);
            }
        }
    }
}
