use std::collections::HashMap;
use std::fs::File;
use std::path::Path;

use half::f16;
use memmap2::Mmap;

use crate::types::DecisionError;

pub const PAGE_ALIGN: usize = 16384;

/// Parsed binary header from a `.glidem` packed weight file.
#[derive(Debug, Clone)]
pub struct MsiHeader {
    pub format_version: u32,
    pub dtype: u32,
    pub num_layers: u32,
    pub hidden_size: u32,
    pub num_heads: u32,
    pub intermediate_size: u32,
    pub vocab_size: u32,
    pub num_options: u32,
    pub global_attn_every_n: u32,
    pub local_attention: u32,
    pub norm_eps: f32,
    pub rope_theta: f32,
    pub payload_bytes: u64,
    pub total_file_bytes: u64,
    pub num_tensors: u32,
}

/// Tensor kind identifier inside the `.glidem` table of contents.
#[repr(u32)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TensorKind {
    TokEmb = 0,
    EmbNorm = 1,
    AttnNorm = 2,
    Wqkv = 3,
    Wo = 4,
    MlpNorm = 5,
    Wi = 6,
    MlpWo = 7,
    FinalNorm = 8,
    Readout = 9,
}

impl TensorKind {
    pub fn from_u32(v: u32) -> Result<Self, DecisionError> {
        match v {
            0 => Ok(Self::TokEmb),
            1 => Ok(Self::EmbNorm),
            2 => Ok(Self::AttnNorm),
            3 => Ok(Self::Wqkv),
            4 => Ok(Self::Wo),
            5 => Ok(Self::MlpNorm),
            6 => Ok(Self::Wi),
            7 => Ok(Self::MlpWo),
            8 => Ok(Self::FinalNorm),
            9 => Ok(Self::Readout),
            _ => Err(DecisionError::CorruptModel(format!("unknown tensor kind {v}"))),
        }
    }
}

/// One tensor entry in the `.glidem` header table of contents.
#[derive(Debug, Clone, Copy)]
pub struct TensorMeta {
    pub layer: i32,
    pub kind: TensorKind,
    pub rows: usize,
    pub cols: usize,
    pub rel_offset: usize,
}
const MAGIC: &[u8; 8] = b"GLIDEM01";
const TOC_OFFSET: usize = 80;
const TOC_ENTRY_BYTES: usize = 24;

/// Memory-mapped `.glidem` FP16 weight file with 16 KiB-aligned payload.
pub struct PackedWeights {
    mmap: Mmap,
    /// Where the `.glidem` image starts and ends in the map: the whole file, or an image
    /// embedded in a v3 `.glidem-q8` (16 KiB aligned).
    base: usize,
    end: usize,
    pub header: MsiHeader,
    tensors: HashMap<(i32, TensorKind), TensorMeta>,
}

fn read_u32(buf: &[u8], off: usize) -> u32 {
    u32::from_le_bytes(buf[off..off + 4].try_into().unwrap())
}

fn read_i32(buf: &[u8], off: usize) -> i32 {
    i32::from_le_bytes(buf[off..off + 4].try_into().unwrap())
}

fn read_u64(buf: &[u8], off: usize) -> u64 {
    u64::from_le_bytes(buf[off..off + 8].try_into().unwrap())
}

fn read_f32(buf: &[u8], off: usize) -> f32 {
    f32::from_le_bytes(buf[off..off + 4].try_into().unwrap())
}

impl PackedWeights {
    /// Open and memory-map a `.glidem` file, validating header and TOC bounds.
    pub fn open(path: &Path) -> Result<Self, DecisionError> {
        Self::open_image(path, None)
    }

    /// Opens the `.glidem` image that starts at byte `base` of `path` and is `len` bytes long
    /// (the image a v3 `.glidem-q8` carries). `base` must be 16 KiB aligned.
    pub fn open_embedded(path: &Path, base: usize, len: usize) -> Result<Self, DecisionError> {
        Self::open_image(path, Some((base, len)))
    }

    fn open_image(path: &Path, part: Option<(usize, usize)>) -> Result<Self, DecisionError> {
        if !path.is_file() {
            return Err(DecisionError::MissingModel(format!(
                "packed weights not found: {}",
                path.display()
            )));
        }
        let file = File::open(path)
            .map_err(|e| DecisionError::Runtime(format!("open weights failed: {e}")))?;
        let mmap = unsafe {
            Mmap::map(&file)
                .map_err(|e| DecisionError::Runtime(format!("mmap weights failed: {e}")))?
        };
        let (base, end) = match part {
            None => (0, mmap.len()),
            Some((b, l)) => (b, b.checked_add(l).filter(|&e| e <= mmap.len() && b % PAGE_ALIGN == 0).ok_or_else(|| {
                DecisionError::CorruptModel("embedded weights image is outside the file or misaligned".to_string())
            })?),
        };
        let img: &[u8] = &mmap[base..end];
        let mmap_len = img.len();
        if mmap_len < PAGE_ALIGN || &img[0..8] != MAGIC {
            return Err(DecisionError::CorruptModel(
                "invalid .glidem magic or truncated header".to_string(),
            ));
        }

        let header = MsiHeader {
            format_version: read_u32(img, 8),
            dtype: read_u32(img, 12),
            num_layers: read_u32(img, 16),
            hidden_size: read_u32(img, 20),
            num_heads: read_u32(img, 24),
            intermediate_size: read_u32(img, 28),
            vocab_size: read_u32(img, 32),
            num_options: read_u32(img, 36),
            global_attn_every_n: read_u32(img, 40),
            local_attention: read_u32(img, 44),
            norm_eps: read_f32(img, 48),
            rope_theta: read_f32(img, 52),
            payload_bytes: read_u64(img, 56),
            total_file_bytes: read_u64(img, 64),
            num_tensors: read_u32(img, 72),
        };
        if header.format_version != 1 || header.dtype != 1 {
            return Err(DecisionError::CorruptModel(format!(
                "unsupported format={} dtype={}",
                header.format_version, header.dtype
            )));
        }
        if mmap_len < header.total_file_bytes as usize {
            return Err(DecisionError::CorruptModel(
                "packed weights file shorter than header total_file_bytes".to_string(),
            ));
        }
        let max_entries = (PAGE_ALIGN - TOC_OFFSET) / TOC_ENTRY_BYTES;
        if header.num_tensors as usize > max_entries {
            return Err(DecisionError::CorruptModel(
                "tensor count exceeds header TOC capacity".to_string(),
            ));
        }

        let mut tensors = HashMap::with_capacity(header.num_tensors as usize);
        for idx in 0..header.num_tensors as usize {
            let base = TOC_OFFSET + idx * TOC_ENTRY_BYTES;
            let layer = read_i32(img, base);
            let kind = TensorKind::from_u32(read_u32(img, base + 4))?;
            let rows = read_u32(img, base + 8) as usize;
            let cols = read_u32(img, base + 12) as usize;
            let rel_offset = read_u64(img, base + 16) as usize;
            let byte_len = rows
                .checked_mul(cols)
                .and_then(|n| n.checked_mul(2))
                .ok_or_else(|| DecisionError::CorruptModel("tensor size overflow".to_string()))?;
            let abs_end = PAGE_ALIGN + rel_offset + byte_len;
            if abs_end > mmap_len {
                return Err(DecisionError::CorruptModel(
                    "tensor extends past end of file".to_string(),
                ));
            }
            tensors.insert(
                (layer, kind),
                TensorMeta {
                    layer,
                    kind,
                    rows,
                    cols,
                    rel_offset,
                },
            );
        }

        Ok(Self {
            mmap,
            base,
            end,
            header,
            tensors,
        })
    }

    /// Pointer and 16 KiB-aligned byte length of the payload region (starts at `PAGE_ALIGN`).
    pub fn payload_ptr_and_len(&self) -> (*const u8, usize) {
        let ptr = unsafe { self.mmap.as_ptr().add(self.base + PAGE_ALIGN) };
        let len = self.header.payload_bytes as usize;
        (ptr, len)
    }

    /// The whole mapped file, for hashing and for reading the table of contents in file order.
    pub fn raw_bytes(&self) -> &[u8] {
        &self.mmap[self.base..self.end]
    }

    /// Byte offset of a tensor relative to the start of the payload region (`PAGE_ALIGN`).
    pub fn tensor_offset(&self, layer: i32, kind: TensorKind) -> Result<usize, DecisionError> {
        let meta = self.tensors.get(&(layer, kind)).copied().ok_or_else(|| {
            DecisionError::CorruptModel(format!("missing tensor layer={layer} kind={kind:?}"))
        })?;
        Ok(meta.rel_offset)
    }

    /// Get tensor metadata and FP16 slice from the memory-mapped payload.
    pub fn tensor(&self, layer: i32, kind: TensorKind) -> Result<(TensorMeta, &[f16]), DecisionError> {
        let meta = self.tensors.get(&(layer, kind)).copied().ok_or_else(|| {
            DecisionError::CorruptModel(format!("missing tensor layer={layer} kind={kind:?}"))
        })?;
        let start = PAGE_ALIGN + meta.rel_offset;
        let elems = meta.rows * meta.cols;
        let bytes = &self.mmap[self.base + start..self.base + start + elems * 2];
        // Safe: 256-byte aligned within PAGE_ALIGN-aligned mmap, f16 is 2-byte aligned.
        let (prefix, slice, suffix) = unsafe { bytes.align_to::<f16>() };
        if !prefix.is_empty() || !suffix.is_empty() || slice.len() != elems {
            return Err(DecisionError::CorruptModel(
                "unaligned FP16 tensor slice".to_string(),
            ));
        }
        Ok((meta, slice))
    }

    /// Convert a tensor's FP16 weights to `Vec<f32>`.
    pub fn tensor_f32(&self, layer: i32, kind: TensorKind) -> Result<(TensorMeta, Vec<f32>), DecisionError> {
        let (meta, slice) = self.tensor(layer, kind)?;
        let out: Vec<f32> = slice.iter().map(|v| v.to_f32()).collect();
        Ok((meta, out))
    }
}
