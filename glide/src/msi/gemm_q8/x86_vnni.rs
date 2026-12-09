//! x86 VNNI q8 tiles. `vpdpbusd` multiplies unsigned bytes by signed bytes, so each activation
//! code is flipped to `a + 128` (xor 0x80) and the sum is fixed by subtracting
//! `128 * colsum(w)`. The non-saturating form keeps every i32 sum exact.

#[cfg(target_arch = "x86_64")]
use std::arch::x86_64::*;

#[cfg(target_arch = "x86_64")]
use super::layout::{MR, NR};

/// AVX-512 VNNI: one zmm per 4-K group covers all 16 channels, 6 accumulators.
///
/// # Safety
/// The CPU must support `avx512vnni`, `avx512vl`, `avx512bw` and `avx512f`. Each row pointer
/// must point at `kp` i8 codes, `panel` at `16 * kp` bytes and `colsum` at 16 i32 values.
#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx512vnni,avx512vl,avx512bw,avx512f")]
pub unsafe fn tile_avx512(rows: &[*const u8; MR], panel: *const i8, kp: usize, colsum: *const i32, acc: &mut [i32; MR * NR]) {
    let flip = _mm512_set1_epi32(0x8080_8080_u32 as i32);
    let mut c = [_mm512_setzero_si512(); MR];
    for g in 0..kp / 4 {
        let w = _mm512_loadu_si512(panel.add(g * 64).cast());
        for r in 0..MR {
            let a4 = rows[r].add(g * 4).cast::<i32>().read_unaligned();
            let a = _mm512_xor_si512(_mm512_set1_epi32(a4), flip);
            c[r] = _mm512_dpbusd_epi32(c[r], a, w);
        }
    }
    let fix = _mm512_slli_epi32::<7>(_mm512_loadu_si512(colsum.cast()));
    for r in 0..MR {
        _mm512_storeu_si512(acc.as_mut_ptr().add(r * NR).cast(), _mm512_sub_epi32(c[r], fix));
    }
}

/// AVX-VNNI: two ymm per 4-K group (channels 0..8 and 8..16), 12 accumulators.
///
/// # Safety
/// The CPU must support `avxvnni` and `avx2`. Same pointer rules as `tile_avx512`.
#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avxvnni,avx2")]
pub unsafe fn tile_avx(rows: &[*const u8; MR], panel: *const i8, kp: usize, colsum: *const i32, acc: &mut [i32; MR * NR]) {
    let flip = _mm256_set1_epi32(0x8080_8080_u32 as i32);
    let zero = _mm256_setzero_si256();
    let mut c = [[zero; 2]; MR];
    for g in 0..kp / 4 {
        let w0 = _mm256_loadu_si256(panel.add(g * 64).cast());
        let w1 = _mm256_loadu_si256(panel.add(g * 64 + 32).cast());
        for r in 0..MR {
            let a4 = rows[r].add(g * 4).cast::<i32>().read_unaligned();
            let a = _mm256_xor_si256(_mm256_set1_epi32(a4), flip);
            c[r][0] = _mm256_dpbusd_avx_epi32(c[r][0], a, w0);
            c[r][1] = _mm256_dpbusd_avx_epi32(c[r][1], a, w1);
        }
    }
    let fix0 = _mm256_slli_epi32::<7>(_mm256_loadu_si256(colsum.cast()));
    let fix1 = _mm256_slli_epi32::<7>(_mm256_loadu_si256(colsum.add(8).cast()));
    for r in 0..MR {
        _mm256_storeu_si256(acc.as_mut_ptr().add(r * NR).cast(), _mm256_sub_epi32(c[r][0], fix0));
        _mm256_storeu_si256(acc.as_mut_ptr().add(r * NR + 8).cast(), _mm256_sub_epi32(c[r][1], fix1));
    }
}
