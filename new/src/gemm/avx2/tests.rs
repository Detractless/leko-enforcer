// Run with ROSETTA_ADVERTISE_AVX=1 under Rosetta; on a real AVX2 CPU nothing is needed. Without AVX2 the tests print SKIPPED.
// The default build is held to the bits of the 4-lane path, the `fma` build to a bound on the rounding.
// Whole model: ALK_MODEL=model.alk ALK_REF=ref.bin (a `parity dump` of the default engine) cargo test --release avx2 -- --nocapture
use super::*;
use crate::gemm::{pack, sse, Rows};

struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    fn below(&mut self, n: usize) -> usize {
        (self.next() >> 11) as usize % n
    }
    fn value(&mut self) -> f32 {
        ((self.next() >> 40) as f32 / (1u32 << 24) as f32 - 0.5) * 4.0
    }
}

// k split in segments (some empty), the way a convolution hands out one per tap; a row steps by `stride` through k
struct Segmented<'a> {
    a: &'a [f32],
    lda: usize,
    stride: usize,
    segs: Vec<(usize, usize)>,
}

impl Source for Segmented<'_> {
    fn segs(&self) -> usize {
        self.segs.len()
    }
    unsafe fn seg(&self, s: usize, i0: usize, rows: &mut [Row]) -> (usize, usize) {
        let (k0, len) = self.segs[s];
        for (r, row) in rows.iter_mut().enumerate() {
            *row = Row { p: self.a.as_ptr().add((i0 + r) * self.lda + k0 * self.stride), s: self.stride as isize };
        }
        (k0, len)
    }
}

fn skipped(test: &str) -> bool {
    if !available() {
        eprintln!("SKIPPED {test}: no AVX2 and FMA here, the 8-lane tile did not run");
    }
    !available()
}

// every tile height, panel grouping, segment split and stride: the bits of the 4-lane path in the default build
#[test]
fn tile_matches_sse_on_random_shapes() {
    if skipped("tile_matches_sse_on_random_shapes") {
        return;
    }
    let mut rng = Rng(0x9e37_79b9_7f4a_7c15);
    for case in 0..12_000 {
        let m = 1 + rng.below(if case % 3 == 0 { 9 } else { 40 });
        let k = 1 + rng.below(if case % 5 == 0 { 300 } else { 40 });
        let n = 1 + rng.below(if case % 7 == 0 { 200 } else { 70 });
        let stride = 1 + rng.below(2);
        let cuts = rng.below(4);
        let mut at = vec![0, k];
        (0..cuts).for_each(|_| at.push(rng.below(k + 1)));
        at.sort();
        let segs: Vec<(usize, usize)> = at.windows(2).map(|w| (w[0], w[1] - w[0])).collect();
        let lda = k * stride;
        let a: Vec<f32> = (0..m * lda).map(|_| rng.value()).collect();
        let b: Vec<f32> = (0..k * n).map(|_| rng.value()).collect();
        let packed = pack(&b, k, n, n, 0);
        let (mut got, mut want) = (vec![f32::NAN; m * n], vec![f32::NAN; m * n]);
        let src = Segmented { a: &a, lda, stride, segs: segs.clone() };
        unsafe {
            run(&src, m, &packed, k, n, &mut |i: usize, j: usize, v: f32| got[i * n + j] = v);
            sse(&src, m, &packed, k, n, &mut |i: usize, j: usize, v: f32| want[i * n + j] = v);
        }
        for i in 0..m {
            for j in 0..n {
                let (g, w) = (got[i * n + j], want[i * n + j]);
                if !FUSED {
                    assert_eq!(g.to_bits(), w.to_bits(), "case {case} m{m} k{k} n{n} [{i}][{j}]: {g} vs {w}");
                    continue;
                }
                // the bound is on the size of the terms: fusing moves each add by at most half an ulp of the running sum
                let mag: f64 = (0..k).map(|kk| (a[i * lda + kk * stride] as f64 * b[kk * n + j] as f64).abs()).sum();
                assert!((g as f64 - w as f64).abs() <= 2e-6 * mag + 1e-30, "case {case} m{m} k{k} n{n} [{i}][{j}]: {g} vs {w} (terms {mag})");
            }
        }
    }
}

#[test]
fn rows_of_every_tile_height_and_odd_edges() {
    if skipped("rows_of_every_tile_height_and_odd_edges") {
        return;
    }
    let mut rng = Rng(77);
    for (m, k, n) in [(1, 1, 1), (1, 7, 8), (1, 64, 64), (1, 64, 65), (2, 9, 100), (3, 17, 24), (4, 5, 72), (5, 33, 25), (7, 8, 129), (1, 192, 768)] {
        let a: Vec<f32> = (0..m * k).map(|_| rng.value()).collect();
        let b: Vec<f32> = (0..k * n).map(|_| rng.value()).collect();
        let packed = pack(&b, k, n, n, 0);
        let src = Rows { rows: |i: usize| Row { p: unsafe { a.as_ptr().add(i * k) }, s: 1 }, k };
        let (mut got, mut want) = (vec![0f32; m * n], vec![0f32; m * n]);
        unsafe {
            run(&src, m, &packed, k, n, &mut |i: usize, j: usize, v: f32| got[i * n + j] = v);
            sse(&src, m, &packed, k, n, &mut |i: usize, j: usize, v: f32| want[i * n + j] = v);
        }
        for (x, y) in got.iter().zip(&want) {
            assert!(if FUSED { (x - y).abs() <= 1e-4 * (1.0 + y.abs()) } else { x.to_bits() == y.to_bits() }, "{m}x{k}x{n}: {x} vs {y}");
        }
    }
}

// a dump is: "ALKPAR1\0", then per record plan, output (u32 length + bytes), run u32, count u32, count f32
#[test]
fn whole_model_against_reference_dump() {
    let (Ok(model), Ok(reference)) = (std::env::var("ALK_MODEL"), std::env::var("ALK_REF")) else {
        eprintln!("SKIPPED whole_model_against_reference_dump: ALK_MODEL and ALK_REF not set, nothing checked");
        return;
    };
    assert!(available(), "ALK_MODEL is set but this CPU has no AVX2 and FMA");
    let bytes = std::fs::read(&model).expect("read the model");
    let model = std::sync::Arc::new(crate::Model::load(&bytes).expect("load"));
    let refd = std::fs::read(&reference).expect("read the reference dump");
    let mut at = 8;
    let u32_at = |at: &mut usize| {
        *at += 4;
        u32::from_le_bytes(refd[*at - 4..*at].try_into().unwrap())
    };
    let str_at = |at: &mut usize| {
        let n = u32_at(at) as usize;
        *at += n;
        String::from_utf8(refd[*at - n..*at].to_vec()).unwrap()
    };
    let (mut worst, mut bad) = (0f64, 0);
    for (p, plan) in model.plans().iter().enumerate() {
        let mut s = crate::Session::of(model.clone(), p).unwrap();
        let seed = plan.name.bytes().fold(0x2545_f491_4f6c_dd1du64, |h, b| (h ^ b as u64).wrapping_mul(0x100_0000_01b3)) | 1;
        let mut rng = Rng(seed);
        for run in 0..4u32 {
            for io in plan.inputs() {
                for v in s.input_mut(&io.name).unwrap() {
                    let noise = (rng.next() >> 40) as u32;
                    *v = if io.name == "audio" || io.name == "print" { (noise as f32 / (1u32 << 24) as f32 - 0.5) * 0.2 } else { (1 + noise % 6) as f32 };
                }
            }
            s.run();
            let mut check = |at: &mut usize, name: &str, values: &[f32]| {
                let (rp, rn, rr, count) = (str_at(at), str_at(at), u32_at(at), u32_at(at) as usize);
                assert_eq!((rp.as_str(), rn.as_str(), rr, count), (plan.name.as_str(), name, run, values.len()));
                for (i, &v) in values.iter().enumerate() {
                    let r = f32::from_bits(u32::from_le_bytes(refd[*at + 4 * i..*at + 4 * i + 4].try_into().unwrap()));
                    let d = (v as f64 - r as f64).abs();
                    // fused: state holds values up to about 50 (ulp 4e-6) and sums of terms that large, moved by up to 2.1e-5 (measured)
                    let tol = if name == "<state>" { 5e-5 } else { 1e-5 };
                    if if FUSED { d >= tol } else { v.to_bits() != r.to_bits() } {
                        eprintln!("{rp}/{rn} run {run} [{i}]: {v} vs {r}");
                        bad += 1;
                    }
                    worst = worst.max(d);
                }
                *at += 4 * count;
            };
            for io in plan.outputs() {
                check(&mut at, &io.name, s.output(&io.name).unwrap());
            }
            let mut state = vec![0.0f32; plan.state_len()];
            s.state(&mut state);
            check(&mut at, "<state>", &state);
        }
    }
    assert_eq!(at, refd.len());
    assert_eq!(bad, 0, "values off the reference: any bit in the default build, 1e-5 (outputs) or 5e-5 (state) in the fma build");
    eprintln!("max abs diff against the reference: {worst:e}");
}
