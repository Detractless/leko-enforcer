//! Metal GEMM: `C[m,n] (+)= A[m,k] (f32) x B[n,k]^T (FP16 weights)`, with the grid and
//! threadgroup sizes in one place (MSM-02). The unit test checks the kernel against a CPU f64
//! reference (contract AC-001) and, with `LEKO_GLIDE_GEMM_BENCH=1`, prints GPU TFLOPS per shape.

use std::ffi::c_void;
use std::ptr::NonNull;

use objc2::runtime::ProtocolObject;
use objc2_metal::{MTLBarrierScope, MTLBuffer, MTLComputeCommandEncoder, MTLSize};

use crate::msi::metal::context::MetalContext;

/// GEMM sizes: `m` activation rows (tokens), `n` weight rows (outputs), `k` shared length.
#[derive(Clone, Copy, Debug)]
pub(super) struct GemmShape {
    pub m: usize,
    pub n: usize,
    pub k: usize,
}

pub(super) fn set_u32(enc: &ProtocolObject<dyn MTLComputeCommandEncoder>, val: u32, idx: usize) {
    let nn = NonNull::from(&val).cast::<c_void>();
    unsafe { enc.setBytes_length_atIndex(nn, std::mem::size_of::<u32>(), idx) };
}

pub(super) fn sz(w: usize, h: usize, d: usize) -> MTLSize {
    MTLSize { width: w, height: h, depth: d }
}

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
    enc.memoryBarrierWithScope(MTLBarrierScope::Buffers);
    enc.setComputePipelineState(&ctx.pso_gemm_nt);
    unsafe {
        enc.setBuffer_offset_atIndex(Some(a), 0, 0);
        enc.setBuffer_offset_atIndex(Some(w.0), w.1, 1);
        enc.setBuffer_offset_atIndex(Some(c), 0, 2);
    }
    set_u32(enc, s.m as u32, 3);
    set_u32(enc, s.n as u32, 4);
    set_u32(enc, s.k as u32, 5);
    set_u32(enc, u32::from(add_residual), 6);
    enc.dispatchThreadgroups_threadsPerThreadgroup(sz(s.n.div_ceil(32), s.m.div_ceil(32), 1), sz(128, 1, 1));
}

/// Run one GEMM on its own command buffer, wait, and return the GPU time in ms.
#[cfg(test)]
fn gemm_once(
    ctx: &MetalContext,
    bufs: [&ProtocolObject<dyn MTLBuffer>; 3],
    s: GemmShape,
    add_residual: bool,
) -> Result<f64, crate::types::DecisionError> {
    use objc2_metal::{MTLCommandBuffer, MTLCommandEncoder, MTLCommandQueue};
    let err = |what: &str| crate::types::DecisionError::Runtime(format!("{what} failed"));
    let cmd = ctx.queue.commandBuffer().ok_or_else(|| err("commandBuffer"))?;
    let enc = cmd.computeCommandEncoder().ok_or_else(|| err("computeCommandEncoder"))?;
    encode_gemm(ctx, &enc, bufs[0], (bufs[1], 0), bufs[2], s, add_residual);
    enc.endEncoding();
    cmd.commit();
    cmd.waitUntilCompleted();
    Ok((cmd.GPUEndTime() - cmd.GPUStartTime()) * 1000.0)
}

#[cfg(test)]
mod tests {
    use half::f16;
    use objc2::rc::Retained;
    use objc2_metal::{MTLDevice, MTLResourceOptions};
    use rayon::prelude::*;

    use super::*;
    use crate::msi::tests::seeded;

    /// Relative max-abs bound: max |gpu - reference| / max |reference|.
    const TOL: f64 = 1e-5;
    const BENCH_ENV: &str = "LEKO_GLIDE_GEMM_BENCH";
    const BENCH_WARMUPS: usize = 3;
    const BENCH_REPS: usize = 20;
    /// (n, k) of the model GEMMs: qkv, wo, wi, mlp_wo, readout.
    const MODEL_NK: [(usize, usize); 5] = [(3072, 1024), (1024, 1024), (5248, 1024), (1024, 2624), (255, 1024)];
    /// Token rows: short prompt, long prompt, batch of 8 long prompts.
    const MODEL_M: [usize; 3] = [113, 264, 2112];
    /// (m, n, k, add_residual): partial tiles in every dimension, and the residual add.
    const EDGE: [(usize, usize, usize, bool); 7] = [
        (1, 1024, 1024, false),
        (7, 3072, 1024, false),
        (33, 1024, 2624, false),
        (113, 33, 1024, false),
        (264, 1024, 40, false),
        (33, 33, 40, true),
        (113, 1024, 1024, true),
    ];

    type Buf = Retained<ProtocolObject<dyn MTLBuffer>>;

    /// A Metal context whose shader archive lives in a temp folder, or `None` without a GPU.
    fn context() -> Option<(tempfile::TempDir, MetalContext)> {
        let dir = tempfile::tempdir().expect("temp dir");
        match MetalContext::new(&dir.path().join("gemm-test.metallib_archive")) {
            Ok(ctx) => Some((dir, ctx)),
            Err(e) => {
                eprintln!("gemm: SKIP, Metal unavailable: {e}");
                None
            }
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
    fn bench(ctx: &MetalContext, bufs: [&ProtocolObject<dyn MTLBuffer>; 3], s: GemmShape) {
        for _ in 0..BENCH_WARMUPS {
            gemm_once(ctx, bufs, s, false).expect("warm-up");
        }
        let ms = median((0..BENCH_REPS).map(|_| gemm_once(ctx, bufs, s, false).expect("bench")).collect());
        let tflops = 2.0 * (s.m * s.n * s.k) as f64 / (ms * 1e-3) / 1e12;
        let line = serde_json::json!({
            "kernel": "gemm_nt_f32_f16", "m": s.m, "n": s.n, "k": s.k,
            "gpu_ms_median": ms, "reps": BENCH_REPS, "tflops": tflops,
        });
        println!("gemm-bench {line}");
    }

    #[test]
    fn gemm_kernel_matches_f64_reference_on_model_and_edge_shapes() {
        let Some((_dir, ctx)) = context() else { return };
        let bench_on = std::env::var(BENCH_ENV).is_ok_and(|v| v == "1");
        let mut cases: Vec<(GemmShape, bool, bool)> = Vec::new();
        for &(n, k) in &MODEL_NK {
            for &m in &MODEL_M {
                cases.push((GemmShape { m, n, k }, false, true));
            }
        }
        for &(m, n, k, add) in &EDGE {
            cases.push((GemmShape { m, n, k }, add, false));
        }
        let mut worst = 0.0_f64;
        for (i, &(s, add, model)) in cases.iter().enumerate() {
            let seed = 7919 * (i as u64 + 1);
            let a = seeded(s.m * s.k, seed, 1.0);
            let b: Vec<f16> = seeded(s.n * s.k, seed + 1, 0.05).into_iter().map(f16::from_f32).collect();
            let c0 = add.then(|| seeded(s.m * s.n, seed + 2, 1.0));
            let (a_buf, b_buf) = (buffer(&ctx, &a), buffer(&ctx, &b));
            let c_buf = buffer(&ctx, c0.as_deref().unwrap_or(&vec![0.0_f32; s.m * s.n]));
            gemm_once(&ctx, [&a_buf, &b_buf, &c_buf], s, add).expect("gemm");
            let got = read_f32(&c_buf, s.m * s.n);
            let rel = rel_max_abs(&got, &reference(&a, &b, c0.as_deref(), s));
            println!("gemm m {:>4} n {:>4} k {:>4} add {add:<5} rel max-abs {rel:.3e}", s.m, s.n, s.k);
            assert!(rel <= TOL, "m {} n {} k {}: rel max-abs {rel:e} > {TOL:e}", s.m, s.n, s.k);
            worst = worst.max(rel);
            if bench_on && model {
                bench(&ctx, [&a_buf, &b_buf, &c_buf], s);
            }
        }
        println!("gemm: {} shapes, worst rel max-abs {worst:.3e} (bound {TOL:e})", cases.len());
    }
}
