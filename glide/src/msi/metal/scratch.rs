//! Upload and scratch buffers for one Metal forward, reused between forwards (MSM-02).
//! The lock on the kept buffers is held for a whole forward, so two calls never share
//! buffers on the GPU (contract AC-003).

use std::ops::Deref;
use std::sync::{Mutex, MutexGuard, PoisonError};

use half::f16;
use objc2::rc::Retained;
use objc2::runtime::ProtocolObject;
use objc2_metal::{MTLBuffer, MTLDevice, MTLResourceOptions};

use crate::types::DecisionError;

/// Scratch bytes kept between forwards (about 630 tokens). A bigger forward, such as a large
/// batch, gets one-off buffers that are freed right after, so RAM while loaded stays small.
/// The limit follows the bytes a token needs: at 32 MiB the smaller scratch kept a 1100 token
/// batch that used to be a one-off, and RAM after warm-up rose by about 7 MB.
const RETAIN_BYTES: usize = 18 << 20;

pub(super) type Buf = Retained<ProtocolObject<dyn MTLBuffer>>;

/// The kept scratch, empty until the first forward.
pub(super) type ScratchSlot = Mutex<Option<Scratch>>;

fn shared_buf(device: &ProtocolObject<dyn MTLDevice>, bytes: usize) -> Result<Buf, DecisionError> {
    device
        .newBufferWithLength_options(bytes.max(64), MTLResourceOptions::StorageModeShared)
        .ok_or_else(|| DecisionError::Runtime("Metal buffer allocation failed".to_string()))
}

/// Model sizes that decide the scratch buffer lengths.
#[derive(Clone, Copy)]
pub(super) struct Dims {
    pub h: usize,
    pub inter: usize,
    pub opts: usize,
}

/// Upload (embedding rows, mask, pos) and scratch buffers for up to `tokens` tokens and `batch` rows.
/// Every kernel fully overwrites the part it uses (masked queries write zeros), so reuse
/// needs no clearing.
pub(super) struct Scratch {
    tokens: usize,
    batch: usize,
    /// The FP16 embedding row of every token, `h` halves each.
    pub emb: Buf,
    pub mask: Buf,
    pub pos: Buf,
    pub hidden: Buf,
    pub norm: Buf,
    pub qkv: Buf,
    /// Attention output, stored as half for the Wo GEMM.
    pub attn: Buf,
    pub act: Buf,
    pub pooled: Buf,
    pub logits: Buf,
}

impl Scratch {
    fn bytes(d: Dims, tokens: usize, batch: usize) -> usize {
        tokens * (2 * 8 + 4 * d.h + 5 * d.h * 4 + d.inter * 2) + batch * (d.h + d.opts) * 4
    }

    fn new(dev: &ProtocolObject<dyn MTLDevice>, d: Dims, tokens: usize, batch: usize) -> Result<Self, DecisionError> {
        let f32s = |n: usize| shared_buf(dev, n * 4);
        let i64s = |n: usize| shared_buf(dev, n * 8);
        Ok(Self {
            tokens,
            batch,
            emb: shared_buf(dev, tokens * d.h * 2)?,
            mask: i64s(tokens)?,
            pos: i64s(tokens)?,
            hidden: f32s(tokens * d.h)?,
            norm: f32s(tokens * d.h)?,
            qkv: f32s(tokens * 3 * d.h)?,
            attn: shared_buf(dev, tokens * d.h * 2)?,
            act: shared_buf(dev, tokens * d.inter * 2)?,
            pooled: f32s(batch * d.h)?,
            logits: f32s(batch * d.opts)?,
        })
    }

    fn fits(&self, tokens: usize, batch: usize) -> bool {
        tokens <= self.tokens && batch <= self.batch
    }

    /// Copy the embedding row of every token id (`tok_emb` is rows of `h`), the attention mask
    /// and the positions into the upload buffers. Only the rows in use are read from the table.
    pub fn upload_inputs(&self, tok_emb: &[f16], h: usize, ids: &[i64], mask: &[i64], pos: &[i64]) -> Result<(), DecisionError> {
        assert!(self.emb.length() >= ids.len() * h * 2, "Metal upload buffer too small");
        let dst = self.emb.contents().as_ptr().cast::<f16>();
        for (t, &id) in ids.iter().enumerate() {
            let row = usize::try_from(id).ok().and_then(|i| tok_emb.get(i * h..(i + 1) * h));
            let row = row.ok_or_else(|| DecisionError::Runtime(format!("token id {id} is outside the embedding table")))?;
            unsafe { std::ptr::copy_nonoverlapping(row.as_ptr(), dst.add(t * h), h) };
        }
        upload(&self.mask, mask);
        upload(&self.pos, pos);
        Ok(())
    }
}

/// Copy `src` to the start of a shared buffer; CPU and GPU see the same memory.
fn upload(buf: &ProtocolObject<dyn MTLBuffer>, src: &[i64]) {
    assert!(buf.length() >= std::mem::size_of_val(src), "Metal upload buffer too small");
    let dst = buf.contents().as_ptr().cast::<i64>();
    unsafe { std::ptr::copy_nonoverlapping(src.as_ptr(), dst, src.len()) };
}

/// Scratch for one forward. Holds the slot lock until dropped, also for one-off buffers.
pub(super) struct Lease<'a> {
    one_off: Option<Scratch>,
    guard: MutexGuard<'a, Option<Scratch>>,
}

impl Deref for Lease<'_> {
    type Target = Scratch;

    fn deref(&self) -> &Scratch {
        self.one_off.as_ref().or(self.guard.as_ref()).expect("lease always holds scratch")
    }
}

/// Lock the slot and return scratch for `tokens` tokens and `batch` rows: the kept buffers,
/// grown on demand, or one-off buffers when they would pass `RETAIN_BYTES`.
pub(super) fn lease<'a>(
    slot: &'a ScratchSlot,
    dev: &ProtocolObject<dyn MTLDevice>,
    dims: Dims,
    tokens: usize,
    batch: usize,
) -> Result<Lease<'a>, DecisionError> {
    let mut guard = slot.lock().unwrap_or_else(PoisonError::into_inner);
    if Scratch::bytes(dims, tokens, batch) > RETAIN_BYTES {
        let one_off = Some(Scratch::new(dev, dims, tokens, batch)?);
        return Ok(Lease { one_off, guard });
    }
    if !guard.as_ref().is_some_and(|s| s.fits(tokens, batch)) {
        let (t, b) = guard.as_ref().map_or((0, 0), |s| (s.tokens, s.batch));
        *guard = None;
        *guard = Some(Scratch::new(dev, dims, t.max(tokens), b.max(batch))?);
    }
    Ok(Lease { one_off: None, guard })
}
