//! The activation quantizer of the lab base (0b9e88c), frozen: scalar, one row per rayon task.
//! Codes, wide rows and scales are the bits of the shipped `quantize_rows`. The VNNI probe lanes
//! add a finish step that turns the shipped codes into what their tile reads.

use rayon::prelude::*;

use crate::msi::gemm_q8::layout::quantize_block;
use crate::msi::gemm_q8::{quantize_rows, KBLOCK};

/// Which quantizer fills a lane's activation buffers.
#[derive(Clone, Copy, PartialEq, Debug)]
#[cfg_attr(not(target_arch = "x86_64"), allow(dead_code))]
pub enum Quant {
    /// The shipped `quantize_rows`.
    Shipped,
    /// Scalar per row: the lab base.
    Scalar,
    /// Shipped, then every code flipped to `a + 128` (read as u8).
    Flipped,
    /// Shipped, then `-128 * rowsum` per K block as i32 at the head of each wide row.
    RowSums,
}

pub fn quantize(q: Quant, src: &[f32], m: usize, k: usize, codes: &mut [i8], wide: &mut [i16], scales: &mut [f32]) {
    match q {
        Quant::Shipped => quantize_rows(src, m, k, codes, wide, scales),
        Quant::Scalar => scalar_rows(src, m, k, codes, wide, scales),
        Quant::Flipped | Quant::RowSums => quantize_rows(src, m, k, codes, &mut [], scales),
    }
    finish(q, m, k, codes, wide);
}

/// Turns shipped codes into what the lane's tile reads; nothing for the plain quantizers.
pub fn finish(q: Quant, m: usize, k: usize, codes: &mut [i8], wide: &mut [i16]) {
    match q {
        Quant::Shipped | Quant::Scalar => {}
        Quant::Flipped => codes[..m * k].par_chunks_mut(k).for_each(|row| row.iter_mut().for_each(|c| *c ^= i8::MIN)),
        Quant::RowSums => codes[..m * k].par_chunks(k).zip(wide[..m * k].par_chunks_mut(k)).for_each(|(row, starts)| {
            for (b, block) in row.chunks_exact(KBLOCK).enumerate() {
                let start = -128 * block.iter().map(|&c| c as i32).sum::<i32>();
                // SAFETY: one i32 per K block fits in the first 4 * k / 64 bytes of a 2 * k byte row.
                unsafe { starts.as_mut_ptr().cast::<i32>().add(b).write_unaligned(start) };
            }
        }),
    }
}

/// Rows one by one when `m < 16`, else one row per rayon task.
fn scalar_rows(src: &[f32], m: usize, k: usize, codes: &mut [i8], wide: &mut [i16], scales: &mut [f32]) {
    let nb = k / KBLOCK;
    let (src, codes, wide, scales) = (&src[..m * k], &mut codes[..m * k], &mut wide[..m * k], &mut scales[..m * nb]);
    if m < 16 {
        for r in 0..m {
            let span = r * k..(r + 1) * k;
            row_scalar(&src[span.clone()], &mut codes[span.clone()], &mut scales[r * nb..(r + 1) * nb], &mut wide[span]);
        }
        return;
    }
    let rows = src.par_chunks(k).zip(codes.par_chunks_mut(k)).zip(scales.par_chunks_mut(nb));
    rows.zip(wide.par_chunks_mut(k)).for_each(|(((s, c), sc), w)| row_scalar(s, c, sc, w));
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
