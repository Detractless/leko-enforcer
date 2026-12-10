//! The plain Rust q8 tile: the reference for every SIMD kernel.
//!
//! Accumulation contract (all kernels, bit-identical): for each output `(r, c)`, `acc = +0.0`;
//! for each 64-K block `b` in order, `isum_b` is the exact i32 sum of `a * w` over the block
//! (|isum| <= 1,032,256 < 2^24, so the f32 conversion is exact), and
//! `acc = fma(isum_b as f32, sa[r][b] * sw[c][b], acc)` with the scale product rounded to f32 first.

use super::kernel_choice::{Q8Kernel, TileEntry};
use super::{PanelRun, RowTile, KBLOCK, NR};

pub const ENTRY: TileEntry = TileEntry { kernel: Q8Kernel::Portable, mr: 4, ready: true, detected, tile: Some(tile), widen: None };

pub fn detected() -> bool {
    true
}

/// # Safety
/// `rows` and `run` pointers must cover the data their counts and `run.k` describe.
pub unsafe fn tile(rows: &RowTile, run: &PanelRun, out: *mut f32, ldc: usize) {
    let (k, nb) = (run.k, run.k / KBLOCK);
    for p in 0..run.panels {
        let codes = unsafe { std::slice::from_raw_parts(run.codes.add(p * NR * k), NR * k) };
        let scales = unsafe { std::slice::from_raw_parts(run.scales.add(p * NR * nb), NR * nb) };
        for r in 0..rows.rows {
            let a = unsafe { std::slice::from_raw_parts(rows.codes[r], k) };
            let sa = unsafe { std::slice::from_raw_parts(rows.scales[r], nb) };
            let mut acc = [0.0f32; NR];
            for b in 0..nb {
                let block = &codes[b * NR * KBLOCK..(b + 1) * NR * KBLOCK];
                let ab = &a[b * KBLOCK..(b + 1) * KBLOCK];
                let mut isum = [0i32; NR];
                for (group, a4) in block.chunks_exact(NR * 4).zip(ab.chunks_exact(4)) {
                    for (s, w4) in isum.iter_mut().zip(group.chunks_exact(4)) {
                        *s += a4[0] as i32 * w4[0] as i32
                            + a4[1] as i32 * w4[1] as i32
                            + a4[2] as i32 * w4[2] as i32
                            + a4[3] as i32 * w4[3] as i32;
                    }
                }
                for j in 0..NR {
                    let sw = scales[b * NR + j];
                    acc[j] = (isum[j] as f32).mul_add(sa[b] * sw, acc[j]);
                }
            }
            let dst = unsafe { out.add(r * ldc + p * NR) };
            for (j, v) in acc.iter().enumerate() {
                unsafe { dst.add(j).write(*v) };
            }
        }
    }
}
