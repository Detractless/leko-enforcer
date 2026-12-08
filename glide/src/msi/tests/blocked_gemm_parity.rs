//! Contract glide-x86-avx2-gemm, AC-001 to AC-005: the cache-blocked GEMM, its plain and AVX2
//! microkernels, the F16C packing and the run-time kernel choice.

use half::f16;
use rayon::prelude::*;

use super::seeded;
use crate::msi::gemm_blocked::{
    active_gemm_kernel, choose_gemm_kernel, column_chunks, cpu_gemm_features, gemm_blocked,
    GemmKernel, Microkernel, GEMM_KERNEL_ENV, NC, NR, WORKER_SCRATCH_FLOATS,
};
use crate::msi::layers::gemm_nt_f16;

const SHAPES: [(usize, usize, usize); 7] = [
    (1, 1, 1),
    (5, 17, 33),
    (6, 16, 256),
    (7, 33, 129),
    (113, 768, 768),
    (264, 2304, 768),
    (264, 768, 2304),
];
const ZERO_SHAPES: [(usize, usize, usize); 3] = [(0, 5, 7), (4, 0, 7), (4, 5, 0)];
const GUARD: usize = 37;
const GUARD_BITS: u32 = 0x7FC0_1234;
const TOLERANCE: f32 = 1e-4;

/// The scalar reference is the old loop in `layers.rs`: `s + x * y` in f32, K order. An f64
/// sum is not used: at K=2304 the f32 loop itself is up to 1.3e-4 away from it.
#[derive(Clone, Copy)]
enum Sum {
    Fold32,
    /// One f32 FMA per K step in K order, which is what the AVX2 kernel computes.
    Fma32,
}

fn reference(m: usize, n: usize, k: usize, a: &[f32], b: &[f16], sum: Sum) -> Vec<f32> {
    let bf: Vec<f32> = b[..n * k].iter().map(|v| v.to_f32()).collect();
    let mut c = vec![0.0_f32; m * n];
    c.par_chunks_mut(n.max(1)).enumerate().for_each(|(i, row)| {
        let ar = &a[i * k..(i + 1) * k];
        for (j, out) in row.iter_mut().enumerate() {
            let pairs = ar.iter().zip(&bf[j * k..(j + 1) * k]);
            *out = match sum {
                Sum::Fold32 => pairs.fold(0.0_f32, |s, (&x, &y)| s + x * y),
                Sum::Fma32 => pairs.fold(0.0_f32, |s, (&x, &y)| x.mul_add(y, s)),
            };
        }
    });
    c
}

/// Inputs in -1..1. `skew` shifts each slice by one element so nothing is 32-byte aligned.
fn inputs(m: usize, n: usize, k: usize, seed: u64, skew: usize) -> (Vec<f32>, Vec<f16>) {
    let a = seeded(m * k + skew, seed, 1.0);
    let b = seeded(n * k + skew, seed ^ 0xB0B, 1.0).into_iter().map(f16::from_f32).collect();
    (a, b)
}

/// Run one GEMM into the middle of a buffer prefilled with a NaN pattern; checks that the
/// guard cells on both sides are untouched and returns the m x n output.
fn run_guarded(m: usize, n: usize, k: usize, a: &[f32], b: &[f16], kernel: Option<Microkernel>, skew: usize) -> Vec<f32> {
    let mut out = vec![f32::from_bits(GUARD_BITS); m * n + 2 * GUARD + skew];
    let mut scratch = Vec::new();
    let cells = &mut out[GUARD + skew..GUARD + skew + m * n];
    match kernel {
        Some(kernel) => gemm_blocked(kernel, m, n, k, a, b, &mut scratch, cells),
        None => gemm_nt_f16(m, n, k, a, b, &mut scratch, cells),
    }
    let guards = out[..GUARD + skew].iter().chain(&out[GUARD + skew + m * n..]);
    assert!(guards.into_iter().all(|v| v.to_bits() == GUARD_BITS), "{m}x{n}x{k}: a guard cell changed");
    out[GUARD + skew..GUARD + skew + m * n].to_vec()
}

fn same_bits(x: f32, y: f32) -> bool {
    x.to_bits() == y.to_bits() || (x.is_nan() && y.is_nan())
}

/// Largest absolute error; a NaN or infinity must match the reference exactly in kind.
fn max_error(got: &[f32], want: &[f32], what: &str) -> f32 {
    assert_eq!(got.len(), want.len());
    let mut worst = 0.0_f32;
    for (i, (&g, &w)) in got.iter().zip(want).enumerate() {
        if w.is_finite() {
            let e = (g - w).abs();
            assert!(e < TOLERANCE, "{what}: cell {i} is {g}, reference {w}");
            worst = worst.max(e);
        } else {
            assert!(same_bits(g, w), "{what}: cell {i} is {g}, reference {w}");
        }
    }
    worst
}

#[test]
fn blocked_gemm_with_the_plain_microkernel_matches_scalar_on_edge_shapes() {
    let plain = Microkernel::plain();
    for (s, &(m, n, k)) in SHAPES.iter().enumerate() {
        let (a, b) = inputs(m, n, k, 11 + s as u64, 0);
        let got = run_guarded(m, n, k, &a, &b, Some(plain), 0);
        let fold = reference(m, n, k, &a, &b, Sum::Fold32);
        let what = format!("plain {m}x{n}x{k}");
        let worst = max_error(&got, &fold, &what);
        assert!(got.iter().zip(&fold).all(|(&g, &f)| same_bits(g, f)), "{what}: differs from the scalar loop");
        // The AVX2 inputs, summed the AVX2 way: FMA rounding must stay inside the bound on every OS.
        let (a1, b1) = inputs(m, n, k, 11 + s as u64, 1);
        let fold1 = reference(m, n, k, &a1[1..], &b1[1..], Sum::Fold32);
        let fma_worst = max_error(&reference(m, n, k, &a1[1..], &b1[1..], Sum::Fma32), &fold1, &format!("fma {what}"));
        println!("BLOCKED_PLAIN {m}x{n}x{k} max_err={worst:.3e} fma_chain_max_err={fma_worst:.3e}");
    }
    for &(m, n, k) in &ZERO_SHAPES {
        let (a, b) = inputs(m, n, k, 5, 0);
        let got = run_guarded(m, n, k, &a, &b, Some(plain), 0);
        assert!(got.iter().all(|v| v.to_bits() == 0), "{m}x{n}x{k}: zero-size case must write +0.0");
    }
    // An infinity in A row 2 and a NaN in B row 5: zero padding must not leak them elsewhere.
    let (m, n, k) = (7, 33, 129);
    let (mut a, mut b) = inputs(m, n, k, 77, 0);
    a[2 * k + 40] = f32::INFINITY;
    b[5 * k + 100] = f16::NAN;
    let got = run_guarded(m, n, k, &a, &b, Some(plain), 0);
    max_error(&got, &reference(m, n, k, &a, &b, Sum::Fold32), "inf and NaN case");
    for (cell, v) in got.iter().enumerate() {
        let (row, col) = (cell / n, cell % n);
        assert_eq!(v.is_finite(), row != 2 && col != 5, "cell ({row}, {col}) is {v}");
    }
}

#[test]
fn avx2_microkernel_matches_scalar_on_edge_and_real_shapes() {
    let (avx2, fma, f16c) = cpu_gemm_features();
    let has_features = cfg!(target_arch = "x86_64") && avx2 && fma && f16c;
    let Some(kernel) = Microkernel::avx2() else {
        assert!(!has_features, "this CPU has AVX2, FMA and F16C but the AVX2 kernel was not built");
        println!("X86_GEMM_KERNEL_TESTED=none (no AVX2, FMA and F16C on this CPU)");
        return;
    };
    assert!(has_features, "the AVX2 kernel was built on a CPU without all three features");
    assert_eq!(kernel.name(), "avx2_fma_f16c");
    let forced_scalar = std::env::var(GEMM_KERNEL_ENV).is_ok_and(|v| v.trim().eq_ignore_ascii_case("scalar"));
    if !forced_scalar {
        assert_eq!(active_gemm_kernel(), GemmKernel::Avx2FmaF16c, "the fast kernel was not chosen");
    }
    for (s, &(m, n, k)) in SHAPES.iter().enumerate() {
        let (a, b) = inputs(m, n, k, 11 + s as u64, 1);
        let got = run_guarded(m, n, k, &a[1..], &b[1..], Some(kernel), 1);
        let what = format!("avx2 {m}x{n}x{k}");
        let worst = max_error(&got, &reference(m, n, k, &a[1..], &b[1..], Sum::Fold32), &what);
        if !forced_scalar {
            let through_layers = run_guarded(m, n, k, &a[1..], &b[1..], None, 1);
            assert!(got.iter().zip(&through_layers).all(|(&g, &t)| same_bits(g, t)), "{what}: gemm_nt_f16 did not run it");
        }
        println!("BLOCKED_AVX2 {m}x{n}x{k} max_err={worst:.3e}");
    }
    for &(m, n, k) in &ZERO_SHAPES {
        let (a, b) = inputs(m, n, k, 5, 0);
        assert!(run_guarded(m, n, k, &a, &b, Some(kernel), 0).iter().all(|v| v.to_bits() == 0));
    }
    let (m, n, k) = (7, 33, 129);
    let (mut a, mut b) = inputs(m, n, k, 77, 0);
    a[2 * k + 40] = f32::INFINITY;
    b[5 * k + 100] = f16::NAN;
    let got = run_guarded(m, n, k, &a, &b, Some(kernel), 0);
    max_error(&got, &reference(m, n, k, &a, &b, Sum::Fold32), "avx2 inf and NaN case");
    println!("X86_GEMM_KERNEL_TESTED=avx2_fma_f16c");
}

/// FP16 bit patterns: zeros, smallest and largest subnormal, smallest normal, largest finite,
/// infinities, one, and quiet NaNs. Random fill avoids signaling NaNs, whose quieting is not
/// what this test is about.
const SPECIAL_F16: [u16; 13] =
    [0x0000, 0x8000, 0x0001, 0x8001, 0x03FF, 0x0400, 0x7BFF, 0xFBFF, 0x7C00, 0xFC00, 0x3C00, 0x7E00, 0xFE00];

fn special_weights(n: usize, k: usize, seed: u64) -> Vec<f16> {
    let mut x = seed | 1;
    (0..n * k)
        .map(|i| {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            let bits = if i % 3 == 0 { SPECIAL_F16[(x >> 32) as usize % SPECIAL_F16.len()] } else { (x >> 16) as u16 };
            let signaling = bits & 0x7C00 == 0x7C00 && bits & 0x03FF != 0 && bits & 0x0200 == 0;
            f16::from_bits(if signaling { 0x7E00 } else { bits })
        })
        .collect()
}

#[test]
fn f16c_panel_packing_matches_software_conversion_bit_for_bit() {
    let fast = Microkernel::avx2();
    let (avx2, fma, f16c) = cpu_gemm_features();
    if cfg!(target_arch = "x86_64") && avx2 && fma && f16c {
        assert!(fast.is_some(), "this CPU has F16C but the F16C packing was not built");
    }
    let plain = Microkernel::plain();
    let mut compared = 0;
    for &(n, k) in &[(1, 1), (7, 9), (9, 7), (16, 16), (17, 40), (33, 15), (40, 300)] {
        let b = special_weights(n, k, (n * 1000 + k) as u64);
        for &(n0, p0) in &[(0, 0), (n / 3, k / 4), (n - 1, k - 1)] {
            for nc in [1, n - n0].into_iter().chain((n - n0 > 9).then_some(9)) {
                for kc in [1, k - p0].into_iter().chain((k - p0 > 7).then_some(7)) {
                    let len = nc.div_ceil(NR) * NR * kc;
                    let mut want = vec![f32::from_bits(0x4242_4242); len + 3];
                    plain.pack_b(&b, k, n0, nc, p0, kc, &mut want);
                    for (i, v) in want[..len].iter().enumerate() {
                        let (panel, p, j) = (i / (NR * kc), i % (NR * kc) / NR, i % NR);
                        let col = panel * NR + j;
                        let bits = if col < nc { b[(n0 + col) * k + p0 + p].to_f32().to_bits() } else { 0 };
                        assert_eq!(v.to_bits(), bits, "software pack n={n} k={k} n0={n0} p0={p0} nc={nc} kc={kc} at {i}");
                    }
                    assert!(want[len..].iter().all(|v| v.to_bits() == 0x4242_4242), "software pack wrote past its panels");
                    if let Some(fast) = fast {
                        let mut got = vec![f32::from_bits(0x4343_4343); len + 3];
                        fast.pack_b(&b, k, n0, nc, p0, kc, &mut got);
                        for (i, (g, w)) in got[..len].iter().zip(&want).enumerate() {
                            assert_eq!(g.to_bits(), w.to_bits(), "F16C pack n={n} k={k} n0={n0} p0={p0} nc={nc} kc={kc} at {i}");
                        }
                        assert!(got[len..].iter().all(|v| v.to_bits() == 0x4343_4343), "F16C pack wrote past its panels");
                        compared += 1;
                    }
                }
            }
        }
    }
    println!("F16C_PACK_CASES_COMPARED={compared}");
}

#[test]
fn blocked_gemm_gives_the_same_bits_at_1_2_and_4_threads_with_bounded_scratch() {
    let mut kernels = vec![Microkernel::plain()];
    kernels.extend(Microkernel::avx2());
    let pools: Vec<_> = [1, 2, 4]
        .iter()
        .map(|&t| (t, rayon::ThreadPoolBuilder::new().num_threads(t).build().expect("thread pool")))
        .collect();
    for kernel in kernels {
        for &(m, n, k) in &[(113, 1024, 1024), (37, 1300, 300), (1, 255, 1024), (113, 5248, 64)] {
            let (a, b) = inputs(m, n, k, (m * n + k) as u64, 0);
            let mut first: Option<Vec<f32>> = None;
            for (t, pool) in &pools {
                let mut c = vec![f32::NAN; m * n];
                let mut scratch = Vec::new();
                pool.install(|| gemm_blocked(kernel, m, n, k, &a, &b, &mut scratch, &mut c));
                let (width, chunks) = column_chunks(n, *t);
                assert!(width % NR == 0 && width <= NC && width * chunks >= n);
                assert_eq!(scratch.len(), (*t).min(chunks) * WORKER_SCRATCH_FLOATS, "scratch at {t} threads");
                if n == 255 {
                    // A longer prompt and a deeper K must not grow the scratch.
                    let (m2, k2) = (558, 2624);
                    let (a2, b2) = inputs(m2, n, k2, 3, 0);
                    let mut c2 = vec![0.0_f32; m2 * n];
                    let before = scratch.len();
                    pool.install(|| gemm_blocked(kernel, m2, n, k2, &a2, &b2, &mut scratch, &mut c2));
                    assert_eq!(scratch.len(), before, "scratch grew with M or K at {t} threads");
                }
                match &first {
                    None => first = Some(c),
                    Some(one) => assert!(
                        one.iter().zip(&c).all(|(x, y)| x.to_bits() == y.to_bits()),
                        "{} {m}x{n}x{k}: bits differ at {t} threads",
                        kernel.name()
                    ),
                }
            }
        }
    }
}

#[test]
fn gemm_kernel_choice_follows_cpu_features_and_the_scalar_switch() {
    use GemmKernel::*;
    for bits in 0..32_u32 {
        let [x86, avx2, fma, f16c, macos] = [0, 1, 2, 3, 4].map(|i| bits >> i & 1 == 1);
        for switch in [None, Some("scalar"), Some(" SCALAR\n"), Some("avx2"), Some("")] {
            let got = choose_gemm_kernel(macos, x86, avx2, fma, f16c, switch);
            let forced = switch.is_some_and(|s| s.trim().eq_ignore_ascii_case("scalar"));
            let want = if macos {
                Accelerate
            } else if x86 && avx2 && fma && f16c && !forced {
                Avx2FmaF16c
            } else {
                Scalar
            };
            assert_eq!(got, want, "macos={macos} x86={x86} avx2={avx2} fma={fma} f16c={f16c} switch={switch:?}");
        }
    }
    assert_eq!([Accelerate.name(), Avx2FmaF16c.name(), Scalar.name()], ["accelerate", "avx2_fma_f16c", "scalar"]);
    let (avx2, fma, f16c) = cpu_gemm_features();
    let switch = std::env::var(GEMM_KERNEL_ENV).ok();
    let live = choose_gemm_kernel(cfg!(target_os = "macos"), cfg!(target_arch = "x86_64"), avx2, fma, f16c, switch.as_deref());
    assert_eq!(active_gemm_kernel(), live, "the cached choice must match the live CPU and switch");
    assert_eq!(crate::msi::gemm_blocked::active_microkernel().is_some(), live == Avx2FmaF16c);
    if cfg!(target_os = "macos") {
        assert_eq!(active_gemm_kernel(), Accelerate, "the Mac keeps Accelerate");
    }
    assert!(!cfg!(target_feature = "avx2"), "the build must not use a CPU-specific target flag");
    if !cfg!(target_arch = "x86_64") {
        assert!(Microkernel::avx2().is_none() && (avx2, fma, f16c) == (false, false, false));
    }
}
