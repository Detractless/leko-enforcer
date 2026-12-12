//! The files native isolation reads: the 3 alkove 0.5.0 models (size and sha256 checked once per
//! worker start, then `Model::load`) and the user's `voiceprint.json` (read with alkove's own JSON
//! reader, a top-level `"voiceprint"` key unwrapped as the script does, reloaded on change).

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Instant, SystemTime};

use alkove_core::timbre::Voiceprint;
use alkove_core::{Models, Value};
use alkove_engine::Model;
use sha2::{Digest, Sha256};

/// One model file: alkove name, file name, size in bytes and sha256, from alkove's `models.json`
/// at commit 75ea3e1f.
pub struct ModelFile {
    pub name: &'static str,
    pub file: &'static str,
    pub bytes: u64,
    pub sha256: &'static str,
}

pub const MODEL_FILES: [ModelFile; 3] = [
    ModelFile {
        name: "focus",
        file: "alkove-focus-1.alk",
        bytes: 2_320_032,
        sha256: "25028c1f9faf765ccab4076716b5e8a8e756cd7662babd2bc078951982df5ce4",
    },
    ModelFile {
        name: "cue",
        file: "alkove-cue-1-preview.alk",
        bytes: 1_199_892,
        sha256: "19e8b6c66ee9ce23bba3b8011f03827c5ba4bb2fe8bec25fe07558a78950190a",
    },
    ModelFile {
        name: "timbre",
        file: "alkove-timbre-1.alk",
        bytes: 970_064,
        sha256: "fc94dfff533f1a4fb2abea172c1f5ff7a92cc00c6331275ea1a26e38f877b0e8",
    },
];

/// `LEKO_ALKOVE_MODELS`, else `~/Library/Application Support/Leko/models/alkove-0.5.0`.
pub fn models_dir() -> PathBuf {
    if let Some(dir) = std::env::var_os("LEKO_ALKOVE_MODELS") {
        return PathBuf::from(dir);
    }
    let home = std::env::var("HOME").unwrap_or_else(|_| ".".to_string());
    PathBuf::from(home).join("Library/Application Support/Leko/models/alkove-0.5.0")
}

/// All 3 model files exist with the right size (cheap; the hash is checked by the worker).
pub fn models_present(dir: &Path) -> bool {
    MODEL_FILES.iter().all(|m| fs::metadata(dir.join(m.file)).is_ok_and(|md| md.len() == m.bytes))
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// Read, size-check and hash-check one model file, then load it. Adds the hash time to `hash_ms`.
fn load_one(dir: &Path, m: &ModelFile, hash_ms: &mut f64) -> Result<Arc<Model>, String> {
    let path = dir.join(m.file);
    let bytes = fs::read(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    if bytes.len() as u64 != m.bytes {
        return Err(format!("{}: {} bytes, expected {}", m.file, bytes.len(), m.bytes));
    }
    let t = Instant::now();
    let sha = hex(&Sha256::digest(&bytes));
    *hash_ms += t.elapsed().as_secs_f64() * 1000.0;
    if sha != m.sha256 {
        return Err(format!("{}: sha256 {sha}, expected {}", m.file, m.sha256));
    }
    let model = Model::load(&bytes).map_err(|e| format!("{}: {e}", m.file))?;
    Ok(Arc::new(model))
}

/// Focus, Cue and Timbre loaded from `dir` (Cue is needed even with cue off), no Spot, plus the
/// milliseconds spent hashing the 3 files.
pub fn load_models(dir: &Path) -> Result<(Models, f64), String> {
    let [focus, cue, timbre] = &MODEL_FILES;
    let mut hash_ms = 0.0;
    let models = Models {
        focus: Some(load_one(dir, focus, &mut hash_ms)?),
        cue: Some(load_one(dir, cue, &mut hash_ms)?),
        timbre: Some(load_one(dir, timbre, &mut hash_ms)?),
        spot: None,
    };
    Ok((models, hash_ms))
}

/// The Focus print from `voiceprint.json`: `centers[0].embedding`, as the Python wrapper's
/// `Voiceprint.embedding` gives it.
pub fn read_print(path: &Path) -> Result<Vec<f32>, String> {
    Ok(read_voiceprint(path)?.centers[0].embedding.clone())
}

/// The whole voiceprint in `voiceprint.json`, the wrapper's `"voiceprint"` key unwrapped (the old
/// Python store and the native writer both use it; a bare print also loads).
pub fn read_voiceprint(path: &Path) -> Result<Voiceprint, String> {
    let bytes = fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let raw = alkove_native::json::parse(&bytes).map_err(|e| format!("voiceprint.json: {e}"))?;
    let doc: &Value = raw.get("voiceprint").unwrap_or(&raw);
    let print = Voiceprint::from_value(doc).map_err(|e| format!("voiceprint.json: {e}"))?;
    let print = print.ok_or("voiceprint.json was learned with another Timbre model; learn it again")?;
    if print.centers.is_empty() {
        return Err("voiceprint.json has no centers".to_string());
    }
    Ok(print)
}

fn stamp(path: &Path) -> Option<(SystemTime, u64)> {
    let md = fs::metadata(path).ok()?;
    Some((md.modified().ok()?, md.len()))
}

/// The current print, read again only when the file's mtime or size changes.
#[derive(Default)]
pub struct PrintCache {
    path: PathBuf,
    stamp: Option<(SystemTime, u64)>,
    print: Option<Vec<f32>>,
    /// How many times the file has been read, for the reload test.
    pub reads: u32,
}

impl PrintCache {
    pub fn new(path: PathBuf) -> PrintCache {
        PrintCache { path, ..PrintCache::default() }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    /// The print for this request; a read error drops the cached print.
    pub fn current(&mut self) -> Result<&[f32], String> {
        let now = stamp(&self.path);
        if now.is_none() || now != self.stamp || self.print.is_none() {
            self.print = None;
            self.stamp = now;
            self.reads += 1;
            self.print = Some(read_print(&self.path)?);
        }
        Ok(self.print.as_deref().unwrap_or(&[]))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_or_short_model_files_are_not_present() {
        let dir = tempfile::tempdir().unwrap();
        assert!(!models_present(dir.path()));
        for m in &MODEL_FILES {
            fs::write(dir.path().join(m.file), b"short").unwrap();
        }
        assert!(!models_present(dir.path()));
        assert!(load_models(dir.path()).err().is_some_and(|e| e.contains("bytes, expected")));
    }

    #[test]
    fn bad_voiceprint_files_are_errors() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("voiceprint.json");
        fs::write(&p, b"{not json").unwrap();
        assert!(read_print(&p).is_err());
        fs::write(&p, br#"{"voiceprint": {"alkove": "other"}}"#).unwrap();
        assert!(read_print(&p).unwrap_err().contains("not an Alkove voiceprint"));
        fs::write(&p, br#"{"alkove": "voiceprint", "model": "timbre-0", "centers": []}"#).unwrap();
        assert!(read_print(&p).unwrap_err().contains("another Timbre"));
        let mut cache = PrintCache::new(dir.path().join("missing.json"));
        assert!(cache.current().is_err());
    }
}
