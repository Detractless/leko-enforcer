//! One reusable set of buffers for the CPU forward. Every slot grows to the largest call it has
//! seen and is sliced to the current call, so the layer loop allocates nothing after a warm-up
//! call. Every slot is fully rewritten before it is read, so no data carries over between
//! calls. A workspace over `TRIM_BYTES` after a call is dropped, so one huge batch does not
//! keep its memory.

use crate::msi::gemm_q8::layout::wide_len;
use crate::msi::layers::RopeTable;
use crate::msi::speed_ops::head_scratch_len;

/// A workspace larger than this after a call is freed.
pub const TRIM_BYTES: usize = 32 << 20;
/// Token rows per MLP chunk on the q8 path (two GEMM row blocks of 72). The FP16 path runs the
/// MLP over all rows at once, as before.
pub const MLP_CHUNK_ROWS: usize = 144;

/// The sizes of one forward call.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CallSizes {
    pub batch: usize,
    pub seq_len: usize,
    pub hidden: usize,
    pub heads: usize,
    pub inter: usize,
    pub options: usize,
    /// True when the encoder matrices are q8.
    pub q8: bool,
    /// True when the q8 kernel reads i16-widened rows (plain AVX2).
    pub wide: bool,
}

impl CallSizes {
    pub fn tokens(&self) -> usize {
        self.batch * self.seq_len
    }

    /// Rows per MLP chunk: `MLP_CHUNK_ROWS` on q8, every row on FP16.
    pub fn mlp_rows(&self) -> usize {
        if self.q8 {
            self.tokens().min(MLP_CHUNK_ROWS)
        } else {
            self.tokens()
        }
    }

    /// Quantized activation codes needed by the largest q8 GEMM input.
    pub fn code_slots(&self) -> usize {
        if !self.q8 {
            return 0;
        }
        (self.tokens() * self.hidden).max(self.mlp_rows() * self.inter)
    }

    /// Wide (interleaved i16) activation values needed: whole groups of 8 rows.
    pub fn wide_slots(&self) -> usize {
        if !self.q8 {
            return 0;
        }
        (wide_len(self.tokens(), self.hidden)).max(wide_len(self.mlp_rows(), self.inter))
    }
}

/// Every forward buffer. Fields are public so the forward can borrow them one by one.
#[derive(Default)]
pub struct Workspace {
    pub pos_ids: Vec<i64>,
    pub rope: Option<RopeTable>,
    pub hidden: Vec<f32>,
    pub norm: Vec<f32>,
    pub qkv: Vec<f32>,
    pub attn_ctx: Vec<f32>,
    pub staged: Vec<f32>,
    pub scores: Vec<f32>,
    pub mlp_up: Vec<f32>,
    pub mlp_act: Vec<f32>,
    pub codes: Vec<i8>,
    pub wide: Vec<i16>,
    pub row_scales: Vec<f32>,
    /// Used by the FP16 GEMM (all FP16 matrices, or only the readout on q8).
    pub scratch_b: Vec<f32>,
    pub pooled: Vec<f32>,
    pub logits: Vec<f32>,
}

fn fit<T: Clone + Default>(v: &mut Vec<T>, n: usize) {
    if v.len() < n {
        v.resize(n, T::default());
    }
}

fn bytes_of<T>(v: &Vec<T>) -> usize {
    v.capacity() * std::mem::size_of::<T>()
}

impl Workspace {
    /// Grows every slot to hold one call of `s`. Never shrinks.
    pub fn prepare(&mut self, s: &CallSizes) {
        let (t, h) = (s.tokens(), s.hidden);
        fit(&mut self.pos_ids, t);
        for slot in [&mut self.hidden, &mut self.norm, &mut self.attn_ctx, &mut self.staged] {
            fit(slot, t * h);
        }
        fit(&mut self.qkv, t * 3 * h);
        fit(&mut self.scores, s.batch * s.heads * head_scratch_len(s.seq_len));
        fit(&mut self.mlp_up, s.mlp_rows() * 2 * s.inter);
        fit(&mut self.mlp_act, s.mlp_rows() * s.inter);
        fit(&mut self.codes, s.code_slots());
        fit(&mut self.wide, if s.wide { s.wide_slots() } else { 0 });
        fit(&mut self.row_scales, s.code_slots() / 64);
        fit(&mut self.pooled, s.batch * h);
        fit(&mut self.logits, s.batch * s.options);
    }

    /// Heap bytes held by every slot, the RoPE table included.
    pub fn bytes(&self) -> usize {
        let f32_slots = [
            &self.hidden,
            &self.norm,
            &self.qkv,
            &self.attn_ctx,
            &self.staged,
            &self.scores,
            &self.mlp_up,
            &self.mlp_act,
            &self.row_scales,
            &self.scratch_b,
            &self.pooled,
            &self.logits,
        ];
        let floats: usize = f32_slots.iter().map(|v| bytes_of(v)).sum();
        let rope = self.rope.as_ref().map_or(0, RopeTable::bytes);
        floats + bytes_of(&self.pos_ids) + bytes_of(&self.codes) + bytes_of(&self.wide) + rope
    }

    /// Frees everything when the workspace holds more than `TRIM_BYTES`.
    pub fn trim(&mut self) {
        if self.bytes() > TRIM_BYTES {
            *self = Self::default();
        }
    }
}
