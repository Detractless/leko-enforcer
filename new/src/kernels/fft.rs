// The complex FFT on split real and imaginary parts and the real transforms built on it. Passes may run two at a time or side by side:
// every element still goes through the butterflies of the plain radix-2 passes in their order, so the bits are those of one by one.
use core::slice::from_raw_parts_mut as view_mut;

use super::shuffle::{reversed, transpose, unzip};
use crate::math;
use crate::ops::Fft;
use crate::simd::F32x4;

#[cfg(test)]
mod tests;

// four complex values: real parts, imaginary parts
type C4 = (F32x4, F32x4);

// (a, b) to (a + b * w, a - b * w)
#[inline(always)]
fn fly(a: C4, b: C4, w: C4) -> (C4, C4) {
    let (br, bi) = (b.0.mul(w.0).sub(b.1.mul(w.1)), b.0.mul(w.1).add(b.1.mul(w.0)));
    ((a.0.add(br), a.1.add(bi)), (a.0.sub(br), a.1.sub(bi)))
}

#[inline(always)]
unsafe fn get(zr: *const f32, zi: *const f32, i: usize) -> C4 {
    (F32x4::load(zr.add(i)), F32x4::load(zi.add(i)))
}

#[inline(always)]
unsafe fn put(zr: *mut f32, zi: *mut f32, i: usize, v: C4) {
    v.0.store(zr.add(i));
    v.1.store(zi.add(i));
}

// four twiddles in a row; the inverse turns them around
#[inline(always)]
unsafe fn twiddles(fft: &Fft, at: usize, inverse: bool) -> C4 {
    let w_i = F32x4::load(fft.wi.as_ptr().add(at));
    (F32x4::load(fft.wr.as_ptr().add(at)), if inverse { math::x4::neg(w_i) } else { w_i })
}

// complex FFT in place from bit-reversed order; the inverse turns the twiddles around (no 1 / m)
fn butterflies(zr: &mut [f32], zi: &mut [f32], fft: &Fft, inverse: bool) {
    passes(zr, zi, fft, inverse, 2)
}

// the passes over blocks of `len` and up. A pass's twiddles start at len / 2 - 1.
fn passes(zr: &mut [f32], zi: &mut [f32], fft: &Fft, inverse: bool, mut len: usize) {
    let m = zr.len();
    assert!(zi.len() == m && fft.wr.len() + 1 >= m && fft.wi.len() + 1 >= m);
    while len <= m && len < 8 {
        let half = len / 2;
        for start in (0..m).step_by(len) {
            for j in 0..half {
                let (w_r, w_i) = (fft.wr[half - 1 + j], if inverse { -fft.wi[half - 1 + j] } else { fft.wi[half - 1 + j] });
                let (p, q) = (start + j, start + j + half);
                let (br, bi) = (zr[q] * w_r - zi[q] * w_i, zr[q] * w_i + zi[q] * w_r);
                let (ar, ai) = (zr[p], zi[p]);
                zr[p] = ar + br;
                zi[p] = ai + bi;
                zr[q] = ar - br;
                zi[q] = ai - bi;
            }
        }
        len *= 2;
    }
    let (zr, zi) = (zr.as_mut_ptr(), zi.as_mut_ptr());
    // Safety: every index is below m, every twiddle below m - 1
    unsafe {
        // two passes at a time: one load and one store per element for both
        while 2 * len <= m {
            let quarter = len / 2;
            for start in (0..m).step_by(2 * len) {
                for j in (0..quarter).step_by(4) {
                    let at = [start + j, start + j + quarter, start + j + len, start + j + len + quarter];
                    let w = twiddles(fft, quarter - 1 + j, inverse);
                    let (a, b) = fly(get(zr, zi, at[0]), get(zr, zi, at[1]), w);
                    let (c, d) = fly(get(zr, zi, at[2]), get(zr, zi, at[3]), w);
                    let (a, c) = fly(a, c, twiddles(fft, len - 1 + j, inverse));
                    let (b, d) = fly(b, d, twiddles(fft, len - 1 + j + quarter, inverse));
                    for (i, v) in at.into_iter().zip([a, b, c, d]) {
                        put(zr, zi, i, v);
                    }
                }
            }
            len *= 4;
        }
        if len <= m {
            let half = len / 2;
            for start in (0..m).step_by(len) {
                for j in (0..half).step_by(4) {
                    let (p, q) = (start + j, start + j + half);
                    let (a, b) = fly(get(zr, zi, p), get(zr, zi, q), twiddles(fft, half - 1 + j, inverse));
                    put(zr, zi, p, a);
                    put(zr, zi, q, b);
                }
            }
        }
    }
}

// Bit reversal and the first two passes in one: the four places from 4g on take the inputs k, k + m/2, k + m/4 and k + 3m/4, k the
// reversal of 4g. Four neighbouring k go through both passes side by side, then each quad is stored at its place.
// `frame` holds the m >= 16 inputs as (re, im) pairs.
unsafe fn quads(frame: &[f32], zr: &mut [f32], zi: &mut [f32], fft: &Fft) {
    let m = fft.bitrev.len();
    assert!(m >= 16 && frame.len() >= 2 * m && zr.len() == m && zi.len() == m && fft.wr.len() >= 3 && fft.wi.len() >= 3);
    let w = |j: usize| (F32x4::splat(fft.wr[j]), F32x4::splat(fft.wi[j]));
    let (w2, w4) = (w(0), [w(1), w(2)]);
    let pairs = |k: usize| unzip(F32x4::load(frame.as_ptr().add(2 * k)), F32x4::load(frame.as_ptr().add(2 * k + 4)));
    for k in (0..m / 4).step_by(4) {
        let (a, b) = fly(pairs(k), pairs(k + m / 2), w2);
        let (c, d) = fly(pairs(k + m / 4), pairs(k + 3 * m / 4), w2);
        let (a, c) = fly(a, c, w4[0]);
        let (b, d) = fly(b, d, w4[1]);
        let (re, im) = (transpose([a.0, b.0, c.0, d.0]), transpose([a.1, b.1, c.1, d.1]));
        for i in 0..4 {
            let at = fft.bitrev[k + i] as usize;
            assert!(at + 4 <= m);
            put(zr.as_mut_ptr(), zi.as_mut_ptr(), at, (re[i], im[i]));
        }
    }
}

// the complex FFT of the frame's (re, im) pairs
fn forward(frame: &[f32], zr: &mut [f32], zi: &mut [f32], fft: &Fft) {
    if fft.bitrev.len() >= 16 {
        unsafe { quads(frame, zr, zi, fft) };
        return passes(zr, zi, fft, false, 8);
    }
    for (k, &r) in fft.bitrev.iter().enumerate() {
        zr[r as usize] = frame[2 * k];
        zi[r as usize] = frame[2 * k + 1];
    }
    butterflies(zr, zi, fft, false)
}

// bin k of the real FFT of n = 2m points from the complex one of m
#[inline(always)]
fn bin(zr: &[f32], zi: &[f32], split: &[f32], k: usize) -> (f32, f32) {
    let m = zr.len();
    if k == 0 || k == m {
        return (if k == 0 { zr[0] + zi[0] } else { zr[0] - zi[0] }, 0.0);
    }
    let (ar, ai) = (zr[k], zi[k]);
    let (cr, ci) = (zr[m - k], -zi[m - k]);
    let (er, ei) = (0.5 * (ar + cr), 0.5 * (ai + ci));
    let (or, oi) = (0.5 * (ai - ci), -0.5 * (ar - cr));
    let (wr, wi) = (split[2 * k], split[2 * k + 1]);
    (er + (wr * or - wi * oi), ei + (wr * oi + wi * or))
}

// real FFT of n = 2m points as a complex one of m, bins 0 to `bins` - 1 handed to `out`
pub(super) fn rfft(frame: &[f32], z: &mut [f32], fft: &Fft, tables: &[f32], bins: usize, mut out: impl FnMut(usize, f32, f32)) {
    let m = fft.bitrev.len();
    let (zr, zi) = z.split_at_mut(m);
    forward(frame, zr, zi, fft);
    for k in 0..bins {
        let (re, im) = bin(zr, zi, &tables[m..], k);
        out(k, re, im);
    }
}

// the squared magnitudes of the same bins, four at a time past the first four
pub(super) fn power(frame: &[f32], z: &mut [f32], fft: &Fft, tables: &[f32], power: &mut [f32]) {
    let (m, bins) = (fft.bitrev.len(), power.len());
    let (zr, zi) = z.split_at_mut(m);
    forward(frame, zr, zi, fft);
    let split = &tables[m..];
    let one = |k: usize| {
        let (re, im) = bin(zr, zi, split, k);
        re * re + im * im
    };
    let top = bins.min(m);
    assert!(split.len() >= 2 * top && zi.len() == m);
    let mut k = 4;
    // Safety: k + 3 < m and bins, so the bins k.. and their mirrors m - k - 3.. are inside
    unsafe {
        while k + 4 <= top {
            let (ar, ai) = get(zr.as_ptr(), zi.as_ptr(), k);
            let (cr, ci) = get(zr.as_ptr(), zi.as_ptr(), m - k - 3);
            let (cr, ci) = (reversed(cr), math::x4::neg(reversed(ci)));
            let (half, back) = (F32x4::splat(0.5), F32x4::splat(-0.5));
            let (er, ei) = (half.mul(ar.add(cr)), half.mul(ai.add(ci)));
            let (or, oi) = (half.mul(ai.sub(ci)), back.mul(ar.sub(cr)));
            let (wr, wi) = unzip(F32x4::load(split.as_ptr().add(2 * k)), F32x4::load(split.as_ptr().add(2 * k + 4)));
            let (re, im) = (er.add(wr.mul(or).sub(wi.mul(oi))), ei.add(wr.mul(oi).add(wi.mul(or))));
            re.mul(re).add(im.mul(im)).store(power.as_mut_ptr().add(k));
            k += 4;
        }
    }
    for k in (0..bins.min(4)).chain(k.min(bins)..bins) {
        power[k] = one(k);
    }
}

// the real signal of a half spectrum, as the real part of the inverse DFT of its Hermitian extension (imaginary parts of bins 0 and m ignored), times 1 / n
#[allow(clippy::too_many_arguments)]
pub(super) unsafe fn irfft(a: *mut f32, x: usize, s: usize, si: usize, n: usize, tables: &[f32], fft: &Fft, out: usize, scratch: usize) {
    let m = n / 2;
    let (zr, zi) = view_mut(a.add(scratch), n).split_at_mut(m);
    let split = &tables[m..];
    let bin = |k: usize| (*a.add(x + k * s), if k == 0 || k == m { 0.0 } else { *a.add(x + k * s + si) });
    for k in 0..m {
        let (ar, ai) = bin(k);
        let (cr, ci) = bin(m - k);
        let ci = -ci;
        let (er, ei) = (0.5 * (ar + cr), 0.5 * (ai + ci));
        let (dr, di) = (0.5 * (ar - cr), 0.5 * (ai - ci));
        let (wr, wi) = (split[2 * k], -split[2 * k + 1]);
        let (or, oi) = (dr * wr - di * wi, dr * wi + di * wr);
        let r = fft.bitrev[k] as usize;
        zr[r] = er - oi;
        zi[r] = ei + or;
    }
    butterflies(zr, zi, fft, true);
    let scale = 1.0 / m as f32;
    let o = view_mut(a.add(out), n);
    for j in 0..m {
        o[2 * j] = zr[j] * scale;
        o[2 * j + 1] = zi[j] * scale;
    }
}
