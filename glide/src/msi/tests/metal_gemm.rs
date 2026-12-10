//! Metal GEMM kernels (`metal/msl/gemm_simd.metal` on FP16 weights, `metal/msl/gemm_q8.metal` on q8
//! codes), plain, with the GeGLU store and with half activations in, against a CPU f64 reference
//! (AC-001). Env flags print GPU TFLOPS per model shape and run the tile sweep.

use half::f16;
use objc2::rc::Retained;
use objc2::runtime::ProtocolObject;
use objc2_foundation::NSString;
use objc2_metal::{MTLBuffer, MTLCommandBuffer, MTLCommandEncoder, MTLCommandQueue, MTLComputeCommandEncoder};
use objc2_metal::{MTLComputePipelineDescriptor, MTLComputePipelineState, MTLDevice, MTLPipelineOption, MTLResourceOptions};
use rayon::prelude::*;

use super::seeded;
use crate::msi::gemm_q8::layout::{quantize_rows, BlockMatrixBuf};
use crate::msi::metal::context::{MetalContext, SHADER_SOURCE};
use crate::msi::metal::gemm::{encode_gemm, encode_variant, variant_pipelines, Flow, GemmShape, GemmVariant, GemmWeights, Kernel};

/// Relative max-abs bound: max |gpu - reference| / max |reference|.
const TOL: f64 = 1e-5;
/// Bound for a result stored as half: FP16 rounds within 2^-11 of the value, relative.
const HALF_TOL: f64 = 5e-4;
/// `LEKO_GLIDE_GEMM_BENCH=1` prints GPU TFLOPS per model shape for the variant in use.
const BENCH_ENV: &str = "LEKO_GLIDE_GEMM_BENCH";
/// `LEKO_GLIDE_GEMM_SWEEP=1` checks and times every tile variant (plan step 4).
const SWEEP_ENV: &str = "LEKO_GLIDE_GEMM_SWEEP";
/// Timed command buffers per shape, after one warm-up buffer; each holds `BENCH_REPS` GEMMs so
/// the GPU is at speed, as it is inside a forward pass.
const BENCH_BUFFERS: usize = 7;
const BENCH_REPS: usize = 12;
/// (n, k) of the model GEMMs: qkv, wo, wi, mlp_wo, readout.
const MODEL_NK: [(usize, usize); 5] = [(3072, 1024), (1024, 1024), (5248, 1024), (1024, 2624), (255, 1024)];
/// Token rows: short prompt, long prompt, batch of 8 long prompts.
const MODEL_M: [usize; 3] = [113, 264, 2112];
/// (m, n, k, add_residual): partial tiles in every dimension, and the residual add.
const EDGE: [(usize, usize, usize, bool); 9] = [
    (1, 1024, 1024, false), (7, 3072, 1024, false), (33, 1024, 2624, false), (113, 33, 1024, false),
    (264, 1024, 40, false), (33, 33, 40, true), (113, 1024, 1024, true), (9, 1024, 1024, true), (294, 1024, 2624, true),
];

/// (m, n outputs, k) for the GeGLU store: the model Wi shape, then partial tiles in every dimension.
const GEGLU_SHAPES: [(usize, usize, usize); 6] =
    [(264, 2624, 1024), (113, 2624, 1024), (1, 2624, 1024), (33, 40, 1024), (70, 16, 36), (9, 33, 38)];

type Buf = Retained<ProtocolObject<dyn MTLBuffer>>;
type Bufs<'a> = [&'a ProtocolObject<dyn MTLBuffer>; 3];
type Pso = Retained<ProtocolObject<dyn MTLComputePipelineState>>;

/// A Metal context whose shader archive lives in a temp folder, or `None` without a GPU.
fn context() -> Option<(tempfile::TempDir, MetalContext)> {
    let dir = tempfile::tempdir().expect("temp dir");
    match MetalContext::new(&dir.path().join("gemm-test.metallib_archive")) {
        Ok(ctx) => Some((dir, ctx)),
        Err(e) if e.to_string().contains("no Metal GPU device") => { eprintln!("gemm: SKIP, {e}"); None }
        Err(e) => panic!("Metal context failed: {e}"),
    }
}

/// Run what `encode` encodes on its own command buffer, wait, and return the GPU time in ms.
fn run_once(ctx: &MetalContext, encode: impl FnOnce(&ProtocolObject<dyn MTLComputeCommandEncoder>)) -> f64 {
    let cmd = ctx.queue.commandBuffer().expect("commandBuffer");
    let enc = cmd.computeCommandEncoder().expect("computeCommandEncoder");
    encode(&enc);
    enc.endEncoding();
    cmd.commit();
    cmd.waitUntilCompleted();
    (cmd.GPUEndTime() - cmd.GPUStartTime()) * 1000.0
}

/// Run the same GEMM `reps` times on one command buffer, wait, and return the GPU ms per GEMM.
fn gemm_run(kernel: Kernel<'_>, ctx: &MetalContext, bufs: Bufs<'_>, s: GemmShape, add: bool, reps: usize) -> f64 {
    let encode = |enc: &ProtocolObject<dyn MTLComputeCommandEncoder>| {
        (0..reps).for_each(|_| encode_variant(enc, kernel, bufs[0], (bufs[1], 0), bufs[2], s, add));
    };
    run_once(ctx, encode) / reps as f64
}

fn buffer<T>(ctx: &MetalContext, data: &[T]) -> Buf {
    let bytes = std::mem::size_of_val(data).max(16);
    let buf = ctx.device.newBufferWithLength_options(bytes, MTLResourceOptions::StorageModeShared).expect("Metal buffer");
    let dst = buf.contents().as_ptr().cast::<T>();
    unsafe { std::ptr::copy_nonoverlapping(data.as_ptr(), dst, data.len()) };
    buf
}

fn read_f32(buf: &Buf, len: usize) -> Vec<f32> {
    let ptr = buf.contents().as_ptr().cast::<f32>();
    unsafe { std::slice::from_raw_parts(ptr, len) }.to_vec()
}

fn read_half(buf: &Buf, len: usize) -> Vec<f32> {
    let ptr = buf.contents().as_ptr().cast::<f16>();
    unsafe { std::slice::from_raw_parts(ptr, len) }.iter().map(|x| x.to_f32()).collect()
}

/// Activations as the half variants stage them: rounded to FP16.
fn round_half(a: &[f32]) -> Vec<f32> {
    a.iter().map(|&x| f16::from_f32(x).to_f32()).collect()
}

/// CPU f64 reference `A x B^T (+ C0)`, 4 partial sums per dot product.
fn reference(a: &[f32], b: &[f16], c0: Option<&[f32]>, s: GemmShape) -> Vec<f64> {
    let bt: Vec<f64> = b.iter().map(|x| x.to_f64()).collect();
    let mut out = vec![0.0_f64; s.m * s.n];
    out.par_chunks_mut(s.n).enumerate().for_each(|(i, row)| {
        let ai: Vec<f64> = a[i * s.k..(i + 1) * s.k].iter().map(|&x| f64::from(x)).collect();
        for (j, o) in row.iter_mut().enumerate() {
            let bj = &bt[j * s.k..(j + 1) * s.k];
            let mut acc = [0.0_f64; 4];
            for (x4, w4) in ai.chunks(4).zip(bj.chunks(4)) {
                for (t, (x, w)) in x4.iter().zip(w4).enumerate() {
                    acc[t] += x * w;
                }
            }
            let base = c0.map_or(0.0, |c| f64::from(c[i * s.n + j]));
            *o = base + acc.iter().sum::<f64>();
        }
    });
    out
}

fn rel_max_abs(got: &[f32], want: &[f64]) -> f64 {
    let scale = want.iter().fold(0.0_f64, |m, w| m.max(w.abs())).max(f64::MIN_POSITIVE);
    let err = got.iter().zip(want).fold(0.0_f64, |m, (g, w)| m.max((f64::from(*g) - w).abs()));
    err / scale
}

fn median(mut xs: Vec<f64>) -> f64 {
    xs.sort_by(|a, b| a.total_cmp(b));
    xs[xs.len() / 2]
}

/// GPU-timed median per GEMM, printed as one `gemm-bench` JSON line.
fn bench(kernel: Kernel<'_>, ctx: &MetalContext, bufs: Bufs<'_>, s: GemmShape) {
    gemm_run(kernel, ctx, bufs, s, false, BENCH_REPS);
    let ms = median((0..BENCH_BUFFERS).map(|_| gemm_run(kernel, ctx, bufs, s, false, BENCH_REPS)).collect());
    let tflops = 2.0 * (s.m * s.n * s.k) as f64 / (ms * 1e-3) / 1e12;
    let line = serde_json::json!({
        "kernel": kernel.1.name(), "m": s.m, "n": s.n, "k": s.k, "gpu_ms_median": ms, "tflops": tflops,
    });
    println!("gemm-bench {line}");
}

/// Seeded A (scale 1), FP16 B (scale 0.05) and, with the residual add, a starting C.
fn inputs(s: GemmShape, seed: u64, add: bool) -> (Vec<f32>, Vec<f16>, Option<Vec<f32>>) {
    let b = seeded(s.n * s.k, seed + 1, 0.05).into_iter().map(f16::from_f32).collect();
    (seeded(s.m * s.k, seed, 1.0), b, add.then(|| seeded(s.m * s.n, seed + 2, 1.0)))
}

#[test]
fn gemm_kernel_matches_f64_reference_on_model_and_edge_shapes() {
    let Some((_dir, ctx)) = context() else { return };
    let bench_on = std::env::var(BENCH_ENV).is_ok_and(|v| v == "1");
    let model = MODEL_NK.iter().flat_map(|&(n, k)| MODEL_M.map(|m| (GemmShape { m, n, k }, false, true)));
    let edge = EDGE.iter().map(|&(m, n, k, add)| (GemmShape { m, n, k }, add, false));
    let cases: Vec<(GemmShape, bool, bool)> = model.chain(edge).collect();
    let mut worst = 0.0_f64;
    for (i, &(s, add, model)) in cases.iter().enumerate() {
        let (a, b, c0) = inputs(s, 7919 * (i as u64 + 1), add);
        let (a_buf, b_buf) = (buffer(&ctx, &a), buffer(&ctx, &b));
        let c_buf = buffer(&ctx, c0.as_deref().unwrap_or(&vec![0.0_f32; s.m * s.n]));
        let kernel = ctx.gemm_kernel(Flow::F32, false);
        gemm_run(kernel, &ctx, [&a_buf, &b_buf, &c_buf], s, add, 1);
        let got = read_f32(&c_buf, s.m * s.n);
        let a_in = if kernel.1.a_half { round_half(&a) } else { a.clone() };
        let rel = rel_max_abs(&got, &reference(&a_in, &b, c0.as_deref(), s));
        let rel32 = if kernel.1.a_half { rel_max_abs(&got, &reference(&a, &b, c0.as_deref(), s)) } else { rel };
        println!(
            "gemm m {:>4} n {:>4} k {:>4} add {add:<5} rel max-abs {rel:.3e} (vs f32 input {rel32:.3e}) {}",
            s.m, s.n, s.k, kernel.1.name()
        );
        assert!(rel <= TOL, "m {} n {} k {}: rel max-abs {rel:e} > {TOL:e}", s.m, s.n, s.k);
        worst = worst.max(rel);
        if bench_on && model {
            bench(kernel, &ctx, [&a_buf, &b_buf, &c_buf], s);
        }
    }
    println!("gemm: {} shapes, worst rel max-abs {worst:.3e} (bound {TOL:e})", cases.len());
}

/// `gelu(gate) * up` in f64 with the erf polynomial of `shaders.metal` (Abramowitz and Stegun 7.1.26).
fn geglu_f64(gate: f64, up: f64) -> f64 {
    let x = gate * std::f64::consts::FRAC_1_SQRT_2;
    let t = 1.0 / (1.0 + 0.3275911 * x.abs());
    let poly = t * (0.254829592 + t * (-0.284496736 + t * (1.421413741 + t * (-1.453152027 + t * 1.061405429))));
    let erf = (1.0 - poly * (-x * x).exp()).copysign(x);
    0.5 * gate * (1.0 + erf) * up
}

/// The Wi variant: half activations in, weights of `2 * n` rows (gate, then up), and a store
/// that writes GeGLU as half, so the bound is an FP16 rounding step plus the f32 bound.
#[test]
fn gemm_geglu_store_matches_f64_reference_on_model_and_edge_shapes() {
    let Some((_dir, ctx)) = context() else { return };
    let kernel = ctx.gemm_kernel(Flow::Geglu, false);
    for (i, &(m, n, k)) in GEGLU_SHAPES.iter().enumerate() {
        let (s, wide) = (GemmShape { m, n, k }, GemmShape { m, n: 2 * n, k });
        let (a, b, _) = inputs(wide, 104_729 * (i as u64 + 1), false);
        let a_half: Vec<f16> = a.iter().map(|&x| f16::from_f32(x)).collect();
        let (a_buf, b_buf) = (buffer(&ctx, &a_half), buffer(&ctx, &b));
        let c_buf = buffer(&ctx, &vec![f16::NAN; m * n]);
        gemm_run(kernel, &ctx, [&a_buf, &b_buf, &c_buf], s, false, 1);
        let sums = reference(&round_half(&a), &b, None, wide);
        let want: Vec<f64> = sums.chunks(2 * n).flat_map(|r| (0..n).map(|j| geglu_f64(r[j], r[n + j]))).collect();
        let rel = rel_max_abs(&read_half(&c_buf, m * n), &want);
        println!("gemm geglu m {m:>4} n {n:>4} k {k:>4} rel max-abs {rel:.3e} {}", kernel.1.name());
        assert!(rel <= HALF_TOL, "geglu m {m} n {n} k {k}: rel max-abs {rel:e} > {HALF_TOL:e}");
    }
}

/// The variant after GeGLU: the activation buffer holds half, with the residual add.
#[test]
fn gemm_half_source_matches_f64_reference_on_model_and_edge_shapes() {
    let Some((_dir, ctx)) = context() else { return };
    let kernel = ctx.gemm_kernel(Flow::HalfSource, false);
    for (i, &(m, k, n)) in GEGLU_SHAPES.iter().enumerate() {
        let s = GemmShape { m, n, k };
        let (a, b, c0) = inputs(s, 15_485_863 * (i as u64 + 1), true);
        let a_half: Vec<f16> = a.iter().map(|&x| f16::from_f32(x)).collect();
        let (a_buf, b_buf, c_buf) = (buffer(&ctx, &a_half), buffer(&ctx, &b), buffer(&ctx, c0.as_deref().expect("c0")));
        gemm_run(kernel, &ctx, [&a_buf, &b_buf, &c_buf], s, true, 1);
        let rel = rel_max_abs(&read_f32(&c_buf, m * n), &reference(&round_half(&a), &b, c0.as_deref(), s));
        println!("gemm half source m {m:>4} n {n:>4} k {k:>4} rel max-abs {rel:.3e} {}", kernel.1.name());
        assert!(rel <= TOL, "half source m {m} n {n} k {k}: rel max-abs {rel:e} > {TOL:e}");
    }
}

/// (m, n, k, add_residual) for the q8 kernel: the four model matrices with a partial last row
/// tile, one row, and one full tile. The q8 file has no N or K tails.
const Q8_CASES: [(usize, usize, usize, bool); 6] = [
    (113, 3072, 1024, false), (264, 1024, 1024, true), (7, 5248, 1024, false),
    (33, 1024, 2624, true), (1, 32, 64, false), (64, 32, 128, true),
];

/// The q8 kernel reads codes and scales as the q8 file stores them (panels of 16 channels, one
/// scale per 64 K) and must match the f64 reference on the weights it decodes, half(code x scale),
/// in every flow: f32 activations in, half activations in, and the GeGLU store over `n / 2` outputs.
#[test]
fn gemm_q8_kernel_matches_f64_reference_on_decoded_weights() {
    let Some((_dir, ctx)) = context() else { return };
    let bench_on = std::env::var(BENCH_ENV).is_ok_and(|v| v == "1");
    for (i, &(m, n, k, add)) in Q8_CASES.iter().enumerate() {
        let (s, nb) = (GemmShape { m, n, k }, k / 64);
        let (a, w, c0) = inputs(s, 104_729 * (i as u64 + 1), add);
        let w: Vec<f32> = w.iter().map(|x| x.to_f32()).collect();
        let (mut codes, mut scales) = (vec![0_i8; n * k], vec![0.0_f32; n * nb]);
        quantize_rows(&w, n, k, &mut codes, &mut [], &mut scales);
        let decoded: Vec<f16> =
            codes.iter().enumerate().map(|(at, &c)| f16::from_f32(f32::from(c) * scales[at / k * nb + at % k / 64])).collect();
        let packed = BlockMatrixBuf::from_codes(n, k, &codes, &scales);
        let q = packed.view();
        // One buffer over codes and scales with their file spacing, as the runner wraps them.
        let (base, scales_at) = (q.codes.as_ptr() as usize, q.scales.as_ptr() as usize);
        let span = scales_at + std::mem::size_of_val(q.scales) - base;
        let w_buf = buffer(&ctx, unsafe { std::slice::from_raw_parts(base as *const u8, span) });
        let weights = GemmWeights { buf: &w_buf, at: 0, q8_scales: Some(scales_at - base) };
        let a_half: Vec<f16> = a.iter().map(|&x| f16::from_f32(x)).collect();
        let (a_f32, a_f16) = (buffer(&ctx, &a), buffer(&ctx, &a_half));
        let sums = reference(&round_half(&a), &decoded, None, s);
        let want_add = reference(&round_half(&a), &decoded, c0.as_deref(), s);
        let want_geglu: Vec<f64> = sums.chunks(n).flat_map(|r| (0..n / 2).map(|j| geglu_f64(r[j], r[n / 2 + j]))).collect();
        for flow in Flow::ALL {
            let geglu = matches!(flow, Flow::Geglu);
            let (a_buf, out) = (if matches!(flow, Flow::F32) { &a_f32 } else { &a_f16 }, if geglu { n / 2 } else { n });
            let c_buf = buffer(&ctx, c0.as_deref().unwrap_or(&vec![f32::NAN; m * n]));
            let shape = GemmShape { m, n: out, k };
            let run = || run_once(&ctx, |enc| encode_gemm(&ctx, enc, flow, [a_buf, &c_buf], weights, shape, add && !geglu));
            run();
            let (rel, tol) = if geglu {
                (rel_max_abs(&read_half(&c_buf, m * out), &want_geglu), HALF_TOL)
            } else {
                (rel_max_abs(&read_f32(&c_buf, m * n), &want_add), TOL)
            };
            println!("gemm q8 {flow:?} m {m:>4} n {n:>4} k {k:>4} add {add:<5} rel max-abs {rel:.3e}");
            assert!(rel <= tol, "q8 {flow:?} m {m} n {n} k {k}: rel max-abs {rel:e} > {tol:e}");
            if bench_on && !add {
                let ms = median((0..BENCH_BUFFERS).map(|_| run()).collect());
                println!("gemm-bench q8 {flow:?} m {m} n {n} k {k} gpu_ms_median {ms:.3} tflops {:.3}", 2e-9 * (m * n * k) as f64 / ms);
            }
        }
    }
}

/// Plan step 4 tile sweep: every tile size, grid order and staging type on the model shapes,
/// each checked at 1e-5 against its own reference, then timed.
#[test]
fn gemm_tile_sweep_on_model_shapes() {
    if !std::env::var(SWEEP_ENV).is_ok_and(|v| v == "1") {
        return;
    }
    let Some((_dir, ctx)) = context() else { return };
    let lib = ctx.device.newLibraryWithSource_options_error(&NSString::from_str(SHADER_SOURCE), None).expect("library");
    let tiles = [(32, 32), (64, 32), (32, 64), (64, 64)];
    let variants: Vec<GemmVariant> = [true, false]
        .into_iter()
        .flat_map(|h| tiles.into_iter().flat_map(move |(tm, tn)| [false, true].map(|r| GemmVariant::new(tm, tn, h, r))))
        .collect();
    let new_pso = |d: &MTLComputePipelineDescriptor| {
        ctx.device.newComputePipelineStateWithDescriptor_options_reflection_error(d, MTLPipelineOption::None, None)
    };
    let psos: Vec<Pso> = variant_pipelines(&lib, &variants)
        .expect("pipelines")
        .iter()
        .map(|(name, d)| new_pso(d).unwrap_or_else(|e| panic!("{name}: {e}")))
        .collect();
    for (i, &(n, k)) in MODEL_NK.iter().enumerate() {
        for &m in &MODEL_M {
            let s = GemmShape { m, n, k };
            let (a, b, _) = inputs(s, 7919 * (i as u64 + 1), false);
            let bufs = (buffer(&ctx, &a), buffer(&ctx, &b), buffer(&ctx, &vec![0.0_f32; m * n]));
            let (want_half, want_f32) = (reference(&round_half(&a), &b, None, s), reference(&a, &b, None, s));
            for (v, pso) in variants.iter().zip(&psos) {
                gemm_run((pso, *v), &ctx, [&bufs.0, &bufs.1, &bufs.2], s, false, 1);
                let rel = rel_max_abs(&read_f32(&bufs.2, m * n), if v.a_half { &want_half } else { &want_f32 });
                assert!(rel <= TOL, "{} m {m} n {n} k {k}: rel max-abs {rel:e}", v.name());
                bench((pso, *v), &ctx, [&bufs.0, &bufs.1, &bufs.2], s);
            }
        }
    }
}
