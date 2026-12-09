//! The shared q8 layout: symmetric per-row quantization and the k4-interleaved weight panels.
//!
//! A weight matrix `W[n][k]` is stored as panels of `NR = 16` output channels. Inside a panel,
//! K is cut into groups of 4, and group `g` holds 64 bytes: channel `j` byte `t` sits at
//! `g * 64 + j * 4 + t`. K is zero-padded to a multiple of 4 and N to a multiple of 16, so
//! every kernel (VNNI, plain AVX2, dotprod, portable) reads the same bytes.

use half::f16;
use rayon::prelude::*;

/// Output channels per panel.
pub const NR: usize = 16;
/// Activation rows per tile.
pub const MR: usize = 6;
/// K values per interleaved group.
pub const KGROUP: usize = 4;
/// Largest code magnitude: codes are -127..=127, so `-128` never appears.
pub const QMAX: f32 = 127.0;

/// K rounded up to a multiple of `KGROUP`.
pub fn padded_k(k: usize) -> usize {
    k.div_ceil(KGROUP) * KGROUP
}

/// N rounded up to a multiple of `NR`.
pub fn padded_n(n: usize) -> usize {
    n.div_ceil(NR) * NR
}

/// Bytes of one packed matrix payload: panels, then f32 scales, then i32 column sums.
pub fn packed_bytes(n: usize, k: usize) -> usize {
    let np = padded_n(n);
    np * padded_k(k) + np * 4 + np * 4
}

/// One weight code: `round(w / scale)` (half away from zero), clamped to -127..=127.
/// A zero scale gives 0.
pub fn weight_code(w: f32, scale: f32) -> i8 {
    if scale == 0.0 {
        return 0;
    }
    (w / scale).round().clamp(-QMAX, QMAX) as i8
}

/// A packed matrix in memory: borrowed panels, scales and column sums.
#[derive(Clone, Copy)]
pub struct Q8Matrix<'a> {
    pub n: usize,
    pub k: usize,
    pub panels: &'a [i8],
    pub scales: &'a [f32],
    pub colsums: &'a [i32],
}

impl Q8Matrix<'_> {
    /// K padded to the group size, the stride of one channel inside its panel.
    pub fn kp(&self) -> usize {
        padded_k(self.k)
    }

    /// Checks that the three parts have the sizes `n` and `k` need.
    pub fn sizes_match(&self) -> bool {
        let np = padded_n(self.n);
        self.panels.len() == np * self.kp() && self.scales.len() == np && self.colsums.len() == np
    }
}

/// An owned packed matrix, as `pack-q8` and the tests build it.
pub struct OwnedQ8Matrix {
    pub n: usize,
    pub k: usize,
    pub panels: Vec<i8>,
    pub scales: Vec<f32>,
    pub colsums: Vec<i32>,
}

impl OwnedQ8Matrix {
    pub fn view(&self) -> Q8Matrix<'_> {
        Q8Matrix { n: self.n, k: self.k, panels: &self.panels, scales: &self.scales, colsums: &self.colsums }
    }
}

/// Quantizes a row-major FP16 matrix `W[n][k]` per output channel (row) and packs it.
/// Scale is `max|w| / 127`; padding channels get scale 0 and zero codes.
pub fn pack_matrix_f16(w: &[f16], n: usize, k: usize) -> OwnedQ8Matrix {
    assert_eq!(w.len(), n * k, "pack_matrix_f16 shape");
    let (np, kp) = (padded_n(n), padded_k(k));
    let mut panels = vec![0i8; np * kp];
    let mut scales = vec![0.0f32; np];
    let mut colsums = vec![0i32; np];
    panels
        .par_chunks_mut((NR * kp).max(1))
        .zip(scales.par_chunks_mut(NR))
        .zip(colsums.par_chunks_mut(NR))
        .enumerate()
        .for_each(|(p, ((panel, sc), cs))| {
            for j in 0..NR {
                let ch = p * NR + j;
                if ch >= n {
                    break;
                }
                let row = &w[ch * k..(ch + 1) * k];
                let max_abs = row.iter().fold(0.0f32, |m, v| m.max(v.to_f32().abs()));
                let scale = max_abs / QMAX;
                sc[j] = scale;
                let mut sum = 0i32;
                for (kk, v) in row.iter().enumerate() {
                    let q = weight_code(v.to_f32(), scale);
                    panel[(kk / KGROUP) * NR * KGROUP + j * KGROUP + kk % KGROUP] = q;
                    sum += q as i32;
                }
                cs[j] = sum;
            }
        });
    OwnedQ8Matrix { n, k, panels, scales, colsums }
}

/// Activation buffers for one GEMM call: `m` rows of `kp` codes, one scale per row, and, for
/// the plain AVX2 kernel only, the same codes widened to i16.
pub struct Q8Rows<'a> {
    pub m: usize,
    pub kp: usize,
    pub codes: &'a [i8],
    pub wide: &'a [i16],
    pub scales: &'a [f32],
}

/// Quantizes `m` rows of `src[m][k]` once per row, the same bits on every CPU:
/// `scale = max|x| / 127`, `code = round(x * (127 / max|x|))` clamped to -127..=127. Writes
/// `codes[m][kp]` with the K padding zeroed, and `wide[m][kp]` when `wide` is not empty.
pub fn quantize_rows(src: &[f32], m: usize, k: usize, codes: &mut [i8], wide: &mut [i16], scales: &mut [f32]) {
    let kp = padded_k(k);
    assert!(src.len() >= m * k && codes.len() >= m * kp && scales.len() >= m, "quantize_rows shape");
    assert!(wide.is_empty() || wide.len() >= m * kp, "quantize_rows wide shape");
    if m == 0 || kp == 0 {
        scales[..m].fill(0.0);
        return;
    }
    let with_wide = !wide.is_empty();
    let wide_rows = if with_wide { &mut wide[..m * kp] } else { &mut [][..] };
    let fill = |(r, (row, scale)): (usize, (&mut [i8], &mut f32)), wide_row: Option<&mut [i16]>| {
        let x = &src[r * k..(r + 1) * k];
        let max_abs = x.iter().fold(0.0f32, |m, v| m.max(v.abs()));
        *scale = max_abs / QMAX;
        let inv = if max_abs > 0.0 { QMAX / max_abs } else { 0.0 };
        for (dst, &v) in row[..k].iter_mut().zip(x) {
            *dst = (v * inv).round().clamp(-QMAX, QMAX) as i8;
        }
        row[k..].fill(0);
        if let Some(w) = wide_row {
            for (dst, &c) in w.iter_mut().zip(row.iter()) {
                *dst = c as i16;
            }
        }
    };
    let rows = codes[..m * kp].par_chunks_mut(kp).zip(scales[..m].par_iter_mut()).enumerate();
    if with_wide {
        rows.zip(wide_rows.par_chunks_mut(kp)).for_each(|(item, w)| fill(item, Some(w)));
    } else {
        rows.for_each(|item| fill(item, None));
    }
}
