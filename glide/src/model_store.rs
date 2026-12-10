use std::fs::File;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::thread;

use sha2::{Digest, Sha256};

use crate::types::{DecisionConfig, DecisionError, ExecutionProvider, ModelManifest, ModelVariant};
use crate::v3_asset::{choose_model_file, q8_allowed_for, ModelFileChoice, FP16_FILE, Q8_FILE};

const WARM_BUF_BYTES: usize = 1 << 20;

#[cfg(target_os = "macos")]
extern "C" {
    fn proc_pid_rusage(pid: i32, flavor: i32, buffer: *mut u8) -> i32;
}

/// Measure current process physical footprint in bytes (`ri_phys_footprint` on macOS).
pub fn process_phys_footprint_bytes() -> u64 {
    #[cfg(target_os = "macos")]
    {
        let mut buf = [0u8; 296];
        let rc = unsafe { proc_pid_rusage(std::process::id() as i32, 4, buf.as_mut_ptr()) };
        if rc == 0 {
            if let Ok(bytes) = buf[72..80].try_into() {
                return u64::from_ne_bytes(bytes);
            }
        }
        0
    }
    #[cfg(target_os = "linux")]
    {
        if let Ok(status) = std::fs::read_to_string("/proc/self/status") {
            for line in status.lines() {
                if let Some(rest) = line.strip_prefix("VmRSS:") {
                    let kb: u64 = rest
                        .split_whitespace()
                        .next()
                        .and_then(|s| s.parse().ok())
                        .unwrap_or(0);
                    return kb * 1024;
                }
            }
        }
        0
    }
    #[cfg(not(any(target_os = "macos", target_os = "linux")))]
    {
        0
    }
}

/// Resolve permanent local GLiDE model directory via override, env var, or OS default (`glide-0.4b-msi`).
pub fn resolve_model_dir(explicit: Option<&Path>) -> Result<PathBuf, DecisionError> {
    if let Some(p) = explicit {
        return Ok(p.to_path_buf());
    }
    for var in ["LEKO_GLIDE_MSI_DIR", "LEKO_GLIDE_ONNX_DIR"] {
        if let Ok(env_dir) = std::env::var(var) {
            let trimmed = env_dir.trim();
            if !trimmed.is_empty() {
                return Ok(PathBuf::from(trimmed));
            }
        }
    }
    #[cfg(target_os = "macos")]
    {
        let home = std::env::var("HOME")
            .map_err(|_| DecisionError::MissingModel("HOME is not set".to_string()))?;
        let msi = PathBuf::from(&home).join("Library/Application Support/Leko/models/glide-0.4b-msi");
        if msi.is_dir() {
            return Ok(msi);
        }
        Ok(PathBuf::from(home).join("Library/Application Support/Leko/models/glide-0.4b-onnx"))
    }
    #[cfg(target_os = "windows")]
    {
        let local = std::env::var("LOCALAPPDATA")
            .or_else(|_| std::env::var("USERPROFILE").map(|h| format!("{h}\\AppData\\Local")))
            .map_err(|_| DecisionError::MissingModel("LOCALAPPDATA is not set".to_string()))?;
        let msi = PathBuf::from(&local).join("Leko\\models\\glide-0.4b-msi");
        if msi.is_dir() {
            return Ok(msi);
        }
        Ok(PathBuf::from(local).join("Leko\\models\\glide-0.4b-onnx"))
    }
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    {
        if let Ok(xdg) = std::env::var("XDG_DATA_HOME") {
            if !xdg.trim().is_empty() {
                let msi = PathBuf::from(&xdg).join("leko/models/glide-0.4b-msi");
                if msi.is_dir() {
                    return Ok(msi);
                }
                return Ok(PathBuf::from(xdg).join("leko/models/glide-0.4b-onnx"));
            }
        }
        let home = std::env::var("HOME")
            .map_err(|_| DecisionError::MissingModel("HOME is not set".to_string()))?;
        let msi = PathBuf::from(&home).join(".local/share/leko/models/glide-0.4b-msi");
        if msi.is_dir() {
            return Ok(msi);
        }
        Ok(PathBuf::from(home).join(".local/share/leko/models/glide-0.4b-onnx"))
    }
}

/// Compute lowercase hex SHA-256 of a file using a 1 MiB streaming buffer.
pub fn sha256_file(path: &Path) -> Result<String, DecisionError> {
    let mut file = File::open(path).map_err(|e| {
        DecisionError::MissingModel(format!("failed to open {}: {e}", path.display()))
    })?;
    let mut hasher = Sha256::new();
    let mut buf = vec![0u8; WARM_BUF_BYTES];
    loop {
        let n = file.read(&mut buf).map_err(|e| {
            DecisionError::CorruptModel(format!("failed to read {}: {e}", path.display()))
        })?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(format!("{:x}", hasher.finalize()))
}

/// Stream a model file sequentially through a 1 MiB buffer on a background thread to warm OS page cache.
pub fn warm_model_file(path: PathBuf) -> thread::JoinHandle<Result<u64, DecisionError>> {
    thread::spawn(move || {
        let mut file = File::open(&path).map_err(|e| {
            DecisionError::MissingModel(format!("page-cache warm failed on {}: {e}", path.display()))
        })?;
        let mut buf = vec![0u8; WARM_BUF_BYTES];
        let mut total = 0u64;
        loop {
            let n = file.read(&mut buf).map_err(|e| {
                DecisionError::Runtime(format!("page-cache read error on {}: {e}", path.display()))
            })?;
            if n == 0 {
                break;
            }
            total += n as u64;
        }
        Ok(total)
    })
}

fn verify_file_entry(
    dir: &Path,
    filename: &str,
    manifest: &ModelManifest,
    verify_sha: bool,
) -> Result<PathBuf, DecisionError> {
    let path = dir.join(filename);
    let meta = std::fs::metadata(&path).map_err(|_| {
        DecisionError::MissingModel(format!("missing model asset: {}", path.display()))
    })?;
    if meta.len() == 0 {
        return Err(DecisionError::CorruptModel(format!(
            "empty model asset: {}",
            path.display()
        )));
    }
    let entry = manifest.files.get(filename).ok_or_else(|| {
        DecisionError::CorruptModel(format!("manifest.json missing entry for {filename}"))
    })?;
    if meta.len() != entry.bytes {
        return Err(DecisionError::CorruptModel(format!(
            "size mismatch for {filename}: expected {}, got {}",
            entry.bytes,
            meta.len()
        )));
    }
    if verify_sha {
        let actual = sha256_file(&path)?;
        if actual != entry.sha256 {
            return Err(DecisionError::CorruptModel(format!(
                "sha256 mismatch for {filename}"
            )));
        }
    }
    Ok(path)
}

fn select_onnx_filename(
    manifest: &ModelManifest,
    override_name: Option<&str>,
) -> Result<String, DecisionError> {
    if let Some(name) = override_name {
        return Ok(name.to_string());
    }
    if let Some(ref variant) = manifest.selected_variant {
        return Ok(ModelVariant::parse(variant)?.filename().to_string());
    }
    for candidate in ["glide-0.4b-fp16.glidem", "model_int8.onnx", "model_fp16.onnx", "model.onnx"] {
        if manifest.files.contains_key(candidate) {
            return Ok(candidate.to_string());
        }
    }
    Err(DecisionError::CorruptModel(
        "manifest.json lists no supported model file".to_string(),
    ))
}

/// Validate `manifest.json`, `decision_config.json`, `tokenizer.json`, and the weights, with the
/// q8 rule of the CPU provider. See `validate_model_dir_for`.
pub fn validate_model_dir(
    dir: &Path,
    override_name: Option<&str>,
    verify_sha: bool,
) -> Result<(ModelManifest, DecisionConfig, PathBuf, PathBuf), DecisionError> {
    validate_model_dir_for(dir, override_name, verify_sha, ExecutionProvider::Cpu)
}

/// The MSI weights entry: the FP16 entry is checked only when the FP16 file is the one the
/// loader opens on `ep`; a listed q8 file that is present is always checked. The returned path
/// is the FP16 path either way, because the session finds the q8 file next to it.
fn msi_weights_path(
    dir: &Path,
    manifest: &ModelManifest,
    verify_sha: bool,
    ep: ExecutionProvider,
) -> Result<PathBuf, DecisionError> {
    let choice = choose_model_file(dir, q8_allowed_for(ep))?;
    if manifest.files.contains_key(Q8_FILE) && std::fs::symlink_metadata(dir.join(Q8_FILE)).is_ok() {
        verify_file_entry(dir, Q8_FILE, manifest, verify_sha)?;
    }
    match choice {
        ModelFileChoice::Q8SelfContained => Ok(dir.join(FP16_FILE)),
        ModelFileChoice::Fp16 => verify_file_entry(dir, FP16_FILE, manifest, verify_sha),
    }
}

/// Validate `manifest.json`, `decision_config.json`, `tokenizer.json`, and the weights the
/// loader will open on `ep`. A folder with only a usable version 3 q8 file passes.
pub fn validate_model_dir_for(
    dir: &Path,
    override_name: Option<&str>,
    verify_sha: bool,
    ep: ExecutionProvider,
) -> Result<(ModelManifest, DecisionConfig, PathBuf, PathBuf), DecisionError> {
    if !dir.is_dir() {
        return Err(DecisionError::MissingModel(format!(
            "model directory does not exist: {}",
            dir.display()
        )));
    }
    let has_weights = [FP16_FILE, Q8_FILE].iter().any(|n| std::fs::symlink_metadata(dir.join(n)).is_ok())
        || std::fs::read_dir(dir).is_ok_and(|r| r.flatten().any(|e| e.file_name().to_string_lossy().ends_with(".onnx")));
    if !has_weights {
        // With no weights at all, name both accepted model files before any manifest problem.
        choose_model_file(dir, true)?;
    }
    let manifest_path = dir.join("manifest.json");
    let raw_manifest = std::fs::read_to_string(&manifest_path).map_err(|_| {
        DecisionError::MissingModel(format!("manifest.json missing in {}", dir.display()))
    })?;
    if raw_manifest.trim().is_empty() {
        return Err(DecisionError::CorruptModel("manifest.json is empty".to_string()));
    }
    let manifest: ModelManifest = serde_json::from_str(&raw_manifest)
        .map_err(|e| DecisionError::CorruptModel(format!("invalid manifest.json: {e}")))?;
    if manifest.format_version != 1 {
        return Err(DecisionError::CorruptModel(format!(
            "unsupported manifest format_version {} (expected 1); re-export model",
            manifest.format_version
        )));
    }
    let tok_path = verify_file_entry(dir, "tokenizer.json", &manifest, verify_sha)?;
    let cfg_path = verify_file_entry(dir, "decision_config.json", &manifest, verify_sha)?;
    let onnx_name = select_onnx_filename(&manifest, override_name)?;
    let model_path = if onnx_name == FP16_FILE {
        msi_weights_path(dir, &manifest, verify_sha, ep)?
    } else {
        verify_file_entry(dir, &onnx_name, &manifest, verify_sha)?
    };
    let ext_data = format!("{onnx_name}.data");
    if manifest.files.contains_key(&ext_data) {
        let _ = verify_file_entry(dir, &ext_data, &manifest, verify_sha)?;
    }
    let cfg_raw = std::fs::read_to_string(&cfg_path).map_err(|e| {
        DecisionError::CorruptModel(format!("failed to read decision_config.json: {e}"))
    })?;
    let decision_cfg: DecisionConfig = serde_json::from_str(&cfg_raw)
        .map_err(|e| DecisionError::CorruptModel(format!("invalid decision_config.json: {e}")))?;
    Ok((manifest, decision_cfg, tok_path, model_path))
}
