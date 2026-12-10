use super::*;
use crate::ops::{Mat, View2};

fn noise(seed: &mut u64) -> f32 {
    *seed ^= *seed << 13;
    *seed ^= *seed >> 7;
    *seed ^= *seed << 17;
    (*seed >> 40) as f32 / (1u64 << 23) as f32 - 1.0
}

// the recurrence one element at a time with the scalar math.rs
#[allow(clippy::too_many_arguments)]
fn plain(x: &[f32], h0: Option<&[f32]>, wt: &[f32], rt: &[f32], bw: &[f32], br: &[f32], [t, nb, ni, h]: [usize; 4], reverse: bool) -> Vec<f32> {
    let mut y = vec![0f32; t * nb * h];
    let mut prev: Vec<f32> = h0.map_or(vec![0.0; nb * h], |v| v.to_vec());
    for step in 0..t {
        let s = if reverse { t - 1 - step } else { step };
        for b in 0..nb {
            let dot = |m: &[f32], v: &[f32], j: usize| v.iter().enumerate().fold(0f32, |acc, (k, &e)| acc + e * m[k * 3 * h + j]);
            let (xr, hr) = (&x[(s * nb + b) * ni..][..ni], &prev[b * h..][..h]);
            for u in 0..h {
                let z = math::sigmoid((dot(wt, xr, u) + bw[u]) + (dot(rt, hr, u) + br[u]));
                let r = math::sigmoid((dot(wt, xr, h + u) + bw[h + u]) + (dot(rt, hr, h + u) + br[h + u]));
                let n = math::tanh((dot(wt, xr, 2 * h + u) + bw[2 * h + u]) + r * (dot(rt, hr, 2 * h + u) + br[2 * h + u]));
                y[(s * nb + b) * h + u] = (1.0 - z) * n + z * hr[u];
            }
        }
        prev.copy_from_slice(&y[s * nb * h..][..nb * h]);
    }
    y
}

#[test]
fn as_the_plain_recurrence() {
    let mut seed = 0x1234_5678_9abc_def1u64;
    for (t, nb, ni, h, start, reverse) in [(3usize, 5usize, 7usize, 8usize, true, false), (4, 1, 5, 12, false, false), (2, 33, 9, 6, true, true), (5, 2, 3, 5, false, true), (1, 4, 6, 3, true, false)] {
        let mut fill = |n: usize, scale: f32| -> Vec<f32> { (0..n).map(|_| noise(&mut seed) * scale).collect() };
        let (x, h0) = (fill(t * nb * ni, 2.0), fill(nb * h, 1.0));
        let (wt, rt, bw, br) = (fill(ni * 3 * h, 0.9), fill(h * 3 * h, 0.9), fill(3 * h, 0.5), fill(3 * h, 0.5));
        let (xo, ho, yo) = (1, 1 + x.len(), 1 + x.len() + h0.len());
        let scratch = yo + t * nb * h + 1;
        let mut arena = vec![7.5f32; scratch + (t + 1) * nb * 3 * h + 1];
        arena[xo..ho].copy_from_slice(&x);
        arena[ho..yo].copy_from_slice(&h0);
        let w = [gemm::pack(&wt, ni, 3 * h, 3 * h, 0), gemm::pack(&rt, h, 3 * h, 3 * h, 0), bw.clone(), br.clone()];
        let g = Gru {
            x: View2 { off: xo, s0: nb * ni, s1: ni },
            t,
            batch: nb,
            i: ni,
            h0: start.then_some(Mat { off: ho, rs: h }),
            y: View2 { off: yo, s0: nb * h, s1: h },
            h,
            w: 0,
            r: 0,
            packed: [0, 1],
            bw: 2,
            br: 3,
            reverse,
            scratch,
        };
        unsafe { gru(arena.as_mut_ptr(), &g, &w) };
        let want = plain(&x, start.then_some(&h0), &wt, &rt, &bw, &br, [t, nb, ni, h], reverse);
        for (i, (got, want)) in arena[yo..yo + t * nb * h].iter().zip(&want).enumerate() {
            assert!((got - want).abs() <= 2e-5, "t {t} batch {nb} h {h} at {i}: {got} vs {want}");
        }
        // nothing outside x, h0, y and the scratch moved
        assert!(arena[0] == 7.5 && arena[scratch - 1] == 7.5 && arena[arena.len() - 1] == 7.5);
        assert!(arena[xo..ho] == x[..] && arena[ho..yo] == h0[..]);
    }
}

// the fused gates against math.rs: a sweep, the edges of the branches and the values that are not numbers
#[cfg(all(target_arch = "aarch64", feature = "fma"))]
#[test]
fn fused_gates_near_math() {
    fn ulps(got: f32, want: f32) -> f64 {
        let spacing = (f32::from_bits(want.abs().to_bits() + 1) - want.abs()) as f64;
        (got as f64 - want as f64).abs() / spacing
    }
    type Pair = (fn(F32x4) -> F32x4, fn(f32) -> f32, &'static str);
    let pairs: [Pair; 2] = [(fused::sigmoid, math::sigmoid, "sigmoid"), (fused::tanh, math::tanh, "tanh")];
    for (f4, f, name) in pairs {
        let one = |x: f32| -> f32 {
            let mut out = [0f32; 4];
            unsafe { f4(F32x4::splat(x)).store(out.as_mut_ptr()) };
            assert!(out.iter().all(|v| v.to_bits() == out[0].to_bits()));
            out[0]
        };
        let (mut worst, mut differ, mut count) = (0f64, 0usize, 0usize);
        let mut x = -40.0f32;
        while x < 40.0 {
            let (got, want) = (one(x), f(x));
            worst = worst.max(ulps(got, want));
            differ += (got != want) as usize;
            count += 1;
            x += 0.000_317;
        }
        println!("{name}: worst {worst} ulp from math.rs, {differ} of {count} differ");
        assert!(worst <= 4.0, "{name}: {worst} ulp");
        for x in [0.0f32, -0.0, 0.625, -0.625, 0.624_999_94, 9.0, -9.0, 10.0, 86.9, -86.9, 1e-30, -1e-30, 1e-6] {
            assert!(ulps(one(x), f(x)) <= 4.0, "{name}({x}) = {} vs {}", one(x), f(x));
        }
        for x in [87.5f32, 1000.0, f32::INFINITY, f32::MAX] {
            assert_eq!(one(x), 1.0, "{name}({x})");
            let low = one(-x);
            assert!(if name == "tanh" { low == -1.0 } else { (0.0..2e-38).contains(&low) && low >= f32::MIN_POSITIVE }, "{name}(-{x}) = {low}");
        }
        assert!(one(f32::NAN).is_nan());
    }
}
