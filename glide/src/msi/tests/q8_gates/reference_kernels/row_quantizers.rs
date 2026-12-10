//! Earlier activation quantizers, frozen, that write the plain wide layout (`wide[m][k]`, row
//! `r` at `r * k`) the base and 6-row tiles read: the scalar one of the lab base (0b9e88c) and the
//! AVX2 one of lab branch e (c6bcf7e). Codes and scales are the bits of the shipped quantizer.

use rayon::prelude::*;

use crate::msi::gemm_q8::layout::quantize_block;
use crate::msi::gemm_q8::{quantize_rows, KBLOCK};

/// Which quantizer fills a lane's activation buffers.
#[derive(Clone, Copy, PartialEq, Debug)]
#[cfg_attr(not(target_arch = "x86_64"), allow(dead_code))]
pub enum Quant {
    /// The shipped `quantize_rows` (interleaved wide groups).
    Shipped,
    /// Scalar per row, plain wide rows: the lab base.
    PlainScalar,
    /// AVX2 per row, plain wide rows: lab branch e.
    PlainAvx2,
}

pub fn quantize(q: Quant, src: &[f32], m: usize, k: usize, codes: &mut [i8], wide: &mut [i16], scales: &mut [f32]) {
    match q {
        Quant::Shipped => quantize_rows(src, m, k, codes, wide, scales),
        Quant::PlainScalar => plain_rows(row_scalar, 1, src, m, k, codes, wide, scales),
        #[cfg(target_arch = "x86_64")]
        Quant::PlainAvx2 => plain_rows(row_avx2, 4, src, m, k, codes, wide, scales),
        #[cfg(not(target_arch = "x86_64"))]
        Quant::PlainAvx2 => plain_rows(row_scalar, 4, src, m, k, codes, wide, scales),
    }
}

type RowFn = fn(src: &[f32], codes: &mut [i8], scales: &mut [f32], wide: &mut [i16]);

/// Rows one by one when `m < 16`, else `task` rows per rayon task (base: 1, branch e: 4).
#[allow(clippy::too_many_arguments)]
fn plain_rows(row: RowFn, task: usize, src: &[f32], m: usize, k: usize, codes: &mut [i8], wide: &mut [i16], scales: &mut [f32]) {
    let nb = k / KBLOCK;
    let (src, codes, wide, scales) = (&src[..m * k], &mut codes[..m * k], &mut wide[..m * k], &mut scales[..m * nb]);
    let run = |(((s, c), sc), w): (((&[f32], &mut [i8]), &mut [f32]), &mut [i16])| {
        for i in 0..sc.len() / nb {
            let span = i * k..(i + 1) * k;
            row(&s[span.clone()], &mut c[span.clone()], &mut sc[i * nb..(i + 1) * nb], &mut w[span]);
        }
    };
    if m < 16 {
        return run((((src, codes), scales), wide));
    }
    let rows = src.par_chunks(k * task).zip(codes.par_chunks_mut(k * task)).zip(scales.par_chunks_mut(nb * task));
    rows.zip(wide.par_chunks_mut(k * task)).for_each(run);
}

fn row_scalar(src: &[f32], codes: &mut [i8], scales: &mut [f32], wide: &mut [i16]) {
    for (b, s) in scales.iter_mut().enumerate() {
        let span = b * KBLOCK..(b + 1) * KBLOCK;
        *s = quantize_block(&src[span.clone()], &mut codes[span]);
    }
    for (d, &c) in wide.iter_mut().zip(codes.iter()) {
        *d = c as i16;
    }
}

#[cfg(target_arch = "x86_64")]
fn row_avx2(src: &[f32], codes: &mut [i8], scales: &mut [f32], wide: &mut [i16]) {
    // SAFETY: the lanes that use it only run when the avx2 kernel is detected.
    unsafe { row_avx2_body(src, codes, scales, wide) }
}

/// Same arithmetic as `quantize_block` / `code_of`, 8 lanes at a time.
#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2")]
unsafe fn row_avx2_body(src: &[f32], codes: &mut [i8], scales: &mut [f32], wide: &mut [i16]) {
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
            wide[b * KBLOCK..(b + 1) * KBLOCK].fill(0);
            *scale = 0.0;
            continue;
        }
        let inv = _mm256_set1_ps(127.0 / amax);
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
        let wp = wide.as_mut_ptr().add(b * KBLOCK);
        for (i, v16) in w16.iter().enumerate() {
            _mm256_storeu_si256(wp.add(i * 16).cast(), *v16);
        }
        *scale = amax / 127.0;
    }
}
