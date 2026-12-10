//! Reads of the FP16 `.glidem` that packing and source checks share: its table of contents, the
//! tensor hash, and its header copy. Moved out of `q8_weights` whole; that module re-exports them.

use super::q8_weights::{bad, is_matrix, sha256, Sha, FP16_TOC_ENTRY_BYTES, FP16_TOC_OFFSET};
use crate::msi::packed_weights::{TensorKind, PAGE_ALIGN};
use crate::types::DecisionError;

fn u32_at(b: &[u8], o: usize) -> u32 {
    u32::from_le_bytes(b[o..o + 4].try_into().expect("4 bytes"))
}

fn u64_at(b: &[u8], o: usize) -> u64 {
    u64::from_le_bytes(b[o..o + 8].try_into().expect("8 bytes"))
}

#[derive(Debug, Clone, Copy)]
pub struct Fp16Entry {
    pub kind: TensorKind,
    pub start: usize,
    pub len: usize,
}

/// The FP16 table of contents of a mapped `.glidem` (already validated by `PackedWeights`).
pub fn fp16_toc(raw: &[u8]) -> Result<Vec<Fp16Entry>, DecisionError> {
    if raw.len() < PAGE_ALIGN {
        return Err(bad("FP16 file is shorter than its header"));
    }
    let n = u32_at(raw, 72) as usize;
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        let o = FP16_TOC_OFFSET + i * FP16_TOC_ENTRY_BYTES;
        let (rows, cols, rel) = (u32_at(raw, o + 8) as usize, u32_at(raw, o + 12) as usize, u64_at(raw, o + 16) as usize);
        let (start, len) = (PAGE_ALIGN + rel, rows * cols * 2);
        if start + len > raw.len() {
            return Err(bad("FP16 tensor runs past the file"));
        }
        out.push(Fp16Entry { kind: TensorKind::from_u32(u32_at(raw, o + 4))?, start, len });
    }
    Ok(out)
}

/// SHA-256 over the raw bytes of the FP16 tensors accepted by `keep`, in FP16 table order.
pub fn fp16_tensor_sha(raw: &[u8], toc: &[Fp16Entry], keep: impl Fn(TensorKind) -> bool) -> Sha {
    sha256(toc.iter().filter(|e| keep(e.kind)).map(|e| &raw[e.start..e.start + e.len]))
}

/// Everything except TokEmb and the four matrices.
pub fn is_small(kind: TensorKind) -> bool {
    kind != TensorKind::TokEmb && !is_matrix(kind)
}

pub fn fp16_header_copy(raw: &[u8]) -> Result<[u8; 72], DecisionError> {
    raw.get(8..80).and_then(|s| s.try_into().ok()).ok_or_else(|| bad("FP16 file is shorter than its header"))
}
