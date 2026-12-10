//! The `.glidem-q8` v2 file: format constants, header and table validation, and the zero copy
//! `Q8Weights` loader (little-endian hosts only). Every read is bounds checked: a bad file is an
//! `Err`, never a panic. The writer lives in `q8_pack`.

use std::collections::HashMap;
use std::fs::File;
use std::path::Path;

use memmap2::Mmap;
use sha2::{Digest, Sha256};

use crate::msi::gemm_q8::layout::{q8b_sections, Q8Matrix, SECTION_ALIGN};
use crate::msi::packed_weights::{PackedWeights, TensorKind, PAGE_ALIGN};
use crate::types::DecisionError;

pub const MAGIC: &[u8; 8] = b"GLIDEQ82";
pub const MAGIC_V1: &[u8; 8] = b"GLIDEQ81";
pub const VERSION: u32 = 2;
pub const HEADER_BYTES: usize = 256;
pub const TOC_ENTRY_BYTES: usize = 32;
pub const DTYPE_Q8_B64: u32 = 3;
pub const DTYPE_F32: u32 = 4;
pub const FP16_TOC_OFFSET: usize = 80;
pub const FP16_TOC_ENTRY_BYTES: usize = 24;
pub const SMOOTH_MASK: u32 = 0b1111;
pub const FIRST_SMOOTHED_QKV_LAYER: u32 = 1;

pub type Sha = [u8; 32];

pub fn bad(msg: impl Into<String>) -> DecisionError {
    DecisionError::CorruptModel(msg.into())
}

pub fn sha256<'a>(parts: impl IntoIterator<Item = &'a [u8]>) -> Sha {
    let mut h = Sha256::new();
    for p in parts {
        h.update(p);
    }
    h.finalize().into()
}

pub fn hex(sha: &Sha) -> String {
    sha.iter().map(|b| format!("{b:02x}")).collect()
}

/// Tensors that get quantized (the rest are read from the FP16 file or stored as f32 norms).
pub fn is_matrix(kind: TensorKind) -> bool {
    matches!(kind, TensorKind::Wqkv | TensorKind::Wo | TensorKind::Wi | TensorKind::MlpWo)
}

fn u32_at(b: &[u8], o: usize) -> u32 {
    u32::from_le_bytes(b[o..o + 4].try_into().expect("4 bytes"))
}

fn u64_at(b: &[u8], o: usize) -> u64 {
    u64::from_le_bytes(b[o..o + 8].try_into().expect("8 bytes"))
}

fn sha_at(b: &[u8], o: usize) -> Sha {
    b[o..o + 32].try_into().expect("32 bytes")
}

/// Model dimensions that decide which tensors a v2 file holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Dims {
    pub layers: usize,
    pub hidden: usize,
    pub inter: usize,
}

impl Dims {
    /// From the 72 FP16 header bytes 8..80 (layers at 8, hidden at 12, inter at 20 of the copy).
    pub fn from_fp16_header(copy: &[u8]) -> Result<Self, DecisionError> {
        if copy.len() != 72 {
            return Err(bad("FP16 header copy has the wrong size"));
        }
        let d = Dims { layers: u32_at(copy, 8) as usize, hidden: u32_at(copy, 12) as usize, inter: u32_at(copy, 20) as usize };
        let sane = (1..=256).contains(&d.layers) && (1..=1 << 16).contains(&d.hidden) && (1..=1 << 18).contains(&d.inter);
        if !sane {
            return Err(bad("q8 file has implausible model dimensions"));
        }
        Ok(d)
    }
}

/// One tensor the file must hold, in table order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Planned {
    pub layer: i32,
    pub kind: TensorKind,
    pub rows: usize,
    pub cols: usize,
    pub dtype: u32,
}

/// The tensors of a v2 file for `d`: per layer AttnNorm (layer 1 on), Wqkv, Wo, MlpNorm, Wi, MlpWo.
pub fn expected(d: &Dims) -> Vec<Planned> {
    let (h, i) = (d.hidden, d.inter);
    let mut out = Vec::with_capacity(d.layers * 6);
    for l in 0..d.layers as i32 {
        let mat = |kind, rows, cols| Planned { layer: l, kind, rows, cols, dtype: DTYPE_Q8_B64 };
        let norm = |kind| Planned { layer: l, kind, rows: 1, cols: h, dtype: DTYPE_F32 };
        if l >= FIRST_SMOOTHED_QKV_LAYER as i32 {
            out.push(norm(TensorKind::AttnNorm));
        }
        out.push(mat(TensorKind::Wqkv, 3 * h, h));
        out.push(mat(TensorKind::Wo, h, h));
        out.push(norm(TensorKind::MlpNorm));
        out.push(mat(TensorKind::Wi, 2 * i, h));
        out.push(mat(TensorKind::MlpWo, h, i));
    }
    out
}

/// Bytes one tensor takes in the file, or `None` for an impossible shape.
pub fn entry_bytes(dtype: u32, rows: usize, cols: usize) -> Option<usize> {
    match dtype {
        DTYPE_Q8_B64 => q8b_sections(rows, cols).map(|s| s.total),
        DTYPE_F32 => rows.checked_mul(cols)?.checked_mul(4),
        _ => None,
    }
}

/// A table of contents entry.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TocEntry {
    pub spec: Planned,
    pub rel: usize,
}

impl TocEntry {
    pub fn bytes(&self) -> Option<usize> {
        entry_bytes(self.spec.dtype, self.spec.rows, self.spec.cols)
    }
}

/// The file header fields that are not derived from the plan.
#[derive(Debug, Clone, PartialEq)]
pub struct Header {
    pub fp16_header: [u8; 72],
    pub fp16_sha: Sha,
    pub alpha: f32,
    pub stats_sha: Sha,
    pub small_sha: Sha,
    pub tensor_sha: Sha,
}

/// Checks the whole file image and returns its header fields, dimensions and table.
pub fn parse(b: &[u8]) -> Result<(Header, Dims, Vec<TocEntry>, usize), DecisionError> {
    if b.len() < HEADER_BYTES {
        return Err(bad("q8 file is shorter than its header"));
    }
    if &b[0..8] == MAGIC_V1 {
        return Err(bad("q8 file is format v1; re-run pack-q8"));
    }
    if &b[0..8] != MAGIC {
        return Err(bad("q8 file has a bad magic"));
    }
    let fixed = [(8, VERSION, "version"), (12, 16, "nr"), (16, 4, "kgroup"), (144, 64, "kblock")];
    for (off, want, what) in fixed {
        if u32_at(b, off) != want {
            return Err(bad(format!("q8 file has {what} {} (want {want}); re-run pack-q8", u32_at(b, off))));
        }
    }
    if u32_at(b, 152) != SMOOTH_MASK || u32_at(b, 156) != FIRST_SMOOTHED_QKV_LAYER {
        return Err(bad("q8 file has an unknown smoothing layout"));
    }
    let alpha = f32::from_le_bytes(b[148..152].try_into().expect("4 bytes"));
    if !alpha.is_finite() {
        return Err(bad("q8 file alpha is not a number"));
    }
    let (count, payload_off, total) = (u32_at(b, 20) as usize, u64_at(b, 24), u64_at(b, 32));
    let payload_off = usize::try_from(payload_off).map_err(|_| bad("q8 payload offset overflows"))?;
    if total != b.len() as u64 {
        return Err(bad("q8 file length differs from its header total"));
    }
    let mut copy = [0u8; 72];
    copy.copy_from_slice(&b[40..112]);
    let dims = Dims::from_fp16_header(&copy)?;
    let want = expected(&dims);
    if count != want.len() {
        return Err(bad(format!("q8 file lists {count} tensors, expected {}", want.len())));
    }
    let toc_end = TOC_ENTRY_BYTES.checked_mul(count).and_then(|n| n.checked_add(HEADER_BYTES)).ok_or_else(|| bad("q8 table overflows"))?;
    if toc_end > payload_off || payload_off % PAGE_ALIGN != 0 || payload_off > b.len() {
        return Err(bad("q8 payload offset is wrong"));
    }
    let (mut toc, mut next_free) = (Vec::with_capacity(count), 0usize);
    for (i, spec) in want.iter().enumerate() {
        let o = HEADER_BYTES + i * TOC_ENTRY_BYTES;
        let kind = TensorKind::from_u32(u32_at(b, o + 4))?;
        let got = Planned { layer: u32_at(b, o) as i32, kind, rows: u32_at(b, o + 8) as usize, cols: u32_at(b, o + 12) as usize, dtype: u32_at(b, o + 16) };
        if u32_at(b, o + 16) == 1 || u32_at(b, o + 16) == 2 {
            return Err(bad("q8 file is format v1; re-run pack-q8"));
        }
        if u32_at(b, o + 20) != 0 || got != *spec {
            return Err(bad(format!("q8 table entry {i} is not the expected tensor (layer {} {:?})", spec.layer, spec.kind)));
        }
        let rel = usize::try_from(u64_at(b, o + 24)).map_err(|_| bad("q8 tensor offset overflows"))?;
        let size = entry_bytes(spec.dtype, spec.rows, spec.cols).ok_or_else(|| bad("q8 tensor shape is impossible"))?;
        let end = rel.checked_add(size).and_then(|e| e.checked_add(payload_off)).ok_or_else(|| bad("q8 tensor offset overflows"))?;
        if rel % SECTION_ALIGN != 0 || rel < next_free || end > b.len() {
            return Err(bad(format!("q8 tensor {i} is misaligned, overlaps or runs past the file")));
        }
        next_free = rel + size;
        toc.push(TocEntry { spec: *spec, rel });
    }
    let header = Header {
        fp16_header: copy,
        fp16_sha: sha_at(b, 112),
        alpha,
        stats_sha: sha_at(b, 160),
        small_sha: sha_at(b, 192),
        tensor_sha: sha_at(b, 224),
    };
    Ok((header, dims, toc, payload_off))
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

/// The q8 weights of one model, memory mapped and used in place.
pub struct Q8Weights {
    map: Mmap,
    header: Header,
    toc: Vec<TocEntry>,
    index: HashMap<(i32, TensorKind), usize>,
    payload_off: usize,
}

fn cast<T>(b: &[u8], count: usize) -> Result<&[T], DecisionError> {
    let ok = b.as_ptr() as usize % std::mem::align_of::<T>() == 0 && count.checked_mul(std::mem::size_of::<T>()).is_some_and(|n| n <= b.len());
    // SAFETY: aligned, in bounds, and i8/f32/i32 accept any bit pattern.
    ok.then(|| unsafe { std::slice::from_raw_parts(b.as_ptr().cast::<T>(), count) }).ok_or_else(|| bad("q8 section is misaligned"))
}

impl Q8Weights {
    /// Maps and validates a `.glidem-q8`. A v1 file is an error that says to run pack-q8 again.
    pub fn open(path: &Path) -> Result<Self, DecisionError> {
        let file = File::open(path).map_err(|e| DecisionError::Runtime(format!("open q8 weights failed: {e}")))?;
        // SAFETY: read-only map of a file this process does not write.
        let map = unsafe { Mmap::map(&file) }.map_err(|e| DecisionError::Runtime(format!("mmap q8 weights failed: {e}")))?;
        let (header, _, toc, payload_off) = parse(&map)?;
        let index = toc.iter().enumerate().map(|(i, e)| ((e.spec.layer, e.spec.kind), i)).collect();
        let q = Self { map, header, toc, index, payload_off };
        for e in &q.toc {
            if e.spec.dtype == DTYPE_Q8_B64 { q.matrix(e.spec.layer, e.spec.kind)?; } else { q.norm_f32(e.spec.layer, e.spec.kind)?; }
        }
        Ok(q)
    }

    fn entry(&self, layer: i32, kind: TensorKind, dtype: u32) -> Result<(&TocEntry, &[u8]), DecisionError> {
        let e = self.index.get(&(layer, kind)).map(|&i| &self.toc[i]).filter(|e| e.spec.dtype == dtype);
        let e = e.ok_or_else(|| bad(format!("q8 file has no tensor layer={layer} kind={kind:?}")))?;
        let start = self.payload_off + e.rel;
        let bytes = self.map.get(start..start + e.bytes().ok_or_else(|| bad("bad q8 tensor"))?).ok_or_else(|| bad("q8 tensor out of bounds"))?;
        Ok((e, bytes))
    }

    /// The packed matrix of `(layer, kind)`, borrowed from the map.
    pub fn matrix(&self, layer: i32, kind: TensorKind) -> Result<Q8Matrix<'_>, DecisionError> {
        let (e, b) = self.entry(layer, kind, DTYPE_Q8_B64)?;
        let (n, k) = (e.spec.rows, e.spec.cols);
        let s = q8b_sections(n, k).ok_or_else(|| bad("bad q8 matrix shape"))?;
        let nb = n * (k / 64);
        Ok(Q8Matrix { n, k, codes: cast(&b[..n * k], n * k)?, scales: cast(&b[s.scales.clone()], nb)?, colsums: cast(&b[s.colsums.clone()], nb)? })
    }

    /// The folded f32 norm weight of `(layer, kind)`.
    pub fn norm_f32(&self, layer: i32, kind: TensorKind) -> Result<&[f32], DecisionError> {
        let (e, b) = self.entry(layer, kind, DTYPE_F32)?;
        cast(b, e.spec.cols)
    }

    pub fn file_bytes(&self) -> usize {
        self.map.len()
    }

    /// Hex SHA-256 of the FP16 file this file was packed from.
    pub fn source_sha256(&self) -> String {
        hex(&self.header.fp16_sha)
    }

    /// Checks that `fp16` is the file this one was packed from (header, shapes, the small FP16
    /// tensors, and the manifest sha when one sits next to it). No full-file hash at load.
    pub fn check_source(&self, fp16_path: &Path, fp16: &PackedWeights) -> Result<(), DecisionError> {
        let raw = fp16.raw_bytes();
        if fp16_header_copy(raw)? != self.header.fp16_header {
            return Err(bad("q8 file was packed from a different FP16 file (header differs); re-run pack-q8"));
        }
        for e in &self.toc {
            let (meta, _) = fp16.tensor(e.spec.layer, e.spec.kind)?;
            let same = if e.spec.dtype == DTYPE_Q8_B64 { (meta.rows, meta.cols) == (e.spec.rows, e.spec.cols) } else { meta.rows * meta.cols == e.spec.cols };
            if !same {
                return Err(bad("q8 file shapes differ from the FP16 file; re-run pack-q8"));
            }
        }
        if fp16_tensor_sha(raw, &fp16_toc(raw)?, is_small) != self.header.small_sha {
            return Err(bad("q8 file does not match the small FP16 tensors; re-run pack-q8"));
        }
        let name = fp16_path.file_name().and_then(|n| n.to_str()).unwrap_or_default();
        let manifest = fp16_path.with_file_name("manifest.json");
        let listed = std::fs::read_to_string(manifest).ok().and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok());
        let listed = listed.and_then(|v| v["files"][name]["sha256"].as_str().map(str::to_ascii_lowercase));
        match listed {
            Some(sha) if sha != self.source_sha256() => Err(bad("q8 file was packed from a different FP16 file (sha differs); re-run pack-q8")),
            _ => Ok(()),
        }
    }
}
