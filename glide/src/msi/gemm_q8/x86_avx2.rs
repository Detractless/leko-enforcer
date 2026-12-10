//! Exact AVX2 + FMA block tile (compiled on x86_64 only). Weights are widened with
//! `_mm256_cvtepi8_epi16` and multiplied by the pre-widened i16 activation rows with
//! `_mm256_madd_epi16`: every product pair sum stays far inside i32, and no `maddubs` form (which
//! saturates) is used anywhere.
//!
//! Per 64-K block and 8 channels, two `madd` accumulators hold pair sums (ch0 k01, ch0 k23, ch1
//! k01, ...). `hadd` adds the pairs and leaves channels in the order [0 1 4 5 | 2 3 6 7]; that
//! order is kept for the f32 accumulators (the weight scales are permuted once per block) and
//! undone once per row at the store. Same accumulation contract as `portable`.
//!
//! Also holds the AVX2 body of the activation row quantizer (`quantize_row`).

use std::arch::x86_64::*;

use super::kernel_choice::{Q8Kernel, TileEntry};
use super::layout::QMAX;
use super::{PanelRun, RowTile, KBLOCK, NR};

/// Rows per tile: per row 2 madd sums + 1 f32 accumulator, plus 2 weight vectors and the
/// broadcast activation, make 15 of the 16 ymm registers at 4 rows.
const MR: usize = 4;

pub const ENTRY: TileEntry =
    TileEntry { kernel: Q8Kernel::Avx2, mr: MR, ready: true, detected, tile: Some(tile) };

pub fn detected() -> bool {
    use std::arch::is_x86_feature_detected as has;
    (has!("avx2") && has!("fma")) || raw_cpuid_says_avx2_fma()
}

/// Test builds also accept the raw cpuid bits: Rosetta runs AVX2 and FMA but hides OSXSAVE.
#[cfg(test)]
#[allow(unused_unsafe)]
fn raw_cpuid_says_avx2_fma() -> bool {
    // SAFETY: cpuid exists on every x86_64 CPU (older toolchains mark it unsafe).
    let (leaf1, leaf7) = unsafe { (__cpuid(1).ecx, __cpuid_count(7, 0).ebx) };
    leaf1 & (1 << 28) != 0 && leaf1 & (1 << 12) != 0 && leaf7 & (1 << 5) != 0
}

#[cfg(not(test))]
fn raw_cpuid_says_avx2_fma() -> bool {
    false
}

/// # Safety
/// The CPU must support `avx2,fma`; pointers as in `TileFn`; `rows.wide` must be non-null.
#[target_feature(enable = "avx2,fma")]
unsafe fn tile(rows: &RowTile, run: &PanelRun, out: *mut f32, ldc: usize) {
    let nb = run.k / KBLOCK;
    // The order hadd leaves; the swap 2 <-> 4, 3 <-> 5 is its own inverse.
    let order = _mm256_setr_epi32(0, 1, 4, 5, 2, 3, 6, 7);
    for p in 0..run.panels {
        for half in 0..2 {
            let mut acc = [_mm256_setzero_ps(); MR];
            for b in 0..nb {
                let at = (p * nb + b) * NR + half * 8;
                let w = run.codes.add(p * NR * run.k + b * KBLOCK * NR + half * 32);
                let zero = _mm256_setzero_si256();
                let mut sum = [[zero; 2]; MR];
                for g in 0..KBLOCK / 4 {
                    let w0 = _mm256_cvtepi8_epi16(_mm_loadu_si128(w.add(g * 64).cast()));
                    let w1 = _mm256_cvtepi8_epi16(_mm_loadu_si128(w.add(g * 64 + 16).cast()));
                    for r in 0..MR {
                        let a4 = rows.wide[r].add(b * KBLOCK + g * 4).cast::<i64>().read_unaligned();
                        let a = _mm256_set1_epi64x(a4);
                        sum[r][0] = _mm256_add_epi32(sum[r][0], _mm256_madd_epi16(w0, a));
                        sum[r][1] = _mm256_add_epi32(sum[r][1], _mm256_madd_epi16(w1, a));
                    }
                }
                let sw = _mm256_permutevar8x32_ps(_mm256_loadu_ps(run.scales.add(at)), order);
                for r in 0..MR {
                    let f = _mm256_cvtepi32_ps(_mm256_hadd_epi32(sum[r][0], sum[r][1]));
                    let s = _mm256_mul_ps(_mm256_set1_ps(*rows.scales[r].add(b)), sw);
                    acc[r] = _mm256_fmadd_ps(f, s, acc[r]);
                }
            }
            for r in 0..rows.rows {
                let v = _mm256_permutevar8x32_ps(acc[r], order);
                _mm256_storeu_ps(out.add(r * ldc + p * NR + half * 8), v);
            }
        }
    }
}

/// One activation row for `quantize_rows`: the arithmetic of `layout::quantize_block` and
/// `code_of`, 8 lanes at a time, so codes and scales are the same bits. NaN lanes are zeroed
/// before the clamp (scalar: NaN gives code 0); `max_ps(x, acc)` keeps `acc` when `x` is NaN, like
/// `f32::max`. `wide`, when given, gets the codes as i16.
///
/// # Safety
/// The CPU must support `avx2`; `src` and `codes` (and `wide`, when given) hold
/// `scales.len() * 64` values.
#[target_feature(enable = "avx2")]
pub unsafe fn quantize_row(src: &[f32], codes: &mut [i8], scales: &mut [f32], mut wide: Option<&mut [i16]>) {
    let need = scales.len() * KBLOCK;
    debug_assert!(src.len() >= need && codes.len() >= need && wide.as_deref().map_or(need, |w| w.len()) >= need);
    let (abs, lo, hi) = (_mm256_castsi256_ps(_mm256_set1_epi32(0x7fff_ffff)), _mm256_set1_ps(-127.5), _mm256_set1_ps(127.5));
    let (half, nhalf) = (_mm256_set1_ps(0.5), _mm256_set1_ps(-0.5));
    let (qlo, qhi) = (_mm256_set1_epi32(-127), _mm256_set1_epi32(127));
    for (b, scale) in scales.iter_mut().enumerate() {
        let x = src.as_ptr().add(b * KBLOCK);
        let mut v = [_mm256_setzero_ps(); 8];
        let mut m = _mm256_setzero_ps();
        for (i, vi) in v.iter_mut().enumerate() {
            *vi = _mm256_loadu_ps(x.add(i * 8));
            m = _mm256_max_ps(_mm256_and_ps(*vi, abs), m);
        }
        let m = _mm_max_ps(_mm256_castps256_ps128(m), _mm256_extractf128_ps::<1>(m));
        let m = _mm_max_ps(m, _mm_movehl_ps(m, m));
        let amax = _mm_cvtss_f32(_mm_max_ss(m, _mm_shuffle_ps::<1>(m, m)));
        let dst = codes.as_mut_ptr().add(b * KBLOCK);
        if amax == 0.0 || !amax.is_finite() {
            _mm256_storeu_si256(dst.cast(), _mm256_setzero_si256());
            _mm256_storeu_si256(dst.add(32).cast(), _mm256_setzero_si256());
            if let Some(w) = wide.as_deref_mut() {
                w[b * KBLOCK..(b + 1) * KBLOCK].fill(0);
            }
            *scale = 0.0;
            continue;
        }
        let inv = _mm256_set1_ps(QMAX / amax);
        let mut q = [_mm256_setzero_si256(); 8];
        for (qi, vi) in q.iter_mut().zip(&v) {
            let y = _mm256_mul_ps(*vi, inv);
            let y = _mm256_and_ps(y, _mm256_cmp_ps::<_CMP_ORD_Q>(y, y));
            let y = _mm256_min_ps(_mm256_max_ps(y, lo), hi);
            let t = _mm256_cvttps_epi32(y);
            let f = _mm256_sub_ps(y, _mm256_cvtepi32_ps(t));
            let up = _mm256_castps_si256(_mm256_cmp_ps::<_CMP_GE_OQ>(f, half));
            let down = _mm256_castps_si256(_mm256_cmp_ps::<_CMP_LE_OQ>(f, nhalf));
            let r = _mm256_add_epi32(_mm256_sub_epi32(t, up), down);
            *qi = _mm256_max_epi32(_mm256_min_epi32(r, qhi), qlo);
        }
        // packs works per 128-bit lane; permute4x64 with 0xD8 restores element order.
        let w16 = [0, 2, 4, 6].map(|i| _mm256_permute4x64_epi64::<0xD8>(_mm256_packs_epi32(q[i], q[i + 1])));
        for (i, pair) in [(0, 1), (2, 3)].into_iter().enumerate() {
            let c8 = _mm256_packs_epi16(w16[pair.0], w16[pair.1]);
            _mm256_storeu_si256(dst.add(i * 32).cast(), _mm256_permute4x64_epi64::<0xD8>(c8));
        }
        if let Some(w) = wide.as_deref_mut() {
            let wp = w.as_mut_ptr().add(b * KBLOCK);
            for (i, v16) in w16.iter().enumerate() {
                _mm256_storeu_si256(wp.add(i * 16).cast(), *v16);
            }
        }
        *scale = amax / QMAX;
    }
}
