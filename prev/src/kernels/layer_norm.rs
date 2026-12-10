// Layer norm over rows, on four lanes: the sums run over lanes (index mod 4) then (l0 + l1) + (l2 + l3), then the tail, each step
// one rounding, so the bits are those of the plain loops it replaces.
use core::slice::{from_raw_parts as view, from_raw_parts_mut as view_mut};

use crate::ops::Mat;
use crate::simd::F32x4;

#[inline(always)]
fn join(l: F32x4) -> f32 {
    let mut s = [0f32; 4];
    unsafe { l.store(s.as_mut_ptr()) };
    (s[0] + s[1]) + (s[2] + s[3])
}

#[allow(clippy::too_many_arguments)]
pub(super) unsafe fn layer_norm(a: *mut f32, x: Mat, out: Mat, m: usize, n: usize, gamma: &[f32], beta: &[f32], eps: f32) {
    // the lanes below read gamma and beta through pointers
    assert!(gamma.len() >= n && beta.len() >= n);
    let body = n & !3;
    for i in 0..m {
        let xr = view(a.add(x.off + i * x.rs), n);
        let o = view_mut(a.add(out.off + i * out.rs), n);
        let mut l = F32x4::splat(0.0);
        for j in (0..body).step_by(4) {
            l = l.add(F32x4::load(xr.as_ptr().add(j)));
        }
        let mut s = join(l);
        for &v in &xr[body..] {
            s += v;
        }
        let mean = s / n as f32;
        let mv = F32x4::splat(mean);
        let mut l = F32x4::splat(0.0);
        for j in (0..body).step_by(4) {
            let d = F32x4::load(xr.as_ptr().add(j)).sub(mv);
            l = l.add(d.mul(d));
        }
        let mut s = join(l);
        for &v in &xr[body..] {
            let d = v - mean;
            s += d * d;
        }
        let var = s / n as f32;
        let d = (var + eps).sqrt();
        let dv = F32x4::splat(d);
        for j in (0..body).step_by(4) {
            let y = F32x4::load(xr.as_ptr().add(j)).sub(mv).div(dv);
            y.mul(F32x4::load(gamma.as_ptr().add(j))).add(F32x4::load(beta.as_ptr().add(j))).store(o.as_mut_ptr().add(j));
        }
        for j in body..n {
            o[j] = (xr[j] - mean) / d * gamma[j] + beta[j];
        }
    }
}
