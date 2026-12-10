//! aarch64 `dotprod` q8 tile. `sdot` multiplies i8 activations by i8 weights, so the block sums
//! need no offset fix. Lane `j` of each accumulator is output channel `j`. Per 64-K block the
//! i32 sums are exact; they are then converted and fused into the f32 accumulator with one
//! `vfmaq_f32` whose multiplier `sa * sw` is rounded to f32 first, which is the portable contract.

use super::kernel_choice::{Q8Kernel, TileEntry};
#[cfg(target_arch = "aarch64")]
use super::{PanelRun, RowTile, KBLOCK, NR};
#[cfg(target_arch = "aarch64")]
use std::arch::aarch64::*;

/// Rows per tile call. Measured against 2, 6 and 8 rows (see the tile speed bench).
pub const DOTPROD_MR: usize = 4;

pub const ENTRY: TileEntry =
    TileEntry { kernel: Q8Kernel::Dotprod, mr: DOTPROD_MR, ready: true, detected, tile: tile_fn(), widen: None };

#[cfg(target_arch = "aarch64")]
const fn tile_fn() -> Option<super::TileFn> {
    Some(tile)
}

#[cfg(not(target_arch = "aarch64"))]
const fn tile_fn() -> Option<super::TileFn> {
    None
}

/// True when the CPU supports `dotprod`.
#[cfg(target_arch = "aarch64")]
pub fn detected() -> bool {
    std::arch::is_aarch64_feature_detected!("dotprod")
}

#[cfg(not(target_arch = "aarch64"))]
pub fn detected() -> bool {
    false
}

/// The registry tile: `DOTPROD_MR` rows.
///
/// # Safety
/// The CPU must support `dotprod`; pointers must cover what `rows` and `run` describe.
#[cfg(target_arch = "aarch64")]
pub unsafe fn tile(rows: &RowTile, run: &PanelRun, out: *mut f32, ldc: usize) {
    unsafe { tile_rows::<DOTPROD_MR>(rows, run, out, ldc) }
}

/// `MR` rows by `run.panels` panels. Rows at or past `rows.rows` repeat the last row (see
/// `RowTile`), so reading all `MR` row pointers is safe and only the real rows are stored.
///
/// # Safety
/// As for [`tile`]; `MR <= 16`.
#[cfg(target_arch = "aarch64")]
#[target_feature(enable = "dotprod")]
pub unsafe fn tile_rows<const MR: usize>(rows: &RowTile, run: &PanelRun, out: *mut f32, ldc: usize) {
    let (k, nb) = (run.k, run.k / KBLOCK);
    for p in 0..run.panels {
        let panel = run.codes.add(p * NR * k);
        let sw = run.scales.add(p * NR * nb);
        let mut acc = [[vdupq_n_f32(0.0); 4]; MR];
        for b in 0..nb {
            let blk = panel.add(b * NR * KBLOCK);
            let mut c = [[vdupq_n_s32(0); 4]; MR];
            for g in 0..KBLOCK / 4 {
                let w = blk.add(g * 64);
                let w = [vld1q_s8(w), vld1q_s8(w.add(16)), vld1q_s8(w.add(32)), vld1q_s8(w.add(48))];
                for r in 0..MR {
                    let a4 = rows.codes[r].add(b * KBLOCK + g * 4).cast::<i32>().read_unaligned();
                    let a = vreinterpretq_s8_s32(vdupq_n_s32(a4));
                    for q in 0..4 {
                        c[r][q] = vdotq_s32(c[r][q], w[q], a);
                    }
                }
            }
            let ws = sw.add(b * NR);
            let ws = [vld1q_f32(ws), vld1q_f32(ws.add(4)), vld1q_f32(ws.add(8)), vld1q_f32(ws.add(12))];
            for r in 0..MR {
                let sa = vdupq_n_f32(*rows.scales[r].add(b));
                for q in 0..4 {
                    // The product is its own multiply (rounded), then one fused add.
                    acc[r][q] = vfmaq_f32(acc[r][q], vcvtq_f32_s32(c[r][q]), vmulq_f32(sa, ws[q]));
                }
            }
        }
        for r in 0..rows.rows.min(MR) {
            for q in 0..4 {
                vst1q_f32(out.add(r * ldc + p * NR + q * 4), acc[r][q]);
            }
        }
    }
}
