use std::ffi::c_void;
use std::ptr::NonNull;

use objc2::rc::Retained;
use objc2::runtime::ProtocolObject;
use objc2_metal::{
    MTLBarrierScope, MTLBuffer, MTLComputeCommandEncoder, MTLComputePipelineState, MTLDevice,
    MTLResourceOptions, MTLSize,
};

use crate::msi::metal::context::{MetalContext, StageEncoder};
use crate::msi::packed_weights::{PackedWeights, TensorKind};
use crate::types::DecisionError;

/// Zero-copy Metal GPU runner over `PackedWeights`.
pub struct MetalRunner {
    ctx: MetalContext,
    weights_buf: Retained<ProtocolObject<dyn MTLBuffer>>,
}

unsafe impl Send for MetalRunner {}
unsafe impl Sync for MetalRunner {}

fn set_u32(enc: &ProtocolObject<dyn MTLComputeCommandEncoder>, val: u32, idx: usize) {
    let nn = NonNull::from(&val).cast::<c_void>();
    unsafe { enc.setBytes_length_atIndex(nn, std::mem::size_of::<u32>(), idx) };
}

fn set_i32(enc: &ProtocolObject<dyn MTLComputeCommandEncoder>, val: i32, idx: usize) {
    let nn = NonNull::from(&val).cast::<c_void>();
    unsafe { enc.setBytes_length_atIndex(nn, std::mem::size_of::<i32>(), idx) };
}

fn set_f32(enc: &ProtocolObject<dyn MTLComputeCommandEncoder>, val: f32, idx: usize) {
    let nn = NonNull::from(&val).cast::<c_void>();
    unsafe { enc.setBytes_length_atIndex(nn, std::mem::size_of::<f32>(), idx) };
}

fn shared_buf(
    device: &ProtocolObject<dyn MTLDevice>,
    bytes: usize,
) -> Result<Retained<ProtocolObject<dyn MTLBuffer>>, DecisionError> {
    device
        .newBufferWithLength_options(bytes.max(64), MTLResourceOptions::StorageModeShared)
        .ok_or_else(|| DecisionError::Runtime("Metal buffer allocation failed".to_string()))
}

fn shared_buf_from_slice<T: Copy>(
    device: &ProtocolObject<dyn MTLDevice>,
    slice: &[T],
) -> Result<Retained<ProtocolObject<dyn MTLBuffer>>, DecisionError> {
    let bytes = std::mem::size_of_val(slice);
    let nn = NonNull::new(slice.as_ptr() as *mut c_void)
        .ok_or_else(|| DecisionError::Runtime("null slice pointer".to_string()))?;
    unsafe {
        device
            .newBufferWithBytes_length_options(nn, bytes, MTLResourceOptions::StorageModeShared)
            .ok_or_else(|| DecisionError::Runtime("Metal upload buffer failed".to_string()))
    }
}

fn sz(w: usize, h: usize, d: usize) -> MTLSize {
    MTLSize {
        width: w,
        height: h,
        depth: d,
    }
}

impl MetalRunner {
    pub fn new(ctx: MetalContext, weights: &PackedWeights) -> Result<Self, DecisionError> {
        let (ptr, len) = weights.payload_ptr_and_len();
        let weights_buf = unsafe { ctx.wrap_no_copy(ptr, len)? };
        Ok(Self { ctx, weights_buf })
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

        let dev = &self.ctx.device;
        let ids_buf = shared_buf_from_slice(dev, ids)?;
        let mask_buf = shared_buf_from_slice(dev, mask)?;
        let pos_buf = shared_buf_from_slice(dev, pos_ids)?;

        let f32_sz = std::mem::size_of::<f32>();
        let hidden_buf = shared_buf(dev, total_tokens * h * f32_sz)?;
        let norm_buf = shared_buf(dev, total_tokens * h * f32_sz)?;
        let qkv_buf = shared_buf(dev, total_tokens * 3 * h * f32_sz)?;
        let attn_buf = shared_buf(dev, total_tokens * h * f32_sz)?;
        let wi_buf = shared_buf(dev, total_tokens * 2 * inter * f32_sz)?;
        let act_buf = shared_buf(dev, total_tokens * inter * f32_sz)?;
        let pooled_buf = shared_buf(dev, batch * h * f32_sz)?;
        let logits_buf = shared_buf(dev, batch * num_opts * f32_sz)?;

        let mut rec = StageEncoder::begin(&self.ctx.queue)?;

        let tok_emb_off = weights.tensor_offset(-1, TensorKind::TokEmb)?;
        let emb_norm_off = weights.tensor_offset(-1, TensorKind::EmbNorm)?;
        let enc = rec.stage("embed_norm")?;
        enc.setComputePipelineState(&self.ctx.pso_embed_norm);
        unsafe {
            enc.setBuffer_offset_atIndex(Some(&ids_buf), 0, 0);
            enc.setBuffer_offset_atIndex(Some(&self.weights_buf), tok_emb_off, 1);
            enc.setBuffer_offset_atIndex(Some(&self.weights_buf), emb_norm_off, 2);
            enc.setBuffer_offset_atIndex(Some(&hidden_buf), 0, 3);
        }
        set_u32(&enc, h as u32, 4);
        set_f32(&enc, eps, 5);
        enc.dispatchThreadgroups_threadsPerThreadgroup(sz(total_tokens, 1, 1), sz(256, 1, 1));

        let dispatch_gemm = |enc: &ProtocolObject<dyn MTLComputeCommandEncoder>,
                             a_buf: &ProtocolObject<dyn MTLBuffer>,
                             w_off: usize,
                             c_buf: &ProtocolObject<dyn MTLBuffer>,
                             m: usize,
                             n: usize,
                             k: usize,
                             add_res: u32| {
            enc.memoryBarrierWithScope(MTLBarrierScope::Buffers);
            enc.setComputePipelineState(&self.ctx.pso_gemm_nt);
            unsafe {
                enc.setBuffer_offset_atIndex(Some(a_buf), 0, 0);
                enc.setBuffer_offset_atIndex(Some(&self.weights_buf), w_off, 1);
                enc.setBuffer_offset_atIndex(Some(c_buf), 0, 2);
            }
            set_u32(&enc, m as u32, 3);
            set_u32(&enc, n as u32, 4);
            set_u32(&enc, k as u32, 5);
            set_u32(&enc, add_res, 6);
            enc.dispatchThreadgroups_threadsPerThreadgroup(
                sz(n.div_ceil(32), m.div_ceil(32), 1),
                sz(128, 1, 1),
            );
        };

        let dispatch_ln = |enc: &ProtocolObject<dyn MTLComputeCommandEncoder>,
                           x_buf: &ProtocolObject<dyn MTLBuffer>,
                           w_off: usize,
                           out_buf: &ProtocolObject<dyn MTLBuffer>| {
            enc.memoryBarrierWithScope(MTLBarrierScope::Buffers);
            enc.setComputePipelineState(&self.ctx.pso_layer_norm);
            unsafe {
                enc.setBuffer_offset_atIndex(Some(x_buf), 0, 0);
                enc.setBuffer_offset_atIndex(Some(&self.weights_buf), w_off, 1);
                enc.setBuffer_offset_atIndex(Some(out_buf), 0, 2);
            }
            set_u32(&enc, h as u32, 3);
            set_f32(&enc, eps, 4);
            enc.dispatchThreadgroups_threadsPerThreadgroup(sz(total_tokens, 1, 1), sz(256, 1, 1));
        };

        for layer in 0..num_layers {
            let l_i32 = layer as i32;
            let attn_in: &ProtocolObject<dyn MTLBuffer> = if layer == 0 {
                &hidden_buf
            } else {
                let an_off = weights.tensor_offset(l_i32, TensorKind::AttnNorm)?;
                dispatch_ln(rec.stage("attn_norm")?, &hidden_buf, an_off, &norm_buf);
                &norm_buf
            };

            let wqkv_off = weights.tensor_offset(l_i32, TensorKind::Wqkv)?;
            dispatch_gemm(rec.stage("qkv_gemm")?, attn_in, wqkv_off, &qkv_buf, total_tokens, 3 * h, h, 0);

            let enc = rec.stage("rope")?;
            enc.memoryBarrierWithScope(MTLBarrierScope::Buffers);
            enc.setComputePipelineState(&self.ctx.pso_rope_qkv);
            unsafe {
                enc.setBuffer_offset_atIndex(Some(&qkv_buf), 0, 0);
                enc.setBuffer_offset_atIndex(Some(&pos_buf), 0, 1);
            }
            set_u32(&enc, num_heads as u32, 2);
            set_u32(&enc, head_dim as u32, 3);
            set_f32(&enc, theta, 4);
            enc.dispatchThreadgroups_threadsPerThreadgroup(
                sz(total_tokens * num_heads, 1, 1),
                sz(head_dim / 2, 1, 1),
            );

            let win = if layer % global_every == 0 { -1 } else { window_half };
            let enc = rec.stage("attention")?;
            enc.memoryBarrierWithScope(MTLBarrierScope::Buffers);
            enc.setComputePipelineState(&self.ctx.pso_attn);
            unsafe {
                enc.setBuffer_offset_atIndex(Some(&qkv_buf), 0, 0);
                enc.setBuffer_offset_atIndex(Some(&mask_buf), 0, 1);
                enc.setBuffer_offset_atIndex(Some(&attn_buf), 0, 2);
            }
            set_u32(&enc, seq_len as u32, 3);
            set_u32(&enc, num_heads as u32, 4);
            set_u32(&enc, head_dim as u32, 5);
            set_i32(&enc, win, 6);
            enc.dispatchThreadgroups_threadsPerThreadgroup(
                sz(total_tokens * num_heads, 1, 1),
                sz(head_dim / 2, 1, 1),
            );

            let wo_off = weights.tensor_offset(l_i32, TensorKind::Wo)?;
            dispatch_gemm(rec.stage("wo_gemm")?, &attn_buf, wo_off, &hidden_buf, total_tokens, h, h, 1);

            let mn_off = weights.tensor_offset(l_i32, TensorKind::MlpNorm)?;
            dispatch_ln(rec.stage("mlp_norm")?, &hidden_buf, mn_off, &norm_buf);

            let wi_off = weights.tensor_offset(l_i32, TensorKind::Wi)?;
            dispatch_gemm(rec.stage("wi_gemm")?, &norm_buf, wi_off, &wi_buf, total_tokens, 2 * inter, h, 0);

            let enc = rec.stage("geglu")?;
            enc.memoryBarrierWithScope(MTLBarrierScope::Buffers);
            enc.setComputePipelineState(&self.ctx.pso_geglu);
            unsafe {
                enc.setBuffer_offset_atIndex(Some(&wi_buf), 0, 0);
                enc.setBuffer_offset_atIndex(Some(&act_buf), 0, 1);
            }
            set_u32(&enc, inter as u32, 2);
            let total_inter = total_tokens * inter;
            let tg_w = self.ctx.pso_geglu.maxTotalThreadsPerThreadgroup().min(256);
            enc.dispatchThreads_threadsPerThreadgroup(sz(total_inter, 1, 1), sz(tg_w, 1, 1));

            let mlp_wo_off = weights.tensor_offset(l_i32, TensorKind::MlpWo)?;
            dispatch_gemm(rec.stage("mlp_wo_gemm")?, &act_buf, mlp_wo_off, &hidden_buf, total_tokens, h, inter, 1);
        }

        let fn_off = weights.tensor_offset(-1, TensorKind::FinalNorm)?;
        dispatch_ln(rec.stage("final_norm")?, &hidden_buf, fn_off, &norm_buf);

        let enc = rec.stage("pool")?;
        enc.memoryBarrierWithScope(MTLBarrierScope::Buffers);
        enc.setComputePipelineState(&self.ctx.pso_pool_last2);
        unsafe {
            enc.setBuffer_offset_atIndex(Some(&norm_buf), 0, 0);
            enc.setBuffer_offset_atIndex(Some(&pooled_buf), 0, 1);
        }
        set_u32(&enc, seq_len as u32, 2);
        set_u32(&enc, h as u32, 3);
        let tg_p = self.ctx.pso_pool_last2.maxTotalThreadsPerThreadgroup().min(256);
        enc.dispatchThreads_threadsPerThreadgroup(sz(batch * h, 1, 1), sz(tg_p, 1, 1));

        let ro_off = weights.tensor_offset(-1, TensorKind::Readout)?;
        dispatch_gemm(rec.stage("readout_gemm")?, &pooled_buf, ro_off, &logits_buf, batch, num_opts, h, 0);

        rec.finish(batch, seq_len);

        let ptr = logits_buf.contents().as_ptr() as *const f32;
        let flat = unsafe { std::slice::from_raw_parts(ptr, batch * num_opts) };
        Ok(flat.chunks_exact(num_opts).map(|c| c.to_vec()).collect())
    }
}
