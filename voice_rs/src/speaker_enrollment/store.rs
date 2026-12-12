//! Writing the voice sample and voiceprint safely. Each file is written to a temp name next to
//! it and renamed over the live one, so a reader never sees half a file. The pair being replaced
//! is first copied to `*.prev`. The sample is renamed first and the print second, so a crash
//! between them leaves a readable pair (the new sample with the old print).

use std::fs;
use std::path::{Path, PathBuf};

use alkove_core::timbre::Voiceprint;
use alkove_native::json::stringify;

use crate::audio::write_wav_16k_mono;
use crate::isolation::speaker_gate::focus_files::{with_suffix, PRINT_FILE, SAMPLE_FILE};

/// The print file's wrapper today's Python store wrote: `{"source":"auto","count":N,"window":20,"voiceprint":..}`.
pub fn print_json(print: &Voiceprint, count: u32) -> String {
    use alkove_core::value::obj;
    stringify(&obj([("source", "auto".into()), ("count", f64::from(count).into()), ("window", 20.0.into()), ("voiceprint", print.to_value())]))
}

/// The `count` the live print file holds, 0 when there is none.
pub fn read_count(dir: &Path) -> u32 {
    let Ok(bytes) = fs::read(dir.join(PRINT_FILE)) else { return 0 };
    let Ok(doc) = alkove_native::json::parse(&bytes) else { return 0 };
    doc.get("count").and_then(|v| v.num()).map_or(0, |n| n.max(0.0) as u32)
}

/// A pair written to temp names, ready to be renamed over the live files.
pub struct Staged {
    sample_tmp: PathBuf,
    print_tmp: PathBuf,
    sample: PathBuf,
    print: PathBuf,
}

impl Staged {
    /// Rename the new sample over `voice_sample.wav`.
    pub fn commit_sample(&self) -> Result<(), String> {
        fs::rename(&self.sample_tmp, &self.sample).map_err(|e| format!("{}: {e}", self.sample.display()))
    }

    /// Rename the new print over `voiceprint.json`.
    pub fn commit_print(&self) -> Result<(), String> {
        fs::rename(&self.print_tmp, &self.print).map_err(|e| format!("{}: {e}", self.print.display()))
    }
}

/// Copy a live file to `*.prev` (through a temp name, so `.prev` is never half written).
fn keep_prev(path: &Path) -> Result<(), String> {
    if !path.is_file() {
        return Ok(());
    }
    let (prev, tmp) = (with_suffix(path, "prev"), with_suffix(path, "prev.tmp"));
    fs::copy(path, &tmp).map_err(|e| format!("{}: {e}", tmp.display()))?;
    fs::rename(&tmp, &prev).map_err(|e| format!("{}: {e}", prev.display()))
}

/// Back up the current pair and write the new one to temp files.
pub fn stage_pair(dir: &Path, sample: &[f32], print_json: &str) -> Result<Staged, String> {
    let (sample_path, print_path) = (dir.join(SAMPLE_FILE), dir.join(PRINT_FILE));
    fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    keep_prev(&sample_path)?;
    keep_prev(&print_path)?;
    let (sample_tmp, print_tmp) = (with_suffix(&sample_path, "tmp"), with_suffix(&print_path, "tmp"));
    write_wav_16k_mono(&sample_tmp, sample)?;
    fs::write(&print_tmp, print_json).map_err(|e| format!("{}: {e}", print_tmp.display()))?;
    Ok(Staged { sample_tmp, print_tmp, sample: sample_path, print: print_path })
}

/// Replace the pair: stage, rename the sample, rename the print.
pub fn replace_pair(dir: &Path, sample: &[f32], print_json: &str) -> Result<(), String> {
    let staged = stage_pair(dir, sample, print_json)?;
    staged.commit_sample()?;
    staged.commit_print()
}
