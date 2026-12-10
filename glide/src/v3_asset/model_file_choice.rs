//! Which GLiDE weights file the loader opens for a model folder. A self-contained version 3
//! `glide-0.4b-fp16.glidem-q8` needs no other weights file; a version 2 q8 file needs the FP16
//! `glide-0.4b-fp16.glidem` next to it. Every check here only reads: no file is ever changed.

use std::fs::File;
use std::io::Read;
use std::path::{Path, PathBuf};

use crate::msi::gemm_q8::kernel_choice::q8_forced_off;
use crate::msi::q8_cpu::q8_weights::{HEADER_BYTES, MAGIC, MAGIC_V1, VERSION, VERSION_SELF_CONTAINED};
use crate::types::{DecisionError, ExecutionProvider};

/// The FP16 weights file name inside a model folder.
pub const FP16_FILE: &str = "glide-0.4b-fp16.glidem";
/// The q8 weights file name inside a model folder (version 2 or 3).
pub const Q8_FILE: &str = "glide-0.4b-fp16.glidem-q8";

/// The weights the loader will open for a folder.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModelFileChoice {
    /// The version 3 q8 file alone.
    Q8SelfContained,
    /// The FP16 file (with a version 2 q8 file next to it when one is there).
    Fp16,
}

/// True when the session for `ep` may load q8 weights, the same rule as `MsiSession::open`:
/// Metal (Apple silicon only) picks by the files alone; the CPU uses q8 unless `LEKO_GLIDE_Q8=off`.
pub fn q8_allowed_for(ep: ExecutionProvider) -> bool {
    ep.uses_metal() || !q8_forced_off()
}

fn u32_le(b: &[u8]) -> u32 {
    u32::from_le_bytes(b[..4].try_into().expect("4 bytes"))
}

fn u64_le(b: &[u8]) -> u64 {
    u64::from_le_bytes(b[..8].try_into().expect("8 bytes"))
}

/// Reads only the fixed q8 header and returns its format version (2 or 3). The magic, the
/// version and the stored total length (which must equal the file size) are checked; any other
/// problem is found later by the full loader. Errors name the file and the reason.
pub fn q8_file_version(path: &Path) -> Result<u32, DecisionError> {
    let broken = |why: String| DecisionError::CorruptModel(format!("q8 model file {} {why}", path.display()));
    let mut file = File::open(path).map_err(|e| broken(format!("cannot be opened: {e}")))?;
    let len = file.metadata().map_err(|e| broken(format!("cannot be read: {e}")))?.len();
    if len == 0 {
        return Err(broken("is empty".to_string()));
    }
    let mut head = [0u8; HEADER_BYTES];
    if len < HEADER_BYTES as u64 || file.read_exact(&mut head).is_err() {
        return Err(broken(format!("is cut short: {len} bytes is less than its {HEADER_BYTES} byte header")));
    }
    if &head[0..8] == MAGIC_V1 {
        return Err(broken("is format v1; re-run pack-q8".to_string()));
    }
    if &head[0..8] != MAGIC {
        return Err(broken("has a wrong magic (not a GLIDEQ82 file)".to_string()));
    }
    let version = u32_le(&head[8..]);
    if version != VERSION && version != VERSION_SELF_CONTAINED {
        return Err(broken(format!("has an unknown format version {version} (this build reads 2 and 3)")));
    }
    let total = u64_le(&head[32..]);
    if total != len {
        return Err(broken(format!("has a stored length of {total} bytes but the file is {len} bytes (cut short or changed)")));
    }
    Ok(version)
}

fn needs_fp16(dir: &Path, why: &str) -> DecisionError {
    DecisionError::MissingModel(format!(
        "{why}, so it needs {FP16_FILE}: missing model asset: {}",
        dir.join(FP16_FILE).display()
    ))
}

/// Decides which weights the loader opens for `dir`. When both files are there and the v3 file
/// is usable it wins; a broken or version 2 q8 file next to the FP16 file leaves the FP16 path
/// as it was. With no FP16 file, a version 2 file, a broken file or q8 turned off is an error.
pub fn choose_model_file(dir: &Path, q8_allowed: bool) -> Result<ModelFileChoice, DecisionError> {
    let (fp16, q8) = (dir.join(FP16_FILE), dir.join(Q8_FILE));
    let has_fp16 = std::fs::metadata(&fp16).is_ok();
    let has_q8 = std::fs::symlink_metadata(&q8).is_ok();
    if !has_q8 {
        if has_fp16 {
            return Ok(ModelFileChoice::Fp16);
        }
        return Err(DecisionError::MissingModel(format!(
            "no GLiDE model file in {}: it needs {Q8_FILE} (version 3) or {FP16_FILE}",
            dir.display()
        )));
    }
    let version = q8_file_version(&q8);
    if has_fp16 {
        return Ok(match version {
            Ok(v) if v == VERSION_SELF_CONTAINED && q8_allowed => ModelFileChoice::Q8SelfContained,
            _ => ModelFileChoice::Fp16,
        });
    }
    if version? == VERSION {
        return Err(needs_fp16(dir, &format!("{} is a version 2 q8 file", q8.display())));
    }
    if !q8_allowed {
        return Err(needs_fp16(
            dir,
            "q8 weights are turned off here (LEKO_GLIDE_Q8=off on the CPU, or Metal without Apple silicon)",
        ));
    }
    Ok(ModelFileChoice::Q8SelfContained)
}

/// The file the loader will open for `dir` on `ep`, for the warm-up read: the v3 q8 file when
/// it is usable, otherwise the FP16 file (which may be missing; callers check before reading).
pub fn model_file_to_open(dir: &Path, ep: ExecutionProvider) -> PathBuf {
    match choose_model_file(dir, q8_allowed_for(ep)) {
        Ok(ModelFileChoice::Q8SelfContained) => dir.join(Q8_FILE),
        _ => dir.join(FP16_FILE),
    }
}
