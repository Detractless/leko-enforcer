//! Activation quantizer: one implementation for every CPU, so the codes are the same bits
//! everywhere. Per row and 64-K block: `scale = amax / 127`, `code = round(v * (127 / amax))`
//! (half away from zero) clamped to -127..=127. A block whose amax is zero or not finite gets
//! codes 0 and scale 0. A NaN element gets code 0.

use rayon::prelude::*;

use super::layout::{KBLOCK, QMAX};

/// Exactly `(v * inv).round().clamp(-127.0, 127.0) as i8`, written without a branch so it
/// vectorizes (`f32::round` does not on x86). NaN gives 0.
#[inline(always)]
pub fn code_of(v: f32, inv: f32) -> i8 {
    let y = (v * inv).clamp(-127.5, 127.5);
    let t = y as i32;
    let f = y - t as f32;
    (t + (f >= 0.5) as i32 - (f <= -0.5) as i32).clamp(-127, 127) as i8
}

fn quantize_block(x: &[f32], out: &mut [i8]) -> f32 {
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
    let row = |r: usize, row_codes: &mut [i8], row_scales: &mut [f32], row_wide: Option<&mut [i16]>| {
        for b in 0..nb {
            let span = b * KBLOCK..(b + 1) * KBLOCK;
            row_scales[b] = quantize_block(&src[r * k + span.start..r * k + span.end], &mut row_codes[span]);
        }
        if let Some(w) = row_wide {
            for (d, &c) in w.iter_mut().zip(row_codes.iter()) {
                *d = c as i16;
            }
        }
    };
    let (codes, scales) = (&mut codes[..m * k], &mut scales[..m * nb]);
    if m < 16 {
        for r in 0..m {
            let w = if with_wide { Some(&mut wide[r * k..(r + 1) * k]) } else { None };
            row(r, &mut codes[r * k..(r + 1) * k], &mut scales[r * nb..(r + 1) * nb], w);
        }
        return;
    }
    let rows = codes.par_chunks_mut(k).zip(scales.par_chunks_mut(nb)).enumerate();
    if with_wide {
        rows.zip(wide[..m * k].par_chunks_mut(k)).for_each(|((r, (c, s)), w)| row(r, c, s, Some(w)));
    } else {
        rows.for_each(|(r, (c, s))| row(r, c, s, None));
    }
}
