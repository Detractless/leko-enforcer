//! Model-free speed probe (ignored by default): times every runnable q8 kernel against the FP16
//! GEMM on the four GLiDE matrix shapes at 264 rows, and on x86_64 measures the raw throughput of
//! the instructions the plain AVX2 tile is built from. Run with
//! `cargo test --release -p leko-glide q8_kernel_speed_probe -- --ignored --nocapture`.
//! Prints one `Q8_PROBE {json}` line per measurement.

use std::time::Instant;

use half::f16;

use super::Rng;
use crate::msi::gemm_q8::kernel_choice::{entries, is_runnable, Q8Kernel};
use crate::msi::gemm_q8::layout::{BlockMatrixBuf, Q8Rows};
use crate::msi::gemm_q8::{gemm_q8_f32, gemm_q8_tuned, quantize_rows, Tuning, DEFAULT_TUNING, KBLOCK};
use crate::msi::layers::gemm_nt_f16;

/// (name, n, k) per layer matrix; MACs per row add up to the 12.26 M of one layer.
const SHAPES: [(&str, usize, usize); 4] =
    [("wqkv", 3072, 1024), ("wo", 1024, 1024), ("wi", 5248, 1024), ("mlp_wo", 1024, 2624)];
const M: usize = 264;
const RUNS: usize = 7;

fn median_ms(mut f: impl FnMut()) -> f64 {
    f();
    let mut t: Vec<f64> = (0..RUNS)
        .map(|_| {
            let s = Instant::now();
            f();
            s.elapsed().as_secs_f64() * 1e3
        })
        .collect();
    t.sort_by(|a, b| a.partial_cmp(b).unwrap());
    t[RUNS / 2]
}

#[test]
#[ignore = "speed probe, run by hand or by the probe workflow"]
fn q8_kernel_speed_probe() {
    let threads = rayon::current_num_threads();
    let mut totals: Vec<(String, f64)> = vec![];
    for (name, n, k) in SHAPES {
        let mut rng = Rng::new(n as u64 * 31 + k as u64);
        let x: Vec<f32> = (0..M * k).map(|_| ((rng.next() >> 40) as f32 / 8.4e6 - 1.0) * 3.0).collect();
        let w16: Vec<f16> = (0..n * k).map(|_| f16::from_f32((rng.next() >> 40) as f32 / 8.4e7 - 0.1)).collect();
        let mut scratch = vec![];
        let mut c = vec![0f32; M * n];
        let fp16 = median_ms(|| gemm_nt_f16(M, n, k, &x, &w16, &mut scratch, &mut c));
        let gmacs = |ms: f64| (M * n * k) as f64 / ms / 1e6;
        println!("Q8_PROBE {{\"shape\":\"{name}\",\"kernel\":\"fp16\",\"threads\":{threads},\"ms\":{fp16:.3},\"gmacs\":{:.1}}}", gmacs(fp16));
        add(&mut totals, "fp16", fp16);
        let nb = k / KBLOCK;
        let codes: Vec<i8> = (0..n * k).map(|_| rng.code()).collect();
        let scales: Vec<f32> = (0..n * nb).map(|_| rng.scale().max(1e-4)).collect();
        let w = BlockMatrixBuf::from_codes(n, k, &codes, &scales);
        let (mut ac, mut aw, mut asc) = (vec![0i8; M * k], vec![0i16; M * k], vec![0f32; M * nb]);
        for e in entries().iter().filter(|e| is_runnable(e)) {
            let kernel: Q8Kernel = e.kernel;
            let wide: &mut [i16] = if kernel.wants_wide_rows() { &mut aw } else { &mut [] };
            let quant = median_ms(|| quantize_rows(&x, M, k, &mut ac, wide, &mut asc));
            let wide: &[i16] = if kernel.wants_wide_rows() { &aw } else { &[] };
            let rows = Q8Rows { m: M, k, codes: &ac, wide, scales: &asc };
            let gemm = median_ms(|| gemm_q8_f32(kernel, &rows, &w.view(), &mut c));
            let ratio = (gemm + quant) / fp16;
            println!(
                "Q8_PROBE {{\"shape\":\"{name}\",\"kernel\":\"{}\",\"threads\":{threads},\"gemm_ms\":{gemm:.3},\"quant_ms\":{quant:.3},\"gmacs\":{:.1},\"ratio_vs_fp16\":{ratio:.4}}}",
                kernel.name(),
                gmacs(gemm)
            );
            add(&mut totals, kernel.name(), gemm + quant);
        }
    }
    let base = totals.iter().find(|t| t.0 == "fp16").map(|t| t.1).unwrap_or(1.0);
    for (kernel, ms) in &totals {
        println!("Q8_PROBE {{\"shape\":\"layer\",\"kernel\":\"{kernel}\",\"threads\":{threads},\"ms\":{ms:.3},\"ratio_vs_fp16\":{:.4}}}", ms / base);
    }
    layer_by_rows();
    driver_sweep();
    #[cfg(target_arch = "x86_64")]
    instruction_rates();
}

/// Layer ratio (avx2 gemm + quantize over fp16) at the row counts a page prompt can have.
fn layer_by_rows() {
    let threads = rayon::current_num_threads();
    for m in [113usize, 160, 264, 400] {
        let (mut fp, mut q8, mut quant) = (0.0, 0.0, 0.0);
        for (_, n, k) in SHAPES {
            let mut rng = Rng::new(n as u64 * 7 + k as u64);
            let x: Vec<f32> = (0..m * k).map(|_| ((rng.next() >> 40) as f32 / 8.4e6 - 1.0) * 3.0).collect();
            let w16: Vec<f16> = (0..n * k).map(|_| f16::from_f32((rng.next() >> 40) as f32 / 8.4e7 - 0.1)).collect();
            let (mut scratch, mut c) = (vec![], vec![0f32; m * n]);
            fp += median_ms(|| gemm_nt_f16(m, n, k, &x, &w16, &mut scratch, &mut c));
            let nb = k / KBLOCK;
            let codes: Vec<i8> = (0..n * k).map(|_| rng.code()).collect();
            let scales: Vec<f32> = (0..n * nb).map(|_| rng.scale().max(1e-4)).collect();
            let w = BlockMatrixBuf::from_codes(n, k, &codes, &scales);
            let (mut ac, mut aw, mut asc) = (vec![0i8; m * k], vec![0i16; m * k], vec![0f32; m * nb]);
            quant += median_ms(|| quantize_rows(&x, m, k, &mut ac, &mut aw, &mut asc));
            let rows = Q8Rows { m, k, codes: &ac, wide: &aw, scales: &asc };
            q8 += median_ms(|| gemm_q8_f32(Q8Kernel::Avx2, &rows, &w.view(), &mut c));
        }
        println!("Q8_PROBE {{\"shape\":\"rows{m}\",\"kernel\":\"avx2\",\"threads\":{threads},\"fp16_ms\":{fp:.3},\"gemm_ms\":{q8:.3},\"quant_ms\":{quant:.3},\"ratio_vs_fp16\":{:.4}}}", (q8 + quant) / fp);
    }
}

/// Driver knobs (rows per item x weight bytes per chunk) on two shapes at 264 rows, gemm only.
fn driver_sweep() {
    if !is_runnable_kernel(Q8Kernel::Avx2) {
        return;
    }
    let threads = rayon::current_num_threads();
    for (name, n, k) in [SHAPES[0], SHAPES[3]] {
        let mut rng = Rng::new(n as u64 + k as u64);
        let nb = k / KBLOCK;
        let x: Vec<f32> = (0..M * k).map(|_| ((rng.next() >> 40) as f32 / 8.4e6 - 1.0) * 3.0).collect();
        let codes: Vec<i8> = (0..n * k).map(|_| rng.code()).collect();
        let scales: Vec<f32> = (0..n * nb).map(|_| rng.scale().max(1e-4)).collect();
        let w = BlockMatrixBuf::from_codes(n, k, &codes, &scales);
        let (mut ac, mut aw, mut asc, mut c) = (vec![0i8; M * k], vec![0i16; M * k], vec![0f32; M * nb], vec![0f32; M * n]);
        quantize_rows(&x, M, k, &mut ac, &mut aw, &mut asc);
        let rows = Q8Rows { m: M, k, codes: &ac, wide: &aw, scales: &asc };
        let mut out = vec![];
        for mc in [24usize, 48, 72, 120] {
            for kb in [64usize, 128, 256] {
                let t = Tuning { mc, panel_budget: kb * 1024 };
                out.push((mc, kb, median_ms(|| gemm_q8_tuned(Q8Kernel::Avx2, &rows, &w.view(), &mut c, t))));
            }
        }
        let base = median_ms(|| gemm_q8_tuned(Q8Kernel::Avx2, &rows, &w.view(), &mut c, DEFAULT_TUNING));
        for (mc, kb, ms) in out {
            println!("Q8_PROBE {{\"shape\":\"sweep_{name}\",\"kernel\":\"avx2\",\"threads\":{threads},\"mc\":{mc},\"budget_kb\":{kb},\"gemm_ms\":{ms:.3},\"vs_default\":{:.4}}}", ms / base);
        }
    }
}

fn is_runnable_kernel(kernel: Q8Kernel) -> bool {
    entries().iter().any(|e| e.kernel == kernel && is_runnable(e))
}

fn add(totals: &mut Vec<(String, f64)>, kernel: &str, ms: f64) {
    match totals.iter_mut().find(|t| t.0 == kernel) {
        Some(t) => t.1 += ms,
        None => totals.push((kernel.to_string(), ms)),
    }
}

/// Single-thread instruction throughput, in instructions per nanosecond, from 8 independent chains
/// (enough to hide latency). Compare `madd_add` with `fma`: one madd + add is 16 int MACs, one FMA
/// is 8 f32 MACs.
#[cfg(target_arch = "x86_64")]
fn instruction_rates() {
    use std::arch::is_x86_feature_detected as has;
    if !(has!("avx2") && has!("fma")) {
        return;
    }
    const ITERS: usize = 20_000_000;
    let probes: [(&str, unsafe fn(usize) -> i64); 4] =
        [("madd_add", madd_add), ("madd_only", madd_only), ("cvt_i8_i16_load", cvt_load), ("fma_f32", fma_f32)];
    for (name, f) in probes {
        // SAFETY: avx2 and fma are present (checked above).
        let ns = median_ms(|| {
            std::hint::black_box(unsafe { f(ITERS) });
        }) * 1e6;
        println!("Q8_PROBE {{\"shape\":\"instr\",\"kernel\":\"{name}\",\"threads\":1,\"per_ns\":{:.3}}}", (ITERS * 8) as f64 / ns);
    }
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2,fma")]
unsafe fn madd_add(iters: usize) -> i64 {
    use std::arch::x86_64::*;
    let w = _mm256_set1_epi16(std::hint::black_box(3));
    let a = _mm256_set1_epi16(std::hint::black_box(5));
    let mut s = [_mm256_setzero_si256(); 8];
    for _ in 0..iters {
        for v in s.iter_mut() {
            *v = _mm256_add_epi32(*v, _mm256_madd_epi16(w, a));
        }
    }
    let t = s.iter().fold(_mm256_setzero_si256(), |x, y| _mm256_add_epi32(x, *y));
    _mm256_extract_epi64::<0>(t)
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2,fma")]
unsafe fn madd_only(iters: usize) -> i64 {
    use std::arch::x86_64::*;
    let a = _mm256_set1_epi16(std::hint::black_box(1));
    let mut s = [_mm256_set1_epi16(1); 8];
    for _ in 0..iters {
        for v in s.iter_mut() {
            // Chained through `v` so the 8 chains stay live; the values stay small.
            *v = _mm256_madd_epi16(*v, a);
        }
    }
    let t = s.iter().fold(_mm256_setzero_si256(), |x, y| _mm256_add_epi32(x, *y));
    _mm256_extract_epi64::<0>(t)
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2,fma")]
unsafe fn cvt_load(iters: usize) -> i64 {
    use std::arch::x86_64::*;
    let buf = [1i8; 256];
    let mut s = _mm256_setzero_si256();
    for i in 0..iters {
        let p = buf.as_ptr().add((i & 7) * 16);
        for j in 0..8 {
            let v = _mm256_cvtepi8_epi16(_mm_loadu_si128(p.add(j * 16 % 128).cast()));
            s = _mm256_or_si256(s, v);
        }
    }
    _mm256_extract_epi64::<0>(s)
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2,fma")]
unsafe fn fma_f32(iters: usize) -> i64 {
    use std::arch::x86_64::*;
    let a = _mm256_set1_ps(std::hint::black_box(0.999));
    let b = _mm256_set1_ps(std::hint::black_box(1e-3));
    let mut s = [_mm256_setzero_ps(); 8];
    for _ in 0..iters {
        for v in s.iter_mut() {
            *v = _mm256_fmadd_ps(*v, a, b);
        }
    }
    let t = s.iter().fold(_mm256_setzero_ps(), |x, y| _mm256_add_ps(x, *y));
    _mm256_cvtss_f32(t) as i64
}
