//! Reads an uploaded list file with safe limits: only `.txt` and `.csv`, nothing over 256 KB,
//! valid UTF-8 text only. Anything else is a refusal that names the reason and reads no more.

use std::fs::File;
use std::io::Read;
use std::path::Path;

/// The biggest list file that is read.
pub const MAX_BYTES: u64 = 256 * 1024;

/// Why a file was not read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refusal {
    WrongType,
    TooBig,
    Unreadable,
}

impl Refusal {
    /// The dialogue key of the reply that says it.
    pub fn key(self) -> &'static str {
        match self {
            Refusal::WrongType => "errors.list_wrong_type",
            Refusal::TooBig => "errors.list_too_big",
            Refusal::Unreadable => "errors.list_unreadable",
        }
    }
}

/// The file's name as the user knows it.
pub fn file_name(path: &Path) -> String {
    path.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default()
}

fn allowed_type(path: &Path) -> bool {
    path.extension().and_then(|ext| ext.to_str()).is_some_and(|ext| matches!(ext.to_lowercase().as_str(), "txt" | "csv"))
}

/// The text of the list file at `path`.
pub fn read(path: &Path) -> Result<String, Refusal> {
    if !allowed_type(path) {
        return Err(Refusal::WrongType);
    }
    let file = File::open(path).map_err(|_| Refusal::Unreadable)?;
    let meta = file.metadata().map_err(|_| Refusal::Unreadable)?;
    if !meta.is_file() {
        return Err(Refusal::Unreadable);
    }
    if meta.len() > MAX_BYTES {
        return Err(Refusal::TooBig);
    }
    // One byte past the limit shows a file that grew after the check.
    let mut bytes = Vec::new();
    file.take(MAX_BYTES + 1).read_to_end(&mut bytes).map_err(|_| Refusal::Unreadable)?;
    if bytes.len() as u64 > MAX_BYTES {
        return Err(Refusal::TooBig);
    }
    if bytes.contains(&0) {
        return Err(Refusal::Unreadable);
    }
    String::from_utf8(bytes).map_err(|_| Refusal::Unreadable)
}
