//! Exact AVX2 + FMA block tile on pre-widened weights. The work item widens a K slab of one i8
//! weight panel to i16 once (`widen_codes`, same layout), so the hot loop has no `cvtepi8_epi16`: it loads
//! two weight vectors per 4-K group, broadcasts each row's four i16 activations and runs
//! `_mm256_madd_epi16` + `add`. Pair sums stay far inside i32, and no `maddubs` form (which
//! saturates) is used anywhere.
//!
//! One pass covers 8 channels of one 64-K block for `MR` rows: two madd accumulators per row (ch0
//! k01, ch0 k23, ch1 k01, ...). `hadd` adds the pairs and leaves channels in the order
//! [0 1 4 5 | 2 3 6 7]. The f32 block accumulators live in the output rows (freeing registers for
//! the taller tile and persisting across K slabs), in that order; the weight scales are permuted
//! once per block and the order is undone in place after the last block of the last slab. Same accumulation contract as `portable`.

use super::kernel_choice::{Q8Kernel, TileEntry};
use super::TileFn;
#[cfg(target_arch = "x86_64")]
use super::{PanelRun, RowTile, KBLOCK, NR};
#[cfg(target_arch = "x86_64")]
use std::arch::x86_64::*;

/// Rows per tile: 2 madd sums per row make 12 of the 16 ymm registers at 6 rows, plus 2 weight
/// vectors and the broadcast activation.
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

/// Widens `n` i8 codes to i16, in place order.
///
/// # Safety
/// The CPU must support `avx2`; `src` covers `n` bytes, `dst` has room for `n` values, `n % 16 == 0`.
#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2")]
pub unsafe fn widen_codes(src: *const i8, dst: *mut i16, n: usize) {
    for i in (0..n).step_by(16) {
        let v = _mm256_cvtepi8_epi16(_mm_loadu_si128(src.add(i).cast()));
        _mm256_storeu_si256(dst.add(i).cast(), v);
    }
}

/// Never called: the avx2 kernel cannot be detected off x86_64.
///
/// # Safety
/// Unreachable off x86_64.
#[cfg(not(target_arch = "x86_64"))]
pub unsafe fn widen_codes(_src: *const i8, _dst: *mut i16, _n: usize) {
    unreachable!("avx2 q8 kernel on a non-x86_64 CPU");
}

#[cfg(target_arch = "x86_64")]
unsafe fn tile(rows: &RowTile, run: &PanelRun, out: *mut f32, ldc: usize) {
    unsafe { tile_rows::<MR>(rows, run, out, ldc) }
}

#[cfg(target_arch = "x86_64")]
unsafe fn tile_alt2(rows: &RowTile, run: &PanelRun, out: *mut f32, ldc: usize) {
    unsafe { tile_rows::<4>(rows, run, out, ldc) }
}

/// # Safety
/// The CPU must support `avx2,fma`; pointers as in `TileFn`; `rows.wide` and `run.wide` must be
/// non-null and cover the activation rows and the widened K slab; `rows.rows <= M`.
#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2,fma")]
unsafe fn tile_rows<const M: usize>(rows: &RowTile, run: &PanelRun, out: *mut f32, ldc: usize) {
    let nb = run.k / KBLOCK;
    let last = run.kb0 + run.kbn == nb;
    // The order hadd leaves; the swap 2 <-> 4, 3 <-> 5 is its own inverse.
    let order = _mm256_setr_epi32(0, 1, 4, 5, 2, 3, 6, 7);
    let zero = _mm256_setzero_si256();
    for p in 0..run.panels {
        for half in 0..2 {
            let dst = out.add(p * NR + half * 8);
            for b in run.kb0..run.kb0 + run.kbn {
                let w = run.wide.add((p * run.kbn + b - run.kb0) * KBLOCK * NR + half * 32);
                let mut ap = [std::ptr::null::<i16>(); M];
                for r in 0..M {
                    ap[r] = rows.wide[r].add(b * KBLOCK);
                }
                let mut sum = [[zero; 2]; M];
                for g in 0..KBLOCK / 4 {
                    let w0 = _mm256_loadu_si256(w.add(g * 64).cast());
                    let w1 = _mm256_loadu_si256(w.add(g * 64 + 16).cast());
                    for r in 0..M {
                        let a = _mm256_set1_epi64x(ap[r].add(g * 4).cast::<i64>().read_unaligned());
                        sum[r][0] = _mm256_add_epi32(sum[r][0], _mm256_madd_epi16(w0, a));
                        sum[r][1] = _mm256_add_epi32(sum[r][1], _mm256_madd_epi16(w1, a));
                    }
                }
                let at = (p * nb + b) * NR + half * 8;
                let sw = _mm256_permutevar8x32_ps(_mm256_loadu_ps(run.scales.add(at)), order);
                let first = b == 0;
                for r in 0..M {
                    if r >= rows.rows {
                        break;
                    }
                    let f = _mm256_cvtepi32_ps(_mm256_hadd_epi32(sum[r][0], sum[r][1]));
                    let s = _mm256_mul_ps(_mm256_set1_ps(*rows.scales[r].add(b)), sw);
                    let o = dst.add(r * ldc);
                    let prev = if first { _mm256_setzero_ps() } else { _mm256_loadu_ps(o) };
                    _mm256_storeu_ps(o, _mm256_fmadd_ps(f, s, prev));
                }
            }
            if last {
                for r in 0..rows.rows {
                    let o = dst.add(r * ldc);
                    _mm256_storeu_ps(o, _mm256_permutevar8x32_ps(_mm256_loadu_ps(o), order));
                }
            }
        }
    }
}

// LAB ONLY: variants for same-run A/B in the probe.
#[cfg(target_arch = "x86_64")]
const ALT_TILE: Option<TileFn> = Some(tile);
#[cfg(target_arch = "x86_64")]
const ALT2_TILE: Option<TileFn> = Some(tile_alt2);
#[cfg(not(target_arch = "x86_64"))]
const ALT_TILE: Option<TileFn> = None;
#[cfg(not(target_arch = "x86_64"))]
const ALT2_TILE: Option<TileFn> = None;
pub const ALT: TileEntry = TileEntry { kernel: Q8Kernel::Avx2Alt, mr: MR, ready: false, detected, tile: ALT_TILE };
pub const ALT2: TileEntry = TileEntry { kernel: Q8Kernel::Avx2Alt2, mr: 4, ready: false, detected, tile: ALT2_TILE };

// LAB ONLY (A/B in one probe run): the base tile, registered as `avx2_old`, not ready.
#[cfg(target_arch = "x86_64")]
const OLD_TILE: Option<TileFn> = Some(old_tile);
#[cfg(not(target_arch = "x86_64"))]
const OLD_TILE: Option<TileFn> = None;
pub const OLD: TileEntry =
    TileEntry { kernel: Q8Kernel::Avx2Old, mr: 4, ready: false, detected, tile: OLD_TILE };

#[cfg(target_arch = "x86_64")]
const MR_OLD: usize = 4;

/// # Safety
/// The CPU must support `avx2,fma`; pointers as in `TileFn`; `rows.wide` must be non-null.
#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2,fma")]
unsafe fn old_tile(rows: &RowTile, run: &PanelRun, out: *mut f32, ldc: usize) {
    let nb = run.k / KBLOCK;
    // The order hadd leaves; the swap 2 <-> 4, 3 <-> 5 is its own inverse.
    let order = _mm256_setr_epi32(0, 1, 4, 5, 2, 3, 6, 7);
    for p in 0..run.panels {
        for half in 0..2 {
            let mut acc = [_mm256_setzero_ps(); MR_OLD];
            for b in 0..nb {
                let at = (p * nb + b) * NR + half * 8;
                let w = run.codes.add(p * NR * run.k + b * KBLOCK * NR + half * 32);
                let zero = _mm256_setzero_si256();
                let mut sum = [[zero; 2]; MR_OLD];
                for g in 0..KBLOCK / 4 {
                    let w0 = _mm256_cvtepi8_epi16(_mm_loadu_si128(w.add(g * 64).cast()));
                    let w1 = _mm256_cvtepi8_epi16(_mm_loadu_si128(w.add(g * 64 + 16).cast()));
                    for r in 0..MR_OLD {
                        let a4 = rows.wide[r].add(b * KBLOCK + g * 4).cast::<i64>().read_unaligned();
                        let a = _mm256_set1_epi64x(a4);
                        sum[r][0] = _mm256_add_epi32(sum[r][0], _mm256_madd_epi16(w0, a));
                        sum[r][1] = _mm256_add_epi32(sum[r][1], _mm256_madd_epi16(w1, a));
                    }
                }
                let sw = _mm256_permutevar8x32_ps(_mm256_loadu_ps(run.scales.add(at)), order);
                for r in 0..MR_OLD {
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
