//! The plain Rust q8 tile: exact i32 sums for any CPU, and the reference for the SIMD kernels.

use super::layout::{KGROUP, MR, NR};

/// `acc[r * 16 + j] = sum over k of a[r][k] * w[j][k]` for one panel and six activation rows.
///
/// # Safety
/// Each row pointer must point at `kp` readable i8 codes, and `panel` at `16 * kp` bytes.
pub unsafe fn tile(rows: &[*const u8; MR], panel: *const i8, kp: usize, _colsum: *const i32, acc: &mut [i32; MR * NR]) {
    acc.fill(0);
    let b = unsafe { std::slice::from_raw_parts(panel, NR * kp) };
    for (r, &row) in rows.iter().enumerate() {
        let a = unsafe { std::slice::from_raw_parts(row.cast::<i8>(), kp) };
        let out = &mut acc[r * NR..(r + 1) * NR];
        for (group, a4) in b.chunks_exact(NR * KGROUP).zip(a.chunks_exact(KGROUP)) {
            for (o, w4) in out.iter_mut().zip(group.chunks_exact(KGROUP)) {
                let mut s = 0i32;
                for t in 0..KGROUP {
                    s += a4[t] as i32 * w4[t] as i32;
                }
                *o += s;
            }
        }
    }
}
