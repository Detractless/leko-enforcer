//! Converts an FP16 `.glidem` into a `.glidem-q8` (format in `q8_weights`). The four encoder
//! matrices per layer are quantized per output channel; every other tensor is copied bit for
//! bit. The file is written to a temp file in the output folder, synced, then renamed, so a
//! failure never leaves a partial file and an existing output stays until the new one is whole.

use std::fs::{self, File};
use std::io::{BufWriter, Read, Write};
use std::path::{Path, PathBuf};

use sha2::{Digest, Sha256};

use super::q8_weights::{
    is_quantized, tensor_bytes, DTYPE_F16, DTYPE_Q8, FP16_HEADER_COPY, FP16_HEADER_SPAN, Q8_MAGIC, Q8_TENSOR_ALIGN,
    Q8_TOC_ENTRY_BYTES, Q8_TOC_OFFSET, Q8_VERSION, SOURCE_SHA_SPAN,
};
use crate::msi::gemm_q8::layout::{pack_matrix_f16, KGROUP, NR};
use crate::msi::packed_weights::{PackedWeights, TensorKind, PAGE_ALIGN};
use crate::types::DecisionError;

/// The FP16 table: 24-byte entries from byte 80, in file order.
const FP16_TOC_OFFSET: usize = 80;
const FP16_TOC_ENTRY_BYTES: usize = 24;

/// What one pack run wrote.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PackSummary {
    pub tensors: usize,
    pub quantized: usize,
    pub bytes: u64,
}

#[derive(Debug, Clone, Copy)]
struct Planned {
    layer: i32,
    kind: TensorKind,
    rows: usize,
    cols: usize,
    dtype: u32,
    rel: u64,
}

fn fail(msg: impl Into<String>) -> DecisionError {
    DecisionError::CorruptModel(msg.into())
}

fn le_u32(buf: &[u8], off: usize) -> u32 {
    u32::from_le_bytes(buf[off..off + 4].try_into().expect("4 bytes"))
}

/// Reads the first page of the input and refuses a q8 file or a short file up front.
fn read_head(input: &Path) -> Result<Vec<u8>, DecisionError> {
    let mut file = File::open(input).map_err(|e| fail(format!("cannot open input {}: {e}", input.display())))?;
    let mut head = vec![0u8; PAGE_ALIGN];
    file.read_exact(&mut head).map_err(|_| fail("input is shorter than one header page"))?;
    if &head[0..8] == Q8_MAGIC {
        return Err(fail("input is already a q8 file"));
    }
    Ok(head)
}

/// Lays out every FP16 table entry in file order, each tensor on a 256-byte boundary.
fn plan(head: &[u8], count: usize) -> Result<(Vec<Planned>, u64), DecisionError> {
    if count > (PAGE_ALIGN - Q8_TOC_OFFSET) / Q8_TOC_ENTRY_BYTES {
        return Err(fail("too many tensors for the q8 table"));
    }
    let mut out = Vec::with_capacity(count);
    let mut rel = 0u64;
    for i in 0..count {
        let base = FP16_TOC_OFFSET + i * FP16_TOC_ENTRY_BYTES;
        let layer = le_u32(head, base) as i32;
        let kind = TensorKind::from_u32(le_u32(head, base + 4))?;
        let (rows, cols) = (le_u32(head, base + 8) as usize, le_u32(head, base + 12) as usize);
        let dtype = if is_quantized(kind) { DTYPE_Q8 } else { DTYPE_F16 };
        rel = rel.next_multiple_of(Q8_TENSOR_ALIGN as u64);
        out.push(Planned { layer, kind, rows, cols, dtype, rel });
        let bytes = tensor_bytes(dtype, rows, cols).ok_or_else(|| fail("tensor size overflow"))?;
        rel += bytes as u64;
    }
    Ok((out, rel))
}

fn sha256_file(path: &Path) -> Result<[u8; 32], DecisionError> {
    let mut file = File::open(path).map_err(|e| fail(format!("cannot read input: {e}")))?;
    let mut hasher = Sha256::new();
    let mut buf = vec![0u8; 1 << 20];
    loop {
        let n = file.read(&mut buf).map_err(|e| fail(format!("cannot read input: {e}")))?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(hasher.finalize().into())
}

fn header_page(head: &[u8], tensors: &[Planned], payload: u64, sha: &[u8; 32]) -> Vec<u8> {
    let mut page = vec![0u8; PAGE_ALIGN];
    page[0..8].copy_from_slice(Q8_MAGIC);
    page[8..12].copy_from_slice(&Q8_VERSION.to_le_bytes());
    page[12..16].copy_from_slice(&(NR as u32).to_le_bytes());
    page[16..20].copy_from_slice(&(KGROUP as u32).to_le_bytes());
    page[20..24].copy_from_slice(&(tensors.len() as u32).to_le_bytes());
    page[24..32].copy_from_slice(&payload.to_le_bytes());
    page[32..40].copy_from_slice(&(PAGE_ALIGN as u64 + payload).to_le_bytes());
    page[FP16_HEADER_COPY].copy_from_slice(&head[FP16_HEADER_SPAN]);
    page[SOURCE_SHA_SPAN].copy_from_slice(sha);
    for (i, t) in tensors.iter().enumerate() {
        let b = Q8_TOC_OFFSET + i * Q8_TOC_ENTRY_BYTES;
        page[b..b + 4].copy_from_slice(&t.layer.to_le_bytes());
        page[b + 4..b + 8].copy_from_slice(&(t.kind as u32).to_le_bytes());
        page[b + 8..b + 12].copy_from_slice(&(t.rows as u32).to_le_bytes());
        page[b + 12..b + 16].copy_from_slice(&(t.cols as u32).to_le_bytes());
        page[b + 16..b + 20].copy_from_slice(&t.dtype.to_le_bytes());
        page[b + 24..b + 32].copy_from_slice(&t.rel.to_le_bytes());
    }
    page
}

fn write_err(e: std::io::Error) -> DecisionError {
    DecisionError::Runtime(format!("write q8 file failed: {e}"))
}

fn write_payload(out: &mut impl Write, fp16: &PackedWeights, tensors: &[Planned]) -> Result<u64, DecisionError> {
    let mut at = 0u64;
    for t in tensors {
        let pad = (t.rel - at) as usize;
        out.write_all(&vec![0u8; pad]).map_err(write_err)?;
        at = t.rel;
        let (_, data) = fp16.tensor(t.layer, t.kind)?;
        if let Some(bad) = data.iter().position(|v| !v.is_finite()) {
            return Err(fail(format!("layer {} {:?} has a NaN or infinite weight at {bad}", t.layer, t.kind)));
        }
        let mut bytes = Vec::with_capacity(tensor_bytes(t.dtype, t.rows, t.cols).unwrap_or(0));
        if t.dtype == DTYPE_Q8 {
            let m = pack_matrix_f16(data, t.rows, t.cols);
            bytes.extend(m.panels.iter().map(|&c| c as u8));
            m.scales.iter().for_each(|s| bytes.extend_from_slice(&s.to_le_bytes()));
            m.colsums.iter().for_each(|s| bytes.extend_from_slice(&s.to_le_bytes()));
        } else {
            data.iter().for_each(|v| bytes.extend_from_slice(&v.to_bits().to_le_bytes()));
        }
        out.write_all(&bytes).map_err(write_err)?;
        at += bytes.len() as u64;
    }
    Ok(at)
}

fn temp_path(output: &Path) -> Result<PathBuf, DecisionError> {
    let name = output.file_name().ok_or_else(|| fail("output has no file name"))?.to_string_lossy();
    Ok(output.with_file_name(format!(".{name}.partial-{}", std::process::id())))
}

/// Packs `input` (FP16 `.glidem`) into `output` (`.glidem-q8`). Any failure removes the temp
/// file and leaves an existing `output` unchanged.
pub fn pack_q8_file(input: &Path, output: &Path) -> Result<PackSummary, DecisionError> {
    if input.canonicalize().ok().is_some_and(|i| output.canonicalize().ok() == Some(i)) {
        return Err(fail("input and output are the same file"));
    }
    let head = read_head(input)?;
    let fp16 = PackedWeights::open(input)?;
    let (tensors, payload) = plan(&head, fp16.header.num_tensors as usize)?;
    let sha = sha256_file(input)?;
    let page = header_page(&head, &tensors, payload, &sha);
    let tmp = temp_path(output)?;
    let result = (|| {
        let file = File::create(&tmp).map_err(write_err)?;
        let mut out = BufWriter::with_capacity(1 << 20, file);
        out.write_all(&page).map_err(write_err)?;
        let written = write_payload(&mut out, &fp16, &tensors)?;
        if written != payload {
            return Err(fail(format!("wrote {written} payload bytes, planned {payload}")));
        }
        let file = out.into_inner().map_err(|e| write_err(e.into_error()))?;
        file.sync_all().map_err(write_err)?;
        fs::rename(&tmp, output).map_err(write_err)
    })();
    if let Err(e) = result {
        let _ = fs::remove_file(&tmp);
        return Err(e);
    }
    let quantized = tensors.iter().filter(|t| t.dtype == DTYPE_Q8).count();
    Ok(PackSummary { tensors: tensors.len(), quantized, bytes: PAGE_ALIGN as u64 + payload })
}
