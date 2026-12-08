//! Wave 1a: how the attention and GeGLU kernel is picked (AC-005), the error bounds of the
//! shared `exp` and `erf` with GeGLU against f64 (AC-007), and the block portable attention
//! against the one-row kernel it replaced (AC-011).

use super::seeded;
use crate::msi::speed_ops::exp_erf_poly::{erf_shared, exp_shift_sum};
use crate::msi::speed_ops::{
    active_ops_kernel, attend_head, choose_ops_kernel, cpu_ops_features, exp_slice, geglu_rows, HeadView,
    OpsKernel, OPS_KERNEL_ENV,
};

/// Every kernel this CPU can run, scalar first.
fn runnable_kernels() -> Vec<OpsKernel> {
    let (avx2, fma) = cpu_ops_features();
    let mut kernels = vec![OpsKernel::Scalar, OpsKernel::Portable];
    if cfg!(target_arch = "x86_64") && avx2 && fma {
        kernels.push(OpsKernel::Avx2Fma);
    }
    kernels
}

#[test]
fn ops_kernel_choice_follows_cpu_features_and_the_scalar_switch() {
    for x86_64 in [false, true] {
        for avx2 in [false, true] {
            for fma in [false, true] {
                let fast = if x86_64 && avx2 && fma { OpsKernel::Avx2Fma } else { OpsKernel::Portable };
                for other in [None, Some(""), Some("avx2"), Some("portable"), Some("scalars")] {
                    assert_eq!(choose_ops_kernel(x86_64, avx2, fma, other), fast, "{x86_64} {avx2} {fma} {other:?}");
                }
                for scalar in ["scalar", " SCALAR ", "Scalar\n"] {
                    assert_eq!(choose_ops_kernel(x86_64, avx2, fma, Some(scalar)), OpsKernel::Scalar);
                }
            }
        }
    }
    let names: Vec<_> = [OpsKernel::Avx2Fma, OpsKernel::Portable, OpsKernel::Scalar].map(|k| k.name()).into();
    assert_eq!(names, ["avx2_fma", "portable", "scalar"]);

    // This process: the same rule applied to the real CPU and environment, picked once.
    let (avx2, fma) = cpu_ops_features();
    let switch = std::env::var(OPS_KERNEL_ENV).ok();
    let want = choose_ops_kernel(cfg!(target_arch = "x86_64"), avx2, fma, switch.as_deref());
    assert_eq!(active_ops_kernel(), want);
    assert_eq!(active_ops_kernel(), want, "the kernel changed between calls");
    if !cfg!(target_arch = "x86_64") {
        assert!(!avx2 && !fma, "AVX2 or FMA reported off x86_64");
    }
    // A global `-C target-cpu` (or `target-feature=+avx2`) build would turn this on for all code.
    assert!(!cfg!(target_feature = "avx2"), "built with AVX2 for all code; the kernel must be picked at run time");
    println!("AC-005 cpu.ops={} (avx2={avx2} fma={fma} switch={switch:?})", want.name());
}

/// erf in f64 from the all-positive series `2/sqrt(pi) e^(-x^2) sum 2^n x^(2n+1) / (1*3*..*(2n+1))`,
/// which has no cancellation, so it is good to about 1e-15 on [-6, 6].
fn erf_series(x: f64) -> f64 {
    let ax = x.abs();
    let (mut term, mut sum, mut n) = (ax, ax, 0.0);
    while term > sum * 1e-18 {
        n += 1.0;
        term *= 2.0 * ax * ax / (2.0 * n + 1.0);
        sum += term;
    }
    let y = 2.0 / std::f64::consts::PI.sqrt() * (-ax * ax).exp() * sum;
    if x < 0.0 {
        -y
    } else {
        y
    }
}

fn check_exp(kernel: OpsKernel) -> f64 {
    // An odd count, so the 8-lane code also runs its tail.
    let count = 350_003;
    let xs: Vec<f32> = (0..count).map(|k| -87.0 + 175.0 * k as f32 / (count - 1) as f32).collect();
    let mut ys = xs.clone();
    exp_slice(kernel, &mut ys);
    let mut worst = 0.0_f64;
    for (&x, &y) in xs.iter().zip(&ys) {
        let want = f64::from(x).exp();
        let rel = (f64::from(y) - want).abs() / want;
        assert!(rel <= 3e-7, "{}: exp({x}) = {y}, want {want}, relative error {rel:.3e}", kernel.name());
        worst = worst.max(rel);
    }
    let mut low = vec![-88.000_01, -88.5, -100.0, -1e30, f32::MIN, f32::NEG_INFINITY, -89.0];
    exp_slice(kernel, &mut low);
    assert!(low.iter().all(|v| v.to_bits() == 0), "{}: below -88 gave {low:?}, want 0", kernel.name());
    // Every finite exponent, both signs, a few mantissas: never NaN, never negative.
    let mut finite: Vec<f32> = (0..255_u32)
        .flat_map(|e| [0_u32, 0x2A_AAAA, 0x7F_FFFF].map(move |m| (e << 23) | m))
        .flat_map(|bits| [f32::from_bits(bits), -f32::from_bits(bits)])
        .collect();
    finite.extend([88.0, 88.5, 100.0, f32::MAX]);
    exp_slice(kernel, &mut finite);
    assert!(finite.iter().all(|v| !v.is_nan() && *v >= 0.0), "{}: NaN or negative exp", kernel.name());
    worst
}

#[test]
fn exp_and_erf_polynomials_stay_within_bounds_and_geglu_matches_f64() {
    let kernels = runnable_kernels();
    for &kernel in &kernels {
        let worst = check_exp(kernel);
        println!("AC-007 exp {}: max relative error {worst:.3e} on [-87, 88]", kernel.name());
    }

    let mut erf_worst = 0.0_f64;
    for k in 0..=120_000 {
        let x = -6.0 + 12.0 * k as f32 / 120_000.0;
        let got = erf_shared(x);
        let err = (f64::from(got) - erf_series(f64::from(x))).abs();
        assert!(err <= 1e-6, "erf({x}) = {got}, error {err:.3e}");
        assert_eq!(erf_shared(-x).to_bits(), (-got).to_bits(), "erf is not odd at {x}");
        erf_worst = erf_worst.max(err);
    }
    println!("AC-007 erf: max absolute error {erf_worst:.3e} on [-6, 6], odd");

    // GeGLU rows of [gate | up]: gate in [-4, 4], up in [-1, 1]; 37 wide, so the lanes have a tail.
    let (rows, inter) = (9, 37);
    let (gate, up) = (seeded(rows * inter, 41, 4.0), seeded(rows * inter, 42, 1.0));
    let mut wi_out = Vec::with_capacity(2 * rows * inter);
    for r in 0..rows {
        wi_out.extend_from_slice(&gate[r * inter..(r + 1) * inter]);
        wi_out.extend_from_slice(&up[r * inter..(r + 1) * inter]);
    }
    wi_out[0] = 0.0;
    wi_out[1] = -0.0;
    let mut first: Option<Vec<f32>> = None;
    let mut geglu_worst = 0.0_f64;
    for &kernel in &kernels {
        let mut act = vec![f32::NAN; rows * inter];
        geglu_rows(kernel, &wi_out, inter, &mut act);
        for (t, &a) in act.iter().enumerate() {
            let (g, u) = (f64::from(wi_out[t / inter * 2 * inter + t % inter]), f64::from(up[t]));
            let want = 0.5 * g * (1.0 + erf_series(g * std::f64::consts::FRAC_1_SQRT_2)) * u;
            let err = (f64::from(a) - want).abs();
            assert!(err <= 1e-6, "{}: geglu({g}, {u}) = {a}, want {want}, error {err:.3e}", kernel.name());
            geglu_worst = geglu_worst.max(err);
        }
        match &first {
            None => first = Some(act),
            Some(scalar) => {
                let same = scalar.iter().zip(&act).all(|(a, b)| a.to_bits() == b.to_bits());
                assert!(same, "{} GeGLU differs from the scalar kernel", kernel.name());
            }
        }
    }
    let names: Vec<_> = kernels.iter().map(|k| k.name()).collect();
    println!("AC-007 geglu {names:?}: same bits, max absolute error {geglu_worst:.3e} vs f64");
}

/// Frozen copy of the one-row portable attention that the 4-row block kernel replaced, for one
/// head of a fused `[n, 3 * heads * hd]` QKV: 8 lane sums per dot added pairwise, the shared exp
/// with the row maximum subtracted, and the weighted V rows added in key order.
fn one_row_portable(
    qkv: &[f32],
    mask: &[i64],
    heads: usize,
    head: usize,
    hd: usize,
    win: Option<usize>,
    out: &mut [f32],
) {
    let (n, hidden) = (mask.len(), heads * hd);
    let part = |row: usize, which: usize| {
        let at = row * 3 * hidden + which * hidden + head * hd;
        &qkv[at..at + hd]
    };
    let scale = 1.0_f32 / (hd as f32).sqrt();
    let dot = |a: &[f32], b: &[f32]| {
        let ((ac, at), (bc, bt)) = (a.as_chunks::<8>(), b.as_chunks::<8>());
        let mut acc = [0.0_f32; 8];
        for (x, y) in ac.iter().zip(bc) {
            for l in 0..8 {
                acc[l] += x[l] * y[l];
            }
        }
        let mut s = ((acc[0] + acc[4]) + (acc[1] + acc[5])) + ((acc[2] + acc[6]) + (acc[3] + acc[7]));
        for (x, y) in at.iter().zip(bt) {
            s += x * y;
        }
        s
    };
    let mut scores = vec![0.0_f32; n];
    for (i, o_row) in out.chunks_exact_mut(hd).enumerate() {
        if mask[i] == 0 {
            continue;
        }
        let (j0, j1) = match win {
            Some(hw) => (i.saturating_sub(hw), (i + hw + 1).min(n)),
            None => (0, n),
        };
        let mut max_s = f32::NEG_INFINITY;
        for j in j0..j1 {
            scores[j] = if mask[j] == 0 { f32::NEG_INFINITY } else { dot(part(i, 0), part(j, 1)) * scale };
            max_s = max_s.max(scores[j]);
        }
        let inv_sum = 1.0 / exp_shift_sum(&mut scores[j0..j1], max_s);
        for j in j0..j1 {
            if scores[j] != 0.0 {
                let w = scores[j] * inv_sum;
                for (o, x) in o_row.iter_mut().zip(part(j, 2)) {
                    *o += w * x;
                }
            }
        }
    }
}

/// Wave 1a (AC-011): the 4-row block portable attention gives the same values as the one-row
/// kernel it replaced, over head sizes with and without an 8-lane tail, sequences that end
/// inside a block, padded keys and queries, and windows from 0 to wider than the sequence.
#[test]
fn portable_block_attention_equals_the_one_row_kernel() {
    let mut cases = 0;
    for (n, hd, heads) in [(264, 64, 3), (301, 72, 2), (97, 70, 2), (5, 64, 1), (1, 64, 1), (130, 6, 1)] {
        for pad in 0..4 {
            let mask: Vec<i64> = (0..n)
                .map(|t| match pad {
                    0 => 1,
                    1 => i64::from(t + 30 < n),
                    2 => i64::from(t % 7 != 3),
                    _ => i64::from(t % 3 == 0),
                })
                .collect();
            let qkv = seeded(n * 3 * heads * hd, (n * 31 + hd + pad) as u64, 3.0);
            for win in [Some(64), None, Some(3), Some(0), Some(500)] {
                for head in 0..heads {
                    let view = HeadView::new(&qkv, &mask, heads, head, hd, win);
                    let (mut block, mut one_row) = (vec![0.0; n * hd], vec![0.0; n * hd]);
                    attend_head(OpsKernel::Portable, &view, &mut block, &mut vec![0.0; n]);
                    one_row_portable(&qkv, &mask, heads, head, hd, win, &mut one_row);
                    for (x, (b, o)) in block.iter().zip(&one_row).enumerate() {
                        assert!(b == o, "n {n} hd {hd} pad {pad} win {win:?} head {head} at {x}: {b} vs {o}");
                    }
                    cases += 1;
                }
            }
        }
    }
    assert_eq!(cases, 200, "every case ran");
    println!("AC-011 portable block attention: {cases} cases equal to the one-row kernel");
}
