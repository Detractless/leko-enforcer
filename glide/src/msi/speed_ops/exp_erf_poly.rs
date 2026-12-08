//! The one `exp` and the one `erf` every attention and GeGLU kernel uses, so all OSes agree.
//!
//! `exp` is the Cephes single-precision form: n = round(x * log2 e), r = x - n * ln 2 split in
//! two parts, a degree-5 polynomial in r, then a 2^n scale built from exponent bits. Measured
//! in f32 emulation, with and without FMA: under 1 ULP (relative error below 9e-8) on [-87, 88].
//! Inputs below -88 give exactly 0 and inputs above 88 give exp(88), so finite input is never NaN.
//!
//! `erf` is the rational x * P(x^2) / Q(x^2) on [-4, 4] (Eigen's fast-erf form), evaluated in
//! f64 so the f32 result is off by at most about 1e-7 on [-6, 6]. It is odd by construction.
//! GeGLU runs the whole `gelu(gate) * up` in f64 and rounds once, with plain `*` and `+` only
//! (no `mul_add`), so the scalar, portable and AVX2 builds of it give the same bits.

/// Lanes per SIMD step in the portable kernels (one AVX2 register, two NEON registers).
pub const LANES: usize = 8;

pub(crate) const EXP_LO: f32 = -88.0;
pub(crate) const EXP_HI: f32 = 88.0;
pub(crate) const LOG2E: f32 = std::f32::consts::LOG2_E;
/// 1.5 * 2^23: adding it rounds to the nearest integer, read back from the low mantissa bits.
pub(crate) const ROUND_MAGIC: f32 = 12_582_912.0;
pub(crate) const ROUND_MAGIC_BITS: i32 = 0x4B40_0000;
pub(crate) const LN2_HI: f32 = 0.693_359_375;
pub(crate) const LN2_LO: f32 = -2.121_944_4e-4;
#[allow(clippy::excessive_precision)]
pub(crate) const EXP_POLY: [f32; 6] = [
    1.987_569_150_0e-4,
    1.398_199_950_7e-3,
    8.333_451_907_3e-3,
    4.166_579_589_4e-2,
    1.666_666_545_9e-1,
    5.000_000_120_1e-1,
];

#[allow(clippy::excessive_precision)]
const ERF_P: [f64; 7] = [
    -2.726_142_258_013_06e-10,
    2.770_681_424_959_02e-08,
    -2.101_024_020_825_08e-06,
    -5.692_506_394_623_46e-05,
    -7.349_906_303_268_55e-04,
    -2.954_599_808_540_25e-03,
    -1.609_603_332_624_15e-02,
];
#[allow(clippy::excessive_precision)]
const ERF_Q: [f64; 5] = [
    -1.456_607_184_649_96e-05,
    -2.133_740_552_789_05e-04,
    -1.682_826_974_382_03e-03,
    -7.373_329_167_204_68e-03,
    -1.426_473_905_141_89e-02,
];

/// `e^x` with the shared polynomial; the 8-lane loops inline this and LLVM vectorizes it.
#[inline(always)]
pub fn exp_poly(x: f32) -> f32 {
    let xc = x.max(EXP_LO).min(EXP_HI);
    let t = xc * LOG2E + ROUND_MAGIC;
    let n = t - ROUND_MAGIC;
    let r = (xc - n * LN2_HI) - n * LN2_LO;
    let mut p = EXP_POLY[0];
    for c in &EXP_POLY[1..] {
        p = p * r + c;
    }
    let y = (p * (r * r) + r) + 1.0;
    // n is in [-127, 127]; n = -127 builds 0.0, which is only reached below -87.68.
    let n_int = t.to_bits() as i32 - ROUND_MAGIC_BITS;
    let pow2 = f32::from_bits(((n_int + 127) << 23) as u32);
    if x < EXP_LO {
        0.0
    } else {
        y * pow2
    }
}

/// `exp_poly` over a whole slice, 8 lanes at a time plus a scalar tail.
pub fn exp_poly_slice(xs: &mut [f32]) {
    let (chunks, tail) = xs.as_chunks_mut::<LANES>();
    for c in chunks {
        for v in c.iter_mut() {
            *v = exp_poly(*v);
        }
    }
    for v in tail {
        *v = exp_poly(*v);
    }
}

#[inline(always)]
fn erf_f64(x: f64) -> f64 {
    let x = x.max(-4.0).min(4.0);
    let x2 = x * x;
    let mut p = ERF_P[0];
    for c in &ERF_P[1..] {
        p = x2 * p + c;
    }
    let mut q = ERF_Q[0];
    for c in &ERF_Q[1..] {
        q = x2 * q + c;
    }
    x * p / q
}

/// The shared `erf`, f32 in and out.
#[inline(always)]
pub fn erf_shared(x: f32) -> f32 {
    erf_f64(f64::from(x)) as f32
}

/// `gelu(gate) * up` for one value, computed in f64 and rounded once.
#[inline(always)]
pub fn geglu_one(gate: f32, up: f32) -> f32 {
    let g = f64::from(gate);
    let gelu = 0.5 * g * (1.0 + erf_f64(g * std::f64::consts::FRAC_1_SQRT_2));
    (gelu * f64::from(up)) as f32
}

/// One GeGLU row, one value at a time (the `scalar` ops kernel).
pub fn geglu_row_scalar(gate: &[f32], up: &[f32], dst: &mut [f32]) {
    assert!(gate.len() == dst.len() && up.len() == dst.len());
    for d in 0..dst.len() {
        dst[d] = geglu_one(gate[d], up[d]);
    }
}

/// One GeGLU row in 8-lane steps (the `portable` ops kernel; AVX2 compiles this same code).
#[inline(always)]
pub fn geglu_row_lanes(gate: &[f32], up: &[f32], dst: &mut [f32]) {
    assert!(gate.len() == dst.len() && up.len() == dst.len());
    let (g_chunks, g_tail) = gate.as_chunks::<LANES>();
    let (u_chunks, u_tail) = up.as_chunks::<LANES>();
    let (d_chunks, d_tail) = dst.as_chunks_mut::<LANES>();
    for ((g, u), d) in g_chunks.iter().zip(u_chunks).zip(d_chunks.iter_mut()) {
        for l in 0..LANES {
            d[l] = geglu_one(g[l], u[l]);
        }
    }
    for ((g, u), d) in g_tail.iter().zip(u_tail).zip(d_tail.iter_mut()) {
        *d = geglu_one(*g, *u);
    }
}

/// Replaces each `x` with `exp(x - shift)` and returns the sum of the results.
/// Masked entries hold `-inf` and come out as exactly 0.
pub fn exp_shift_sum(xs: &mut [f32], shift: f32) -> f32 {
    let (chunks, tail) = xs.as_chunks_mut::<LANES>();
    let mut acc = [0.0_f32; LANES];
    for c in chunks {
        for l in 0..LANES {
            let e = exp_poly(c[l] - shift);
            c[l] = e;
            acc[l] += e;
        }
    }
    let mut sum = ((acc[0] + acc[4]) + (acc[1] + acc[5])) + ((acc[2] + acc[6]) + (acc[3] + acc[7]));
    for v in tail {
        *v = exp_poly(*v - shift);
        sum += *v;
    }
    sum
}
