//! Plain-Rust 6x16 microkernel. Same block loops and panels as the AVX2 one, so the packing
//! and blocking code is tested on every OS. Each cell is `acc += a * b` in K order, the same
//! unfused sum the scalar loop makes.

use super::{panel_packing, Microkernel, MR, NR};

pub(super) fn kernel() -> Microkernel {
    Microkernel { name: "plain", pack_b: panel_packing::pack_b_software, tile: tile_plain }
}

/// One 6x16 tile of C at `c` with row stride `ldc`. `accumulate` adds to the old values.
///
/// # Safety
/// `a` must hold `kc * MR` values, `b` must hold `kc * NR` values, and `c` must have 6 rows
/// of 16 writable values, `ldc` apart.
unsafe fn tile_plain(kc: usize, a: *const f32, b: *const f32, c: *mut f32, ldc: usize, accumulate: bool) {
    // SAFETY: the caller guarantees the panel lengths and the 6x16 output window.
    let (a, b) = unsafe { (std::slice::from_raw_parts(a, kc * MR), std::slice::from_raw_parts(b, kc * NR)) };
    let mut acc = [[0.0_f32; NR]; MR];
    if accumulate {
        for (r, row) in acc.iter_mut().enumerate() {
            for (j, v) in row.iter_mut().enumerate() {
                // SAFETY: inside the 6x16 window.
                *v = unsafe { *c.add(r * ldc + j) };
            }
        }
    }
    for (ap, bp) in a.chunks_exact(MR).zip(b.chunks_exact(NR)) {
        for (row, &x) in acc.iter_mut().zip(ap) {
            for (v, &y) in row.iter_mut().zip(bp) {
                *v += x * y;
            }
        }
    }
    for (r, row) in acc.iter().enumerate() {
        for (j, &v) in row.iter().enumerate() {
            // SAFETY: inside the 6x16 window.
            unsafe { *c.add(r * ldc + j) = v };
        }
    }
}
