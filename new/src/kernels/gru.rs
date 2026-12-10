// ONNX GRU, gates z r h, linear_before_reset = 1: x times W for every step at once, then step by step h times R and the gates.
// The gates take math::x4, the bits of the scalar math.rs; in the `fma` build on aarch64 the fused sigmoid and tanh of gru/fused.rs
// (a few ulp from math.rs). Elements past the last four of a row take the scalar math.rs everywhere.
use crate::gemm::{self, Row, NO_ROW};
use crate::math;
use crate::ops::Gru;
use crate::simd::F32x4;

#[cfg(all(target_arch = "aarch64", feature = "fma"))]
mod fused;
#[cfg(all(target_arch = "aarch64", feature = "fma"))]
use fused::{sigmoid, tanh};
#[cfg(not(all(target_arch = "aarch64", feature = "fma")))]
use math::x4::{sigmoid, tanh};

pub(super) unsafe fn gru(a: *mut f32, g: &Gru, w: &[Vec<f32>]) {
    let (h, nb) = (g.h, g.batch);
    let (bw, br) = (&w[g.bw], &w[g.br]);
    let gx = a.add(g.scratch);
    let gh = gx.add(g.t * nb * 3 * h);
    let xs = gemm::Rows { rows: |i: usize| Row { p: a.add(g.x.off + (i / nb) * g.x.s0 + (i % nb) * g.x.s1), s: 1 }, k: g.i };
    gemm::run_into(&xs, g.t * nb, &w[g.packed[0]], g.i, 3 * h, gemm::Grid { p: gx, row: 3 * h as isize, col: 1 });
    for step in 0..g.t {
        let t = if g.reverse { g.t - 1 - step } else { step };
        let prev = |b: usize| -> Row {
            if step > 0 {
                let tp = if g.reverse { t + 1 } else { t - 1 };
                Row { p: a.add(g.y.off + tp * g.y.s0 + b * g.y.s1), s: 1 }
            } else if let Some(m) = g.h0 {
                Row { p: a.add(m.off + b * m.rs), s: 1 }
            } else {
                NO_ROW
            }
        };
        let hs = gemm::Rows { rows: prev, k: h };
        gemm::run_into(&hs, nb, &w[g.packed[1]], h, 3 * h, gemm::Grid { p: gh, row: 3 * h as isize, col: 1 });
        for b in 0..nb {
            let (x, r) = (gx.add((t * nb + b) * 3 * h), gh.add(b * 3 * h));
            let p = prev(b);
            let y = a.add(g.y.off + t * g.y.s0 + b * g.y.s1);
            let (bw4, br4) = (bw.as_ptr(), br.as_ptr());
            let one = F32x4::splat(1.0);
            let mut u0 = 0;
            while u0 + 4 <= h {
                let at = |q: *const f32, k: usize| F32x4::load(q.add(k + u0));
                let z = sigmoid(at(x, 0).add(at(bw4, 0)).add(at(r, 0).add(at(br4, 0))));
                let rr = sigmoid(at(x, h).add(at(bw4, h)).add(at(r, h).add(at(br4, h))));
                let n = tanh(at(x, 2 * h).add(at(bw4, 2 * h)).add(rr.mul(at(r, 2 * h).add(at(br4, 2 * h)))));
                let hp = if p.s == 1 { F32x4::load(p.p.add(u0)) } else { F32x4::splat(*p.p) };
                one.sub(z).mul(n).add(z.mul(hp)).store(y.add(u0));
                u0 += 4;
            }
            for u in u0..h {
                let z = math::sigmoid((*x.add(u) + bw[u]) + (*r.add(u) + br[u]));
                let rr = math::sigmoid((*x.add(h + u) + bw[h + u]) + (*r.add(h + u) + br[h + u]));
                let n = math::tanh((*x.add(2 * h + u) + bw[2 * h + u]) + rr * (*r.add(2 * h + u) + br[2 * h + u]));
                *y.add(u) = (1.0 - z) * n + z * *p.p.offset(u as isize * p.s);
            }
        }
    }
}

#[cfg(test)]
mod tests;
