//! Exact AVX2 + FMA block tile with the roles transposed: a vector holds 8 activation ROWS of one
//! K pair (i16, the interleaved layout of `layout::widen_group`) and one channel's weight K pair
//! is a broadcast `i32` from the pre-widened panel (`widen_panels`). `_mm256_madd_epi16` then
//! gives one exact i32 per (row, channel) with no horizontal add and no conversion in the hot
//! loop. No `maddubs` form (which saturates) is used anywhere.
//!
//! Per 64-K block, 32 K pairs are summed into i32 accumulators (at most 12 of them: up to 16 rows
//! by 6 channels, plus 2 row vectors and 1 broadcast). Then, per channel and row vector,
//! `facc = fma(isum as f32, sa * sw, facc)` with `sa` the 8 row scales and `sw` the channel
//! scale: the accumulation contract of `portable`. The f32 accumulators live on the stack for
//! the panel and are transposed into C at its end.

use super::kernel_choice::{Q8Kernel, TileEntry};
#[cfg(target_arch = "x86_64")]
use super::layout::QMAX;
use super::TileFn;
#[cfg(target_arch = "x86_64")]
use super::{PanelRun, RowTile, KBLOCK, NR, WIDE_K_MAX};
#[cfg(target_arch = "x86_64")]
use std::arch::x86_64::*;

/// Rows per tile: two vectors of 8 rows.
const MR: usize = 16;

#[cfg(target_arch = "x86_64")]
const TILE: Option<TileFn> = Some(tile);
#[cfg(not(target_arch = "x86_64"))]
const TILE: Option<TileFn> = None;

pub const ENTRY: TileEntry = TileEntry {
    kernel: Q8Kernel::Avx2,
    mr: MR,
    ready: true,
    detected,
    tile: TILE,
    // Widens weight panels to i16 pairs; the driver runs it once per work item.
    #[cfg(target_arch = "x86_64")]
    widen: Some(widen_panels),
    #[cfg(not(target_arch = "x86_64"))]
    widen: None,
};

/// Quantizes one group of up to 8 activation rows (see `quantize_group`).
pub type GroupQuantFn = unsafe fn(src: &[f32], k: usize, codes: &mut [i8], scales: &mut [f32], wide: Option<&mut [i16]>);

/// The AVX2 group quantizer when this CPU runs it. Its codes and scales are the bits of the
/// scalar `layout::quantize_block`, so every kernel may read them.
pub fn group_quantizer() -> Option<GroupQuantFn> {
    #[cfg(target_arch = "x86_64")]
    if detected() {
        return Some(quantize_group);
    }
    None
}

#[cfg(target_arch = "x86_64")]
pub fn detected() -> bool {
    use std::arch::is_x86_feature_detected as has;
    has!("avx2") && has!("fma") || cfg!(test) && raw_cpuid_has_avx2_fma()
}

/// Test builds also accept the raw cpuid bits: Rosetta runs AVX2 and FMA but hides OSXSAVE.
#[cfg(target_arch = "x86_64")]
fn raw_cpuid_has_avx2_fma() -> bool {
    let (l1, l7) = (__cpuid(1), __cpuid_count(7, 0));
    l1.ecx & (1 << 28) != 0 && l1.ecx & (1 << 12) != 0 && l7.ebx & (1 << 5) != 0
}

#[cfg(not(target_arch = "x86_64"))]
pub fn detected() -> bool {
    false
}

/// Quantizes `codes.len() / k` rows (at most 8) of `src` per 64-K block with the arithmetic of
/// `layout::quantize_block` and `code_of`, 8 lanes at a time, so the bits are equal. NaN lanes
/// are zeroed before the clamp (scalar: NaN gives code 0); `max_ps(x, acc)` keeps `acc` when `x`
/// is NaN, like `f32::max`. With `wide`, also writes the group in the interleaved layout of
/// `layout::widen_group` (missing rows zero): an 8 x 8 transpose of the rows' K pairs.
///
/// # Safety
/// The CPU must support `avx2`; `src` holds the rows, `scales` `k / 64` values per row and
/// `wide` `8 * k` values.
#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2")]
unsafe fn quantize_group(src: &[f32], k: usize, codes: &mut [i8], scales: &mut [f32], wide: Option<&mut [i16]>) {
    let (nb, rows) = (k / KBLOCK, codes.len() / k);
    debug_assert!(rows <= 8 && src.len() >= rows * k && scales.len() >= rows * nb);
    debug_assert!(wide.as_ref().is_none_or(|w| w.len() >= 8 * k));
    let (abs, lo, hi) = (_mm256_castsi256_ps(_mm256_set1_epi32(0x7fff_ffff)), _mm256_set1_ps(-127.5), _mm256_set1_ps(127.5));
    let (half, nhalf) = (_mm256_set1_ps(0.5), _mm256_set1_ps(-0.5));
    let (qlo, qhi) = (_mm256_set1_epi32(-127), _mm256_set1_epi32(127));
    let wide = wide.map_or(std::ptr::null_mut(), |w| w.as_mut_ptr());
    for b in 0..nb {
        // Per row, the block's 64 codes as i16: 4 vectors of 8 K pairs.
        let mut w16 = [[_mm256_setzero_si256(); 4]; 8];
        for i in 0..rows {
            let x = src.as_ptr().add(i * k + b * KBLOCK);
            let mut v = [_mm256_setzero_ps(); 8];
            let mut m = _mm256_setzero_ps();
            for (j, vj) in v.iter_mut().enumerate() {
                *vj = _mm256_loadu_ps(x.add(j * 8));
                m = _mm256_max_ps(_mm256_and_ps(*vj, abs), m);
            }
            let m = _mm_max_ps(_mm256_castps256_ps128(m), _mm256_extractf128_ps::<1>(m));
            let m = _mm_max_ps(m, _mm_movehl_ps(m, m));
            let amax = _mm_cvtss_f32(_mm_max_ss(m, _mm_shuffle_ps::<1>(m, m)));
            let dst = codes.as_mut_ptr().add(i * k + b * KBLOCK);
            if amax == 0.0 || !amax.is_finite() {
                _mm256_storeu_si256(dst.cast(), _mm256_setzero_si256());
                _mm256_storeu_si256(dst.add(32).cast(), _mm256_setzero_si256());
                scales[i * nb + b] = 0.0;
                continue;
            }
            let inv = _mm256_set1_ps(QMAX / amax);
            let mut q = [_mm256_setzero_si256(); 8];
            for (qj, vj) in q.iter_mut().zip(&v) {
                let y = _mm256_mul_ps(*vj, inv);
                let y = _mm256_and_ps(y, _mm256_cmp_ps::<_CMP_ORD_Q>(y, y));
                let y = _mm256_min_ps(_mm256_max_ps(y, lo), hi);
                let t = _mm256_cvttps_epi32(y);
                let f = _mm256_sub_ps(y, _mm256_cvtepi32_ps(t));
                let up = _mm256_castps_si256(_mm256_cmp_ps::<_CMP_GE_OQ>(f, half));
                let down = _mm256_castps_si256(_mm256_cmp_ps::<_CMP_LE_OQ>(f, nhalf));
                let r = _mm256_add_epi32(_mm256_sub_epi32(t, up), down);
                *qj = _mm256_max_epi32(_mm256_min_epi32(r, qhi), qlo);
            }
            // packs works per 128-bit lane; permute4x64 with 0xD8 restores element order.
            w16[i] = [0, 2, 4, 6].map(|j| _mm256_permute4x64_epi64::<0xD8>(_mm256_packs_epi32(q[j], q[j + 1])));
            for (j, pair) in [(0, 1), (2, 3)].into_iter().enumerate() {
                let c8 = _mm256_packs_epi16(w16[i][pair.0], w16[i][pair.1]);
                _mm256_storeu_si256(dst.add(j * 32).cast(), _mm256_permute4x64_epi64::<0xD8>(c8));
            }
            scales[i * nb + b] = amax / QMAX;
        }
        if wide.is_null() {
            continue;
        }
        for (g, out) in (0..4).map(|g| (g, wide.add((b * KBLOCK + g * 16) * 8))) {
            // Lane `e` of row vector `i` is K pair `e` of row `i`; transpose to [pair][row].
            let r = |i: usize| w16[i][g];
            let t = [0, 2, 4, 6].map(|i| (_mm256_unpacklo_epi32(r(i), r(i + 1)), _mm256_unpackhi_epi32(r(i), r(i + 1))));
            let u = [(0, 1), (2, 3)].map(|(a, c)| {
                [
                    _mm256_unpacklo_epi64(t[a].0, t[c].0),
                    _mm256_unpackhi_epi64(t[a].0, t[c].0),
                    _mm256_unpacklo_epi64(t[a].1, t[c].1),
                    _mm256_unpackhi_epi64(t[a].1, t[c].1),
                ]
            });
            for e in 0..4 {
                let (low, high) = (_mm256_permute2x128_si256::<0x20>(u[0][e], u[1][e]), _mm256_permute2x128_si256::<0x31>(u[0][e], u[1][e]));
                _mm256_storeu_si256(out.add(e * 16).cast(), low);
                _mm256_storeu_si256(out.add((e + 4) * 16).cast(), high);
            }
        }
    }
}

/// Widens `panels` packed panels (`k` codes x 16 channels each) into `dst`: per panel `[k / 2]
/// [16 channels][2]` i16, so the pair `(2q, 2q + 1)` of channel `j` is the i32 at `(q * 16 + j)`.
///
/// # Safety
/// The CPU must support `avx2`; `codes` covers `panels * 16 * k` bytes, `dst` as many i16.
#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2")]
pub unsafe fn widen_panels(codes: *const i8, k: usize, panels: usize, dst: *mut i16) {
    // 4 channels x 4 K bytes -> the K pair (0, 1) of the 4 channels, then the pair (2, 3).
    let pairs = _mm_setr_epi8(0, 1, 4, 5, 8, 9, 12, 13, 2, 3, 6, 7, 10, 11, 14, 15);
    for p in 0..panels {
        for g in 0..k / 4 {
            let src = codes.add(p * NR * k + g * 64);
            let out = dst.add(p * NR * k + g * 64);
            for c4 in 0..4 {
                let v = _mm_shuffle_epi8(_mm_loadu_si128(src.add(c4 * 16).cast()), pairs);
                let w = _mm256_cvtepi8_epi16(v);
                _mm_storeu_si128(out.add(c4 * 8).cast(), _mm256_castsi256_si128(w));
                _mm_storeu_si128(out.add(32 + c4 * 8).cast(), _mm256_extracti128_si256(w, 1));
            }
        }
    }
}

/// # Safety
/// The CPU must support `avx2,fma`; pointers as in `TileFn`; `rows.wide` and `run.wpairs` set;
/// `run.k <= WIDE_K_MAX`.
#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2,fma")]
unsafe fn tile(rows: &RowTile, run: &PanelRun, out: *mut f32, ldc: usize) {
    if rows.rows <= 8 {
        panels::<1>(rows, run, out, ldc)
    } else {
        panels::<2>(rows, run, out, ldc)
    }
}

/// `RV` vectors of 8 rows. `SA` holds the 8 row scales per block, transposed once per call.
#[cfg(target_arch = "x86_64")]
#[inline(always)]
unsafe fn panels<const RV: usize>(rows: &RowTile, run: &PanelRun, out: *mut f32, ldc: usize) {
    let (k, nb) = (run.k, run.k / KBLOCK);
    let mut sa = [0.0f32; 16 * (WIDE_K_MAX / KBLOCK)];
    for b in 0..nb {
        for i in 0..RV * 8 {
            sa[b * RV * 8 + i] = *rows.scales[i].add(b);
        }
    }
    for p in 0..run.panels {
        let w = run.wpairs.add(p * NR * k);
        let sw = run.scales.add(p * NR * nb);
        let mut facc = [[_mm256_setzero_ps(); RV]; NR];
        for b in 0..nb {
            let s = sa.as_ptr().add(b * RV * 8);
            if RV == 2 {
                block::<RV, 0, 6>(rows, w, sw, s, b, &mut facc);
                block::<RV, 6, 6>(rows, w, sw, s, b, &mut facc);
                block::<RV, 12, 4>(rows, w, sw, s, b, &mut facc);
            } else {
                block::<RV, 0, 12>(rows, w, sw, s, b, &mut facc);
                block::<RV, 12, 4>(rows, w, sw, s, b, &mut facc);
            }
        }
        // Transpose [channel][row] into C.
        let mut t = [0.0f32; NR * 16];
        for c in 0..NR {
            for g in 0..RV {
                _mm256_storeu_ps(t.as_mut_ptr().add(c * RV * 8 + g * 8), facc[c][g]);
            }
        }
        for r in 0..rows.rows {
            for c in 0..NR {
                *out.add(r * ldc + p * NR + c) = t[c * RV * 8 + r];
            }
        }
    }
}

/// One 64-K block for channels `C0..C0 + NC`: exact i32 sums per (row, channel), then the scaled
/// fma into `facc`.
#[cfg(target_arch = "x86_64")]
#[inline(always)]
unsafe fn block<const RV: usize, const C0: usize, const NC: usize>(
    rows: &RowTile,
    w: *const i16,
    sw: *const f32,
    sa: *const f32,
    b: usize,
    facc: &mut [[__m256; RV]; NR],
) {
    let mut sum = [[_mm256_setzero_si256(); RV]; NC];
    for t in 0..KBLOCK / 2 {
        let q = b * (KBLOCK / 2) + t;
        let mut a = [_mm256_setzero_si256(); RV];
        for g in 0..RV {
            a[g] = _mm256_loadu_si256(rows.wide[g].add(q * 16).cast());
        }
        let wq = w.add(q * 32 + C0 * 2).cast::<i32>();
        for c in 0..NC {
            let v = _mm256_set1_epi32(wq.add(c).read_unaligned());
            for g in 0..RV {
                sum[c][g] = _mm256_add_epi32(sum[c][g], _mm256_madd_epi16(a[g], v));
            }
        }
    }
    let mut sav = [_mm256_setzero_ps(); RV];
    for g in 0..RV {
        sav[g] = _mm256_loadu_ps(sa.add(g * 8));
    }
    for c in 0..NC {
        let swc = _mm256_set1_ps(*sw.add(b * NR + C0 + c));
        for g in 0..RV {
            let f = _mm256_cvtepi32_ps(sum[c][g]);
            facc[C0 + c][g] = _mm256_fmadd_ps(f, _mm256_mul_ps(sav[g], swc), facc[C0 + c][g]);
        }
    }
}
