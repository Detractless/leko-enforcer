//! Exact AVX2 + FMA block tile. Weights are widened with `_mm256_cvtepi8_epi16` and multiplied by
//! the pre-widened i16 activation rows with `_mm256_madd_epi16`: every product pair sum stays far
//! inside i32, and no `maddubs` form (which saturates) is used anywhere.
//!
//! Per 64-K block and 8 channels, two `madd` accumulators hold pair sums (ch0 k01, ch0 k23, ch1
//! k01, ...). `hadd` adds the pairs and leaves channels in the order [0 1 4 5 | 2 3 6 7]; that
//! order is kept for the f32 accumulators (the weight scales are permuted once per block) and
//! undone once per row at the store. Same accumulation contract as `portable`.

use super::kernel_choice::{Q8Kernel, TileEntry};
use super::TileFn;
#[cfg(target_arch = "x86_64")]
use super::{PanelRun, RowTile, KBLOCK, NR};
#[cfg(target_arch = "x86_64")]
use std::arch::x86_64::*;

/// Rows per tile: 12 madd sums, 2 widened weight vectors, the broadcast activation and one madd
/// result make all 16 ymm registers at 6 rows. The f32 block accumulators live in the output rows.
const MR: usize = 6;

#[cfg(target_arch = "x86_64")]
const TILE: Option<TileFn> = Some(tile);
#[cfg(not(target_arch = "x86_64"))]
const TILE: Option<TileFn> = None;

pub const ENTRY: TileEntry =
    TileEntry { kernel: Q8Kernel::Avx2, mr: MR, ready: true, detected, tile: TILE };

#[cfg(target_arch = "x86_64")]
pub fn detected() -> bool {
    use std::arch::is_x86_feature_detected as has;
    has!("avx2") && has!("fma")
}

#[cfg(not(target_arch = "x86_64"))]
pub fn detected() -> bool {
    false
}

/// # Safety
/// The CPU must support `avx2,fma`; pointers as in `TileFn`; `rows.wide` must be non-null.
#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2,fma")]
unsafe fn tile(rows: &RowTile, run: &PanelRun, out: *mut f32, ldc: usize) {
    let nb = run.k / KBLOCK;
    // The order hadd leaves; the swap 2 <-> 4, 3 <-> 5 is its own inverse.
    let order = _mm256_setr_epi32(0, 1, 4, 5, 2, 3, 6, 7);
    let zero = _mm256_setzero_si256();
    for p in 0..run.panels {
        for half in 0..2 {
            let col = p * NR + half * 8;
            for b in 0..nb {
                let at = (p * nb + b) * NR + half * 8;
                let w = run.codes.add(p * NR * run.k + b * KBLOCK * NR + half * 32);
                let wide: [*const i16; MR] = std::array::from_fn(|r| rows.wide[r].add(b * KBLOCK));
                let mut sum = [[zero; 2]; MR];
                for g in 0..KBLOCK / 4 {
                    let w0 = _mm256_cvtepi8_epi16(_mm_loadu_si128(w.add(g * 64).cast()));
                    let w1 = _mm256_cvtepi8_epi16(_mm_loadu_si128(w.add(g * 64 + 16).cast()));
                    for r in 0..MR {
                        let a = _mm256_set1_epi64x(wide[r].add(g * 4).cast::<i64>().read_unaligned());
                        sum[r][0] = _mm256_add_epi32(sum[r][0], _mm256_madd_epi16(w0, a));
                        sum[r][1] = _mm256_add_epi32(sum[r][1], _mm256_madd_epi16(w1, a));
                    }
                }
                let sw = _mm256_permutevar8x32_ps(_mm256_loadu_ps(run.scales.add(at)), order);
                for r in 0..MR {
                    if r < rows.rows {
                        let dst = out.add(r * ldc + col);
                        let prev = if b == 0 { _mm256_setzero_ps() } else { _mm256_loadu_ps(dst) };
                        let f = _mm256_cvtepi32_ps(_mm256_hadd_epi32(sum[r][0], sum[r][1]));
                        let s = _mm256_mul_ps(_mm256_set1_ps(*rows.scales[r].add(b)), sw);
                        let mut v = _mm256_fmadd_ps(f, s, prev);
                        if b + 1 == nb {
                            v = _mm256_permutevar8x32_ps(v, order);
                        }
                        _mm256_storeu_ps(dst, v);
                    }
                }
            }
        }
    }
}
