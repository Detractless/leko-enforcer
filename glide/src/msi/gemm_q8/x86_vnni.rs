//! x86 VNNI block tiles. `vpdpbusd` multiplies unsigned bytes by signed bytes, so a tile first
//! writes its activation rows as `a + 128` (xor 0x80) into a stack scratch, once per call, and
//! every 64-K block sum starts at `-128 * colsum(w)`. The inner loop is then one broadcast load
//! and one `vpdpbusd` per row; a flip inside the loop costs a second and third vector uop per
//! row. The non-saturating form keeps the i32 block sums exact.
//!
//! Contract (same as `portable`): per output, `acc = +0.0`, then for each 64-K block in order
//! `acc = fma(isum as f32, sa * sw, acc)` with the product `sa * sw` rounded to f32 first.

use super::kernel_choice::{Q8Kernel, TileEntry};
use super::TileFn;
#[cfg(target_arch = "x86_64")]
use super::{PanelRun, RowTile, KBLOCK, NR};
#[cfg(target_arch = "x86_64")]
use std::arch::x86_64::*;
#[cfg(target_arch = "x86_64")]
use std::mem::MaybeUninit;

/// Rows per `avx512_vnni` tile: 12 i32 sums + 12 f32 accumulators leave 8 of 32 zmm registers
/// for the weight group, the activation and the flush temporaries.
#[cfg(target_arch = "x86_64")]
const MR_512: usize = 12;
/// Rows per `avx_vnni` tile: 6 rows x 16 channels are 12 i32 sums in the sixteen ymm registers,
/// next to the two weight halves and the activation; the f32 accumulators wait on the stack.
#[cfg(target_arch = "x86_64")]
const MR_256: usize = 6;
#[cfg(target_arch = "x86_64")]
const FLIP: i32 = 0x8080_8080_u32 as i32;
/// K blocks flipped at a time: 64 blocks are 4096 K. A longer K runs in segments and the f32
/// accumulators of a panel wait in `out` between two segments.
#[cfg(target_arch = "x86_64")]
const SEG: usize = 64;
/// Bytes from one scratch row to the next: a segment plus one cache line, so the rows of a
/// tile do not share an L1 set.
#[cfg(target_arch = "x86_64")]
const STRIDE: usize = SEG * KBLOCK + 64;

/// The rows of one tile as unsigned bytes.
#[cfg(target_arch = "x86_64")]
#[repr(C, align(64))]
struct FlippedRows<const ROWS: usize>([[u8; STRIDE]; ROWS]);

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
};

pub const AVX_VNNI: TileEntry = TileEntry {
    kernel: Q8Kernel::AvxVnni,
    mr: 6,
    ready: true,
    detected: detected_avx,
    tile: TILE_256,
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
    let mut scratch = MaybeUninit::<FlippedRows<MR_512>>::uninit();
    let au = scratch.as_mut_ptr().cast::<u8>();
    for s0 in (0..nb).step_by(SEG) {
        let sb = SEG.min(nb - s0);
        for r in 0..MR_512 {
            for i in 0..sb {
                let v = _mm512_loadu_si512(rows.codes[r].add((s0 + i) * KBLOCK).cast());
                _mm512_store_si512(au.add(r * STRIDE + i * KBLOCK).cast(), _mm512_xor_si512(v, flip));
            }
        }
        for p in 0..run.panels {
            let mut acc = [_mm512_setzero_ps(); MR_512];
            if s0 > 0 {
                for r in 0..rows.rows {
                    acc[r] = _mm512_loadu_ps(out.add(r * ldc + p * NR));
                }
            }
            for i in 0..sb {
                let at = (p * nb + s0 + i) * NR;
                let w = run.codes.add(p * NR * run.k + (s0 + i) * KBLOCK * NR);
                let fix = _mm512_slli_epi32::<7>(_mm512_loadu_si512(run.colsums.add(at).cast()));
                let mut sum = [_mm512_sub_epi32(_mm512_setzero_si512(), fix); MR_512];
                for g in 0..KBLOCK / 4 {
                    let wv = _mm512_loadu_si512(w.add(g * 64).cast());
                    for r in 0..MR_512 {
                        let a4 = au.add(r * STRIDE + i * KBLOCK + g * 4).cast::<i32>().read();
                        sum[r] = _mm512_dpbusd_epi32(sum[r], _mm512_set1_epi32(a4), wv);
                    }
                }
                let sw = _mm512_loadu_ps(run.scales.add(at));
                for r in 0..MR_512 {
                    let s = _mm512_mul_ps(_mm512_set1_ps(*rows.scales[r].add(s0 + i)), sw);
                    acc[r] = _mm512_fmadd_ps(_mm512_cvtepi32_ps(sum[r]), s, acc[r]);
                }
            }
            for r in 0..rows.rows {
                _mm512_storeu_ps(out.add(r * ldc + p * NR), acc[r]);
            }
        }
    }
}

/// # Safety
/// The CPU must support `avx2,fma,avxvnni`; pointers as in `TileFn`.
#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2,fma,avxvnni")]
unsafe fn tile_avx(rows: &RowTile, run: &PanelRun, out: *mut f32, ldc: usize) {
    let (nb, flip, zero) = (run.k / KBLOCK, _mm256_set1_epi32(FLIP), _mm256_setzero_si256());
    let mut scratch = MaybeUninit::<FlippedRows<MR_256>>::uninit();
    let au = scratch.as_mut_ptr().cast::<u8>();
    for s0 in (0..nb).step_by(SEG) {
        let sb = SEG.min(nb - s0);
        for r in 0..MR_256 {
            for i in 0..2 * sb {
                let v = _mm256_loadu_si256(rows.codes[r].add(s0 * KBLOCK + i * 32).cast());
                _mm256_store_si256(au.add(r * STRIDE + i * 32).cast(), _mm256_xor_si256(v, flip));
            }
        }
        for p in 0..run.panels {
            // One activation broadcast feeds both 8-channel halves of the panel.
            let mut acc = [[_mm256_setzero_ps(); 2]; MR_256];
            if s0 > 0 {
                for r in 0..rows.rows {
                    acc[r][0] = _mm256_loadu_ps(out.add(r * ldc + p * NR));
                    acc[r][1] = _mm256_loadu_ps(out.add(r * ldc + p * NR + 8));
                }
            }
            for i in 0..sb {
                let at = (p * nb + s0 + i) * NR;
                let w = run.codes.add(p * NR * run.k + (s0 + i) * KBLOCK * NR);
                let fix0 = _mm256_slli_epi32::<7>(_mm256_loadu_si256(run.colsums.add(at).cast()));
                let fix1 = _mm256_slli_epi32::<7>(_mm256_loadu_si256(run.colsums.add(at + 8).cast()));
                let mut sum = [[_mm256_sub_epi32(zero, fix0), _mm256_sub_epi32(zero, fix1)]; MR_256];
                for g in 0..KBLOCK / 4 {
                    let w0 = _mm256_loadu_si256(w.add(g * 64).cast());
                    let w1 = _mm256_loadu_si256(w.add(g * 64 + 32).cast());
                    for r in 0..MR_256 {
                        let a = _mm256_set1_epi32(au.add(r * STRIDE + i * KBLOCK + g * 4).cast::<i32>().read());
                        sum[r][0] = _mm256_dpbusd_avx_epi32(sum[r][0], a, w0);
                        sum[r][1] = _mm256_dpbusd_avx_epi32(sum[r][1], a, w1);
                    }
                }
                for h in 0..2 {
                    let sw = _mm256_loadu_ps(run.scales.add(at + h * 8));
                    for r in 0..MR_256 {
                        let s = _mm256_mul_ps(_mm256_set1_ps(*rows.scales[r].add(s0 + i)), sw);
                        acc[r][h] = _mm256_fmadd_ps(_mm256_cvtepi32_ps(sum[r][h]), s, acc[r][h]);
                    }
                }
            }
            for r in 0..rows.rows {
                _mm256_storeu_ps(out.add(r * ldc + p * NR), acc[r][0]);
                _mm256_storeu_ps(out.add(r * ldc + p * NR + 8), acc[r][1]);
            }
        }
    }
}
