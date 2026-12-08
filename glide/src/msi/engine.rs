use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;

use crate::msi::layers::{
    attention_bidirectional, geglu_exact_into, gemm_nt_f16, layer_norm_no_bias_inplace,
    rope_qkv_with_table, RopeTable,
};
#[cfg(target_os = "macos")]
use crate::msi::metal::{context::archive_path_for, MetalContext, MetalRunner};
use crate::msi::packed_weights::{PackedWeights, TensorKind};
use crate::types::DecisionError;

/// Padding allowed in one length group, as a share of the group's token rows (plan step 5).
pub const MAX_GROUP_PADDING: f64 = 0.10;

/// Tokens from each row's first real token to the row end, so left padding is not counted.
/// At least 2, because pooling reads the last two positions.
pub fn row_spans(mask: &[i64], batch: usize, seq_len: usize) -> Vec<usize> {
    mask.chunks_exact(seq_len.max(1))
        .take(batch)
        .map(|row| (seq_len - row.iter().position(|&m| m != 0).unwrap_or(seq_len)).max(2).min(seq_len))
        .collect()
}

/// Item indexes grouped by span: shortest first, and a group takes the next item only while its
/// padding stays within `MAX_GROUP_PADDING` of the group's rows (items times longest span).
pub fn length_groups(spans: &[usize]) -> Vec<Vec<usize>> {
    let mut order: Vec<usize> = (0..spans.len()).collect();
    order.sort_by_key(|&i| spans[i]);
    let (mut groups, mut real): (Vec<Vec<usize>>, usize) = (Vec::new(), 0);
    for i in order {
        let rows = groups.last().map_or(0, |g| (g.len() + 1) * spans[i]);
        match groups.last_mut() {
            Some(g) if (rows - real - spans[i]) as f64 <= MAX_GROUP_PADDING * rows as f64 => {
                g.push(i);
                real += spans[i];
            }
            _ => {
                groups.push(vec![i]);
                real = spans[i];
            }
        }
    }
    groups
}

/// Set to 1 to time the CPU forward pass by stage. Read once per forward; off costs one check.
pub const CPU_STAGES_ENV: &str = "LEKO_GLIDE_CPU_STAGES";
const GEMM: usize = 0;
const ATTENTION: usize = 1;
const OTHER: usize = 2;
const WHOLE: usize = 3;
static STAGE_NS: [AtomicU64; 4] = [AtomicU64::new(0), AtomicU64::new(0), AtomicU64::new(0), AtomicU64::new(0)];

/// Milliseconds spent in the CPU forward passes since the last call, as
/// `[gemm, attention, norms and other, whole pass]`, then reset to zero. The whole pass is
/// timed on its own clock around the forward call. All zero when the timers are off.
pub fn take_cpu_stage_ms() -> [f64; 4] {
    std::array::from_fn(|i| STAGE_NS[i].swap(0, Ordering::Relaxed) as f64 / 1e6)
}

/// Lap clock: each `lap` books the time since the last lap to one stage. It only reads the
/// clock, so the math and the thread layout are the same with it on or off.
struct StageClock(Option<Instant>);

impl StageClock {
    fn lap(&mut self, stage: usize) {
        if let Some(last) = self.0.as_mut() {
            let now = Instant::now();
            STAGE_NS[stage].fetch_add((now - *last).as_nanos() as u64, Ordering::Relaxed);
            *last = now;
        }
    }
}

/// Loaded MSI session (16 KiB-aligned `mmap` weights + optional Apple Silicon Metal runner).
pub struct MsiSession {
    weights: PackedWeights,
    #[cfg(target_os = "macos")]
    metal: Option<MetalRunner>,
}

impl MsiSession {
    /// Memory-map `.glidem` weights and initialize Metal runner if `use_metal` is true.
    pub fn open(weights_path: &Path, use_metal: bool) -> Result<Self, DecisionError> {
        let weights = PackedWeights::open(weights_path)?;
        #[cfg(target_os = "macos")]
        let metal = if use_metal {
            let ctx = MetalContext::new(&archive_path_for(weights_path))?;
            Some(MetalRunner::new(ctx, &weights)?)
        } else {
            None
        };
        #[cfg(not(target_os = "macos"))]
        let _ = use_metal;
        Ok(Self {
            weights,
            #[cfg(target_os = "macos")]
            metal,
        })
    }

    /// Run a batched ModernBERT forward pass over left-padded `(input_ids, attention_mask)`.
    /// Items run in length groups (`length_groups`) with the shared left padding cut off, and
    /// come back in the original order. An empty batch returns an empty result.
    pub fn forward_batch_ids(
        &self,
        ids: &[i64],
        mask: &[i64],
        batch: usize,
        seq_len: usize,
    ) -> Result<Vec<Vec<f32>>, DecisionError> {
        if batch == 0 && ids.is_empty() && mask.is_empty() {
            return Ok(Vec::new());
        }
        if batch == 0 || seq_len < 2 || ids.len() != batch * seq_len || mask.len() != batch * seq_len {
            return Err(DecisionError::InvalidInput("invalid batch tensor dimensions".to_string()));
        }
        #[cfg(target_os = "macos")]
        let on_cpu = self.metal.is_none();
        #[cfg(not(target_os = "macos"))]
        let on_cpu = true;
        let timed = on_cpu && std::env::var_os(CPU_STAGES_ENV).is_some_and(|v| v == "1");
        let mut whole = StageClock(timed.then(Instant::now));
        let out = self.forward_groups(ids, mask, batch, seq_len, timed);
        whole.lap(WHOLE);
        out
    }

    /// The length groups of one validated batch, run one after another.
    fn forward_groups(
        &self,
        ids: &[i64],
        mask: &[i64],
        batch: usize,
        seq_len: usize,
        timed: bool,
    ) -> Result<Vec<Vec<f32>>, DecisionError> {
        let spans = row_spans(mask, batch, seq_len);
        let mut out = vec![Vec::new(); batch];
        for g in length_groups(&spans) {
            let len = spans[*g.last().expect("a group is never empty")];
            if g.len() == batch && len == seq_len {
                return self.forward_group(ids, mask, batch, seq_len, timed);
            }
            // Keep the last `len` positions of each row: only left padding is dropped.
            let crop = |src: &[i64]| -> Vec<i64> {
                g.iter().flat_map(|&i| &src[(i + 1) * seq_len - len..(i + 1) * seq_len]).copied().collect()
            };
            let rows = self.forward_group(&crop(ids), &crop(mask), g.len(), len, timed)?;
            for (&i, row) in g.iter().zip(rows) {
                out[i] = row;
            }
        }
        Ok(out)
    }

    /// One forward over `batch` left-padded rows of `seq_len` tokens, already validated.
    fn forward_group(
        &self,
        ids: &[i64],
        mask: &[i64],
        batch: usize,
        seq_len: usize,
        timed: bool,
    ) -> Result<Vec<Vec<f32>>, DecisionError> {
        let mut clock = StageClock(timed.then(Instant::now));
        let total_tokens = batch * seq_len;
        let mut pos_ids = vec![0i64; total_tokens];
        for b in 0..batch {
            let mut cs = 0i64;
            for t in 0..seq_len {
                let idx = b * seq_len + t;
                cs += mask[idx];
                pos_ids[idx] = (cs - 1).max(0);
            }
        }

        #[cfg(target_os = "macos")]
        if let Some(ref runner) = self.metal {
            return runner.forward_batch_ids(&self.weights, ids, mask, &pos_ids, batch, seq_len);
        }

        let w = &self.weights;
        let h = w.header.hidden_size as usize;
        let num_heads = w.header.num_heads as usize;
        let head_dim = h / num_heads;
        let inter = w.header.intermediate_size as usize;
        let num_layers = w.header.num_layers as usize;
        let eps = w.header.norm_eps;
        let theta = w.header.rope_theta;
        let global_every = w.header.global_attn_every_n as usize;
        let window_half = (w.header.local_attention as usize) / 2;

        let (_, tok_emb) = w.tensor(-1, TensorKind::TokEmb)?;
        let (_, emb_norm) = w.tensor(-1, TensorKind::EmbNorm)?;
        let mut hidden = vec![0.0_f32; total_tokens * h];
        for (tok_i, &tok_id) in ids.iter().enumerate() {
            let tid = usize::try_from(tok_id)
                .map_err(|_| DecisionError::InvalidInput(format!("negative token id {tok_id}")))?;
            let src = &tok_emb[tid * h..(tid + 1) * h];
            let dst = &mut hidden[tok_i * h..(tok_i + 1) * h];
            for d in 0..h {
                dst[d] = src[d].to_f32();
            }
        }
        layer_norm_no_bias_inplace(&mut hidden, emb_norm, h, eps);

        let mut scratch_b = Vec::new();
        let mut norm_buf = vec![0.0_f32; total_tokens * h];
        let mut qkv = vec![0.0_f32; total_tokens * 3 * h];
        let mut attn_ctx = vec![0.0_f32; total_tokens * h];
        let mut proj_out = vec![0.0_f32; total_tokens * h];
        let mut wi_out = vec![0.0_f32; total_tokens * 2 * inter];
        let mut act = vec![0.0_f32; total_tokens * inter];

        // Built once per forward; its time is booked to attention, where RoPE runs.
        clock.lap(OTHER);
        let rope = RopeTable::new(&pos_ids, head_dim, theta);
        clock.lap(ATTENTION);

        for layer in 0..num_layers {
            let l_i32 = layer as i32;
            let attn_in = if layer == 0 {
                &hidden[..]
            } else {
                norm_buf.copy_from_slice(&hidden);
                let (_, an) = w.tensor(l_i32, TensorKind::AttnNorm)?;
                layer_norm_no_bias_inplace(&mut norm_buf, an, h, eps);
                &norm_buf[..]
            };

            let (_, wqkv) = w.tensor(l_i32, TensorKind::Wqkv)?;
            clock.lap(OTHER);
            gemm_nt_f16(total_tokens, 3 * h, h, attn_in, wqkv, &mut scratch_b, &mut qkv);
            clock.lap(GEMM);
            rope_qkv_with_table(&mut qkv, num_heads, head_dim, &pos_ids, &rope);

            let win = if layer % global_every == 0 { None } else { Some(window_half) };
            attention_bidirectional(&qkv, mask, batch, seq_len, num_heads, head_dim, win, &mut attn_ctx);
            clock.lap(ATTENTION);

            let (_, wo) = w.tensor(l_i32, TensorKind::Wo)?;
            gemm_nt_f16(total_tokens, h, h, &attn_ctx, wo, &mut scratch_b, &mut proj_out);
            clock.lap(GEMM);
            for i in 0..total_tokens * h {
                hidden[i] += proj_out[i];
            }

            norm_buf.copy_from_slice(&hidden);
            let (_, mn) = w.tensor(l_i32, TensorKind::MlpNorm)?;
            layer_norm_no_bias_inplace(&mut norm_buf, mn, h, eps);
            let (_, wi) = w.tensor(l_i32, TensorKind::Wi)?;
            clock.lap(OTHER);
            gemm_nt_f16(total_tokens, 2 * inter, h, &norm_buf, wi, &mut scratch_b, &mut wi_out);
            clock.lap(GEMM);
            geglu_exact_into(&wi_out, inter, &mut act);
            let (_, mlp_wo) = w.tensor(l_i32, TensorKind::MlpWo)?;
            clock.lap(OTHER);
            gemm_nt_f16(total_tokens, h, inter, &act, mlp_wo, &mut scratch_b, &mut proj_out);
            clock.lap(GEMM);
            for i in 0..total_tokens * h {
                hidden[i] += proj_out[i];
            }
        }

        let (_, fn_w) = w.tensor(-1, TensorKind::FinalNorm)?;
        layer_norm_no_bias_inplace(&mut hidden, fn_w, h, eps);

        let mut pooled = vec![0.0_f32; batch * h];
        for b in 0..batch {
            let src_start = (b * seq_len + (seq_len - 2)) * h;
            pooled[b * h..(b + 1) * h].copy_from_slice(&hidden[src_start..src_start + h]);
        }
        let (ro_meta, ro_w) = w.tensor(-1, TensorKind::Readout)?;
        let num_opts = ro_meta.rows;
        let mut logits_flat = vec![0.0_f32; batch * num_opts];
        clock.lap(OTHER);
        gemm_nt_f16(batch, num_opts, h, &pooled, ro_w, &mut scratch_b, &mut logits_flat);
        clock.lap(GEMM);

        Ok(logits_flat.chunks_exact(num_opts).map(|c| c.to_vec()).collect())
    }
}
