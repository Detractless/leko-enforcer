//! Every runnable q8 kernel (tile present and detected, ready or not) must return exactly the
//! portable bits, at every shape and code pattern, on 1 and 4 threads.

use rayon::ThreadPoolBuilder;

use super::Rng;
use crate::msi::gemm_q8::kernel_choice::{entry_for, is_runnable, Q8Kernel};
use crate::msi::gemm_q8::layout::{BlockMatrixBuf, Q8Rows};
use crate::msi::gemm_q8::kernel_choice::entries;
use crate::msi::gemm_q8::{quantize_rows, KBLOCK};
use crate::msi::gemm_q8::gemm_q8_f32;

#[derive(Clone, Copy, Debug)]
enum Pattern {
    Plus,
    Minus,
    Alternating,
    Random,
}

fn codes_for(p: Pattern, len: usize, rng: &mut Rng) -> Vec<i8> {
    (0..len)
        .map(|i| match p {
            Pattern::Plus => 127,
            Pattern::Minus => -127,
            Pattern::Alternating => if i % 2 == 0 { 127 } else { -127 },
            Pattern::Random => rng.code(),
        })
        .collect()
}

struct Case {
    w: BlockMatrixBuf,
    a_codes: Vec<i8>,
    a_wide: Vec<i16>,
    a_scales: Vec<f32>,
    m: usize,
    k: usize,
}

fn case(m: usize, n: usize, k: usize, wp: Pattern, ap: Pattern, seed: u64) -> Case {
    let mut rng = Rng::new(seed);
    let nb = k / KBLOCK;
    let w_codes = codes_for(wp, n * k, &mut rng);
    let w_scales: Vec<f32> = (0..n * nb).map(|_| rng.scale()).collect();
    let a_codes = codes_for(ap, m * k, &mut rng);
    let a_scales: Vec<f32> = (0..m * nb).map(|_| rng.scale()).collect();
    let a_wide = a_codes.iter().map(|&c| c as i16).collect();
    Case { w: BlockMatrixBuf::from_codes(n, k, &w_codes, &w_scales), a_codes, a_wide, a_scales, m, k }
}

fn run(c: &Case, kernel: Q8Kernel) -> Vec<f32> {
    let rows = Q8Rows { m: c.m, k: c.k, codes: &c.a_codes, wide: &c.a_wide, scales: &c.a_scales };
    let w = c.w.view();
    let mut out = vec![f32::NAN; c.m * w.n];
    gemm_q8_f32(kernel, &rows, &w, &mut out);
    out
}

fn assert_same(c: &Case, kernel: Q8Kernel, what: &str) {
    let want = run(c, Q8Kernel::Portable);
    let got = run(c, kernel);
    let bad = want.iter().zip(&got).position(|(a, b)| a.to_bits() != b.to_bits());
    assert!(bad.is_none(), "{} differs at {what} index {:?}: {} vs {}", kernel.name(), bad, want[bad.unwrap_or(0)], got[bad.unwrap_or(0)]);
}

/// With scales 1.0 in one block and 0 elsewhere (sa = 1), the output is that block's exact i32 sum.
fn one_hot_case(kernel: Q8Kernel, k: usize) {
    let (m, n, nb) = (3, 32, k / KBLOCK);
    let mut rng = Rng::new(99 + k as u64);
    let w_codes = codes_for(Pattern::Random, n * k, &mut rng);
    let a_codes = codes_for(Pattern::Random, m * k, &mut rng);
    let a_wide: Vec<i16> = a_codes.iter().map(|&c| c as i16).collect();
    let a_scales = vec![1.0f32; m * nb];
    for hot in [0, nb / 2, nb - 1] {
        let w_scales: Vec<f32> = (0..n * nb).map(|i| if i % nb == hot { 1.0 } else { 0.0 }).collect();
        let w = BlockMatrixBuf::from_codes(n, k, &w_codes, &w_scales);
        let rows = Q8Rows { m, k, codes: &a_codes, wide: &a_wide, scales: &a_scales };
        let mut out = vec![f32::NAN; m * n];
        gemm_q8_f32(kernel, &rows, &w.view(), &mut out);
        for r in 0..m {
            for c in 0..n {
                let s: i32 = (hot * KBLOCK..(hot + 1) * KBLOCK)
                    .map(|i| a_codes[r * k + i] as i32 * w_codes[c * k + i] as i32)
                    .sum();
                assert_eq!(out[r * n + c], s as f32, "{} one-hot k={k} hot={hot} ({r},{c})", kernel.name());
            }
        }
    }
}

fn exercise(kernel: Q8Kernel) {
    let mut seed = 1;
    let mut next_seed = || {
        seed += 1;
        seed
    };
    for k in [64, 1024, 2624] {
        let rows: Vec<usize> = if k == 2624 { vec![1, 5, 17, 72, 81] } else { (1..=17).chain([72, 81]).collect() };
        for n in [16, 48] {
            for &m in &rows {
                for (wp, ap) in [
                    (Pattern::Random, Pattern::Random),
                    (Pattern::Plus, Pattern::Plus),
                    (Pattern::Minus, Pattern::Plus),
                    (Pattern::Alternating, Pattern::Random),
                ] {
                    assert_same(&case(m, n, k, wp, ap, next_seed()), kernel, &format!("m={m} n={n} k={k} {wp:?}/{ap:?}"));
                }
            }
        }
    }
    // K above the 64 blocks a VNNI tile flips at a time: two and three segments, the last one short.
    for (m, k) in [(13, 4160), (72, 4160), (5, 8256)] {
        for (wp, ap) in [(Pattern::Random, Pattern::Random), (Pattern::Minus, Pattern::Plus)] {
            assert_same(&case(m, 32, k, wp, ap, next_seed()), kernel, &format!("m={m} n=32 k={k} {wp:?}/{ap:?}"));
        }
    }
    for k in [64, 1024, 2624, 4160] {
        one_hot_case(kernel, k);
    }
    // The model-sized case on 1 and 4 threads, with quantized activations from the real quantizer.
    let big = case(81, 1024, 2624, Pattern::Random, Pattern::Random, 4242);
    for threads in [1, 4] {
        let pool = ThreadPoolBuilder::new().num_threads(threads).build().expect("pool");
        pool.install(|| assert_same(&big, kernel, &format!("big, {threads} threads")));
    }
    let mut rng = Rng::new(5);
    let x: Vec<f32> = (0..20 * 1024).map(|_| (rng.next() >> 40) as f32 / 1e5 - 80.0).collect();
    let (mut codes, mut wide, mut scales) = (vec![0i8; x.len()], vec![0i16; x.len()], vec![0f32; 20 * 16]);
    quantize_rows(&x, 20, 1024, &mut codes, &mut wide, &mut scales);
    let q = Case { a_codes: codes, a_wide: wide, a_scales: scales, m: 20, k: 1024, w: big_matrix(1024) };
    assert_same(&q, kernel, "quantized rows");
}

fn big_matrix(k: usize) -> BlockMatrixBuf {
    let (n, mut rng) = (64, Rng::new(77));
    let codes: Vec<i8> = (0..n * k).map(|_| rng.code()).collect();
    let scales: Vec<f32> = (0..n * k / KBLOCK).map(|_| rng.scale()).collect();
    BlockMatrixBuf::from_codes(n, k, &codes, &scales)
}

#[test]
fn every_runnable_kernel_matches_portable() {
    let mut tested = vec![];
    for e in entries().iter().filter(|e| is_runnable(e)) {
        exercise(e.kernel);
        tested.push(e.kernel.name());
    }
    assert!(tested.contains(&"portable"), "the portable tile must always run");
    assert!(entry_for(Q8Kernel::Portable).is_some_and(|e| e.ready));
    println!("Q8_KERNEL_TESTED={}", tested.join(","));
}
