//! Plain AVX2 q8 tile with exact i16 widening: weights are widened with `_mm256_cvtepi8_epi16`
//! and multiplied by pre-widened activations with `_mm256_madd_epi16`, which cannot saturate
//! on codes within -127..=127. Two passes of 8 channels keep 12 accumulators in registers.

#[cfg(target_arch = "x86_64")]
use std::arch::x86_64::*;

#[cfg(target_arch = "x86_64")]
use super::layout::{MR, NR};

/// Same contract as `portable::tile`, except each row pointer points at `kp` i16 codes (the
/// widened activations).
///
/// # Safety
/// The CPU must support AVX2. Each row pointer must point at `kp` i16 values and `panel` at
/// `16 * kp` bytes.
#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2")]
pub unsafe fn tile(rows: &[*const u8; MR], panel: *const i8, kp: usize, _colsum: *const i32, acc: &mut [i32; MR * NR]) {
    for half in 0..2 {
        let zero = _mm256_setzero_si256();
        let mut c = [[zero; 2]; MR];
        for g in 0..kp / 4 {
            let b = panel.add(g * 64 + half * 32);
            let w0 = _mm256_cvtepi8_epi16(_mm_loadu_si128(b.cast()));
            let w1 = _mm256_cvtepi8_epi16(_mm_loadu_si128(b.add(16).cast()));
            for r in 0..MR {
                // Four i16 codes, repeated in every 64-bit lane: one broadcast load.
                let a4 = rows[r].cast::<i16>().add(g * 4).cast::<i64>().read_unaligned();
                let a = _mm256_set1_epi64x(a4);
                c[r][0] = _mm256_add_epi32(c[r][0], _mm256_madd_epi16(w0, a));
                c[r][1] = _mm256_add_epi32(c[r][1], _mm256_madd_epi16(w1, a));
            }
        }
        for r in 0..MR {
            // Lanes hold pair sums [ch0 k01, ch0 k23, ch1 ...]; add the pairs, then fix the order.
            let sums = _mm256_hadd_epi32(c[r][0], c[r][1]);
            let ordered = _mm256_permute4x64_epi64::<0xD8>(sums);
            _mm256_storeu_si256(acc.as_mut_ptr().add(r * NR + half * 8).cast(), ordered);
        }
    }
}
