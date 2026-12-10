//! `glide-cpu-bench manifest`: write the `manifest.json` the model loader needs, also for a
//! folder that holds only the self-contained v3 q8 file.

use std::collections::BTreeMap;
use std::path::Path;

use leko_glide::types::ManifestFileEntry;
use leko_glide::v3_asset::Q8_FILE;
use leko_glide::{sha256_file, ModelManifest, ModelVariant};

/// File name inside the model folder and the role the loader's manifest gives it.
const FILES: [(&str, &str); 2] = [("tokenizer.json", "tokenizer"), ("decision_config.json", "decision_config")];

/// Write `DIR/manifest.json` for `tokenizer.json`, `decision_config.json` and the weights files
/// that are there: the FP16 file, the q8 file, or both (a v3-only folder lists just the q8 file).
/// Keys are bare file names, so the same file is valid on every OS. Nothing is written when a
/// needed file is missing, the file is written through a temp file in the same folder that is
/// renamed at the end, and a second run on the same folder writes the same bytes.
pub fn run(model_dir: &Path) -> Result<(), String> {
    if !model_dir.is_dir() {
        return Err(format!("model folder does not exist: {}", model_dir.display()));
    }
    let weights: Vec<(&str, &str)> = [(ModelVariant::MsiFp16.filename(), "msi_fp16"), (Q8_FILE, "msi_q8")]
        .into_iter()
        .filter(|(name, _)| model_dir.join(name).is_file())
        .collect();
    if weights.is_empty() {
        return Err(format!("no weights file in {}: it needs {Q8_FILE} or {}", model_dir.display(), ModelVariant::MsiFp16.filename()));
    }
    let mut files = BTreeMap::new();
    for (name, role) in FILES.into_iter().chain(weights) {
        let path = model_dir.join(name);
        let meta = std::fs::metadata(&path)
            .ok()
            .filter(|m| m.is_file())
            .ok_or_else(|| format!("{name} is missing in {}", model_dir.display()))?;
        if meta.len() == 0 {
            return Err(format!("{name} is empty in {}", model_dir.display()));
        }
        let sha256 = sha256_file(&path).map_err(|e| format!("could not hash {name}: {e}"))?;
        files.insert(name.to_string(), ManifestFileEntry { role: role.to_string(), bytes: meta.len(), sha256 });
    }
    let manifest = ModelManifest {
        format_version: 1,
        model_name: "glide-0.4b".to_string(),
        selected_variant: Some("msi_fp16".to_string()),
        files,
    };
    let mut text = serde_json::to_string_pretty(&manifest).map_err(|e| format!("could not build the manifest: {e}"))?;
    text.push('\n');
    let out = model_dir.join("manifest.json");
    let unchanged = std::fs::read_to_string(&out).is_ok_and(|old| old == text);
    if !unchanged {
        let tmp = model_dir.join(format!(".manifest.json.tmp-{}", std::process::id()));
        std::fs::write(&tmp, &text).and_then(|()| std::fs::rename(&tmp, &out)).map_err(|e| {
            let _ = std::fs::remove_file(&tmp);
            format!("could not write {}: {e}", out.display())
        })?;
    }
    println!(
        "{}",
        serde_json::json!({
            "command": "manifest",
            "files": manifest.files.len(),
            "bytes": manifest.files.values().map(|f| f.bytes).sum::<u64>(),
            "result": if unchanged { "unchanged" } else { "written" },
        })
    );
    Ok(())
}
