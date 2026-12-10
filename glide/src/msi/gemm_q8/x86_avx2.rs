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

/// One 64-K block of 8 channels for `MR` rows: sixteen 4-K groups into i32 sums, then the sums fold
/// into the f32 accumulators held in `dst` (zero start when `FIRST`, channel order restored when
/// `LAST`). Rows past the real rows point `dst` at a scratch block, so no branch is needed.
///
/// # Safety
/// The CPU must support `avx2,fma`; `w` covers the 8-channel block, each `wide[r]` 64 i16 and each
/// `scales[r]` one f32 at `b`, each `dst[r]` 8 f32.
#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2,fma")]
unsafe fn block<const FIRST: bool, const LAST: bool>(
    w: *const i8,
    wide: &[*const i16; MR],
    scales: &[*const f32; MR],
    dst: &[*mut f32; MR],
    sw: __m256,
    order: __m256i,
) {
    let zero = _mm256_setzero_si256();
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
    for r in 0..MR {
        let prev = if FIRST { _mm256_setzero_ps() } else { _mm256_loadu_ps(dst[r]) };
        let f = _mm256_cvtepi32_ps(_mm256_hadd_epi32(sum[r][0], sum[r][1]));
        let s = _mm256_mul_ps(_mm256_set1_ps(*scales[r]), sw);
        let mut v = _mm256_fmadd_ps(f, s, prev);
        if LAST {
            v = _mm256_permutevar8x32_ps(v, order);
        }
        _mm256_storeu_ps(dst[r], v);
    }
}

/// # Safety
/// The CPU must support `avx2,fma`; pointers as in `TileFn`; `rows.wide` must be non-null.
#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2,fma")]
unsafe fn tile(rows: &RowTile, run: &PanelRun, out: *mut f32, ldc: usize) {
    let nb = run.k / KBLOCK;
    // The order hadd leaves; the swap 2 <-> 4, 3 <-> 5 is its own inverse.
    let order = _mm256_setr_epi32(0, 1, 4, 5, 2, 3, 6, 7);
    let mut scratch = [0.0f32; 8];
    for p in 0..run.panels {
        for half in 0..2 {
            let col = p * NR + half * 8;
            let dst: [*mut f32; MR] =
                std::array::from_fn(|r| if r < rows.rows { out.add(r * ldc + col) } else { scratch.as_mut_ptr() });
            for b in 0..nb {
                let w = run.codes.add(p * NR * run.k + b * KBLOCK * NR + half * 32);
                let wide: [*const i16; MR] = std::array::from_fn(|r| rows.wide[r].add(b * KBLOCK));
                let scales: [*const f32; MR] = std::array::from_fn(|r| rows.scales[r].add(b));
                let sw = _mm256_permutevar8x32_ps(_mm256_loadu_ps(run.scales.add((p * nb + b) * NR + half * 8)), order);
                match (b == 0, b + 1 == nb) {
                    (true, true) => block::<true, true>(w, &wide, &scales, &dst, sw, order),
                    (true, false) => block::<true, false>(w, &wide, &scales, &dst, sw, order),
                    (false, true) => block::<false, true>(w, &wide, &scales, &dst, sw, order),
                    (false, false) => block::<false, false>(w, &wide, &scales, &dst, sw, order),
                }
            }
        }
    }
}
