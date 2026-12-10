//! The CPU encoder forward over one `Workspace`. With q8 weights the four encoder matrices per
//! layer run through the q8 GEMM and the MLP runs in row chunks; without them every matrix is
//! FP16 and the order of operations is the one the FP16 path always had, so its bits do not
//! move. Embeddings, norms, attention and the readout are FP16 weights with f32 math on both.

use half::f16;

use super::calib_observer::observe;
use super::q8_weights::Q8Weights;
use super::workspace::{CallSizes, Workspace};
use crate::msi::engine::{StageClock, ATTENTION, GEMM, OTHER};
use crate::msi::gemm_q8::layout::wide_len;
use crate::msi::gemm_q8::{active_q8_kernel, gemm_q8_f32, quantize_rows, Q8Kernel, Q8Matrix, Q8Rows};
use crate::msi::layers::{
    attention_bidirectional_into, geglu_exact_into, gemm_nt_f16, layer_norm_no_bias_inplace, layer_norm_no_bias_into,
    rope_qkv_with_table, AttnShape, RopeTable,
};
use crate::msi::packed_weights::{PackedWeights, TensorKind};
use crate::msi::speed_ops::active_ops_kernel;
use crate::types::DecisionError;

/// Called with `true` as the layer loop starts and `false` as it ends, for the allocation test.
#[cfg(test)]
pub(crate) static LAYER_LOOP_HOOK: std::sync::OnceLock<fn(bool)> = std::sync::OnceLock::new();

fn layer_loop_mark(_on: bool) {
    #[cfg(test)]
    if let Some(hook) = LAYER_LOOP_HOOK.get() {
        hook(_on);
    }
}

/// One encoder matrix, FP16 `[n][k]` or packed q8.
enum Linear<'a> {
    F16 { w: &'a [f16], n: usize, k: usize },
    Q8(Q8Matrix<'a>),
}

/// The q8 activation slots of the workspace.
struct RowCodes<'a> {
    kernel: Q8Kernel,
    codes: &'a mut [i8],
    wide: &'a mut [i16],
    scales: &'a mut [f32],
}

fn linear<'a>(
    w: &'a PackedWeights,
    q8: Option<&'a Q8Weights>,
    layer: i32,
    kind: TensorKind,
) -> Result<Linear<'a>, DecisionError> {
    match q8 {
        Some(q) => Ok(Linear::Q8(q.matrix(layer, kind)?)),
        None => {
            let (meta, data) = w.tensor(layer, kind)?;
            Ok(Linear::F16 { w: data, n: meta.rows, k: meta.cols })
        }
    }
}

/// `c[m][n] = a[m][k] @ W^T`. On q8 the rows are quantized first; that time counts as GEMM.
fn apply(lin: &Linear, m: usize, a: &[f32], rc: &mut RowCodes, scratch_b: &mut Vec<f32>, c: &mut [f32]) {
    match lin {
        Linear::F16 { w, n, k } => gemm_nt_f16(m, *n, *k, a, w, scratch_b, c),
        Linear::Q8(mat) => {
            let (k, nb) = (mat.k, mat.nb());
            let wide: &mut [i16] = if rc.kernel.wants_wide_rows() { &mut rc.wide[..wide_len(m, k)] } else { &mut [] };
            quantize_rows(a, m, k, &mut rc.codes[..m * k], wide, &mut rc.scales[..m * nb]);
            let rows = Q8Rows { m, k, codes: &rc.codes[..m * k], wide, scales: &rc.scales[..m * nb] };
            gemm_q8_f32(rc.kernel, &rows, mat, &mut c[..m * mat.n]);
        }
    }
}

/// `dst = LN(src) * weight`, with the norm weight from the q8 file (folded f32) or the FP16 file.
#[allow(clippy::too_many_arguments)]
fn norm_into(
    w: &PackedWeights,
    q8: Option<&Q8Weights>,
    layer: i32,
    kind: TensorKind,
    src: &[f32],
    dst: &mut [f32],
    h: usize,
    eps: f32,
) -> Result<(), DecisionError> {
    match q8 {
        Some(q) => layer_norm_no_bias_into(src, dst, q.norm_f32(layer, kind)?, h, eps),
        None => layer_norm_no_bias_into(src, dst, w.tensor(layer, kind)?.1, h, eps),
    }
    Ok(())
}

fn add_into(dst: &mut [f32], src: &[f32]) {
    for (d, s) in dst.iter_mut().zip(src) {
        *d += s;
    }
}

/// Position ids for left-padded rows: the running count of real tokens minus one, floored at 0.
pub fn fill_pos_ids(mask: &[i64], batch: usize, seq_len: usize, pos_ids: &mut [i64]) {
    for b in 0..batch {
        let mut cs = 0i64;
        for t in 0..seq_len {
            let idx = b * seq_len + t;
            cs += mask[idx];
            pos_ids[idx] = (cs - 1).max(0);
        }
    }
}

/// The sizes `cpu_forward` will use for one call, for sizing a workspace ahead of time.
pub fn call_sizes(w: &PackedWeights, q8: bool, batch: usize, seq_len: usize) -> CallSizes {
    let hd = &w.header;
    CallSizes {
        batch,
        seq_len,
        hidden: hd.hidden_size as usize,
        heads: hd.num_heads as usize,
        inter: hd.intermediate_size as usize,
        options: hd.num_options as usize,
        q8,
        wide: q8 && active_q8_kernel().wants_wide_rows(),
    }
}

/// One CPU forward over `batch` left-padded rows of `seq_len` tokens, already validated.
#[allow(clippy::too_many_arguments)]
pub(crate) fn cpu_forward(
    w: &PackedWeights,
    q8: Option<&Q8Weights>,
    ws: &mut Workspace,
    ids: &[i64],
    mask: &[i64],
    batch: usize,
    seq_len: usize,
    clock: &mut StageClock,
) -> Result<Vec<Vec<f32>>, DecisionError> {
    let s = call_sizes(w, q8.is_some(), batch, seq_len);
    let hd = &w.header;
    let (t, h, inter) = (s.tokens(), s.hidden, s.inter);
    let (heads, eps, theta) = (s.heads, hd.norm_eps, hd.rope_theta);
    let head_dim = h / heads;
    let global_every = (hd.global_attn_every_n as usize).max(1);
    let window_half = (hd.local_attention as usize) / 2;
    let chunk = s.mlp_rows().max(1);
    ws.prepare(&s);
    let rope = ws.rope.get_or_insert_with(|| RopeTable::new(&[], head_dim, theta));
    let Workspace {
        pos_ids, hidden, norm, qkv, attn_ctx, staged, scores, mlp_up, mlp_act, codes, wide, row_scales, scratch_b,
        pooled, logits, ..
    } = ws;
    let (pos_ids, hidden, norm) = (&mut pos_ids[..t], &mut hidden[..t * h], &mut norm[..t * h]);
    let (qkv, attn_ctx) = (&mut qkv[..t * 3 * h], &mut attn_ctx[..t * h]);
    let mut rc = RowCodes { kernel: active_q8_kernel(), codes, wide, scales: row_scales };
    fill_pos_ids(mask, batch, seq_len, pos_ids);

    let (_, tok_emb) = w.tensor(-1, TensorKind::TokEmb)?;
    let (_, emb_norm) = w.tensor(-1, TensorKind::EmbNorm)?;
    for (dst, &tok_id) in hidden.chunks_exact_mut(h).zip(ids) {
        let tid = usize::try_from(tok_id)
            .map_err(|_| DecisionError::InvalidInput(format!("negative token id {tok_id}")))?;
        let src = tok_emb
            .get(tid * h..(tid + 1) * h)
            .ok_or_else(|| DecisionError::InvalidInput(format!("token id {tok_id} is out of range")))?;
        for (d, v) in dst.iter_mut().zip(src) {
            *d = v.to_f32();
        }
    }
    layer_norm_no_bias_inplace(hidden, emb_norm, h, eps);

    // Built once per forward; its time is booked to attention, where RoPE runs.
    clock.lap(OTHER);
    rope.rebuild(pos_ids, head_dim, theta);
    clock.lap(ATTENTION);

    let ops = active_ops_kernel();
    layer_loop_mark(true);
    for layer in 0..hd.num_layers as usize {
        let l = layer as i32;
        let attn_in: &[f32] = if layer == 0 {
            hidden
        } else {
            norm_into(w, q8, l, TensorKind::AttnNorm, hidden, norm, h, eps)?;
            norm
        };
        observe(layer, 0, attn_in, h);
        let wqkv = linear(w, q8, l, TensorKind::Wqkv)?;
        clock.lap(OTHER);
        apply(&wqkv, t, attn_in, &mut rc, scratch_b, qkv);
        clock.lap(GEMM);
        rope_qkv_with_table(qkv, heads, head_dim, pos_ids, rope);
        let win = if layer % global_every == 0 { None } else { Some(window_half) };
        let shape = AttnShape { batch, seq_len, num_heads: heads, head_dim, window_half: win };
        attention_bidirectional_into(ops, qkv, mask, shape, staged, scores, attn_ctx);
        observe(layer, 1, attn_ctx, h);
        clock.lap(ATTENTION);

        // The Wo output lands in `norm`, which is rebuilt from `hidden` right after.
        apply(&linear(w, q8, l, TensorKind::Wo)?, t, attn_ctx, &mut rc, scratch_b, norm);
        clock.lap(GEMM);
        add_into(hidden, norm);
        norm_into(w, q8, l, TensorKind::MlpNorm, hidden, norm, h, eps)?;
        let (wi, mlp_wo) = (linear(w, q8, l, TensorKind::Wi)?, linear(w, q8, l, TensorKind::MlpWo)?);
        clock.lap(OTHER);
        for r0 in (0..t).step_by(chunk) {
            let rows = chunk.min(t - r0);
            let (up, act) = (&mut mlp_up[..rows * 2 * inter], &mut mlp_act[..rows * inter]);
            observe(layer, 2, &norm[r0 * h..(r0 + rows) * h], h);
            apply(&wi, rows, &norm[r0 * h..(r0 + rows) * h], &mut rc, scratch_b, up);
            clock.lap(GEMM);
            geglu_exact_into(up, inter, act);
            observe(layer, 3, act, inter);
            clock.lap(OTHER);
            // The MLP output for these rows lands in `attn_ctx`, free until the next layer.
            let out = &mut attn_ctx[r0 * h..(r0 + rows) * h];
            apply(&mlp_wo, rows, act, &mut rc, scratch_b, out);
            clock.lap(GEMM);
            add_into(&mut hidden[r0 * h..(r0 + rows) * h], out);
        }
    }
    layer_loop_mark(false);

    let (_, fn_w) = w.tensor(-1, TensorKind::FinalNorm)?;
    layer_norm_no_bias_inplace(hidden, fn_w, h, eps);
    let pooled = &mut pooled[..batch * h];
    for (b, dst) in pooled.chunks_exact_mut(h).enumerate() {
        let src = (b * seq_len + (seq_len - 2)) * h;
        dst.copy_from_slice(&hidden[src..src + h]);
    }
    let (ro_meta, ro_w) = w.tensor(-1, TensorKind::Readout)?;
    let options = ro_meta.rows;
    if options * batch > logits.len() {
        logits.resize(options * batch, 0.0);
    }
    let logits = &mut logits[..batch * options];
    clock.lap(OTHER);
    gemm_nt_f16(batch, options, h, pooled, ro_w, scratch_b, logits);
    clock.lap(GEMM);
    Ok(logits.chunks_exact(options).map(<[f32]>::to_vec).collect())
}
