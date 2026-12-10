//! x86 VNNI block tiles. `vpdpbusd` multiplies unsigned bytes by signed bytes, so every activation
//! code is flipped to `a + 128` (xor 0x80) and each 64-K block sum is fixed by subtracting
//! `128 * colsum(w)`. The non-saturating form keeps the i32 block sums exact.
//!
//! Contract (same as `portable`): per output, `acc = +0.0`, then for each 64-K block in order
//! `acc = fma(isum as f32, sa * sw, acc)` with the product `sa * sw` rounded to f32 first.

use super::kernel_choice::{Q8Kernel, TileEntry};
use super::TileFn;
#[cfg(target_arch = "x86_64")]
use super::{PanelRun, RowTile, KBLOCK, NR};
#[cfg(target_arch = "x86_64")]
use std::arch::x86_64::*;

/// Rows per `avx512_vnni` tile: 12 i32 sums + 12 f32 accumulators leave 8 of 32 zmm registers
/// for the weight group, the flip mask and the flush temporaries.
#[cfg(target_arch = "x86_64")]
const MR_512: usize = 12;
/// Rows per `avx_vnni` tile: sixteen ymm registers hold 6 sums + 6 f32 accumulators, the weight
/// group, the activation and the flip mask, so a pass covers 8 channels, not 16.
#[cfg(target_arch = "x86_64")]
const MR_256: usize = 6;
#[cfg(target_arch = "x86_64")]
const FLIP: i32 = 0x8080_8080_u32 as i32;

#[cfg(target_arch = "x86_64")]
const TILE_512: Option<TileFn> = Some(tile_avx512);
#[cfg(not(target_arch = "x86_64"))]
const TILE_512: Option<TileFn> = None;
#[cfg(target_arch = "x86_64")]
const TILE_256: Option<TileFn> = Some(tile_avx);
#[cfg(not(target_arch = "x86_64"))]
const TILE_256: Option<TileFn> = None;

pub const AVX512_VNNI: TileEntry = TileEntry {
    kernel: Q8Kernel::Avx512Vnni,
    mr: 12,
    ready: true,
    detected: detected_avx512,
    tile: TILE_512,
    widen: None,
};

pub const AVX_VNNI: TileEntry = TileEntry {
    kernel: Q8Kernel::AvxVnni,
    mr: 6,
    ready: true,
    detected: detected_avx,
    tile: TILE_256,
    widen: None,
};

#[cfg(target_arch = "x86_64")]
pub fn detected_avx512() -> bool {
    use std::arch::is_x86_feature_detected as has;
    has!("avx512f") && has!("avx512bw") && has!("avx512vl") && has!("avx512vnni")
}

#[cfg(target_arch = "x86_64")]
pub fn detected_avx() -> bool {
    use std::arch::is_x86_feature_detected as has;
    has!("avx2") && has!("fma") && has!("avxvnni")
}

#[cfg(not(target_arch = "x86_64"))]
pub fn detected_avx512() -> bool {
    false
}

#[cfg(not(target_arch = "x86_64"))]
pub fn detected_avx() -> bool {
    false
}

/// # Safety
/// The CPU must support `avx512f,avx512bw,avx512vl,avx512vnni`; pointers as in `TileFn`.
#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx512f,avx512bw,avx512vl,avx512vnni")]
unsafe fn tile_avx512(rows: &RowTile, run: &PanelRun, out: *mut f32, ldc: usize) {
    let (nb, flip) = (run.k / KBLOCK, _mm512_set1_epi32(FLIP));
    for p in 0..run.panels {
        let mut acc = [_mm512_setzero_ps(); MR_512];
        for b in 0..nb {
            let at = (p * nb + b) * NR;
            let w = run.codes.add(p * NR * run.k + b * KBLOCK * NR);
            let mut sum = [_mm512_setzero_si512(); MR_512];
            for g in 0..KBLOCK / 4 {
                let wv = _mm512_loadu_si512(w.add(g * 64).cast());
                for r in 0..MR_512 {
                    let a4 = rows.codes[r].add(b * KBLOCK + g * 4).cast::<i32>().read_unaligned();
                    let a = _mm512_xor_si512(_mm512_set1_epi32(a4), flip);
                    sum[r] = _mm512_dpbusd_epi32(sum[r], a, wv);
                }
            }
            let fix = _mm512_slli_epi32::<7>(_mm512_loadu_si512(run.colsums.add(at).cast()));
            let sw = _mm512_loadu_ps(run.scales.add(at));
            for r in 0..MR_512 {
                let f = _mm512_cvtepi32_ps(_mm512_sub_epi32(sum[r], fix));
                let s = _mm512_mul_ps(_mm512_set1_ps(*rows.scales[r].add(b)), sw);
                acc[r] = _mm512_fmadd_ps(f, s, acc[r]);
            }
        }
        for r in 0..rows.rows {
            _mm512_storeu_ps(out.add(r * ldc + p * NR), acc[r]);
        }
    }
}

/// # Safety
/// The CPU must support `avx2,fma,avxvnni`; pointers as in `TileFn`.
#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2,fma,avxvnni")]
unsafe fn tile_avx(rows: &RowTile, run: &PanelRun, out: *mut f32, ldc: usize) {
    let (nb, flip) = (run.k / KBLOCK, _mm256_set1_epi32(FLIP));
    for p in 0..run.panels {
        for half in 0..2 {
            let mut acc = [_mm256_setzero_ps(); MR_256];
            for b in 0..nb {
                let at = (p * nb + b) * NR + half * 8;
                let w = run.codes.add(p * NR * run.k + b * KBLOCK * NR + half * 32);
                let mut sum = [_mm256_setzero_si256(); MR_256];
                for g in 0..KBLOCK / 4 {
                    let wv = _mm256_loadu_si256(w.add(g * 64).cast());
                    for r in 0..MR_256 {
                        let a4 = rows.codes[r].add(b * KBLOCK + g * 4).cast::<i32>().read_unaligned();
                        let a = _mm256_xor_si256(_mm256_set1_epi32(a4), flip);
                        sum[r] = _mm256_dpbusd_avx_epi32(sum[r], a, wv);
                    }
                }
                let fix = _mm256_slli_epi32::<7>(_mm256_loadu_si256(run.colsums.add(at).cast()));
                let sw = _mm256_loadu_ps(run.scales.add(at));
                for r in 0..MR_256 {
                    let f = _mm256_cvtepi32_ps(_mm256_sub_epi32(sum[r], fix));
                    let s = _mm256_mul_ps(_mm256_set1_ps(*rows.scales[r].add(b)), sw);
                    acc[r] = _mm256_fmadd_ps(f, s, acc[r]);
                }
            }
            for r in 0..rows.rows {
                _mm256_storeu_ps(out.add(r * ldc + p * NR + half * 8), acc[r]);
            }
        }
    }
}
