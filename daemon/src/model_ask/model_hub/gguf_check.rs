//! Checks a model file inside: it starts with GGUF, has version 2 or 3, a header that makes sense
//! (the counts are not absurd) and a size within a limit. The file is only read, never changed.

use std::io::Read;
use std::path::Path;

/// A model file over 200 GB is refused as not plausible.
pub const MAX_BYTES: u64 = 200_000_000_000;
const MIN_BYTES: u64 = 1024;

/// Why a path was refused: nothing is there, it is a folder (or another thing that is not a file),
/// or the file is wrong inside or cannot be read.
#[derive(Debug, PartialEq, Eq)]
pub enum Refusal { Gone, NotAFile, Bad(String) }

impl Refusal {
    /// The reason code the app knows.
    pub fn code(&self) -> &'static str {
        match self { Refusal::Gone => "file_gone", Refusal::NotAFile => "not_a_file", Refusal::Bad(_) => "bad_file" }
    }

    /// The one plain reason.
    pub fn text(&self) -> &str {
        match self { Refusal::Gone => "the file is not there", Refusal::NotAFile => "that is not a file", Refusal::Bad(why) => why }
    }
}

fn bad(why: &str) -> Refusal { Refusal::Bad(why.to_string()) }

/// Ok with the size, or one typed reason.
pub fn check(path: &Path) -> Result<u64, Refusal> {
    let meta = std::fs::metadata(path).map_err(|e| match e.kind() {
        std::io::ErrorKind::NotFound | std::io::ErrorKind::NotADirectory => Refusal::Gone,
        _ => bad("the file cannot be read"),
    })?;
    if !meta.is_file() { return Err(Refusal::NotAFile); }
    let size = meta.len();
    if size < MIN_BYTES { return Err(bad("the file is too small to be a model")); }
    if size > MAX_BYTES { return Err(bad("the file is too big to be a model")); }
    let mut head = [0u8; 24];
    std::fs::File::open(path).and_then(|mut f| f.read_exact(&mut head)).map_err(|_| bad("the file cannot be read"))?;
    if &head[..4] != b"GGUF" { return Err(bad("the file is not a model file of the right kind")); }
    let version = u32::from_le_bytes([head[4], head[5], head[6], head[7]]);
    if version != 2 && version != 3 { return Err(bad("the file has a version this app cannot use")); }
    let tensors = u64::from_le_bytes(head[8..16].try_into().unwrap());
    let pairs = u64::from_le_bytes(head[16..24].try_into().unwrap());
    // Each tensor and each pair takes at least a few bytes, so a count beyond the size is false.
    if tensors == 0 || tensors > size / 8 || pairs > size / 8 { return Err(bad("the file header is not plausible")); }
    Ok(size)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn model_bytes(version: u32, tensors: u64, pairs: u64, total: usize) -> Vec<u8> {
        let mut v = b"GGUF".to_vec();
        v.extend(version.to_le_bytes());
        v.extend(tensors.to_le_bytes());
        v.extend(pairs.to_le_bytes());
        v.resize(total, 0);
        v
    }

    #[test]
    fn only_a_real_looking_model_file_passes() {
        let dir = tempfile::tempdir().unwrap();
        let put = |name: &str, bytes: Vec<u8>| { let p = dir.path().join(name); std::fs::write(&p, bytes).unwrap(); p };
        assert_eq!(check(&put("ok.gguf", model_bytes(3, 4, 5, 4096))), Ok(4096));
        assert!(check(&put("v2.gguf", model_bytes(2, 4, 5, 4096))).is_ok());
        assert!(check(&put("v1.gguf", model_bytes(1, 4, 5, 4096))).unwrap_err().text().contains("version"));
        assert!(check(&put("v9.gguf", model_bytes(9, 4, 5, 4096))).is_err());
        assert!(check(&put("text.gguf", vec![b'a'; 4096])).unwrap_err().text().contains("right kind"));
        assert!(check(&put("tiny.gguf", b"GGUF".to_vec())).unwrap_err().text().contains("too small"));
        assert!(check(&put("count.gguf", model_bytes(3, u64::MAX, 5, 4096))).unwrap_err().text().contains("plausible"));
        assert!(check(&put("none.gguf", model_bytes(3, 0, 5, 4096))).is_err());
        assert!(check(&dir.path().join("missing.gguf")).is_err());
        assert!(check(dir.path()).is_err(), "a folder");
    }
}
