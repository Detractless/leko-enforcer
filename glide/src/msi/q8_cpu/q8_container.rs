//! The v3 (self-contained) part of a `.glidem-q8`. After the v2 table comes a 64 byte descriptor
//! (`image_off` u64, `image_len` u64, image SHA-256, 16 zero bytes). The image is a small FP16
//! `.glidem` that holds every tensor the q8 forward still reads from FP16: token embeddings,
//! embedding norm, final norm, readout and layer 0 AttnNorm. It starts on a 16 KiB page and runs
//! to the end of the file, so `PackedWeights::open_embedded` and the Metal no-copy wrap use it as
//! they use a whole FP16 file. A v2 file has no descriptor and no image.

use std::path::Path;

use super::q8_weights::{bad, sha256, Header, Sha, TocEntry, HEADER_BYTES, TOC_ENTRY_BYTES};
use crate::msi::gemm_q8::layout::align256;
use crate::msi::packed_weights::{PackedWeights, TensorKind, PAGE_ALIGN};
use crate::types::DecisionError;

pub const VERSION_SELF_CONTAINED: u32 = 3;
pub const EXT_BYTES: usize = 64;
const FP16_TOC: usize = 80;
const FP16_ENTRY: usize = 24;
/// FP16 header bytes 8..56 (format, dtype, dimensions, eps, theta) must match the q8 header copy.
const MODEL_FIELDS: usize = 48;
const REQUIRED: [TensorKind; 4] = [TensorKind::TokEmb, TensorKind::EmbNorm, TensorKind::FinalNorm, TensorKind::Readout];

/// Where the embedded image sits in the file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Ext {
    pub off: usize,
    pub len: usize,
    pub sha: Sha,
}

/// The FP16 tensors the q8 forward still reads.
pub fn is_embedded(layer: i32, kind: TensorKind) -> bool {
    REQUIRED.contains(&kind) || (kind == TensorKind::AttnNorm && layer == 0)
}

fn u32_at(b: &[u8], o: usize) -> u32 {
    u32::from_le_bytes(b[o..o + 4].try_into().expect("4 bytes"))
}

fn u64_at(b: &[u8], o: usize) -> u64 {
    u64::from_le_bytes(b[o..o + 8].try_into().expect("8 bytes"))
}

/// Where the descriptor of a file with `count` table entries sits.
pub fn ext_slot(count: usize) -> usize {
    HEADER_BYTES + TOC_ENTRY_BYTES * count
}

/// One tensor of an FP16 table: its 24 byte entry, data start and length in the FP16 file.
struct Source {
    entry: [u8; FP16_ENTRY],
    start: usize,
    len: usize,
}

fn sources(raw: &[u8]) -> Result<Vec<Source>, DecisionError> {
    if raw.len() < PAGE_ALIGN {
        return Err(bad("FP16 file is shorter than its header"));
    }
    let n = (u32_at(raw, 72) as usize).min((PAGE_ALIGN - FP16_TOC) / FP16_ENTRY);
    let mut out = Vec::new();
    for i in 0..n {
        let o = FP16_TOC + i * FP16_ENTRY;
        let entry: [u8; FP16_ENTRY] = raw[o..o + FP16_ENTRY].try_into().expect("24 bytes");
        if !is_embedded(u32_at(raw, o) as i32, TensorKind::from_u32(u32_at(raw, o + 4))?) {
            continue;
        }
        let len = (u32_at(raw, o + 8) as usize).checked_mul(u32_at(raw, o + 12) as usize).and_then(|n| n.checked_mul(2));
        let start = PAGE_ALIGN.checked_add(u64_at(raw, o + 16) as usize);
        let (Some(len), Some(start)) = (len, start) else { return Err(bad("FP16 tensor size overflows")) };
        if start.checked_add(len).map_or(true, |e| e > raw.len()) {
            return Err(bad("FP16 tensor runs past the file"));
        }
        out.push(Source { entry, start, len });
    }
    Ok(out)
}

/// The image layout for the FP16 file `raw`: tensor offsets and the image length.
pub struct ImagePlan {
    sources: Vec<Source>,
    rels: Vec<usize>,
    pub len: usize,
}

pub fn plan_image(raw: &[u8]) -> Result<ImagePlan, DecisionError> {
    let sources = sources(raw)?;
    let (mut rels, mut rel) = (Vec::with_capacity(sources.len()), 0usize);
    for s in &sources {
        rels.push(rel);
        rel += align256(s.len);
    }
    if !REQUIRED.iter().all(|&k| sources.iter().any(|s| u32_at(&s.entry, 4) == k as u32)) {
        return Err(bad("FP16 file lacks a tensor the q8 path reads"));
    }
    Ok(ImagePlan { sources, rels, len: PAGE_ALIGN + rel.next_multiple_of(PAGE_ALIGN) })
}

/// Writes the image into `out` (`plan.len` zeroed bytes): the FP16 header with the patched table
/// and sizes, then the tensors.
pub fn write_image(raw: &[u8], plan: &ImagePlan, out: &mut [u8]) {
    out[..FP16_TOC].copy_from_slice(&raw[..FP16_TOC]);
    out[56..64].copy_from_slice(&((plan.len - PAGE_ALIGN) as u64).to_le_bytes());
    out[64..72].copy_from_slice(&(plan.len as u64).to_le_bytes());
    out[72..76].copy_from_slice(&(plan.sources.len() as u32).to_le_bytes());
    for (i, (s, &rel)) in plan.sources.iter().zip(&plan.rels).enumerate() {
        let o = FP16_TOC + i * FP16_ENTRY;
        out[o..o + 16].copy_from_slice(&s.entry[..16]);
        out[o + 16..o + 24].copy_from_slice(&(rel as u64).to_le_bytes());
        out[PAGE_ALIGN + rel..PAGE_ALIGN + rel + s.len].copy_from_slice(&raw[s.start..s.start + s.len]);
    }
}

pub fn encode_ext(e: &Ext) -> [u8; EXT_BYTES] {
    let mut b = [0u8; EXT_BYTES];
    b[0..8].copy_from_slice(&(e.off as u64).to_le_bytes());
    b[8..16].copy_from_slice(&(e.len as u64).to_le_bytes());
    b[16..48].copy_from_slice(&e.sha);
    b
}

/// The descriptor of a parsed file image `b`: `None` for v2, an error when a v3 one is wrong.
pub fn read_ext(b: &[u8], version: u32, toc: &[TocEntry], payload_off: usize) -> Result<Option<Ext>, DecisionError> {
    if version != VERSION_SELF_CONTAINED {
        return Ok(None);
    }
    let slot = ext_slot(toc.len());
    let raw = b.get(slot..slot + EXT_BYTES).filter(|_| slot + EXT_BYTES <= payload_off).ok_or_else(|| bad("q8 file has no room for its image descriptor"))?;
    if raw[48..].iter().any(|&x| x != 0) {
        return Err(bad("q8 image descriptor has unknown fields"));
    }
    let (Ok(off), Ok(len)) = (usize::try_from(u64_at(raw, 0)), usize::try_from(u64_at(raw, 8))) else {
        return Err(bad("q8 image descriptor overflows"));
    };
    let tensors_end = toc.iter().filter_map(|e| e.bytes().map(|n| payload_off + e.rel + n)).max().unwrap_or(payload_off);
    if off % PAGE_ALIGN != 0 || off < tensors_end || len < PAGE_ALIGN || off.checked_add(len) != Some(b.len()) {
        return Err(bad("q8 image is misplaced or the file is cut short"));
    }
    Ok(Some(Ext { off, len, sha: raw[16..48].try_into().expect("32 bytes") }))
}

/// Opens the embedded image as the session's weights, after checking it belongs to this file.
pub fn open_view(path: &Path, header: &Header, ext: &Ext) -> Result<PackedWeights, DecisionError> {
    let w = PackedWeights::open_embedded(path, ext.off, ext.len)?;
    if w.raw_bytes()[8..8 + MODEL_FIELDS] != header.fp16_header[..MODEL_FIELDS] {
        return Err(bad("q8 image was made for a different model"));
    }
    if w.header.total_file_bytes as usize != ext.len || w.header.payload_bytes as usize % PAGE_ALIGN != 0 {
        return Err(bad("q8 image sizes disagree with its descriptor"));
    }
    for kind in REQUIRED {
        w.tensor_offset(-1, kind)?;
    }
    Ok(w)
}

/// SHA-256 of the image bytes of a whole file image `b`.
pub fn image_sha(b: &[u8], e: &Ext) -> Sha {
    sha256([&b[e.off..e.off + e.len]])
}
