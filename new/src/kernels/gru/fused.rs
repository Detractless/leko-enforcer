// Sigmoid and tanh for the GRU gates in the `fma` build on aarch64: the polynomials and constants of math.rs, with fused steps, the rounding instruction
// and one power of two, and the input clamped where math.rs selects. About half the instructions of math::x4. Not the same bits:
// the tests bound the distance to math.rs in ulp.
use core::arch::aarch64::*;
use core::mem::transmute;

use crate::math::{EXP, LN2_HI, LN2_LO, LOG2E, TANH};
use crate::simd::F32x4;

#[inline(always)]
unsafe fn horner(c: &[f32; 5], x: float32x4_t) -> float32x4_t {
    let mut r = vdupq_n_f32(c[4]);
    for i in (0..4).rev() {
        r = vfmaq_f32(vdupq_n_f32(c[i]), r, x);
    }
    r
}

// e^x for x in -87 ..= 87, where 2^n is a normal number; a NaN stays one
#[inline(always)]
unsafe fn exp(x: float32x4_t) -> float32x4_t {
    let n = vrndnq_f32(vmulq_n_f32(x, LOG2E));
    let r = vfmsq_n_f32(vfmsq_n_f32(x, n, LN2_HI), n, LN2_LO);
    let p = vfmaq_f32(vaddq_f32(vdupq_n_f32(1.0), r), vmulq_f32(r, r), horner(&EXP, r));
    let scale = vshlq_n_s32::<23>(vaddq_s32(vcvtq_s32_f32(n), vdupq_n_s32(127)));
    vmulq_f32(p, vreinterpretq_f32_s32(scale))
}

// 1 / (1 + e^-x); past 87 either way the result is 1, or a number under 2e-38 where math.rs gives 0
#[inline(always)]
pub fn sigmoid(x: F32x4) -> F32x4 {
    unsafe {
        let x = vmaxq_f32(vminq_f32(transmute::<F32x4, float32x4_t>(x), vdupq_n_f32(87.0)), vdupq_n_f32(-87.0));
        let one = vdupq_n_f32(1.0);
        transmute(vdivq_f32(one, vaddq_f32(one, exp(vnegq_f32(x)))))
    }
}

// the odd polynomial under 0.625, else 1 - 2 / (e^2|x| + 1) with the sign of x; from 10 on that is 1 to the bit
#[inline(always)]
pub fn tanh(x: F32x4) -> F32x4 {
    unsafe {
        let x = transmute::<F32x4, float32x4_t>(x);
        let a = vminq_f32(vabsq_f32(x), vdupq_n_f32(10.0));
        let z = vmulq_f32(x, x);
        let small = vfmaq_f32(x, vmulq_f32(z, x), horner(&TANH, z));
        let one = vdupq_n_f32(1.0);
        let mid = vsubq_f32(one, vdivq_f32(vdupq_n_f32(2.0), vaddq_f32(exp(vaddq_f32(a, a)), one)));
        let mid = vbslq_f32(vdupq_n_u32(0x8000_0000), x, mid);
        transmute(vbslq_f32(vcltq_f32(a, vdupq_n_f32(0.625)), small, mid))
    }
}
