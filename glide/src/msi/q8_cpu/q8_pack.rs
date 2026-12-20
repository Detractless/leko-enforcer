//! The v2 packer: FP16 `.glidem` plus the statistics file in, `.glidem-q8` out. SmoothQuant
//! factors are folded into the weights and norms in f32 (IEEE mul, div and round only), then each
//! 64-K block is quantized. Output is deterministic and independent of the thread count.

use std::fs::{self, OpenOptions};
use std::path::{Path, PathBuf};

use half::f16;
use memmap2::MmapMut;
use rayon::prelude::*;

use super::q8_weights::{
    bad, entry_bytes, expected, fp16_header_copy, fp16_tensor_sha, fp16_toc, hex, is_matrix, is_small, sha256, Dims, Header, TocEntry, DTYPE_Q8_B64,
    FIRST_SMOOTHED_QKV_LAYER, HEADER_BYTES, MAGIC, SMOOTH_MASK, TOC_ENTRY_BYTES, VERSION,
};
use super::q8_container::{encode_ext, image_sha, plan_image, write_image, Ext, ImagePlan, VERSION_SELF_CONTAINED};
use super::{mat_index, SmoothStats};
use crate::msi::gemm_q8::layout::{align256, pack_panel, q8b_sections, quantize_block, KBLOCK, NR};
use crate::msi::packed_weights::{PackedWeights, TensorKind, PAGE_ALIGN};
use crate::types::DecisionError;

/// What one pack run wrote.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PackSummary {
    pub tensors: usize,
    pub quantized: usize,
    pub bytes: u64,
    pub sha256: String,
    pub fp16_sha256: String,
    pub stats_sha256: String,
}

/// Where everything goes: the table with offsets, `payload_off` and the file length.
pub struct Plan {
    pub toc: Vec<TocEntry>,
    pub payload_off: usize,
    pub total: usize,
}

pub fn plan(d: &Dims) -> Result<Plan, DecisionError> {
    let list = expected(d);
    let payload_off = (HEADER_BYTES + TOC_ENTRY_BYTES * list.len()).next_multiple_of(PAGE_ALIGN);
    let (mut toc, mut rel) = (Vec::with_capacity(list.len()), 0usize);
    for spec in list {
        let size = entry_bytes(spec.dtype, spec.rows, spec.cols).ok_or_else(|| bad("tensor shape needs rows % 16 == 0 and cols % 64 == 0"))?;
        toc.push(TocEntry { spec, rel });
        rel += align256(size);
    }
    Ok(Plan { toc, payload_off, total: payload_off + rel })
}

pub fn encode_header(h: &Header, count: usize, payload_off: usize, total: usize) -> [u8; HEADER_BYTES] {
    let mut b = [0u8; HEADER_BYTES];
    b[0..8].copy_from_slice(MAGIC);
    b[8..12].copy_from_slice(&VERSION.to_le_bytes());
    b[12..16].copy_from_slice(&16u32.to_le_bytes());
    b[16..20].copy_from_slice(&4u32.to_le_bytes());
    b[20..24].copy_from_slice(&(count as u32).to_le_bytes());
    b[24..32].copy_from_slice(&(payload_off as u64).to_le_bytes());
    b[32..40].copy_from_slice(&(total as u64).to_le_bytes());
    b[40..112].copy_from_slice(&h.fp16_header);
    b[112..144].copy_from_slice(&h.fp16_sha);
    b[144..148].copy_from_slice(&64u32.to_le_bytes());
    b[148..152].copy_from_slice(&h.alpha.to_le_bytes());
    b[152..156].copy_from_slice(&SMOOTH_MASK.to_le_bytes());
    b[156..160].copy_from_slice(&FIRST_SMOOTHED_QKV_LAYER.to_le_bytes());
    b[160..192].copy_from_slice(&h.stats_sha);
    b[192..224].copy_from_slice(&h.small_sha);
    b[224..256].copy_from_slice(&h.tensor_sha);
    b
}

pub fn encode_toc(toc: &[TocEntry]) -> Vec<u8> {
    let mut b = Vec::with_capacity(toc.len() * TOC_ENTRY_BYTES);
    for e in toc {
        b.extend_from_slice(&e.spec.layer.to_le_bytes());
        b.extend_from_slice(&(e.spec.kind as u32).to_le_bytes());
        b.extend_from_slice(&(e.spec.rows as u32).to_le_bytes());
        b.extend_from_slice(&(e.spec.cols as u32).to_le_bytes());
        b.extend_from_slice(&e.spec.dtype.to_le_bytes());
        b.extend_from_slice(&0u32.to_le_bytes());
        b.extend_from_slice(&(e.rel as u64).to_le_bytes());
    }
    b
}

/// The factors folded into one matrix: input channels by `s_in`, and rows `rows_from..` by `1 / s_rows`.
struct Fold<'a> {
    s_in: &'a [f32],
    rows_from: usize,
    s_rows: &'a [f32],
}

fn cast_mut<T>(b: &mut [u8], count: usize) -> &mut [T] {
    assert!(b.as_ptr() as usize % std::mem::align_of::<T>() == 0 && count * std::mem::size_of::<T>() <= b.len());
    // SAFETY: aligned, in bounds, and i8/f32/i32 accept any bit pattern.
    unsafe { std::slice::from_raw_parts_mut(b.as_mut_ptr().cast::<T>(), count) }
}

/// Folds, quantizes and packs one `n` by `k` matrix into `out` (its sections, zeroed).
fn pack_matrix(w: &[f16], n: usize, k: usize, f: &Fold, out: &mut [u8]) {
    let s = q8b_sections(n, k).expect("plan checked the shape");
    let nb = k / KBLOCK;
    let (code_part, rest) = out.split_at_mut(s.scales.start);
    let (scale_part, col_part) = rest.split_at_mut(s.colsums.start - s.scales.start);
    let (codes, scales, cols) = (cast_mut::<i8>(code_part, n * k), cast_mut::<f32>(scale_part, n * nb), cast_mut::<i32>(col_part, n * nb));
    let panels = codes.par_chunks_mut(NR * k).zip(scales.par_chunks_mut(NR * nb)).zip(cols.par_chunks_mut(NR * nb));
    panels.enumerate().for_each(|(p, ((pc, ps), pcs))| {
        let (mut rows, mut x) = (vec![0i8; NR * k], vec![0f32; k]);
        for j in 0..NR {
            let r = p * NR + j;
            let post = (r >= f.rows_from).then(|| 1.0f32 / f.s_rows[r - f.rows_from]);
            for (c, (v, o)) in w[r * k..(r + 1) * k].iter().zip(&mut x).enumerate() {
                let mut t = v.to_f32() * f.s_in[c];
                if let Some(m) = post {
                    t *= m;
                }
                *o = t;
            }
            for b in 0..nb {
                let blk = j * k + b * KBLOCK;
                ps[b * NR + j] = quantize_block(&x[b * KBLOCK..(b + 1) * KBLOCK], &mut rows[blk..blk + KBLOCK]);
            }
        }
        pack_panel(&rows, k, pc, pcs);
    });
}

/// Writes every tensor of the plan into `payload`.
fn pack_payload(w: &PackedWeights, d: &Dims, st: &SmoothStats, p: &Plan, payload: &mut [u8]) -> Result<(), DecisionError> {
    for e in &p.toc {
        let sp = e.spec;
        let size = e.bytes().ok_or_else(|| bad("bad tensor shape"))?;
        let out = &mut payload[e.rel..e.rel + size];
        let (meta, data) = w.tensor(sp.layer, sp.kind)?;
        let same = if is_matrix(sp.kind) { (meta.rows, meta.cols) == (sp.rows, sp.cols) } else { meta.rows * meta.cols == sp.rows * sp.cols };
        if !same {
            return Err(bad(format!("FP16 tensor layer {} {:?} has shape {}x{}", sp.layer, sp.kind, meta.rows, meta.cols)));
        }
        let l = sp.layer as usize;
        if is_matrix(sp.kind) {
            debug_assert_eq!(sp.dtype, DTYPE_Q8_B64);
            let s = |kind| st.s(d, l, mat_index(kind));
            let (s_in, rows_from, s_rows) = match sp.kind {
                TensorKind::Wqkv => (s(TensorKind::Wqkv), 2 * d.hidden, s(TensorKind::Wo)),
                TensorKind::Wi => (s(TensorKind::Wi), d.inter, s(TensorKind::MlpWo)),
                kind => (s(kind), usize::MAX, &[][..]),
            };
            pack_matrix(data, sp.rows, sp.cols, &Fold { s_in, rows_from, s_rows }, out);
        } else {
            let s_in = st.s(d, l, if sp.kind == TensorKind::AttnNorm { 0 } else { 2 });
            for ((o, v), s) in cast_mut::<f32>(out, sp.cols).iter_mut().zip(data).zip(s_in) {
                *o = v.to_f32() / s;
            }
        }
    }
    Ok(())
}

/// The v3 extras: the image plan and where it starts (the first page after the q8 tensors).
fn image_at(raw: &[u8], plan: &Plan) -> Result<(ImagePlan, usize), DecisionError> {
    Ok((plan_image(raw)?, plan.total.next_multiple_of(PAGE_ALIGN)))
}

fn pack_to(input: &Path, tmp: &Path, stats_path: &Path, self_contained: bool) -> Result<PackSummary, DecisionError> {
    let fp16 = PackedWeights::open(input)?;
    let (raw, hd) = (fp16.raw_bytes(), &fp16.header);
    let d = Dims { layers: hd.num_layers as usize, hidden: hd.hidden_size as usize, inter: hd.intermediate_size as usize };
    let stats_bytes = fs::read(stats_path).map_err(|e| DecisionError::Runtime(format!("read stats {} failed: {e}", stats_path.display())))?;
    let stats_sha = sha256([stats_bytes.as_slice()]);
    let plan = plan(&d)?;
    let image = self_contained.then(|| image_at(raw, &plan)).transpose()?;
    let file_len = image.as_ref().map_or(plan.total, |(p, at)| at + p.len);
    let (fp16_sha, packed) = rayon::join(
        || sha256([raw]),
        || -> Result<_, DecisionError> {
            let toc = fp16_toc(raw)?;
            let (tensor_sha, small_sha) = (fp16_tensor_sha(raw, &toc, |_| true), fp16_tensor_sha(raw, &toc, is_small));
            let stats = SmoothStats::decode(&stats_bytes, &d, &tensor_sha)?;
            let file = OpenOptions::new().read(true).write(true).create(true).truncate(true).open(tmp);
            let file = file.map_err(|e| DecisionError::Runtime(format!("create {} failed: {e}", tmp.display())))?;
            file.set_len(file_len as u64).map_err(|e| DecisionError::Runtime(format!("size output failed: {e}")))?;
            // SAFETY: this process created the file and is its only writer.
            let mut map = unsafe { MmapMut::map_mut(&file) }.map_err(|e| DecisionError::Runtime(format!("mmap output failed: {e}")))?;
            pack_payload(&fp16, &d, &stats, &plan, &mut map[plan.payload_off..])?;
            Ok((map, stats.alpha, tensor_sha, small_sha))
        },
    );
    let (mut map, alpha, tensor_sha, small_sha) = packed?;
    let header = Header { fp16_header: fp16_header_copy(raw)?, fp16_sha, alpha, stats_sha, small_sha, tensor_sha };
    map[..HEADER_BYTES].copy_from_slice(&encode_header(&header, plan.toc.len(), plan.payload_off, file_len));
    let toc = encode_toc(&plan.toc);
    map[HEADER_BYTES..HEADER_BYTES + toc.len()].copy_from_slice(&toc);
    if let Some((img, at)) = &image {
        map[8..12].copy_from_slice(&VERSION_SELF_CONTAINED.to_le_bytes());
        write_image(raw, img, &mut map[*at..*at + img.len]);
        let ext = Ext { off: *at, len: img.len, sha: image_sha(&map, &Ext { off: *at, len: img.len, sha: [0; 32] }) };
        let slot = HEADER_BYTES + toc.len();
        map[slot..slot + 64].copy_from_slice(&encode_ext(&ext));
    }
    map.flush().map_err(|e| DecisionError::Runtime(format!("flush output failed: {e}")))?;
    let quantized = plan.toc.iter().filter(|e| is_matrix(e.spec.kind)).count();
    Ok(PackSummary { tensors: plan.toc.len(), quantized, bytes: file_len as u64, sha256: hex(&sha256([&map[..]])), fp16_sha256: hex(&fp16_sha), stats_sha256: hex(&stats_sha) })
}

/// Packs a v2 file: `input` (FP16) to `output` using the statistics file `stats_path`.
pub fn pack_q8_file(input: &Path, output: &Path, stats_path: &Path) -> Result<PackSummary, DecisionError> {
    pack_q8_file_with(input, output, stats_path, false)
}

/// Like `pack_q8_file`; with `self_contained` the file is v3 and also carries the FP16 tensors the
/// q8 path reads. Writes `<output>.tmp-<pid>` in the same folder and renames it; the temp file is
/// removed on any error.
pub fn pack_q8_file_with(input: &Path, output: &Path, stats_path: &Path, self_contained: bool) -> Result<PackSummary, DecisionError> {
    let same = |a: &Path, b: &Path| matches!((a.canonicalize(), b.canonicalize()), (Ok(x), Ok(y)) if x == y);
    if same(input, output) {
        return Err(DecisionError::Runtime("pack-q8 input and output are the same file".into()));
    }
    let tmp = PathBuf::from(format!("{}.tmp-{}", output.display(), std::process::id()));
    let result = pack_to(input, &tmp, stats_path, self_contained)
        .and_then(|s| fs::rename(&tmp, output).map(|()| s).map_err(|e| DecisionError::Runtime(format!("rename output failed: {e}"))));
    if result.is_err() {
        let _ = fs::remove_file(&tmp);
    }
    result
}

/// Patches the 28 `Wi` tensors in an existing v2/v3 `.glidem-q8` file in-place using captured
/// smoothed `Wi` Grams (`B=128, damp=0.01`), returning the new full-file SHA-256 hex digest.
pub fn patch_wi_gptq_file(
    fp16_path: &Path,
    q8_path: &Path,
    stats_path: &Path,
    grams: &super::wi_gptq::WiGrams,
) -> Result<(String, f64, f64), DecisionError> {
    let fp16 = PackedWeights::open(fp16_path)?;
    let (raw, hd) = (fp16.raw_bytes(), &fp16.header);
    let d = Dims { layers: hd.num_layers as usize, hidden: hd.hidden_size as usize, inter: hd.intermediate_size as usize };
    if grams.layers != d.layers || grams.k != d.hidden {
        return Err(bad(format!("Wi Gram dimensions mismatch: got {}x{}, expected {}x{}", grams.layers, grams.k, d.layers, d.hidden)));
    }
    let stats_bytes = fs::read(stats_path).map_err(|e| DecisionError::Runtime(format!("read stats {} failed: {e}", stats_path.display())))?;
    let toc = fp16_toc(raw)?;
    let tensor_sha = fp16_tensor_sha(raw, &toc, |_| true);
    let stats = SmoothStats::decode(&stats_bytes, &d, &tensor_sha)?;
    let p = plan(&d)?;

    let file = OpenOptions::new().read(true).write(true).open(q8_path)
        .map_err(|e| DecisionError::Runtime(format!("open {} failed: {e}", q8_path.display())))?;
    // SAFETY: exclusive writer in this process.
    let mut map = unsafe { MmapMut::map_mut(&file) }.map_err(|e| DecisionError::Runtime(format!("mmap {} failed: {e}", q8_path.display())))?;
    let (mut hinv_s, mut solve_s) = (0.0f64, 0.0f64);
    for e in &p.toc {
        if e.spec.kind != TensorKind::Wi {
            continue;
        }
        let l = e.spec.layer as usize;
        let size = e.bytes().ok_or_else(|| bad("bad Wi tensor shape"))?;
        let (_meta, data) = fp16.tensor(e.spec.layer, TensorKind::Wi)?;
        let s_in = stats.s(&d, l, mat_index(TensorKind::Wi));
        let s_rows = stats.s(&d, l, mat_index(TensorKind::MlpWo));
        let t0 = std::time::Instant::now();
        let gram_sq = grams.expand_layer(l)?;
        hinv_s += t0.elapsed().as_secs_f64();
        let t1 = std::time::Instant::now();
        let dst = &mut map[p.payload_off + e.rel..p.payload_off + e.rel + size];
        dst.fill(0);
        super::wi_gptq::solve_and_pack_wi(
            data,
            e.spec.rows,
            e.spec.cols,
            s_in,
            d.inter,
            s_rows,
            &gram_sq,
            super::wi_gptq::DEFAULT_BLOCK,
            super::wi_gptq::DEFAULT_DAMP,
            dst,
        )?;
        solve_s += t1.elapsed().as_secs_f64();
    }
    map.flush().map_err(|e| DecisionError::Runtime(format!("flush {} failed: {e}", q8_path.display())))?;
    Ok((hex(&sha256([&map[..]])), hinv_s, solve_s))
}

/// A whole zeroed v2 file image for tests: header, table and zero payload.
pub fn encode_for_test(d: &Dims, h: &Header) -> Result<Vec<u8>, DecisionError> {
    let p = plan(d)?;
    let mut img = vec![0u8; p.total];
    img[..HEADER_BYTES].copy_from_slice(&encode_header(h, p.toc.len(), p.payload_off, p.total));
    let toc = encode_toc(&p.toc);
    img[HEADER_BYTES..HEADER_BYTES + toc.len()].copy_from_slice(&toc);
    Ok(img)
}
