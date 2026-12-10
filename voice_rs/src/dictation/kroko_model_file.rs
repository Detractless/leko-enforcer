//! Where the Kroko `.krokom` model file lives and the one plain error for a bad file.
//! The file is only ever opened read only; nothing here creates, repairs or writes it.

use std::path::{Path, PathBuf};

pub const MODEL_FILE: &str = "kroko-asr-xl-en.krokom";
pub const MODEL_DIR_SETTING: &str = "LEKO_KROKO_MODEL_DIR";

/// The model file inside `dir`.
pub fn model_path(dir: &Path) -> PathBuf {
    dir.join(MODEL_FILE)
}

fn advice(path: &Path) -> String {
    format!("Put a good {MODEL_FILE} in that folder or point {MODEL_DIR_SETTING} at the folder that holds it (looked for {})", path.display())
}

/// The model path if the file is there and not empty; else one plain error that names the file
/// and `LEKO_KROKO_MODEL_DIR`.
pub fn check_model_file(dir: &Path) -> Result<PathBuf, String> {
    let path = model_path(dir);
    match std::fs::metadata(&path) {
        Ok(m) if m.is_file() && m.len() > 0 => Ok(path),
        Ok(_) => Err(format!("Kroko model file {} is empty or not a file. {}", path.display(), advice(&path))),
        Err(e) => Err(format!("Kroko model file {} is missing or unreadable ({e}). {}", path.display(), advice(&path))),
    }
}

/// The plain error for a file that is there but cannot be loaded (cut short, corrupt, wrong kind).
pub fn load_failure(path: &Path, why: &str) -> String {
    format!("Kroko model file {} cannot be loaded ({why}). {}", path.display(), advice(path))
}
