//! Step 4 (M1): the N-tiled FP16 GEMM must match the old whole-matrix expansion at the model
//! shapes, relative max-abs 1e-5 or less. Also prints old vs new time per shape.

use std::time::Instant;

use half::f16;
use rayon::prelude::*;

use super::seeded;
use crate::msi::layers::gemm_nt_f16;

#[cfg(target_os = "macos")]
#[link(name = "Accelerate", kind = "framework")]
extern "C" {
    fn cblas_sgemm(
        order: i32,
        trans_a: i32,
        trans_b: i32,
        m: i32,
        n: i32,
        k: i32,
        alpha: f32,
        a: *const f32,
        lda: i32,
        b: *const f32,
        ldb: i32,
        beta: f32,
        c: *mut f32,
        ldc: i32,
    );
}

/// Frozen copy of `gemm_nt_f16` before step 4 (expands all of B to f32 on every call).
fn gemm_whole_expand(
    m: usize,
    n: usize,
    k: usize,
    a: &[f32],
    b_f16: &[f16],
    scratch_b: &mut Vec<f32>,
    c: &mut [f32],
) {
    scratch_b.resize(n * k, 0.0);
    scratch_b
        .par_iter_mut()
        .zip(b_f16.par_iter())
        .for_each(|(dst, src)| {
            *dst = src.to_f32();
        });

    #[cfg(target_os = "macos")]
    unsafe {
        // CblasRowMajor=101, CblasNoTrans=111, CblasTrans=112
        cblas_sgemm(
            101,
            111,
            112,
            m as i32,
            n as i32,
            k as i32,
            1.0,
            a.as_ptr(),
            k as i32,
            scratch_b.as_ptr(),
            k as i32,
            0.0,
            c.as_mut_ptr(),
            n as i32,
        );
    }

    #[cfg(not(target_os = "macos"))]
    {
        c.par_chunks_exact_mut(n).enumerate().for_each(|(row, c_row)| {
            let a_row = &a[row * k..(row + 1) * k];
            for col in 0..n {
                let b_row = &scratch_b[col * k..(col + 1) * k];
                let mut acc = 0.0_f32;
                for i in 0..k {
                    acc += a_row[i] * b_row[i];
                }
                c_row[col] = acc;
            }
        });
    }
}

fn median_ms(mut f: impl FnMut(), reps: usize) -> f64 {
    let mut xs: Vec<f64> = (0..reps)
        .map(|_| {
            let t0 = Instant::now();
            f();
            t0.elapsed().as_secs_f64() * 1000.0
        })
        .collect();
    xs.sort_by(|a, b| a.total_cmp(b));
    xs[xs.len() / 2]
}

#[test]
fn tiled_gemm_matches_whole_expand_at_model_shapes() {
    // (name, n, k) for hidden 1024, intermediate 2624, 255 option logits; m = tokens (probe short 113, long 264, batch 8 x 264).
    let shapes = [
        ("Wqkv", 3072, 1024),
        ("Wo", 1024, 1024),
        ("Wi", 5248, 1024),
        ("MlpWo", 1024, 2624),
        ("Readout", 255, 1024),
    ];
    let (mut old_scratch, mut new_scratch) = (Vec::new(), Vec::new());
    let mut worst = 0.0_f32;
    for (si, &(name, n, k)) in shapes.iter().enumerate() {
        let ms: &[usize] = if name == "Readout" { &[1, 8] } else { &[113, 264, 2112] };
        let b: Vec<f16> = seeded(n * k, 7 + si as u64, 0.05).into_iter().map(f16::from_f32).collect();
        for &m in ms {
            let a = seeded(m * k, 1000 + (si * 10 + m) as u64, 1.0);
            let mut old = vec![f32::NAN; m * n];
            let mut new = vec![f32::NAN; m * n];
            let t_old = median_ms(|| gemm_whole_expand(m, n, k, &a, &b, &mut old_scratch, &mut old), 5);
            let t_new = median_ms(|| gemm_nt_f16(m, n, k, &a, &b, &mut new_scratch, &mut new), 5);
            let scale = old.iter().fold(0.0_f32, |acc, v| acc.max(v.abs()));
            let max_abs = old.iter().zip(&new).map(|(x, y)| (x - y).abs()).fold(0.0_f32, f32::max);
            assert!(new.iter().all(|v| v.is_finite()), "{name} m={m}: non-finite output");
            let rel = max_abs / scale.max(f32::MIN_POSITIVE);
            worst = worst.max(rel);
            println!("gemm_parity {name:<7} m={m:<4} n={n:<4} k={k:<4} rel max-abs {rel:.2e}  old {t_old:.2} ms  new {t_new:.2} ms");
            assert!(rel <= 1e-5, "{name} m={m}: relative max-abs {rel} > 1e-5");
        }
    }
    println!(
        "gemm_parity: worst rel max-abs {worst:.2e}; scratch old {} KiB, new {} KiB",
        old_scratch.capacity() * 4 / 1024,
        new_scratch.capacity() * 4 / 1024
    );
}
