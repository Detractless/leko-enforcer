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
/// (row-major), and, for the plain AVX2 kernel only, the codes in the interleaved i16 layout of
/// `widen_rows` (`wide_len(m, k)` values).
pub struct Q8Rows<'a> {
    pub m: usize,
    pub k: usize,
    pub codes: &'a [i8],
    pub wide: &'a [i16],
    pub scales: &'a [f32],
}

/// Rows per interleaved group of the wide layout.
pub const WIDE_ROWS: usize = 8;

/// Length of the wide buffer for `m` rows: whole groups of 8 rows.
pub fn wide_len(m: usize, k: usize) -> usize {
    m.next_multiple_of(WIDE_ROWS) * k
}

/// Widens up to 8 rows of `k` codes (`codes[rows][k]`) into one group: `[k / 2][8 rows][2]` i16,
/// so element `(q * 8 + i) * 2 + e` is code `2 * q + e` of row `i`. Missing rows are zero.
pub fn widen_group(codes: &[i8], rows: usize, k: usize, wide: &mut [i16]) {
    debug_assert!(rows <= WIDE_ROWS && k % 2 == 0 && codes.len() >= rows * k && wide.len() >= WIDE_ROWS * k);
    for i in 0..WIDE_ROWS {
        for (q, d) in wide[..WIDE_ROWS * k].chunks_exact_mut(2 * WIDE_ROWS).enumerate() {
            let (c0, c1) = if i < rows { (codes[i * k + 2 * q], codes[i * k + 2 * q + 1]) } else { (0, 0) };
            d[2 * i] = c0 as i16;
            d[2 * i + 1] = c1 as i16;
        }
    }
}

/// The wide layout of `m` rows of `codes[m][k]`, group by group (`wide_len(m, k)` values).
pub fn widen_rows(codes: &[i8], m: usize, k: usize, wide: &mut [i16]) {
    for (g, w) in wide[..wide_len(m, k)].chunks_exact_mut(WIDE_ROWS * k).enumerate() {
        let rows = (m - g * WIDE_ROWS).min(WIDE_ROWS);
        widen_group(&codes[g * WIDE_ROWS * k..], rows, k, w);
    }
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

/// Quantizes `m` rows of `src[m][k]` into `codes[m][k]` and `scales[m][k / 64]`; fills `wide`
/// (`wide_len(m, k)` values, see `widen_rows`) with the same codes when `wide` is not empty.
pub fn quantize_rows(src: &[f32], m: usize, k: usize, codes: &mut [i8], wide: &mut [i16], scales: &mut [f32]) {
    assert!(k % KBLOCK == 0, "quantize_rows needs k % 64 == 0");
    let nb = k / KBLOCK;
    assert!(src.len() >= m * k && codes.len() >= m * k && scales.len() >= m * nb, "quantize_rows shape");
    assert!(wide.is_empty() || wide.len() >= wide_len(m, k), "quantize_rows wide shape");
    if m == 0 || k == 0 {
        return;
    }
    let with_wide = !wide.is_empty();
    let fast = super::x86_avx2::group_quantizer();
    // One group of up to 8 rows: quantize, then interleave while the codes are hot in cache.
    let group = |g: usize, group_codes: &mut [i8], group_scales: &mut [f32], group_wide: Option<&mut [i16]>| {
        let rows = group_codes.len() / k;
        let from = &src[g * WIDE_ROWS * k..(g * WIDE_ROWS + rows) * k];
        if let Some(quantize) = fast {
            // SAFETY: the CPU runs it (`group_quantizer`); the group slices hold `rows` rows.
            return unsafe { quantize(from, k, group_codes, group_scales, group_wide) };
        }
        for (i, row) in from.chunks_exact(k).enumerate() {
            for b in 0..nb {
                let span = b * KBLOCK..(b + 1) * KBLOCK;
                group_scales[i * nb + b] = quantize_block(&row[span.clone()], &mut group_codes[i * k + span.start..i * k + span.end]);
            }
        }
        if let Some(w) = group_wide {
            widen_group(group_codes, rows, k, w);
        }
    };
    let (codes, scales) = (&mut codes[..m * k], &mut scales[..m * nb]);
    let groups = m.div_ceil(WIDE_ROWS);
    if m < 16 {
        for g in 0..groups {
            let (r0, r1) = (g * WIDE_ROWS, ((g + 1) * WIDE_ROWS).min(m));
            let w = if with_wide { Some(&mut wide[g * WIDE_ROWS * k..(g + 1) * WIDE_ROWS * k]) } else { None };
            group(g, &mut codes[r0 * k..r1 * k], &mut scales[r0 * nb..r1 * nb], w);
        }
        return;
    }
    let items = codes.par_chunks_mut(WIDE_ROWS * k).zip(scales.par_chunks_mut(WIDE_ROWS * nb)).enumerate();
    if with_wide {
        items
            .zip(wide[..groups * WIDE_ROWS * k].par_chunks_mut(WIDE_ROWS * k))
            .for_each(|((g, (c, s)), w)| group(g, c, s, Some(w)));
    } else {
        items.for_each(|(g, (c, s))| group(g, c, s, None));
    }
}
