//! Model-free speed probe (ignored by default): times the FP16 GEMM, every runnable q8 kernel and
//! the frozen reference lanes (`reference_kernels`) side by side on the four GLiDE matrix shapes.
//! The lanes take turns inside each round, so drift of a shared runner hits all of them alike.
//! Run with `cargo test --release -p leko-glide q8_kernel_speed_probe -- --ignored --nocapture`.
//! Prints one `Q8_PROBE {json}` line per measurement; a q8 lane's time is gemm + quantize.

use std::time::Instant;

use half::f16;

use super::reference_kernels::{gemm_through, lanes, quantize, skewed, Lane, SKEW_ROOM};
use super::Rng;
use crate::msi::gemm_q8::kernel_choice::{entries, is_runnable, Q8Kernel};
use crate::msi::gemm_q8::layout::{BlockMatrixBuf, Q8Rows};
use crate::msi::gemm_q8::{gemm_q8_f32, quantize_rows, wide_len, KBLOCK};
use crate::msi::layers::gemm_nt_f16;

/// (name, n, k) per layer matrix; MACs per row add up to the 12.26 M of one layer.
const SHAPES: [(&str, usize, usize); 4] =
    [("wqkv", 3072, 1024), ("wo", 1024, 1024), ("wi", 5248, 1024), ("mlp_wo", 1024, 2624)];
const M: usize = 264;

#[derive(Clone, Copy)]
enum Via {
    Fp16,
    Registry(Q8Kernel),
    Reference(Lane),
}

impl Via {
    fn name(&self) -> &'static str {
        match self {
            Via::Fp16 => "fp16",
            Via::Registry(k) => k.name(),
            Via::Reference(l) => l.name,
        }
    }
}

/// One lane's layer sums over the four shapes, in ms: median gemm, median quantize, median of
/// (gemm + quantize) and the fastest (gemm + quantize).
#[derive(Clone, Copy, Default)]
struct Layer {
    gemm: f64,
    quant: f64,
    both: f64,
    best: f64,
}

fn median(v: &[f64]) -> f64 {
    let mut t = v.to_vec();
    t.sort_by(|a, b| a.partial_cmp(b).unwrap());
    t[t.len() / 2]
}

fn ms(f: impl FnOnce()) -> f64 {
    let s = Instant::now();
    f();
    s.elapsed().as_secs_f64() * 1e3
}

/// Times `vias` on every shape at `m` rows over `rounds` rounds (after one warm-up round) and
/// checks that all q8 lanes return the same bits. Prints per-shape lines when `per_shape`.
fn measure(m: usize, vias: &[Via], rounds: usize, per_shape: bool) -> Vec<Layer> {
    let threads = rayon::current_num_threads();
    let mut layer = vec![Layer::default(); vias.len()];
    for (shape, n, k) in SHAPES {
        let nb = k / KBLOCK;
        let mut rng = Rng::new(n as u64 * 31 + k as u64 + m as u64);
        let x: Vec<f32> = (0..m * k).map(|_| ((rng.next() >> 40) as f32 / 8.4e6 - 1.0) * 3.0).collect();
        let w16: Vec<f16> = (0..n * k).map(|_| f16::from_f32((rng.next() >> 40) as f32 / 8.4e7 - 0.1)).collect();
        let codes: Vec<i8> = (0..n * k).map(|_| rng.code()).collect();
        let scales: Vec<f32> = (0..n * nb).map(|_| rng.scale().max(1e-4)).collect();
        let w = BlockMatrixBuf::from_codes(n, k, &codes, &scales);
        let mut scratch = vec![];
        // Per lane: codes, wide rows, scales and its own output.
        let mut bufs: Vec<_> =
            vias.iter().map(|_| (vec![0i8; m * k], vec![0i16; wide_len(m, k) + SKEW_ROOM], vec![0f32; m * nb], vec![0f32; m * n])).collect();
        let mut times = vec![(vec![], vec![]); vias.len()];
        for round in 0..=rounds {
            for (i, via) in vias.iter().enumerate() {
                let (ac, aw, asc, c) = &mut bufs[i];
                let (quant, gemm) = match via {
                    Via::Fp16 => (0.0, ms(|| gemm_nt_f16(m, n, k, &x, &w16, &mut scratch, c))),
                    Via::Registry(kernel) => {
                        let wide: &mut [i16] = if kernel.wants_wide_rows() { &mut aw[..wide_len(m, k)] } else { &mut [] };
                        let quant = ms(|| quantize_rows(&x, m, k, ac, wide, asc));
                        let rows = Q8Rows { m, k, codes: ac, wide, scales: asc };
                        (quant, ms(|| gemm_q8_f32(*kernel, &rows, &w.view(), c)))
                    }
                    Via::Reference(lane) => {
                        let aw = skewed(aw, wide_len(m, k), lane.skew);
                        let quant = ms(|| quantize(lane.quant, &x, m, k, ac, aw, asc));
                        let rows = Q8Rows { m, k, codes: ac, wide: aw, scales: asc };
                        (quant, ms(|| gemm_through(lane, &rows, &w.view(), c)))
                    }
                };
                if round > 0 {
                    times[i].0.push(gemm);
                    times[i].1.push(quant);
                }
            }
        }
        if per_shape {
            // Where the allocator put the buffers of the first q8 lane, within a cache line.
            let at = |p: usize| p % 64;
            let b = &bufs[1.min(bufs.len() - 1)];
            println!(
                "Q8_PROBE {{\"shape\":\"{shape}\",\"kernel\":\"buffers\",\"threads\":{threads},\"wide_mod64\":{},\"out_mod64\":{},\"wcodes_mod64\":{}}}",
                at(b.1.as_ptr() as usize),
                at(b.3.as_ptr() as usize),
                at(w.view().codes.as_ptr() as usize)
            );
        }
        let q8: Vec<usize> = (0..vias.len()).filter(|&i| !matches!(vias[i], Via::Fp16)).collect();
        for &i in q8.iter().skip(1) {
            let same = bufs[q8[0]].3.iter().zip(&bufs[i].3).all(|(a, b)| a.to_bits() == b.to_bits());
            assert!(same, "{} and {} differ on {shape} at {m} rows", vias[q8[0]].name(), vias[i].name());
        }
        for (i, via) in vias.iter().enumerate() {
            let (gemm, quant) = (median(&times[i].0), median(&times[i].1));
            let both: Vec<f64> = times[i].0.iter().zip(&times[i].1).map(|(g, q)| g + q).collect();
            let l = &mut layer[i];
            (l.gemm, l.quant, l.both) = (l.gemm + gemm, l.quant + quant, l.both + median(&both));
            l.best += both.iter().cloned().fold(f64::INFINITY, f64::min);
            if per_shape {
                println!(
                    "Q8_PROBE {{\"shape\":\"{shape}\",\"kernel\":\"{}\",\"threads\":{threads},\"gemm_ms\":{gemm:.3},\"quant_ms\":{quant:.3},\"gmacs\":{:.1}}}",
                    via.name(),
                    (m * n * k) as f64 / gemm / 1e6
                );
            }
        }
    }
    layer
}

/// One line per lane: layer time and its ratio to fp16 and to the frozen base lane.
fn print_layers(label: &str, vias: &[Via], layer: &[Layer]) {
    let threads = rayon::current_num_threads();
    let of = |name: &str| vias.iter().position(|v| v.name() == name).map(|i| layer[i].both);
    let (fp16, base) = (of("fp16").unwrap_or(f64::NAN), of("base").unwrap_or(f64::NAN));
    for (via, l) in vias.iter().zip(layer) {
        println!(
            "Q8_PROBE {{\"shape\":\"{label}\",\"kernel\":\"{}\",\"threads\":{threads},\"ms\":{:.3},\"gemm_ms\":{:.3},\"quant_ms\":{:.3},\"best_ms\":{:.3},\"ratio_vs_fp16\":{:.4},\"vs_base\":{:.4}}}",
            via.name(),
            l.both,
            l.gemm,
            l.quant,
            l.best,
            l.both / fp16,
            l.both / base
        );
    }
}

#[test]
#[ignore = "speed probe, run by hand or by the probe workflow"]
fn q8_kernel_speed_probe() {
    let mut vias = vec![Via::Fp16];
    // The portable tile is the reference for bits, not for speed.
    let runnable = entries().iter().filter(|e| is_runnable(e) && e.kernel != Q8Kernel::Portable);
    vias.extend(runnable.map(|e| Via::Registry(e.kernel)));
    vias.extend(lanes().into_iter().map(Via::Reference));
    print_layers("layer", &vias, &measure(M, &vias, 15, true));
    // The row counts a page prompt can have: fp16, the shipped kernels and the two base lanes.
    let few: Vec<Via> = vias.iter().copied().filter(|v| !matches!(v, Via::Reference(l) if !l.name.starts_with("base"))).collect();
    for m in [113usize, 160, 264, 400] {
        print_layers(&format!("rows{m}"), &few, &measure(m, &few, 7, false));
    }
    #[cfg(target_arch = "x86_64")]
    if rayon::current_num_threads() > 1 {
        super::instruction_rates::instruction_rates();
    }
}
