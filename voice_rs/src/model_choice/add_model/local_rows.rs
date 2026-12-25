//! The state of a local added model (a file on this Mac or a model fetched from Hugging Face).
//! Only files are looked at: nothing is started and nothing is loaded.
//! `connect` means llama.cpp is not on this Mac, `loading` a download in progress, `missing` a file
//! or folder that is gone, `ready` a file that still looks like a model file.

use std::io::Read;
use std::path::Path;

use leko_core::model_catalog::added_list::AddedEntry;

/// True when the file starts like a model file and is not tiny.
fn looks_like_model(path: &Path) -> bool {
    let Ok(mut file) = std::fs::File::open(path) else { return false };
    let big_enough = file.metadata().is_ok_and(|m| m.is_file() && m.len() >= 1024);
    let mut head = [0u8; 8];
    big_enough && file.read_exact(&mut head).is_ok() && &head[..4] == b"GGUF" && matches!(u32::from_le_bytes([head[4], head[5], head[6], head[7]]), 2 | 3)
}

/// The state word for a local entry. `models_dir` holds one folder per fetched model, named by id.
pub fn state(entry: &AddedEntry, models_dir: &Path, llama_found: bool, loading: &[String]) -> &'static str {
    if !llama_found {
        return "connect";
    }
    match entry.kind.as_str() {
        "file" => if entry.text("path").is_some_and(|p| looks_like_model(Path::new(p))) { "ready" } else { "missing" },
        _ => {
            let file = entry.text("file").unwrap_or_default();
            let ours = !file.is_empty() && !file.contains(['/', '\\']) && !entry.id.contains(['/', '\\']) && !entry.id.contains("..");
            if ours && looks_like_model(&models_dir.join(&entry.id).join(file)) { "ready" }
            else if loading.contains(&entry.id) { "loading" }
            else { "missing" }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_small_or_wrong_file_is_not_a_model_file() {
        let tmp = tempfile::tempdir().unwrap();
        let (good, bad) = (tmp.path().join("a.gguf"), tmp.path().join("b.gguf"));
        let mut bytes = b"GGUF".to_vec();
        bytes.extend(3u32.to_le_bytes());
        bytes.resize(2048, 0);
        std::fs::write(&good, &bytes).unwrap();
        std::fs::write(&bad, vec![b'a'; 2048]).unwrap();
        assert!(looks_like_model(&good) && !looks_like_model(&bad) && !looks_like_model(&tmp.path().join("none")));
        let entry = |path: &Path| AddedEntry { id: "own-a".into(), name: "A".into(), kind: "file".into(), fields: json!({ "path": path }).as_object().unwrap().clone() };
        assert_eq!(state(&entry(&good), tmp.path(), true, &[]), "ready");
        assert_eq!(state(&entry(&bad), tmp.path(), true, &[]), "missing");
        assert_eq!(state(&entry(&good), tmp.path(), false, &[]), "connect");
    }
}
