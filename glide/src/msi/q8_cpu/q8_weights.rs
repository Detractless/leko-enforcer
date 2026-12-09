//! The `.glidem-q8` file and its loader. The loader memory-maps the file, so the weights stay
//! clean file-backed pages, and checks every header field and tensor size before use. It never
//! panics on a bad file: it returns an error and the engine keeps using FP16.
//!
//! Layout (little-endian):
//! - `0..8` magic `GLIDEQ81`; `8` u32 version 1; `12` u32 NR (16); `16` u32 K group (4);
//!   `20` u32 tensor count; `24` u64 payload bytes; `32` u64 total file bytes.
//! - `40..112` a copy of bytes `8..80` of the FP16 header (model shape and tensor count).
//! - `112..144` the SHA-256 of the FP16 source file, for the record.
//! - `256..` the table: 32-byte entries of layer i32, kind u32, rows u32, cols u32, dtype u32
//!   (1 = FP16 copied bit for bit, 2 = q8), reserved u32, offset u64 (from the payload start).
//! - The payload starts at `PAGE_ALIGN`, each tensor on a 256-byte boundary. A q8 tensor is the
//!   `i8` panels, then one `f32` scale and one `i32` column sum per padded output channel.

use std::collections::HashMap;
use std::fs::File;
use std::io::Read;
use std::ops::Range;
use std::path::Path;

use half::f16;
use memmap2::Mmap;

use crate::msi::gemm_q8::layout::{packed_bytes, padded_k, padded_n, Q8Matrix, KGROUP, NR};
use crate::msi::packed_weights::{PackedWeights, TensorKind, PAGE_ALIGN};
use crate::types::DecisionError;

pub const Q8_MAGIC: &[u8; 8] = b"GLIDEQ81";
pub const Q8_VERSION: u32 = 1;
pub const Q8_TOC_OFFSET: usize = 256;
pub const Q8_TOC_ENTRY_BYTES: usize = 32;
pub const Q8_TENSOR_ALIGN: usize = 256;
pub const DTYPE_F16: u32 = 1;
pub const DTYPE_Q8: u32 = 2;
/// Bytes of the FP16 header that the q8 file copies, and where the copy sits.
pub const FP16_HEADER_SPAN: Range<usize> = 8..80;
pub const FP16_HEADER_COPY: Range<usize> = 40..112;
pub const SOURCE_SHA_SPAN: Range<usize> = 112..144;

/// The four encoder matrices per layer that are stored as q8. Everything else stays FP16.
pub fn is_quantized(kind: TensorKind) -> bool {
    matches!(kind, TensorKind::Wqkv | TensorKind::Wo | TensorKind::Wi | TensorKind::MlpWo)
}

/// Payload bytes of one tensor, or `None` on an unknown dtype or an overflow.
pub fn tensor_bytes(dtype: u32, rows: usize, cols: usize) -> Option<usize> {
    match dtype {
        DTYPE_F16 => rows.checked_mul(cols)?.checked_mul(2),
        DTYPE_Q8 => {
            let (np, kp) = (padded_n(rows), padded_k(cols));
            np.checked_mul(kp)?.checked_add(np.checked_mul(8)?)
        }
        _ => None,
    }
}

/// Bytes `8..80` of an FP16 `.glidem` header, read straight from the file.
pub fn fp16_header_bytes(path: &Path) -> Result<[u8; 72], DecisionError> {
    let mut head = [0u8; 80];
    File::open(path)
        .and_then(|mut f| f.read_exact(&mut head))
        .map_err(|e| DecisionError::CorruptModel(format!("cannot read FP16 header {}: {e}", path.display())))?;
    let mut out = [0u8; 72];
    out.copy_from_slice(&head[FP16_HEADER_SPAN]);
    Ok(out)
}

#[derive(Debug, Clone, Copy)]
struct Entry {
    dtype: u32,
    rows: usize,
    cols: usize,
    start: usize,
}

/// A validated, memory-mapped `.glidem-q8` file.
pub struct Q8Weights {
    mmap: Mmap,
    entries: HashMap<(i32, TensorKind), Entry>,
}

fn corrupt(msg: impl Into<String>) -> DecisionError {
    DecisionError::CorruptModel(format!("q8 weights: {}", msg.into()))
}

fn u32_at(buf: &[u8], off: usize) -> u32 {
    u32::from_le_bytes(buf[off..off + 4].try_into().expect("4 bytes"))
}

fn u64_at(buf: &[u8], off: usize) -> u64 {
    u64::from_le_bytes(buf[off..off + 8].try_into().expect("8 bytes"))
}

impl Q8Weights {
    /// Maps and checks a q8 file: magic, version, layout constants, sizes, and every table
    /// entry (kind, dtype, alignment, bounds, no duplicates, all q8 matrices present).
    pub fn open(path: &Path) -> Result<Self, DecisionError> {
        if !path.is_file() {
            return Err(DecisionError::MissingModel(format!("q8 weights not found: {}", path.display())));
        }
        let file = File::open(path).map_err(|e| DecisionError::Runtime(format!("open q8 weights failed: {e}")))?;
        // SAFETY: the file is opened read-only and the map is never written.
        let mmap = unsafe { Mmap::map(&file) }.map_err(|e| DecisionError::Runtime(format!("mmap q8 failed: {e}")))?;
        let entries = Self::check(&mmap)?;
        Ok(Self { mmap, entries })
    }

    fn check(buf: &[u8]) -> Result<HashMap<(i32, TensorKind), Entry>, DecisionError> {
        if buf.len() < PAGE_ALIGN || &buf[0..8] != Q8_MAGIC {
            return Err(corrupt("bad magic or truncated header"));
        }
        let (version, nr, kgroup) = (u32_at(buf, 8), u32_at(buf, 12), u32_at(buf, 16));
        if version != Q8_VERSION || nr as usize != NR || kgroup as usize != KGROUP {
            return Err(corrupt(format!("unsupported version={version} nr={nr} kgroup={kgroup}")));
        }
        let count = u32_at(buf, 20) as usize;
        let (payload, total) = (u64_at(buf, 24), u64_at(buf, 32));
        let payload_end = (PAGE_ALIGN as u64).checked_add(payload).ok_or_else(|| corrupt("payload size overflow"))?;
        if total != buf.len() as u64 || payload_end > total {
            return Err(corrupt(format!("file is {} bytes, header says {total}", buf.len())));
        }
        let copy = &buf[FP16_HEADER_COPY];
        if u32_at(copy, 0) != 1 || u32_at(copy, 4) != 1 {
            return Err(corrupt("the copied FP16 header is not format 1 dtype 1"));
        }
        if count > (PAGE_ALIGN - Q8_TOC_OFFSET) / Q8_TOC_ENTRY_BYTES {
            return Err(corrupt("tensor count exceeds the table"));
        }
        let mut entries = HashMap::with_capacity(count);
        for i in 0..count {
            let base = Q8_TOC_OFFSET + i * Q8_TOC_ENTRY_BYTES;
            let layer = u32_at(buf, base) as i32;
            let kind = TensorKind::from_u32(u32_at(buf, base + 4)).map_err(|e| corrupt(e.to_string()))?;
            let (rows, cols) = (u32_at(buf, base + 8) as usize, u32_at(buf, base + 12) as usize);
            let dtype = u32_at(buf, base + 16);
            let rel = u64_at(buf, base + 24);
            let want = if is_quantized(kind) { DTYPE_Q8 } else { DTYPE_F16 };
            if dtype != want {
                return Err(corrupt(format!("layer {layer} {kind:?} has dtype {dtype}, expected {want}")));
            }
            if rel % Q8_TENSOR_ALIGN as u64 != 0 {
                return Err(corrupt(format!("layer {layer} {kind:?} is not 256-byte aligned")));
            }
            let bytes = tensor_bytes(dtype, rows, cols).ok_or_else(|| corrupt("tensor size overflow"))?;
            let end = rel.checked_add(bytes as u64).ok_or_else(|| corrupt("tensor size overflow"))?;
            if end > payload {
                return Err(corrupt(format!("layer {layer} {kind:?} runs past the payload")));
            }
            let entry = Entry { dtype, rows, cols, start: PAGE_ALIGN + rel as usize };
            if entries.insert((layer, kind), entry).is_some() {
                return Err(corrupt(format!("layer {layer} {kind:?} appears twice")));
            }
        }
        let layers = u32_at(copy, 8) as i32;
        for layer in 0..layers {
            for kind in [TensorKind::Wqkv, TensorKind::Wo, TensorKind::Wi, TensorKind::MlpWo] {
                if !entries.contains_key(&(layer, kind)) {
                    return Err(corrupt(format!("missing layer {layer} {kind:?}")));
                }
            }
        }
        Ok(entries)
    }

    /// Checks that this file was packed from `fp16` (the `.glidem` at `fp16_path`): the header
    /// copy matches, every tensor has the FP16 shape, and every FP16 tensor kept here except the
    /// large embedding table is the same to the bit. Reads only the small tensors.
    pub fn check_source(&self, fp16_path: &Path, fp16: &PackedWeights) -> Result<(), DecisionError> {
        if fp16_header_bytes(fp16_path)? != self.mmap[FP16_HEADER_COPY] {
            return Err(corrupt("packed from a different FP16 model (header differs)"));
        }
        for (&(layer, kind), e) in &self.entries {
            let (meta, data) =
                fp16.tensor(layer, kind).map_err(|_| corrupt(format!("FP16 has no layer {layer} {kind:?}")))?;
            if (meta.rows, meta.cols) != (e.rows, e.cols) {
                return Err(corrupt(format!("layer {layer} {kind:?} shape differs from FP16")));
            }
            if e.dtype == DTYPE_F16 && kind != TensorKind::TokEmb && !same_bits(self.tensor_f16(layer, kind)?, data) {
                return Err(corrupt(format!("layer {layer} {kind:?} differs from FP16")));
            }
        }
        Ok(())
    }

    fn entry(&self, layer: i32, kind: TensorKind, dtype: u32) -> Result<Entry, DecisionError> {
        let e = self
            .entries
            .get(&(layer, kind))
            .copied()
            .ok_or_else(|| corrupt(format!("missing layer {layer} {kind:?}")))?;
        if e.dtype != dtype {
            return Err(corrupt(format!("layer {layer} {kind:?} has dtype {}", e.dtype)));
        }
        Ok(e)
    }

    /// The packed q8 matrix of one encoder linear layer, read in place from the map.
    pub fn matrix(&self, layer: i32, kind: TensorKind) -> Result<Q8Matrix<'_>, DecisionError> {
        let e = self.entry(layer, kind, DTYPE_Q8)?;
        let (np, kp) = (padded_n(e.rows), padded_k(e.cols));
        let panels_end = e.start + np * kp;
        let panel_bytes = &self.mmap[e.start..panels_end];
        // SAFETY: i8 has the size and alignment of u8, and the slice stays inside the map.
        let panels = unsafe { std::slice::from_raw_parts(panel_bytes.as_ptr().cast::<i8>(), np * kp) };
        let scales = cast_slice::<f32>(&self.mmap[panels_end..panels_end + np * 4])?;
        let colsums = cast_slice::<i32>(&self.mmap[panels_end + np * 4..e.start + packed_bytes(e.rows, e.cols)])?;
        Ok(Q8Matrix { n: e.rows, k: e.cols, panels, scales, colsums })
    }

    /// One FP16 tensor kept bit for bit (embeddings, norms, readout).
    pub fn tensor_f16(&self, layer: i32, kind: TensorKind) -> Result<&[f16], DecisionError> {
        let e = self.entry(layer, kind, DTYPE_F16)?;
        cast_slice::<f16>(&self.mmap[e.start..e.start + e.rows * e.cols * 2])
    }

    /// Size of the mapped file in bytes.
    pub fn file_bytes(&self) -> usize {
        self.mmap.len()
    }

    /// The SHA-256 of the FP16 file this was packed from, as stored in the header.
    pub fn source_sha256(&self) -> &[u8] {
        &self.mmap[SOURCE_SHA_SPAN]
    }
}

/// Bit equality, so a NaN or a signed zero never hides a difference.
fn same_bits(a: &[f16], b: &[f16]) -> bool {
    a.len() == b.len() && a.iter().zip(b).all(|(x, y)| x.to_bits() == y.to_bits())
}

fn cast_slice<T: Copy>(bytes: &[u8]) -> Result<&[T], DecisionError> {
    // SAFETY: f16, f32 and i32 accept every bit pattern; align_to checks the alignment.
    let (prefix, body, suffix) = unsafe { bytes.align_to::<T>() };
    if !prefix.is_empty() || !suffix.is_empty() {
        return Err(corrupt("unaligned tensor"));
    }
    Ok(body)
}
