//! The two files the speaker split reads from the support folder: `voiceprint.json` (the gate's
//! print and Focus's print) and `voice_sample.wav` (the 3 s voice sample Focus is told). A file
//! that is empty, cut off or from another model is reported with its path, renamed to `*.bad`
//! and treated as missing; it is never silently overwritten.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use alkove_core::timbre::Voiceprint;

use crate::audio::read_wav_pcm;
use crate::isolation::alkove_files::read_voiceprint;

pub const PRINT_FILE: &str = "voiceprint.json";
pub const SAMPLE_FILE: &str = "voice_sample.wav";
/// The sample is exactly 3 s at 16 kHz.
pub const SAMPLE_LEN: usize = 48_000;

pub type Stamp = Option<(SystemTime, u64)>;

pub fn stamp(path: &Path) -> Stamp {
    let md = fs::metadata(path).ok()?;
    Some((md.modified().ok()?, md.len()))
}

/// `path` with `.suffix` added to its file name (`voiceprint.json.bad`, `.prev`, `.tmp`).
pub fn with_suffix(path: &Path, suffix: &str) -> PathBuf {
    let mut name = path.file_name().map(|n| n.to_os_string()).unwrap_or_default();
    name.push(".");
    name.push(suffix);
    path.with_file_name(name)
}

/// Report a broken file and move it aside as `*.bad`.
fn quarantine(path: &Path, why: &str) {
    let bad = with_suffix(path, "bad");
    match fs::rename(path, &bad) {
        Ok(()) => eprintln!("[leko-voice] {} is broken ({why}); kept as {} and treated as missing", path.display(), bad.display()),
        Err(e) => eprintln!("[leko-voice] {} is broken ({why}); could not move it aside: {e}", path.display()),
    }
}

/// The voice sample, exactly 3 s of 16 kHz mono 16-bit audio.
pub fn read_sample(path: &Path) -> Result<Vec<f32>, String> {
    let (pcm, rate) = read_wav_pcm(path)?;
    if rate != 16_000 {
        return Err(format!("sample rate {rate}, expected 16000"));
    }
    if pcm.len() != SAMPLE_LEN {
        return Err(format!("{} samples, expected {SAMPLE_LEN}", pcm.len()));
    }
    Ok(pcm)
}

/// What the support folder holds right now, and the stamps it was read at.
#[derive(Default)]
pub struct Pair {
    pub print: Option<Voiceprint>,
    pub sample: Option<Vec<f32>>,
    pub stamps: (Stamp, Stamp),
}

/// Read both files. A missing file is `None`; a broken one is reported, renamed and `None`.
pub fn load_pair(dir: &Path) -> Pair {
    let (print_path, sample_path) = (dir.join(PRINT_FILE), dir.join(SAMPLE_FILE));
    let print = match print_path.is_file() {
        true => read_voiceprint(&print_path).map_err(|e| quarantine(&print_path, &e)).ok(),
        false => None,
    };
    let sample = match sample_path.is_file() {
        true => read_sample(&sample_path).map_err(|e| quarantine(&sample_path, &e)).ok(),
        false => None,
    };
    Pair { print, sample, stamps: (stamp(&print_path), stamp(&sample_path)) }
}

/// True when either file changed on disk since `pair` was read.
pub fn changed(dir: &Path, pair: &Pair) -> bool {
    pair.stamps != (stamp(&dir.join(PRINT_FILE)), stamp(&dir.join(SAMPLE_FILE)))
}
