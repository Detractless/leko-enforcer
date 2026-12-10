//! Probe-only 512-bit VNNI tiles. The tile shipped before flipped every broadcast activation
//! group with an xor inside the inner loop; on Intel cores with two 512-bit ports that xor
//! competes with `vpdpbusd`. Each candidate here moves the flip out of the inner loop and must
//! return the portable bits:
//!
//! * `flip_in_loop`: a copy of the tile shipped before, the base of every 512-bit lane.
//! * `preflipped`: the rows arrive already flipped to `a + 128` (`Quant::Flipped`).
//! * `scratch_flipped`: plain rows in; the tile flips its rows once per 16 K blocks into an
//!   aligned stack buffer. Needs nothing from the driver.
//! * `weights_flipped`: the weight group is flipped once per group (`w + 128`), the signed
//!   activation is the broadcast memory operand, and each block sum starts at `-128 * rowsum(a)`
//!   (`Quant::RowSums` puts those start values in the `wide` buffer).
//! * `scratch_weights_flipped`: the same with the row sums made in the tile, per 16 K blocks.

use std::arch::x86_64::*;
use std::mem::MaybeUninit;

use crate::msi::gemm_q8::{PanelRun, RowTile, KBLOCK, NR};

const FLIP: i32 = 0x8080_8080_u32 as i32;
/// K blocks per scratch segment: 12 rows x 16 blocks x 64 codes are 12 KB, inside L1.
const SEG: usize = 16;
/// Most rows a scratch tile takes.
const ROWS_MAX: usize = 16;

#[repr(C, align(64))]
struct RowScratch([u8; ROWS_MAX * SEG * KBLOCK]);

pub fn detected() -> bool {
    use std::arch::is_x86_feature_detected as has;
    has!("avx512f") && has!("avx512bw") && has!("avx512vl") && has!("avx512vnni")
}

/// The tile shipped before: plain rows in, one xor per broadcast group inside the K loop.
///
/// # Safety
/// The CPU must support the enabled features; pointers as in `TileFn`.
#[target_feature(enable = "avx512f,avx512bw,avx512vl,avx512vnni")]
pub unsafe fn flip_in_loop<const MR: usize>(rows: &RowTile, run: &PanelRun, out: *mut f32, ldc: usize) {
    let (nb, flip) = (run.k / KBLOCK, _mm512_set1_epi32(FLIP));
    for p in 0..run.panels {
        let mut acc = [_mm512_setzero_ps(); MR];
        for b in 0..nb {
            let at = (p * nb + b) * NR;
            let w = run.codes.add(p * NR * run.k + b * KBLOCK * NR);
            let mut sum = [_mm512_setzero_si512(); MR];
            for g in 0..KBLOCK / 4 {
                let wv = _mm512_loadu_si512(w.add(g * 64).cast());
                for r in 0..MR {
                    let a4 = rows.codes[r].add(b * KBLOCK + g * 4).cast::<i32>().read_unaligned();
                    sum[r] = _mm512_dpbusd_epi32(sum[r], _mm512_xor_si512(_mm512_set1_epi32(a4), flip), wv);
                }
            }
            let fix = _mm512_slli_epi32::<7>(_mm512_loadu_si512(run.colsums.add(at).cast()));
            let sw = _mm512_loadu_ps(run.scales.add(at));
            for r in 0..MR {
                let f = _mm512_cvtepi32_ps(_mm512_sub_epi32(sum[r], fix));
                let s = _mm512_mul_ps(_mm512_set1_ps(*rows.scales[r].add(b)), sw);
                acc[r] = _mm512_fmadd_ps(f, s, acc[r]);
            }
        }
        for r in 0..rows.rows.min(MR) {
            _mm512_storeu_ps(out.add(r * ldc + p * NR), acc[r]);
        }
    }
}

/// Rows already hold `a + 128`. `SUB` keeps the shipped flush (`sum - 128 * colsum`); without it
/// every block sum starts at `-128 * colsum`.
///
/// # Safety
/// The CPU must support the enabled features; pointers as in `TileFn`.
#[target_feature(enable = "avx512f,avx512bw,avx512vl,avx512vnni")]
pub unsafe fn preflipped<const MR: usize, const SUB: bool>(rows: &RowTile, run: &PanelRun, out: *mut f32, ldc: usize) {
    let nb = run.k / KBLOCK;
    for p in 0..run.panels {
        let mut acc = [_mm512_setzero_ps(); MR];
        for b in 0..nb {
            let at = (p * nb + b) * NR;
            let w = run.codes.add(p * NR * run.k + b * KBLOCK * NR);
            let fix = _mm512_slli_epi32::<7>(_mm512_loadu_si512(run.colsums.add(at).cast()));
            let start = if SUB { _mm512_setzero_si512() } else { _mm512_sub_epi32(_mm512_setzero_si512(), fix) };
            let mut sum = [start; MR];
            for g in 0..KBLOCK / 4 {
                let wv = _mm512_loadu_si512(w.add(g * 64).cast());
                for r in 0..MR {
                    let a4 = rows.codes[r].add(b * KBLOCK + g * 4).cast::<i32>().read_unaligned();
                    sum[r] = _mm512_dpbusd_epi32(sum[r], _mm512_set1_epi32(a4), wv);
                }
            }
            let sw = _mm512_loadu_ps(run.scales.add(at));
            for r in 0..MR {
                let i = if SUB { _mm512_sub_epi32(sum[r], fix) } else { sum[r] };
                let s = _mm512_mul_ps(_mm512_set1_ps(*rows.scales[r].add(b)), sw);
                acc[r] = _mm512_fmadd_ps(_mm512_cvtepi32_ps(i), s, acc[r]);
            }
        }
        for r in 0..rows.rows.min(MR) {
            _mm512_storeu_ps(out.add(r * ldc + p * NR), acc[r]);
        }
    }
}

/// Plain rows in. Per segment of 16 K blocks the tile writes its rows as `a + 128` into a stack
/// buffer, then runs every panel over that segment; the f32 accumulators of a panel wait in `out`
/// between segments.
///
/// # Safety
/// The CPU must support the enabled features; pointers as in `TileFn`; `MR <= 16`.
#[target_feature(enable = "avx512f,avx512bw,avx512vl,avx512vnni")]
pub unsafe fn scratch_flipped<const MR: usize>(rows: &RowTile, run: &PanelRun, out: *mut f32, ldc: usize) {
    let (nb, flip, live) = (run.k / KBLOCK, _mm512_set1_epi32(FLIP), rows.rows.min(MR));
    let mut buf = MaybeUninit::<RowScratch>::uninit();
    let au = buf.as_mut_ptr().cast::<u8>();
    for s0 in (0..nb).step_by(SEG) {
        let sb = SEG.min(nb - s0);
        for r in 0..MR {
            for i in 0..sb {
                let v = _mm512_loadu_si512(rows.codes[r].add((s0 + i) * KBLOCK).cast());
                _mm512_store_si512(au.add((r * SEG + i) * KBLOCK).cast(), _mm512_xor_si512(v, flip));
            }
        }
        for p in 0..run.panels {
            let mut acc = [_mm512_setzero_ps(); MR];
            if s0 > 0 {
                for r in 0..live {
                    acc[r] = _mm512_loadu_ps(out.add(r * ldc + p * NR));
                }
            }
            for i in 0..sb {
                let at = (p * nb + s0 + i) * NR;
                let w = run.codes.add(p * NR * run.k + (s0 + i) * KBLOCK * NR);
                let fix = _mm512_slli_epi32::<7>(_mm512_loadu_si512(run.colsums.add(at).cast()));
                let mut sum = [_mm512_sub_epi32(_mm512_setzero_si512(), fix); MR];
                for g in 0..KBLOCK / 4 {
                    let wv = _mm512_loadu_si512(w.add(g * 64).cast());
                    for r in 0..MR {
                        let a4 = au.add((r * SEG + i) * KBLOCK + g * 4).cast::<i32>().read();
                        sum[r] = _mm512_dpbusd_epi32(sum[r], _mm512_set1_epi32(a4), wv);
                    }
                }
                let sw = _mm512_loadu_ps(run.scales.add(at));
                for r in 0..MR {
                    let s = _mm512_mul_ps(_mm512_set1_ps(*rows.scales[r].add(s0 + i)), sw);
                    acc[r] = _mm512_fmadd_ps(_mm512_cvtepi32_ps(sum[r]), s, acc[r]);
                }
            }
            for r in 0..live {
                _mm512_storeu_ps(out.add(r * ldc + p * NR), acc[r]);
            }
        }
    }
}

/// Plain rows in; `rows.wide[r]` points at one i32 per K block, `-128 * rowsum` of that block.
///
/// # Safety
/// The CPU must support the enabled features; pointers as in `TileFn`.
#[target_feature(enable = "avx512f,avx512bw,avx512vl,avx512vnni")]
pub unsafe fn weights_flipped<const MR: usize>(rows: &RowTile, run: &PanelRun, out: *mut f32, ldc: usize) {
    let (nb, flip) = (run.k / KBLOCK, _mm512_set1_epi32(FLIP));
    for p in 0..run.panels {
        let mut acc = [_mm512_setzero_ps(); MR];
        for b in 0..nb {
            let at = (p * nb + b) * NR;
            let w = run.codes.add(p * NR * run.k + b * KBLOCK * NR);
            let mut sum = [_mm512_setzero_si512(); MR];
            for r in 0..MR {
                sum[r] = _mm512_set1_epi32(rows.wide[r].cast::<i32>().add(b).read_unaligned());
            }
            for g in 0..KBLOCK / 4 {
                let wu = _mm512_xor_si512(_mm512_loadu_si512(w.add(g * 64).cast()), flip);
                for r in 0..MR {
                    let a4 = rows.codes[r].add(b * KBLOCK + g * 4).cast::<i32>().read_unaligned();
                    sum[r] = _mm512_dpbusd_epi32(sum[r], wu, _mm512_set1_epi32(a4));
                }
            }
            let sw = _mm512_loadu_ps(run.scales.add(at));
            for r in 0..MR {
                let s = _mm512_mul_ps(_mm512_set1_ps(*rows.scales[r].add(b)), sw);
                acc[r] = _mm512_fmadd_ps(_mm512_cvtepi32_ps(sum[r]), s, acc[r]);
            }
        }
        for r in 0..rows.rows.min(MR) {
            _mm512_storeu_ps(out.add(r * ldc + p * NR), acc[r]);
        }
    }
}

/// Plain rows in. Per segment of 16 K blocks the tile copies its rows into a stack buffer and
/// makes the `-128 * rowsum` start values, then runs every panel over that segment.
///
/// # Safety
/// The CPU must support the enabled features; pointers as in `TileFn`; `MR <= 16`.
#[target_feature(enable = "avx512f,avx512bw,avx512vl,avx512vnni")]
pub unsafe fn scratch_weights_flipped<const MR: usize>(rows: &RowTile, run: &PanelRun, out: *mut f32, ldc: usize) {
    let (nb, flip, live) = (run.k / KBLOCK, _mm512_set1_epi32(FLIP), rows.rows.min(MR));
    let ones = _mm512_set1_epi8(1);
    let mut buf = MaybeUninit::<RowScratch>::uninit();
    let a = buf.as_mut_ptr().cast::<u8>();
    let mut starts = [[0i32; SEG]; ROWS_MAX];
    for s0 in (0..nb).step_by(SEG) {
        let sb = SEG.min(nb - s0);
        for r in 0..MR {
            for i in 0..sb {
                let v = _mm512_loadu_si512(rows.codes[r].add((s0 + i) * KBLOCK).cast());
                _mm512_store_si512(a.add((r * SEG + i) * KBLOCK).cast(), v);
                let quads = _mm512_dpbusd_epi32(_mm512_setzero_si512(), ones, v);
                starts[r][i] = -128 * _mm512_reduce_add_epi32(quads);
            }
        }
        for p in 0..run.panels {
            let mut acc = [_mm512_setzero_ps(); MR];
            if s0 > 0 {
                for r in 0..live {
                    acc[r] = _mm512_loadu_ps(out.add(r * ldc + p * NR));
                }
            }
            for i in 0..sb {
                let at = (p * nb + s0 + i) * NR;
                let w = run.codes.add(p * NR * run.k + (s0 + i) * KBLOCK * NR);
                let mut sum = [_mm512_setzero_si512(); MR];
                for r in 0..MR {
                    sum[r] = _mm512_set1_epi32(starts[r][i]);
                }
                for g in 0..KBLOCK / 4 {
                    let wu = _mm512_xor_si512(_mm512_loadu_si512(w.add(g * 64).cast()), flip);
                    for r in 0..MR {
                        let a4 = a.add((r * SEG + i) * KBLOCK + g * 4).cast::<i32>().read();
                        sum[r] = _mm512_dpbusd_epi32(sum[r], wu, _mm512_set1_epi32(a4));
                    }
                }
                let sw = _mm512_loadu_ps(run.scales.add(at));
                for r in 0..MR {
                    let s = _mm512_mul_ps(_mm512_set1_ps(*rows.scales[r].add(s0 + i)), sw);
                    acc[r] = _mm512_fmadd_ps(_mm512_cvtepi32_ps(sum[r]), s, acc[r]);
                }
            }
            for r in 0..live {
                _mm512_storeu_ps(out.add(r * ldc + p * NR), acc[r]);
            }
        }
    }
}
