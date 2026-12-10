// Depthwise convolution (one channel per group). Each output is one sum over the taps in order from 0.0: one product then one add
// in the default build, the two fused on the lanes in the `fma` build on aarch64 (`F32x4::mul_add`).
use core::slice::{from_raw_parts as view, from_raw_parts_mut as view_mut};

use super::{epilogue_plane, tap};
use crate::ops::Conv;
use crate::simd::{madd, F32x4};

// channels side by side when they are contiguous, positions side by side when the rows are, else one by one
pub(super) unsafe fn depthwise(a: *mut f32, c: &Conv, [hi, wi, ho, wo]: [usize; 4], w: &[Vec<f32>]) {
    let wt = w[c.w].as_ptr();
    let n = c.c_out;
    if !(c.x.c == 1 && c.out.c == 1) && c.x.w == 1 && c.out.w == 1 && c.stride[1] == 1 {
        return depthwise_rows(a, c, [hi, wi, ho, wo], w);
    }
    let lanes = if c.x.c == 1 && c.out.c == 1 { n & !3 } else { 0 };
    let zero = [0f32; 4];
    for y in 0..ho {
        for x in 0..wo {
            let o = a.add(c.out.off + y * c.out.h + x * c.out.w);
            let mut ch = 0;
            while ch < lanes {
                let mut acc = F32x4::splat(0.0);
                for ky in 0..c.k[0] {
                    let iy = tap(y, ky, c.stride[0], c.dil[0], c.pad[0], hi, c.transposed);
                    for kx in 0..c.k[1] {
                        let ix = tap(x, kx, c.stride[1], c.dil[1], c.pad[1], wi, c.transposed);
                        let xv = match (iy, ix) {
                            (Some(iy), Some(ix)) => F32x4::load(a.add(c.x.off + iy * c.x.h + ix * c.x.w + ch)),
                            _ => F32x4::load(zero.as_ptr()),
                        };
                        acc = xv.mul_add(F32x4::load(wt.add((ky * c.k[1] + kx) * n + ch)), acc);
                    }
                }
                acc.store(o.add(ch));
                ch += 4;
            }
            while ch < n {
                let mut acc = 0f32;
                for ky in 0..c.k[0] {
                    let iy = tap(y, ky, c.stride[0], c.dil[0], c.pad[0], hi, c.transposed);
                    for kx in 0..c.k[1] {
                        let ix = tap(x, kx, c.stride[1], c.dil[1], c.pad[1], wi, c.transposed);
                        let xv = match (iy, ix) {
                            (Some(iy), Some(ix)) => *a.add(c.x.off + iy * c.x.h + ix * c.x.w + ch * c.x.c),
                            _ => 0.0,
                        };
                        acc = madd(xv, *wt.add((ky * c.k[1] + kx) * n + ch), acc);
                    }
                }
                *o.add(ch * c.out.c) = acc;
                ch += 1;
            }
        }
    }
    epilogue_plane(a, c, ho, wo, w);
}

// A transposed conv with unit stride along the row reads input column x + pad - kx * dil: the mirror of a plain one with
// the padding (kw - 1) * dil - pad and the taps in reverse. (padding, offset of tap kx in the padded row), or none when that padding is negative.
#[inline(always)]
fn mirror(c: &Conv) -> Option<(usize, impl Fn(usize) -> usize)> {
    let (kw, dw, pw) = (c.k[1], c.dil[1], c.pad[1]);
    let tr = c.transposed;
    let pad = if tr { ((kw - 1) * dw).checked_sub(pw)? } else { pw };
    Some((pad, move |kx: usize| if tr { kw - 1 - kx } else { kx } * dw))
}

// 4 C output positions x0 .. of one channel: C sums side by side, each one tap after another in order from 0.0. rows[ky] is
// (column 0 of the input row under that tap, 1), or (zeros, 0) for a row in the padding; tap kx reads column x + first + kx * step.
#[inline(always)]
unsafe fn block<const C: usize>(rows: &[(*const f32, usize)], wt: *const f32, every: usize, [first, step, kw]: [isize; 3], o: *mut f32) {
    let mut acc = [F32x4::splat(0.0); C];
    for (ky, (p, real)) in rows.iter().enumerate() {
        for kx in 0..kw {
            let (q, wv) = (p.offset((first + kx * step) * *real as isize), F32x4::splat(*wt.add((ky as isize * kw + kx) as usize * every)));
            for c in 0..C {
                acc[c] = F32x4::load(q.add(4 * c)).mul_add(wv, acc[c]);
            }
        }
    }
    for c in 0..C {
        acc[c].store(o.add(4 * c));
    }
}

// The positions whose taps all fall inside the input row read it where it lies, in blocks of up to 32 (a block that would pass the
// last of them steps back over ones already done: the same sums, and the output is apart from the input); the few beside the padding
// go one by one. Every sum is the one of `depthwise_padded`: each tap in order from 0.0, a tap in the padding as a product with 0.0.
unsafe fn depthwise_rows(a: *mut f32, c: &Conv, [hi, wi, ho, wo]: [usize; 4], w: &[Vec<f32>]) {
    const ROWS: usize = 8;
    let (wt, n, kh, kw) = (w[c.w].as_ptr(), c.c_out, c.k[0], c.k[1]);
    let Some((pw, shift)) = mirror(c) else { return depthwise_slow(a, c, [hi, wi, ho, wo], w) };
    // outputs lo .. end read the input columns x - pw ..= x - pw + (kw - 1) * dil, all of them in the row
    let (lo, end) = (pw, (wi + pw).saturating_sub((kw - 1) * c.dil[1]).min(wo));
    if kh > ROWS || end < lo + 4 {
        return depthwise_padded(a, c, [hi, wi, ho, wo], w);
    }
    let zero = [0f32; 32];
    // tap kx at shift(kx) = shift(0) + kx * step
    let step = if kw > 1 { shift(1) as isize - shift(0) as isize } else { 0 };
    for ch in 0..n {
        for y in 0..ho {
            let o = a.add(c.out.off + y * c.out.h + ch * c.out.c);
            let mut rows = [(zero.as_ptr(), 0usize); ROWS];
            for (ky, row) in rows.iter_mut().enumerate().take(kh) {
                if let Some(iy) = tap(y, ky, c.stride[0], c.dil[0], c.pad[0], hi, c.transposed) {
                    *row = (a.add(c.x.off + iy * c.x.h + ch * c.x.c) as *const f32, 1);
                }
            }
            let (rows, wc) = (&rows[..kh], wt.add(ch));
            let mut x = lo;
            while x < end {
                let (all, rest) = (end - lo, end - x);
                let wide = if all >= 32 && rest > 16 {
                    8
                } else if all >= 16 && rest > 8 {
                    4
                } else if all >= 8 && rest > 4 {
                    2
                } else {
                    1
                };
                let x0 = x.min(end - 4 * wide);
                let at = [(x0 + shift(0)) as isize - pw as isize, step, kw as isize];
                match wide {
                    8 => block::<8>(rows, wc, n, at, o.add(x0)),
                    4 => block::<4>(rows, wc, n, at, o.add(x0)),
                    2 => block::<2>(rows, wc, n, at, o.add(x0)),
                    _ => block::<1>(rows, wc, n, at, o.add(x0)),
                }
                x = x0 + 4 * wide;
            }
            for x in (0..lo).chain(end..wo) {
                let mut acc = 0f32;
                for (ky, (p, real)) in rows.iter().enumerate() {
                    for kx in 0..kw {
                        let col = (x + shift(kx)).wrapping_sub(pw);
                        let xv = if *real == 1 && col < wi { *p.add(col) } else { 0.0 };
                        acc = madd(xv, *wc.add((ky * kw + kx) * n), acc);
                    }
                }
                *o.add(x) = acc;
            }
        }
    }
    epilogue_plane(a, c, ho, wo, w);
}

// the same sums for a row with fewer than four such positions or a kernel of many taps: every row read in tiles through copies
// padded with zeros on both sides
unsafe fn depthwise_padded(a: *mut f32, c: &Conv, [hi, wi, ho, wo]: [usize; 4], w: &[Vec<f32>]) {
    const ROWS: usize = 8;
    const WIDTH: usize = 96;
    let (wt, n) = (w[c.w].as_ptr(), c.c_out);
    let (dw, kh, kw) = (c.dil[1], c.k[0], c.k[1]);
    let halo = (kw - 1) * dw;
    let Some((pw, shift)) = mirror(c) else { return depthwise_slow(a, c, [hi, wi, ho, wo], w) };
    if kh > ROWS || halo + 4 > WIDTH {
        return depthwise_slow(a, c, [hi, wi, ho, wo], w);
    }
    let tile = (WIDTH - halo) & !3;
    let mut rows = [[0f32; WIDTH]; ROWS];
    let mut out = [0f32; WIDTH];
    for ch in 0..n {
        for y in 0..ho {
            let mut x0 = 0;
            while x0 < wo {
                let m = tile.min(wo - x0);
                let chunks = m.div_ceil(4);
                let width = chunks * 4 + halo;
                // the tile's padded positions x0.. hold the input from x0 - pw on
                let (from, to) = (x0.saturating_sub(pw), (x0 + width).saturating_sub(pw).min(wi));
                for (ky, row) in rows.iter_mut().enumerate().take(kh) {
                    row[..width].fill(0.0);
                    if let (Some(iy), true) = (tap(y, ky, c.stride[0], c.dil[0], c.pad[0], hi, c.transposed), to > from) {
                        let src = a.add(c.x.off + iy * c.x.h + ch * c.x.c + from);
                        let at = from + pw - x0;
                        row[at..at + to - from].copy_from_slice(view(src, to - from));
                    }
                }
                for q in 0..chunks {
                    let mut acc = F32x4::splat(0.0);
                    for (ky, row) in rows.iter().enumerate().take(kh) {
                        for kx in 0..kw {
                            acc = F32x4::load(row.as_ptr().add(4 * q + shift(kx))).mul_add(F32x4::splat(*wt.add((ky * kw + kx) * n + ch)), acc);
                        }
                    }
                    acc.store(out.as_mut_ptr().add(4 * q));
                }
                view_mut(a.add(c.out.off + y * c.out.h + ch * c.out.c + x0), m).copy_from_slice(&out[..m]);
                x0 += m;
            }
        }
    }
    epilogue_plane(a, c, ho, wo, w);
}

// the same sums for kernels too tall or too dilated for the stack copies: the output row takes one tap after another over the span of
// positions where that tap reads the input (the rest of the row is in the padding). The row is zeroed first: the decoder keeps a
// conv's output apart from its input.
unsafe fn depthwise_slow(a: *mut f32, c: &Conv, [hi, wi, ho, wo]: [usize; 4], w: &[Vec<f32>]) {
    let (wt, n, kw, dw, pw) = (w[c.w].as_ptr(), c.c_out, c.k[1], c.dil[1] as isize, c.pad[1] as isize);
    for ch in 0..n {
        for y in 0..ho {
            let o = a.add(c.out.off + y * c.out.h + ch * c.out.c);
            view_mut(o, wo).fill(0.0);
            for ky in 0..c.k[0] {
                let Some(iy) = tap(y, ky, c.stride[0], c.dil[0], c.pad[0], hi, c.transposed) else { continue };
                let row = a.add(c.x.off + iy * c.x.h + ch * c.x.c);
                for kx in 0..kw {
                    // output x reads input column x + d
                    let d = if c.transposed { pw - kx as isize * dw } else { kx as isize * dw - pw };
                    let (lo, hi) = ((-d).max(0) as usize, (wi as isize - d).clamp(0, wo as isize) as usize);
                    if lo >= hi {
                        continue;
                    }
                    let wv = F32x4::splat(*wt.add((ky * kw + kx) * n + ch));
                    let (mut p, mut q, len) = (o.add(lo), row.offset(d + lo as isize), hi - lo);
                    for _ in 0..len / 4 {
                        F32x4::load(q).mul_add(wv, F32x4::load(p)).store(p);
                        p = p.add(4);
                        q = q.add(4);
                    }
                    for _ in 0..len % 4 {
                        *p = madd(*q, *wt.add((ky * kw + kx) * n + ch), *p);
                        p = p.add(1);
                        q = q.add(1);
                    }
                }
            }
        }
    }
    epilogue_plane(a, c, ho, wo, w);
}
