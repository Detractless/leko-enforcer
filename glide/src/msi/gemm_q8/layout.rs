//! The q8 block layout (format v2). A weight matrix `W[n][k]` (n output channels, k inputs) is
//! stored as panels of 16 channels. Inside a panel K is cut into 64-wide blocks, and each block
//! into 16 groups of 4: byte `(kk / 4) * 64 + j * 4 + kk % 4` of the panel holds channel `j`,
//! K index `kk`. Every channel and 64-K block has its own f32 scale and an i32 sum of its codes
//! (the column sum the VNNI kernels need). Scales and column sums are indexed
//! `[(p * nb + b) * 16 + j]` with `nb = k / 64`. No N or K tails exist: `n % 16 == 0` and
//! `k % 64 == 0` are hard invariants.

use std::ops::Range;

use rayon::prelude::*;

pub use super::{KBLOCK, NR};

/// Largest code magnitude: codes are -127..=127, so `-128` never appears.
pub const QMAX: f32 = 127.0;
/// Alignment of every section and tensor in the q8 file.
pub const SECTION_ALIGN: usize = 256;

pub fn align256(v: usize) -> usize {
    v.next_multiple_of(SECTION_ALIGN)
}

/// Byte ranges of the three sections of one packed matrix, relative to its start.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Q8bSections {
    pub codes: Range<usize>,
    pub scales: Range<usize>,
    pub colsums: Range<usize>,
    pub total: usize,
}

/// Section layout of an `n` by `k` matrix, or `None` when `n % 16 != 0`, `k % 64 != 0`, either is
/// zero, or the sizes overflow.
pub fn q8b_sections(n: usize, k: usize) -> Option<Q8bSections> {
    if n == 0 || k == 0 || n % NR != 0 || k % KBLOCK != 0 {
        return None;
    }
    let codes_end = n.checked_mul(k)?;
    let scales_start = codes_end.checked_next_multiple_of(SECTION_ALIGN)?;
    let scales_end = scales_start.checked_add(n.checked_mul(k / KBLOCK)?.checked_mul(4)?)?;
    let colsums_start = scales_end.checked_next_multiple_of(SECTION_ALIGN)?;
    let colsums_end = colsums_start.checked_add(n.checked_mul(k / KBLOCK)?.checked_mul(4)?)?;
    Some(Q8bSections {
        codes: 0..codes_end,
        scales: scales_start..scales_end,
        colsums: colsums_start..colsums_end,
        total: colsums_end.checked_next_multiple_of(SECTION_ALIGN)?,
    })
}

/// A packed matrix in memory: borrowed codes, scales and column sums.
#[derive(Clone, Copy)]
pub struct Q8Matrix<'a> {
    pub n: usize,
    pub k: usize,
    pub codes: &'a [i8],
    pub scales: &'a [f32],
    pub colsums: &'a [i32],
}

impl Q8Matrix<'_> {
    /// Scale blocks along K.
    pub fn nb(&self) -> usize {
        self.k / KBLOCK
    }

    /// Checks the shape invariants and that the three parts have the sizes `n` and `k` need.
    pub fn sizes_match(&self) -> bool {
        let nb = self.nb();
        self.n % NR == 0
            && self.k % KBLOCK == 0
            && self.n > 0
            && self.k > 0
            && self.codes.len() == self.n * self.k
            && self.scales.len() == self.n * nb
            && self.colsums.len() == self.n * nb
    }
}

/// Packs one panel: `rows` is 16 channels of `k` row-major codes. Writes the panel bytes and the
/// column sums (`[b * 16 + j]`, `k / 64` blocks).
pub fn pack_panel(rows: &[i8], k: usize, codes: &mut [i8], colsums: &mut [i32]) {
    debug_assert!(rows.len() == NR * k && codes.len() == NR * k && colsums.len() == NR * (k / KBLOCK));
    colsums.fill(0);
    for j in 0..NR {
        for (kk, &c) in rows[j * k..(j + 1) * k].iter().enumerate() {
            codes[(kk / 4) * NR * 4 + j * 4 + kk % 4] = c;
            colsums[(kk / KBLOCK) * NR + j] += c as i32;
        }
    }
}

/// An owned packed matrix with 256-byte aligned sections, for tests and tools.
pub struct BlockMatrixBuf {
    n: usize,
    k: usize,
    bytes: Vec<u8>,
    offset: usize,
    sections: Q8bSections,
}

impl BlockMatrixBuf {
    /// Builds from row-major `codes[n][k]` and row-major `scales[n][k / 64]`.
    pub fn from_codes(n: usize, k: usize, codes: &[i8], scales: &[f32]) -> Self {
        let sections = q8b_sections(n, k).expect("n % 16 == 0 and k % 64 == 0");
        let nb = k / KBLOCK;
        assert_eq!(codes.len(), n * k, "from_codes codes shape");
        assert_eq!(scales.len(), n * nb, "from_codes scales shape");
        let mut bytes = vec![0u8; sections.total + SECTION_ALIGN];
        let offset = bytes.as_ptr().align_offset(SECTION_ALIGN);
        let body = &mut bytes[offset..offset + sections.total];
        let (code_part, rest) = body.split_at_mut(sections.scales.start);
        let (scale_part, col_part) = rest.split_at_mut(sections.colsums.start - sections.scales.start);
        // SAFETY: the sections are 256-aligned inside a 256-aligned body; i8/f32/i32 take any bits.
        let (codes_out, scales_out, cols_out) = unsafe {
            (
                std::slice::from_raw_parts_mut(code_part.as_mut_ptr().cast::<i8>(), n * k),
                std::slice::from_raw_parts_mut(scale_part.as_mut_ptr().cast::<f32>(), n * nb),
                std::slice::from_raw_parts_mut(col_part.as_mut_ptr().cast::<i32>(), n * nb),
            )
        };
        for p in 0..n / NR {
            pack_panel(
                &codes[p * NR * k..(p + 1) * NR * k],
                k,
                &mut codes_out[p * NR * k..(p + 1) * NR * k],
                &mut cols_out[p * NR * nb..(p + 1) * NR * nb],
            );
            for b in 0..nb {
                for j in 0..NR {
                    scales_out[(p * nb + b) * NR + j] = scales[(p * NR + j) * nb + b];
                }
            }
        }
        Self { n, k, bytes, offset, sections }
    }

    pub fn view(&self) -> Q8Matrix<'_> {
        let (n, k, s) = (self.n, self.k, &self.sections);
        let body = &self.bytes[self.offset..self.offset + s.total];
        // SAFETY: from_codes laid these sections out aligned and in bounds.
        unsafe {
            Q8Matrix {
                n,
                k,
                codes: std::slice::from_raw_parts(body.as_ptr().cast(), n * k),
                scales: std::slice::from_raw_parts(body[s.scales.start..].as_ptr().cast(), s.scales.len() / 4),
                colsums: std::slice::from_raw_parts(body[s.colsums.start..].as_ptr().cast(), s.colsums.len() / 4),
            }
        }
    }
}

/// Activation buffers for one GEMM call: `m` rows of `k` codes, `k / 64` scales per row
/// (row-major), and, for the plain AVX2 kernel only, the same codes widened to i16.
pub struct Q8Rows<'a> {
    pub m: usize,
    pub k: usize,
    pub codes: &'a [i8],
    pub wide: &'a [i16],
    pub scales: &'a [f32],
}

// Activation quantizer: one implementation for every CPU, so the codes are the same bits
// everywhere. Per row and 64-K block: `scale = amax / 127`, `code = round(v * (127 / amax))`
// (half away from zero) clamped to -127..=127. A block whose amax is zero or not finite gets
// codes 0 and scale 0. A NaN element gets code 0.

/// Exactly `(v * inv).round().clamp(-127.0, 127.0) as i8`, written without a branch so it
/// vectorizes (`f32::round` does not on x86). NaN gives 0.
#[inline(always)]
pub fn code_of(v: f32, inv: f32) -> i8 {
    let y = (v * inv).clamp(-127.5, 127.5);
    let t = y as i32;
    let f = y - t as f32;
    (t + (f >= 0.5) as i32 - (f <= -0.5) as i32).clamp(-127, 127) as i8
}

pub fn quantize_block(x: &[f32], out: &mut [i8]) -> f32 {
    let amax = x.iter().fold(0.0f32, |m, v| m.max(v.abs()));
    if amax == 0.0 || !amax.is_finite() {
        out.fill(0);
        return 0.0;
    }
    let inv = QMAX / amax;
    for (o, &v) in out.iter_mut().zip(x) {
        *o = code_of(v, inv);
    }
    amax / QMAX
}

/// One row: scalar reference path, used off x86 or without AVX2.
fn quantize_row_scalar(src: &[f32], codes: &mut [i8], scales: &mut [f32], wide: Option<&mut [i16]>) {
    for (b, s) in scales.iter_mut().enumerate() {
        let span = b * KBLOCK..(b + 1) * KBLOCK;
        *s = quantize_block(&src[span.clone()], &mut codes[span]);
    }
    if let Some(w) = wide {
        for (d, &c) in w.iter_mut().zip(codes.iter()) {
            *d = c as i16;
        }
    }
}

/// Test builds also accept the raw cpuid bits, so Rosetta (which runs AVX2 but hides OSXSAVE) works.
#[cfg(all(target_arch = "x86_64", test))]
fn has_avx2() -> bool {
    use std::arch::x86_64::{__cpuid, __cpuid_count};
    // SAFETY: cpuid exists on every x86_64 CPU.
    let (a, b) = unsafe { (__cpuid(1).ecx, __cpuid_count(7, 0).ebx) };
    std::arch::is_x86_feature_detected!("avx2") || (a & (1 << 28) != 0 && a & (1 << 12) != 0 && b & (1 << 5) != 0)
}

#[cfg(all(target_arch = "x86_64", not(test)))]
fn has_avx2() -> bool {
    std::arch::is_x86_feature_detected!("avx2")
}

fn quantize_row(src: &[f32], codes: &mut [i8], scales: &mut [f32], wide: Option<&mut [i16]>) {
    #[cfg(target_arch = "x86_64")]
    if has_avx2() {
        // SAFETY: avx2 detected; slices hold `scales.len() * 64` values each (asserted by the caller).
        unsafe { quantize_row_avx2(src, codes, scales, wide) };
        return;
    }
    quantize_row_scalar(src, codes, scales, wide)
}

/// Same arithmetic as `quantize_block` / `code_of`, 8 lanes at a time, so the bits are equal.
/// NaN lanes are zeroed before the clamp (scalar: NaN gives code 0); `max_ps(x, acc)` keeps `acc`
/// when `x` is NaN, like `f32::max`.
#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2")]
unsafe fn quantize_row_avx2(src: &[f32], codes: &mut [i8], scales: &mut [f32], mut wide: Option<&mut [i16]>) {
    use std::arch::x86_64::*;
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

/// Quantizes `m` rows of `src[m][k]` into `codes[m][k]` and `scales[m][k / 64]`; fills
/// `wide[m][k]` with the same codes as i16 when `wide` is not empty.
pub fn quantize_rows(src: &[f32], m: usize, k: usize, codes: &mut [i8], wide: &mut [i16], scales: &mut [f32]) {
    assert!(k % KBLOCK == 0, "quantize_rows needs k % 64 == 0");
    let nb = k / KBLOCK;
    assert!(src.len() >= m * k && codes.len() >= m * k && scales.len() >= m * nb, "quantize_rows shape");
    assert!(wide.is_empty() || wide.len() >= m * k, "quantize_rows wide shape");
    if m == 0 || k == 0 {
        return;
    }
    let with_wide = !wide.is_empty();
    let (src, codes, scales) = (&src[..m * k], &mut codes[..m * k], &mut scales[..m * nb]);
    if m < 16 {
        for r in 0..m {
            let w = if with_wide { Some(&mut wide[r * k..(r + 1) * k]) } else { None };
            quantize_row(&src[r * k..(r + 1) * k], &mut codes[r * k..(r + 1) * k], &mut scales[r * nb..(r + 1) * nb], w);
        }
        return;
    }
    // Four rows per rayon task keeps the split overhead small next to the work.
    const TASK: usize = 4;
    let rows = src.par_chunks(k * TASK).zip(codes.par_chunks_mut(k * TASK)).zip(scales.par_chunks_mut(nb * TASK));
    let run = |((s, c), sc): ((&[f32], &mut [i8]), &mut [f32]), mut w: Option<&mut [i16]>| {
        for i in 0..sc.len() / nb {
            let wi = w.as_deref_mut().map(|w| &mut w[i * k..(i + 1) * k]);
            quantize_row(&s[i * k..(i + 1) * k], &mut c[i * k..(i + 1) * k], &mut sc[i * nb..(i + 1) * nb], wi);
        }
    };
    if with_wide {
        rows.zip(wide[..m * k].par_chunks_mut(k * TASK)).for_each(|(r, w)| run(r, Some(w)));
    } else {
        rows.for_each(|r| run(r, None));
    }
}
