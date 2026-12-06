//! Metal GEMM: `C[m,n] (+)= A[m,k] (f32) x B[n,k]^T (FP16 weights)` on the simdgroup kernel in
//! `gemm_simd.metal`; tile variants, grid and threadgroup sizes live here (MSM-02). Tests check
//! it against a CPU f64 reference (AC-001); env flags print TFLOPS and run the tile sweep.

use std::ffi::c_void;
use std::ptr::NonNull;

use objc2::runtime::ProtocolObject;
use objc2_foundation::NSString;
use objc2_metal::{MTLBarrierScope, MTLBuffer, MTLComputeCommandEncoder, MTLComputePipelineDescriptor};
use objc2_metal::{MTLComputePipelineState, MTLDataType, MTLFunctionConstantValues, MTLLibrary, MTLSize};

use crate::msi::metal::context::{MetalContext, Pipeline};
use crate::types::DecisionError;

/// Metal function behind every variant; function constants 0 to 3 pick the variant.
const KERNEL: &str = "gemm_nt_f32_f16_simd";
const K_STEP: usize = 32;
const THREADS: usize = 128;

/// GEMM sizes: `m` activation rows (tokens), `n` weight rows (outputs), `k` shared length.
#[derive(Clone, Copy, Debug)]
pub(super) struct GemmShape {
    pub m: usize,
    pub n: usize,
    pub k: usize,
}

/// One tile setup of the kernel: C tile rows and columns, activations staged as half or f32,
/// and the grid order (row tiles first reuses each weight tile from cache).
#[derive(Clone, Copy, Debug)]
pub(super) struct GemmVariant {
    pub tm: u16,
    pub tn: u16,
    pub a_half: bool,
    pub row_first: bool,
}

impl GemmVariant {
    pub const fn new(tm: u16, tn: u16, a_half: bool, row_first: bool) -> Self {
        Self { tm, tn, a_half, row_first }
    }

    /// A and B tiles with 16 bytes of padding per row, plus one 8x8 edge block per simdgroup.
    fn shmem_bytes(self) -> usize {
        let a = if self.a_half { 2 } else { 4 };
        usize::from(self.tm) * (K_STEP + 16 / a) * a + usize::from(self.tn) * (K_STEP + 8) * 2 + 4 * 64 * 4
    }

    pub fn name(self) -> String {
        let (a, order) = (if self.a_half { "half" } else { "f32" }, if self.row_first { "rows" } else { "cols" });
        format!("{KERNEL}_{}x{}_{a}_{order}", self.tm, self.tn)
    }
}

/// The variant built at start-up: the plan step 4 sweep winner on every model shape, small and
/// large m alike (`kernel-sweep.json` in the plan folder). Set `a_half` false for f32 activations.
pub(super) const VARIANT: GemmVariant = GemmVariant::new(64, 32, true, true);

/// One pipeline descriptor per variant, specialized through the function constants.
pub(super) fn variant_pipelines(
    lib: &ProtocolObject<dyn MTLLibrary>,
    variants: &[GemmVariant],
) -> Result<Vec<Pipeline>, DecisionError> {
    variants
        .iter()
        .map(|v| {
            let values = MTLFunctionConstantValues::new();
            let set = |p: NonNull<c_void>, t: MTLDataType, i: usize| unsafe { values.setConstantValue_type_atIndex(p, t, i) };
            set(NonNull::from(&v.tm).cast(), MTLDataType::UShort, 0);
            set(NonNull::from(&v.tn).cast(), MTLDataType::UShort, 1);
            set(NonNull::from(&v.a_half).cast(), MTLDataType::Bool, 2);
            set(NonNull::from(&v.row_first).cast(), MTLDataType::Bool, 3);
            let func = lib
                .newFunctionWithName_constantValues_error(&NSString::from_str(KERNEL), &values)
                .map_err(|e| DecisionError::Runtime(format!("Metal function {} failed: {e}", v.name())))?;
            let desc = MTLComputePipelineDescriptor::new();
            desc.setComputeFunction(Some(&func));
            Ok((v.name(), desc))
        })
        .collect()
}

pub(super) fn set_u32(enc: &ProtocolObject<dyn MTLComputeCommandEncoder>, val: u32, idx: usize) {
    let nn = NonNull::from(&val).cast::<c_void>();
    unsafe { enc.setBytes_length_atIndex(nn, std::mem::size_of::<u32>(), idx) };
}

pub(super) fn sz(w: usize, h: usize, d: usize) -> MTLSize {
    MTLSize { width: w, height: h, depth: d }
}

/// A compiled variant and the setup it was built with.
type Kernel<'a> = (&'a ProtocolObject<dyn MTLComputePipelineState>, GemmVariant);

/// Encode one GEMM after a buffer barrier. `w` is the weights buffer and the byte offset of this
/// matrix inside it. With `add_residual`, `C += A x B^T`; otherwise `C = A x B^T`.
pub(super) fn encode_gemm(
    ctx: &MetalContext,
    enc: &ProtocolObject<dyn MTLComputeCommandEncoder>,
    a: &ProtocolObject<dyn MTLBuffer>,
    w: (&ProtocolObject<dyn MTLBuffer>, usize),
    c: &ProtocolObject<dyn MTLBuffer>,
    s: GemmShape,
    add_residual: bool,
) {
    encode_variant(enc, (&ctx.pso_gemm, VARIANT), a, w, c, s, add_residual);
}

fn encode_variant(
    enc: &ProtocolObject<dyn MTLComputeCommandEncoder>,
    (pso, v): Kernel<'_>,
    a: &ProtocolObject<dyn MTLBuffer>,
    w: (&ProtocolObject<dyn MTLBuffer>, usize),
    c: &ProtocolObject<dyn MTLBuffer>,
    s: GemmShape,
    add_residual: bool,
) {
    enc.memoryBarrierWithScope(MTLBarrierScope::Buffers);
    enc.setComputePipelineState(pso);
    unsafe {
        enc.setBuffer_offset_atIndex(Some(a), 0, 0);
        enc.setBuffer_offset_atIndex(Some(w.0), w.1, 1);
        enc.setBuffer_offset_atIndex(Some(c), 0, 2);
        enc.setThreadgroupMemoryLength_atIndex(v.shmem_bytes(), 0);
    }
    set_u32(enc, s.m as u32, 3);
    set_u32(enc, s.n as u32, 4);
    set_u32(enc, s.k as u32, 5);
    set_u32(enc, u32::from(add_residual), 6);
    let (rows, cols) = (s.m.div_ceil(usize::from(v.tm)), s.n.div_ceil(usize::from(v.tn)));
    let grid = if v.row_first { sz(rows, cols, 1) } else { sz(cols, rows, 1) };
    enc.dispatchThreadgroups_threadsPerThreadgroup(grid, sz(THREADS, 1, 1));
}

/// Run one GEMM on its own command buffer, wait, and return the GPU time in ms.
#[cfg(test)]
fn gemm_once(
    kernel: Kernel<'_>,
    ctx: &MetalContext,
    bufs: [&ProtocolObject<dyn MTLBuffer>; 3],
    s: GemmShape,
    add_residual: bool,
) -> Result<f64, DecisionError> {
    use objc2_metal::{MTLCommandBuffer, MTLCommandEncoder, MTLCommandQueue};
    let err = |what: &str| DecisionError::Runtime(format!("{what} failed"));
    let cmd = ctx.queue.commandBuffer().ok_or_else(|| err("commandBuffer"))?;
    let enc = cmd.computeCommandEncoder().ok_or_else(|| err("computeCommandEncoder"))?;
    encode_variant(&enc, kernel, bufs[0], (bufs[1], 0), bufs[2], s, add_residual);
    enc.endEncoding();
    cmd.commit();
    cmd.waitUntilCompleted();
    Ok((cmd.GPUEndTime() - cmd.GPUStartTime()) * 1000.0)
}

#[cfg(test)]
mod tests {
    use half::f16;
    use objc2::rc::Retained;
    use objc2_metal::{MTLDevice, MTLPipelineOption, MTLResourceOptions};
    use rayon::prelude::*;

    use super::*;
    use crate::msi::metal::context::SHADER_SOURCE;
    use crate::msi::tests::seeded;

    /// Relative max-abs bound: max |gpu - reference| / max |reference|.
    const TOL: f64 = 1e-5;
    /// `LEKO_GLIDE_GEMM_BENCH=1` prints GPU TFLOPS per model shape for the variant in use.
    const BENCH_ENV: &str = "LEKO_GLIDE_GEMM_BENCH";
    /// `LEKO_GLIDE_GEMM_SWEEP=1` checks and times every tile variant (plan step 4).
    const SWEEP_ENV: &str = "LEKO_GLIDE_GEMM_SWEEP";
    const BENCH_WARMUPS: usize = 3;
    const BENCH_REPS: usize = 20;
    /// (n, k) of the model GEMMs: qkv, wo, wi, mlp_wo, readout.
    const MODEL_NK: [(usize, usize); 5] = [(3072, 1024), (1024, 1024), (5248, 1024), (1024, 2624), (255, 1024)];
    /// Token rows: short prompt, long prompt, batch of 8 long prompts.
    const MODEL_M: [usize; 3] = [113, 264, 2112];
    /// (m, n, k, add_residual): partial tiles in every dimension, and the residual add.
    const EDGE: [(usize, usize, usize, bool); 7] = [
        (1, 1024, 1024, false), (7, 3072, 1024, false), (33, 1024, 2624, false), (113, 33, 1024, false),
        (264, 1024, 40, false), (33, 33, 40, true), (113, 1024, 1024, true),
    ];

    type Buf = Retained<ProtocolObject<dyn MTLBuffer>>;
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

    fn buffer<T>(ctx: &MetalContext, data: &[T]) -> Buf {
        let bytes = std::mem::size_of_val(data).max(16);
        let buf = ctx
            .device
            .newBufferWithLength_options(bytes, MTLResourceOptions::StorageModeShared)
            .expect("Metal buffer");
        let dst = buf.contents().as_ptr().cast::<T>();
        unsafe { std::ptr::copy_nonoverlapping(data.as_ptr(), dst, data.len()) };
        buf
    }

    fn read_f32(buf: &Buf, len: usize) -> Vec<f32> {
        let ptr = buf.contents().as_ptr().cast::<f32>();
        unsafe { std::slice::from_raw_parts(ptr, len) }.to_vec()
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

    /// GPU-timed median over `BENCH_REPS` runs, printed as one `gemm-bench` JSON line.
    fn bench(kernel: Kernel<'_>, ctx: &MetalContext, bufs: [&ProtocolObject<dyn MTLBuffer>; 3], s: GemmShape) {
        for _ in 0..BENCH_WARMUPS {
            gemm_once(kernel, ctx, bufs, s, false).expect("warm-up");
        }
        let ms = median((0..BENCH_REPS).map(|_| gemm_once(kernel, ctx, bufs, s, false).expect("bench")).collect());
        let tflops = 2.0 * (s.m * s.n * s.k) as f64 / (ms * 1e-3) / 1e12;
        let line = serde_json::json!({
            "kernel": kernel.1.name(), "m": s.m, "n": s.n, "k": s.k,
            "gpu_ms_median": ms, "reps": BENCH_REPS, "tflops": tflops,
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
            let kernel: Kernel<'_> = (&ctx.pso_gemm, VARIANT);
            gemm_once(kernel, &ctx, [&a_buf, &b_buf, &c_buf], s, add).expect("gemm");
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
                    gemm_once((pso, *v), &ctx, [&bufs.0, &bufs.1, &bufs.2], s, false).expect("gemm");
                    let rel = rel_max_abs(&read_f32(&bufs.2, m * n), if v.a_half { &want_half } else { &want_f32 });
                    assert!(rel <= TOL, "{} m {m} n {n} k {k}: rel max-abs {rel:e}", v.name());
                    bench((pso, *v), &ctx, [&bufs.0, &bufs.1, &bufs.2], s);
                }
            }
        }
    }
}
