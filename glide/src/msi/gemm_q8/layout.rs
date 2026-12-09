//! The q8 block layout (format v2). A weight matrix `W[n][k]` (n output channels, k inputs) is
//! stored as panels of 16 channels. Inside a panel K is cut into 64-wide blocks, and each block
//! into 16 groups of 4: byte `(kk / 4) * 64 + j * 4 + kk % 4` of the panel holds channel `j`,
//! K index `kk`. Every channel and 64-K block has its own f32 scale and an i32 sum of its codes
//! (the column sum the VNNI kernels need). Scales and column sums are indexed
//! `[(p * nb + b) * 16 + j]` with `nb = k / 64`. No N or K tails exist: `n % 16 == 0` and
//! `k % 64 == 0` are hard invariants.

use std::ops::Range;

pub use super::tile_kernels::{KBLOCK, NR};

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
