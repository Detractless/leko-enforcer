//! aarch64 `dotprod` q8 tile: `sdot` multiplies i8 activations by i8 weights directly, so the
//! sums need no offset fix. Lane `j` of each accumulator is output channel `j`.

#[cfg(target_arch = "aarch64")]
use std::arch::aarch64::*;

#[cfg(target_arch = "aarch64")]
use super::layout::{MR, NR};

/// Same contract as `portable::tile`, using 24 `int32x4` accumulators.
///
/// # Safety
/// The CPU must support `dotprod`. Each row pointer must point at `kp` i8 codes and `panel` at
/// `16 * kp` bytes.
#[cfg(target_arch = "aarch64")]
#[target_feature(enable = "dotprod")]
pub unsafe fn tile(rows: &[*const u8; MR], panel: *const i8, kp: usize, _colsum: *const i32, acc: &mut [i32; MR * NR]) {
    let zero = vdupq_n_s32(0);
    let mut c = [[zero; 4]; MR];
    for g in 0..kp / 4 {
        let b = panel.add(g * 64);
        let w = [vld1q_s8(b), vld1q_s8(b.add(16)), vld1q_s8(b.add(32)), vld1q_s8(b.add(48))];
        for r in 0..MR {
            let a4 = rows[r].add(g * 4).cast::<i32>().read_unaligned();
            let a = vreinterpretq_s8_s32(vdupq_n_s32(a4));
            for q in 0..4 {
                c[r][q] = vdotq_s32(c[r][q], w[q], a);
            }
        }
    }
    for r in 0..MR {
        for q in 0..4 {
            vst1q_s32(acc.as_mut_ptr().add(r * NR + q * 4), c[r][q]);
        }
    }
}
