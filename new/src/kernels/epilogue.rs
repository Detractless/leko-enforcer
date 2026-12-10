// The epilogue over a conv's output in place: bias, activation, scale, shift and residual, in that order on every element.
use super::{finish, finish4};
use crate::math;
use crate::ops::{Act, Conv};
use crate::simd::F32x4;

// what one channel adds and multiplies, the same on four lanes for each of its positions
#[derive(Clone, Copy)]
struct Lanes {
    bias: Option<F32x4>,
    act: Act,
    slope: F32x4,
    scale: Option<F32x4>,
    shift: Option<F32x4>,
}

// Positions 0 .. n & !3 of one channel's row, four at a time; res is the residual's row. Inlined into each caller with the steps
// that caller fixes, so the loop left there tests none of them.
#[inline(always)]
unsafe fn span(p: *mut f32, n: usize, l: Lanes, res: Option<*const f32>) {
    let mut x = 0;
    while x + 4 <= n {
        let mut v = F32x4::load(p.add(x));
        if let Some(b) = l.bias {
            v = v.add(b);
        }
        v = match l.act {
            Act::None => v,
            Act::Gelu => math::x4::gelu(v),
            Act::Relu => math::x4::relu(v),
            Act::Sigmoid => math::x4::sigmoid(v),
            Act::Tanh => math::x4::tanh(v),
            Act::Prelu(_) => v.lt(F32x4::splat(0.0)).select(v.mul(l.slope), v),
        };
        if let Some(s) = l.scale {
            v = v.mul(s);
        }
        if let Some(s) = l.shift {
            v = v.add(s);
        }
        if let Some(r) = res {
            v = v.add(F32x4::load(r.add(x)));
        }
        v.store(p.add(x));
        x += 4;
    }
}

// along the channels when they are contiguous, else along the positions of one channel
pub(super) unsafe fn epilogue_plane(a: *mut f32, c: &Conv, ho: usize, wo: usize, w: &[Vec<f32>]) {
    let e = &c.epi;
    if e.bias.is_none() && e.act == Act::None && e.scale.is_none() && e.shift.is_none() && e.res.is_none() {
        return;
    }
    let o = |y: usize, x: usize, ch: usize| a.add(c.out.off + y * c.out.h + x * c.out.w + ch * c.out.c);
    if c.out.c == 1 {
        for y in 0..ho {
            for x in 0..wo {
                let (p, i) = (o(y, x, 0), y * wo + x);
                let mut j = 0;
                while j + 4 <= c.c_out {
                    finish4(a, F32x4::load(p.add(j)), i, j, e, w).store(p.add(j));
                    j += 4;
                }
                for j in j..c.c_out {
                    *p.add(j) = finish(a, *p.add(j), i, j, e, w);
                }
            }
        }
        return;
    }
    let lanes = c.out.w == 1 && e.res.is_none_or(|r| r.s0 == 1);
    for ch in 0..c.c_out {
        let wv = |id: Option<usize>| id.map(|i| F32x4::splat(w[i][ch]));
        let slope = if let Act::Prelu(s) = e.act { F32x4::splat(w[s][ch]) } else { F32x4::splat(0.0) };
        let l = Lanes { bias: wv(e.bias), act: e.act, slope, scale: wv(e.scale), shift: wv(e.shift) };
        let bare = Lanes { scale: None, shift: None, ..l };
        for y in 0..ho {
            let p = o(y, 0, ch);
            let res = e.res.map(|r| a.add(r.off + y * wo * r.s0 + ch * r.s1) as *const f32);
            // the steps the model's convs take most, each with a loop of its own
            match (l.bias, l.act, l.scale.is_some() || l.shift.is_some(), res) {
                _ if !lanes => {}
                (Some(b), Act::Prelu(_), false, None) => span(p, wo, Lanes { bias: Some(b), act: Act::Prelu(0), ..bare }, None),
                (Some(b), Act::Prelu(_), false, Some(r)) => span(p, wo, Lanes { bias: Some(b), act: Act::Prelu(0), ..bare }, Some(r)),
                (Some(b), Act::None, false, None) => span(p, wo, Lanes { bias: Some(b), act: Act::None, ..bare }, None),
                _ => span(p, wo, l, res),
            }
            for x in if lanes { wo & !3 } else { 0 }..wo {
                let q = p.add(x * c.out.w);
                *q = finish(a, *q, y * wo + x, ch, e, w);
            }
        }
    }
}
