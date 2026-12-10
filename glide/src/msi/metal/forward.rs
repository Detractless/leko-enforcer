use std::ffi::c_void;
use std::ops::Range;
use std::ptr::NonNull;

use objc2::rc::Retained;
use objc2::runtime::ProtocolObject;
use objc2_metal::{MTLBarrierScope, MTLBuffer, MTLComputeCommandEncoder, MTLComputePipelineState};

use crate::msi::metal::context::{MetalContext, StageEncoder};
use crate::msi::metal::gemm::{encode_gemm, q8_shape_ok, set_u32, sz, Flow, GemmShape, GemmWeights};
use crate::msi::metal::scratch::{lease, Dims, ScratchSlot};
use crate::msi::packed_weights::{PackedWeights, TensorKind, PAGE_ALIGN};
use crate::msi::q8_cpu::Q8Weights;
use crate::types::DecisionError;

type Buf = Retained<ProtocolObject<dyn MTLBuffer>>;

/// The four big matrices of a layer, in the order of `Q8Layer::mats`.
const MATS: [TensorKind; 4] = [TensorKind::Wqkv, TensorKind::Wo, TensorKind::Wi, TensorKind::MlpWo];
/// What a q8 forward still reads from the FP16 file.
const FP16_KEPT: [TensorKind; 4] = [TensorKind::TokEmb, TensorKind::EmbNorm, TensorKind::FinalNorm, TensorKind::Readout];

/// Byte offsets of one layer's tensors in the q8 buffer: the two f32 norm weights, then the
/// codes and the scales of each matrix in `MATS` order.
struct Q8Layer {
    attn_norm: usize,
    mlp_norm: usize,
    mats: [(usize, usize); 4],
}

/// The mapped `.glidem-q8` as one no-copy buffer. `buf` is first, so it goes before the map.
struct Q8Gpu {
    buf: Buf,
    layers: Vec<Q8Layer>,
    _map: Q8Weights,
}

/// Widens `span` (lowest address, end address) by one tensor section and returns its address.
fn note<T>(span: &mut (usize, usize), section: &[T]) -> usize {
    let at = section.as_ptr() as usize;
    *span = (span.0.min(at), span.1.max(at + std::mem::size_of_val(section)));
    at
}

/// Wraps the pages of the q8 map that hold the norm weights, codes and scales. The map starts
/// on a 16 KiB page and its last page is mapped whole, so rounding to pages stays inside it.
fn wrap_q8(ctx: &MetalContext, fp16: &PackedWeights, q: Q8Weights) -> Result<Q8Gpu, DecisionError> {
    let mut span = (usize::MAX, 0);
    let mut layers = Vec::with_capacity(fp16.header.num_layers as usize);
    for layer in 0..fp16.header.num_layers as i32 {
        let attn_norm = if layer == 0 { 0 } else { note(&mut span, q.norm_f32(layer, TensorKind::AttnNorm)?) };
        let mlp_norm = note(&mut span, q.norm_f32(layer, TensorKind::MlpNorm)?);
        let mut mats = [(0, 0); 4];
        for (slot, kind) in mats.iter_mut().zip(MATS) {
            let m = q.matrix(layer, kind)?;
            if !q8_shape_ok(m.n, m.k) {
                return Err(DecisionError::Runtime(format!("{kind:?} is {} x {}, not a shape the q8 kernel takes", m.n, m.k)));
            }
            *slot = (note(&mut span, m.codes), note(&mut span, m.scales));
        }
        layers.push(Q8Layer { attn_norm, mlp_norm, mats });
    }
    let base = span.0 / PAGE_ALIGN * PAGE_ALIGN;
    // SAFETY: whole pages of the read-only map that `_map` keeps alive as long as the buffer.
    let buf = unsafe { ctx.wrap_no_copy(base as *const u8, (span.1 - base).next_multiple_of(PAGE_ALIGN))? };
    for l in &mut layers {
        l.attn_norm = l.attn_norm.saturating_sub(base);
        l.mlp_norm -= base;
        l.mats = l.mats.map(|(codes, scales)| (codes - base, scales - base));
    }
    Ok(Q8Gpu { buf, layers, _map: q })
}

/// Page ranges of the FP16 payload that hold the `FP16_KEPT` tensors, merged where they touch.
fn kept_ranges(w: &PackedWeights, payload_len: usize) -> Result<Vec<Range<usize>>, DecisionError> {
    let mut ranges = Vec::with_capacity(FP16_KEPT.len());
    for kind in FP16_KEPT {
        let (meta, data) = w.tensor(-1, kind)?;
        let end = (meta.rel_offset + std::mem::size_of_val(data)).next_multiple_of(PAGE_ALIGN);
        ranges.push(meta.rel_offset / PAGE_ALIGN * PAGE_ALIGN..end.min(payload_len));
    }
    ranges.sort_by_key(|r| r.start);
    let mut merged: Vec<Range<usize>> = Vec::with_capacity(ranges.len());
    for r in ranges {
        match merged.last_mut() {
            Some(last) if r.start <= last.end => last.end = last.end.max(r.end),
            _ => merged.push(r),
        }
    }
    Ok(merged)
}

/// Zero-copy Metal GPU runner over `PackedWeights`, and over the q8 file when one is given.
pub struct MetalRunner {
    ctx: MetalContext,
    /// No-copy views of the FP16 payload, each with its byte range in the payload: all of it,
    /// or with q8 weights only the pages of `FP16_KEPT`, so the GPU never holds the rest.
    fp16: Vec<(Buf, Range<usize>)>,
    q8: Option<Q8Gpu>,
    /// Reused upload and scratch buffers (MSM-02). The lock is held for a whole forward.
    scratch: ScratchSlot,
}

unsafe impl Send for MetalRunner {}
unsafe impl Sync for MetalRunner {}

fn set_i32(enc: &ProtocolObject<dyn MTLComputeCommandEncoder>, val: i32, idx: usize) {
    let nn = NonNull::from(&val).cast::<c_void>();
    unsafe { enc.setBytes_length_atIndex(nn, std::mem::size_of::<i32>(), idx) };
}

fn set_f32(enc: &ProtocolObject<dyn MTLComputeCommandEncoder>, val: f32, idx: usize) {
    let nn = NonNull::from(&val).cast::<c_void>();
    unsafe { enc.setBytes_length_atIndex(nn, std::mem::size_of::<f32>(), idx) };
}

/// Queries per attention threadgroup: `8 * AT_QB` in `attention.metal`.
const ATTN_TILE: usize = 8;
/// Head size `attention.metal` is built for (`AT_HD`).
const ATTN_HEAD_DIM: u32 = 64;

impl MetalRunner {
    /// With `q8` (already checked against `weights`) the four matrices and the layer norms of
    /// every layer run from the q8 file. If it cannot be wrapped, the runner uses FP16 only.
    pub fn new(ctx: MetalContext, weights: &PackedWeights, q8: Option<Q8Weights>) -> Result<Self, DecisionError> {
        let hd = weights.header.hidden_size / weights.header.num_heads.max(1);
        if hd != ATTN_HEAD_DIM {
            return Err(DecisionError::Runtime(format!("Metal attention needs head size {ATTN_HEAD_DIM}, model has {hd}")));
        }
        let q8 = q8.and_then(|q| {
            wrap_q8(&ctx, weights, q).map_err(|e| eprintln!("glide: Metal runs FP16, q8 file not usable: {e}")).ok()
        });
        let (ptr, len) = weights.payload_ptr_and_len();
        let ranges = if q8.is_some() { kept_ranges(weights, len)? } else { vec![0..len] };
        let wrap = |r: Range<usize>| unsafe { ctx.wrap_no_copy(ptr.add(r.start), r.len()) }.map(|b| (b, r));
        let fp16 = ranges.into_iter().map(wrap).collect::<Result<Vec<_>, _>>()?;
        Ok(Self { ctx, fp16, q8, scratch: ScratchSlot::new(None) })
    }

    /// True when the layer matrices run from the q8 file.
    pub fn uses_q8(&self) -> bool {
        self.q8.is_some()
    }

    /// The buffer that holds FP16 tensor `(layer, kind)` and the tensor's byte offset in it.
    fn fp16_at(
        &self,
        weights: &PackedWeights,
        layer: i32,
        kind: TensorKind,
    ) -> Result<(&ProtocolObject<dyn MTLBuffer>, usize), DecisionError> {
        let off = weights.tensor_offset(layer, kind)?;
        let hit = self.fp16.iter().find(|(_, r)| r.contains(&off));
        hit.map(|(b, r)| (&**b, off - r.start))
            .ok_or_else(|| DecisionError::Runtime(format!("FP16 tensor {kind:?} is not mapped for Metal")))
    }

    pub fn forward_batch_ids(
        &self,
        weights: &PackedWeights,
        ids: &[i64],
        mask: &[i64],
        pos_ids: &[i64],
        batch: usize,
        seq_len: usize,
    ) -> Result<Vec<Vec<f32>>, DecisionError> {
        let h = weights.header.hidden_size as usize;
        let num_heads = weights.header.num_heads as usize;
        let head_dim = h / num_heads;
        let inter = weights.header.intermediate_size as usize;
        let num_layers = weights.header.num_layers as usize;
        let eps = weights.header.norm_eps;
        let theta = weights.header.rope_theta;
        let global_every = weights.header.global_attn_every_n as usize;
        let window_half = (weights.header.local_attention as i32) / 2;
        let total_tokens = batch * seq_len;
        let num_opts = weights.header.num_options as usize;

        let dims = Dims { h, inter, opts: num_opts };
        // Held until the logits are read back, so two calls never share buffers on the GPU.
        let s = lease(&self.scratch, &self.ctx.device, dims, total_tokens, batch)?;
        s.upload_inputs(ids, mask, pos_ids);
        let (ids_buf, mask_buf, pos_buf) = (&*s.ids, &*s.mask, &*s.pos);
        let (hidden_buf, norm_buf, qkv_buf, attn_buf) = (&*s.hidden, &*s.norm, &*s.qkv, &*s.attn);
        let (act_buf, pooled_buf, logits_buf) = (&*s.act, &*s.pooled, &*s.logits);

        let mut rec = StageEncoder::begin(&self.ctx.queue)?;

        let (tok_emb, tok_emb_off) = self.fp16_at(weights, -1, TensorKind::TokEmb)?;
        let (emb_norm, emb_norm_off) = self.fp16_at(weights, -1, TensorKind::EmbNorm)?;
        let enc = rec.stage("embed_norm")?;
        enc.setComputePipelineState(&self.ctx.pso_embed_norm);
        unsafe {
            enc.setBuffer_offset_atIndex(Some(ids_buf), 0, 0);
            enc.setBuffer_offset_atIndex(Some(tok_emb), tok_emb_off, 1);
            enc.setBuffer_offset_atIndex(Some(emb_norm), emb_norm_off, 2);
            enc.setBuffer_offset_atIndex(Some(hidden_buf), 0, 3);
        }
        set_u32(&enc, h as u32, 4);
        set_f32(&enc, eps, 5);
        enc.dispatchThreadgroups_threadsPerThreadgroup(sz(total_tokens, 1, 1), sz(256, 1, 1));

        let (ctx, q8) = (&self.ctx, self.q8.as_ref());
        let gemm = |m: usize, n: usize, k: usize| GemmShape { m, n, k };

        // Layer norm of `x_buf` into `out_buf`: f32 weights from the q8 file for the norms inside
        // a layer when it is in use, FP16 weights otherwise (and always for the final norm). The
        // norms inside a layer store half: the GEMM after each stages half anyway.
        let dispatch_ln = |enc: &ProtocolObject<dyn MTLComputeCommandEncoder>,
                           x_buf: &ProtocolObject<dyn MTLBuffer>,
                           layer: i32,
                           kind: TensorKind,
                           out_buf: &ProtocolObject<dyn MTLBuffer>|
         -> Result<(), DecisionError> {
            let (pso, w_buf, w_off) = match q8.filter(|_| layer >= 0) {
                Some(q) => {
                    let l = &q.layers[layer as usize];
                    (&ctx.pso_layer_norm_f32, &*q.buf, if kind == TensorKind::AttnNorm { l.attn_norm } else { l.mlp_norm })
                }
                None => {
                    let (buf, off) = self.fp16_at(weights, layer, kind)?;
                    (&ctx.pso_layer_norm, buf, off)
                }
            };
            enc.memoryBarrierWithScope(MTLBarrierScope::Buffers);
            enc.setComputePipelineState(pso);
            unsafe {
                enc.setBuffer_offset_atIndex(Some(x_buf), 0, 0);
                enc.setBuffer_offset_atIndex(Some(w_buf), w_off, 1);
                enc.setBuffer_offset_atIndex(Some(out_buf), 0, 2);
            }
            set_u32(&enc, h as u32, 3);
            set_f32(&enc, eps, 4);
            set_u32(&enc, u32::from(layer >= 0), 5);
            enc.dispatchThreadgroups_threadsPerThreadgroup(sz(total_tokens, 1, 1), sz(256, 1, 1));
            Ok(())
        };

        // One of the four layer GEMMs (`mat` indexes `MATS`) from `a` into `c` (`io`), on q8
        // codes when they are in use.
        let layer_gemm = |enc: &ProtocolObject<dyn MTLComputeCommandEncoder>,
                          flow: Flow,
                          io: [&ProtocolObject<dyn MTLBuffer>; 2],
                          (layer, mat): (usize, usize),
                          shape: GemmShape,
                          add_residual: bool|
         -> Result<(), DecisionError> {
            let w = match q8 {
                Some(q) => {
                    let (codes, scales) = q.layers[layer].mats[mat];
                    GemmWeights { buf: &q.buf, at: codes, q8_scales: Some(scales) }
                }
                None => {
                    let (buf, at) = self.fp16_at(weights, layer as i32, MATS[mat])?;
                    GemmWeights { buf, at, q8_scales: None }
                }
            };
            encode_gemm(ctx, enc, flow, io, w, shape, add_residual);
            Ok(())
        };

        for layer in 0..num_layers {
            let l_i32 = layer as i32;
            let qkv = gemm(total_tokens, 3 * h, h);
            if layer == 0 {
                layer_gemm(rec.stage("qkv_gemm")?, Flow::F32, [hidden_buf, qkv_buf], (layer, 0), qkv, false)?;
            } else {
                dispatch_ln(rec.stage("attn_norm")?, hidden_buf, l_i32, TensorKind::AttnNorm, norm_buf)?;
                layer_gemm(rec.stage("qkv_gemm")?, Flow::HalfSource, [norm_buf, qkv_buf], (layer, 0), qkv, false)?;
            }

            let enc = rec.stage("rope")?;
            enc.memoryBarrierWithScope(MTLBarrierScope::Buffers);
            enc.setComputePipelineState(&self.ctx.pso_rope_qkv);
            unsafe {
                enc.setBuffer_offset_atIndex(Some(qkv_buf), 0, 0);
                enc.setBuffer_offset_atIndex(Some(pos_buf), 0, 1);
            }
            set_u32(&enc, num_heads as u32, 2);
            set_u32(&enc, head_dim as u32, 3);
            set_f32(&enc, theta, 4);
            enc.dispatchThreadgroups_threadsPerThreadgroup(sz(total_tokens, 1, 1), sz(head_dim / 2, 1, 1));

            let win = if layer % global_every == 0 { -1 } else { window_half };
            let enc = rec.stage("attention")?;
            enc.memoryBarrierWithScope(MTLBarrierScope::Buffers);
            enc.setComputePipelineState(&self.ctx.pso_attn);
            unsafe {
                enc.setBuffer_offset_atIndex(Some(qkv_buf), 0, 0);
                enc.setBuffer_offset_atIndex(Some(mask_buf), 0, 1);
                enc.setBuffer_offset_atIndex(Some(attn_buf), 0, 2);
                enc.setBuffer_offset_atIndex(Some(pos_buf), 0, 6);
            }
            set_u32(&enc, seq_len as u32, 3);
            set_u32(&enc, num_heads as u32, 4);
            set_i32(&enc, win, 5);
            enc.dispatchThreadgroups_threadsPerThreadgroup(sz((seq_len + 2 * ATTN_TILE - 2) / ATTN_TILE, num_heads, batch), sz(32, 1, 1));
            layer_gemm(rec.stage("wo_gemm")?, Flow::F32, [attn_buf, hidden_buf], (layer, 1), gemm(total_tokens, h, h), true)?;

            dispatch_ln(rec.stage("mlp_norm")?, hidden_buf, l_i32, TensorKind::MlpNorm, norm_buf)?;

            // GeGLU runs in the store of the Wi GEMM: gate and up never reach a buffer, and the
            // result stays half until the next GEMM has read it.
            layer_gemm(rec.stage("wi_gemm")?, Flow::Geglu, [norm_buf, act_buf], (layer, 2), gemm(total_tokens, inter, h), false)?;

            let mlp_wo = gemm(total_tokens, h, inter);
            layer_gemm(rec.stage("mlp_wo_gemm")?, Flow::HalfSource, [act_buf, hidden_buf], (layer, 3), mlp_wo, true)?;
        }

        dispatch_ln(rec.stage("final_norm")?, hidden_buf, -1, TensorKind::FinalNorm, norm_buf)?;

        let enc = rec.stage("pool")?;
        enc.memoryBarrierWithScope(MTLBarrierScope::Buffers);
        enc.setComputePipelineState(&self.ctx.pso_pool_last2);
        unsafe {
            enc.setBuffer_offset_atIndex(Some(norm_buf), 0, 0);
            enc.setBuffer_offset_atIndex(Some(pooled_buf), 0, 1);
        }
        set_u32(&enc, seq_len as u32, 2);
        set_u32(&enc, h as u32, 3);
        let tg_p = self.ctx.pso_pool_last2.maxTotalThreadsPerThreadgroup().min(256);
        enc.dispatchThreads_threadsPerThreadgroup(sz(batch * h, 1, 1), sz(tg_p, 1, 1));

        let (buf, at) = self.fp16_at(weights, -1, TensorKind::Readout)?;
        let (readout, shape) = (GemmWeights { buf, at, q8_scales: None }, gemm(batch, num_opts, h));
        encode_gemm(ctx, rec.stage("readout_gemm")?, Flow::F32, [pooled_buf, logits_buf], readout, shape, false);

        rec.finish(batch, seq_len);

        let ptr = logits_buf.contents().as_ptr() as *const f32;
        let flat = unsafe { std::slice::from_raw_parts(ptr, batch * num_opts) };
        Ok(flat.chunks_exact(num_opts).map(|c| c.to_vec()).collect())
    }
}
