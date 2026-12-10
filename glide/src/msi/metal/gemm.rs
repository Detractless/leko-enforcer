//! Metal GEMM: `C[m,n] (+)= A[m,k] (f32 or half) x B[n,k]^T (FP16 weights)` on the simdgroup kernel in
//! `gemm_simd.metal`; tile variants, grid and threadgroup sizes live here (MSM-02). The tests
//! are in `msi/tests/metal_gemm.rs` (CPU f64 reference, AC-001, TFLOPS print, tile sweep). The
//! q8 kernel in `gemm_q8.metal` runs the same tile on the int8 codes and block scales of the q8
//! weight file.

use std::ffi::c_void;
use std::ptr::NonNull;

use objc2::runtime::ProtocolObject;
use objc2_foundation::NSString;
use objc2_metal::{MTLBarrierScope, MTLBuffer, MTLComputeCommandEncoder, MTLComputePipelineDescriptor};
use objc2_metal::{MTLComputePipelineState, MTLDataType, MTLFunctionConstantValues, MTLLibrary, MTLSize};

use crate::msi::metal::context::{MetalContext, Pipeline};
use crate::types::DecisionError;

/// Metal function behind every FP16 variant; function constants 0 to 5 pick the variant.
const KERNEL: &str = "gemm_nt_f32_f16_simd";
/// Kernel in `gemm_q8.metal`: the tile of `VARIANT`, fixed; it reads constants 4 and 5 only.
const Q8_KERNEL: &str = "gemm_q8_nt_simd";
const K_STEP: usize = 32;
const THREADS: usize = 128;

/// GEMM sizes: `m` activation rows (tokens), `n` weight rows (outputs), `k` shared length.
#[derive(Clone, Copy, Debug)]
pub(in crate::msi) struct GemmShape {
    pub m: usize,
    pub n: usize,
    pub k: usize,
}

/// One tile setup of the kernel: C tile rows and columns, activations staged as half or f32,
/// and the grid order (row tiles first reuses each weight tile from cache). With `geglu` the
/// weights hold `2 * n` rows (gate rows, then up rows) and `C = gelu(gate) * up`, so the Wi
/// GEMM writes the GeGLU result itself, as half; a tile then covers `tn / 2` output columns.
/// With `a_src_half` the activation buffer holds half (layer norm or GeGLU output), not f32.
/// With `q8` the weights are the codes and scales of the q8 file (`VARIANT` tile only).
#[derive(Clone, Copy, Debug)]
pub(in crate::msi) struct GemmVariant {
    pub tm: u16,
    pub tn: u16,
    pub a_half: bool,
    pub row_first: bool,
    pub geglu: bool,
    pub a_src_half: bool,
    pub q8: bool,
}

impl GemmVariant {
    pub const fn new(tm: u16, tn: u16, a_half: bool, row_first: bool) -> Self {
        Self { tm, tn, a_half, row_first, geglu: false, a_src_half: false, q8: false }
    }

    pub const fn with_q8(self) -> Self {
        Self { q8: true, ..self }
    }

    pub const fn with_geglu(self) -> Self {
        Self { geglu: true, ..self }
    }

    pub const fn with_half_source(self) -> Self {
        Self { a_src_half: true, ..self }
    }

    /// A and B tiles with 16 bytes of padding per row, plus one 8x8 edge block per simdgroup.
    fn shmem_bytes(self) -> usize {
        let a = if self.a_half { 2 } else { 4 };
        usize::from(self.tm) * (K_STEP + 16 / a) * a + usize::from(self.tn) * (K_STEP + 8) * 2 + 4 * 64 * 4
    }

    fn kernel(self) -> &'static str {
        if self.q8 { Q8_KERNEL } else { KERNEL }
    }

    pub fn name(self) -> String {
        let (a, order) = (if self.a_half { "half" } else { "f32" }, if self.row_first { "rows" } else { "cols" });
        let (geglu, src) = (if self.geglu { "_geglu" } else { "" }, if self.a_src_half { "_halfsrc" } else { "" });
        format!("{}_{}x{}_{a}_{order}{geglu}{src}", self.kernel(), self.tm, self.tn)
    }
}

/// The variant built at start-up: the plan step 4 sweep winner on every model shape, small and
/// large m alike (`kernel-sweep.json` in the plan folder). Set `a_half` false for f32 activations.
pub(in crate::msi) const VARIANT: GemmVariant = GemmVariant::new(64, 32, true, true);

/// One pipeline descriptor per variant, specialized through the function constants.
pub(in crate::msi) fn variant_pipelines(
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
            set(NonNull::from(&v.geglu).cast(), MTLDataType::Bool, 4);
            set(NonNull::from(&v.a_src_half).cast(), MTLDataType::Bool, 5);
            let func = lib
                .newFunctionWithName_constantValues_error(&NSString::from_str(v.kernel()), &values)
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
pub(in crate::msi) type Kernel<'a> = (&'a ProtocolObject<dyn MTLComputePipelineState>, GemmVariant);

/// How a layer GEMM reads its activations and writes its result.
#[derive(Clone, Copy, Debug)]
pub(in crate::msi) enum Flow {
    /// f32 activations in, f32 out.
    F32,
    /// Half activations in (layer norm or GeGLU output), f32 out.
    HalfSource,
    /// The Wi GEMM with GeGLU in its store: the weights hold `2 * n` rows of length `k` (gate
    /// rows, then up rows), `a` holds halves and `c` gets `gelu(gate) * up` as `[m, n]` halves.
    Geglu,
}

impl Flow {
    pub const ALL: [Flow; 3] = [Flow::F32, Flow::HalfSource, Flow::Geglu];

    /// The pipeline variant for this flow on FP16 weights or on q8 codes.
    pub const fn variant(self, q8: bool) -> GemmVariant {
        let v = match self {
            Flow::F32 => VARIANT,
            Flow::HalfSource => VARIANT.with_half_source(),
            Flow::Geglu => VARIANT.with_geglu().with_half_source(),
        };
        if q8 { v.with_q8() } else { v }
    }
}

/// True when the q8 kernel can run an `n` by `k` weight matrix: it has no N or K edge code.
pub(in crate::msi) fn q8_shape_ok(n: usize, k: usize) -> bool {
    n > 0 && k > 0 && n % usize::from(VARIANT.tn) == 0 && k % 64 == 0
}

/// One weight matrix on the GPU: its buffer and byte offset there (FP16 rows, or q8 codes),
/// and for q8 the byte offset of its block scales in the same buffer.
#[derive(Clone, Copy)]
pub(in crate::msi) struct GemmWeights<'a> {
    pub buf: &'a ProtocolObject<dyn MTLBuffer>,
    pub at: usize,
    pub q8_scales: Option<usize>,
}

/// Encode one GEMM from `a` into `c` (`io`) after a buffer barrier. With `add_residual`,
/// `C += A x B^T`; otherwise `C = A x B^T` (`Flow::Geglu` never adds). q8 weights must pass
/// `q8_shape_ok`.
pub(in crate::msi) fn encode_gemm(
    ctx: &MetalContext,
    enc: &ProtocolObject<dyn MTLComputeCommandEncoder>,
    flow: Flow,
    [a, c]: [&ProtocolObject<dyn MTLBuffer>; 2],
    w: GemmWeights<'_>,
    s: GemmShape,
    add_residual: bool,
) {
    if let Some(scales) = w.q8_scales {
        unsafe { enc.setBuffer_offset_atIndex(Some(w.buf), scales, 7) };
    }
    encode_variant(enc, ctx.gemm_kernel(flow, w.q8_scales.is_some()), a, (w.buf, w.at), c, s, add_residual);
}

pub(in crate::msi) fn encode_variant(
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
    let tile_cols = usize::from(v.tn) / if v.geglu { 2 } else { 1 };
    let (rows, cols) = (s.m.div_ceil(usize::from(v.tm)), s.n.div_ceil(tile_cols));
    let grid = if v.row_first { sz(rows, cols, 1) } else { sz(cols, rows, 1) };
    enc.dispatchThreadgroups_threadsPerThreadgroup(grid, sz(THREADS, 1, 1));
}
