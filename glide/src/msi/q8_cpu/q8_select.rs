//! Which weights a session runs. Order: a self-contained v3 `.glidem-q8` (alone is enough), then a
//! v2 `.glidem-q8` that checks out against its FP16 `.glidem`, then the FP16 file alone. A q8 file
//! that is bad, cut short or of an unknown version is named in one log line on stderr, is only
//! ever read, and the loader moves on. With no FP16 file left it returns a plain error.

use std::path::Path;

use super::q8_container::open_view;
use super::q8_weights::Q8Weights;
use crate::msi::packed_weights::PackedWeights;
use crate::types::DecisionError;

/// The weights a session runs: the FP16 view (the whole FP16 file, or the image inside a v3 file),
/// the q8 weights when one was usable, and the log line when a q8 file was skipped.
pub struct Chosen {
    pub weights: PackedWeights,
    pub q8: Option<Q8Weights>,
    pub note: Option<String>,
}

/// Opens the q8 file next to `weights_path`: v3 alone, or v2 checked against the FP16 file.
fn try_q8(weights_path: &Path, q8_path: &Path) -> Result<Chosen, DecisionError> {
    let q8 = Q8Weights::open(q8_path)?;
    let weights = match q8.ext() {
        Some(ext) => open_view(q8_path, q8.header(), &ext)?,
        None => {
            let w = PackedWeights::open(weights_path)?;
            q8.check_source(weights_path, &w)?;
            w
        }
    };
    Ok(Chosen { weights, q8: Some(q8), note: None })
}

/// Picks the weights for `weights_path` (the FP16 path). `q8_allowed` is false when the platform
/// or a switch rules q8 out, which goes straight to FP16.
pub fn select(weights_path: &Path, q8_allowed: bool) -> Result<Chosen, DecisionError> {
    let q8_path = weights_path.with_extension("glidem-q8");
    let mut note = None;
    if q8_allowed && q8_path.is_file() {
        match try_q8(weights_path, &q8_path) {
            Ok(chosen) => return Ok(chosen),
            Err(e) => {
                let line = format!("glide: ignoring {}: {e}", q8_path.display());
                eprintln!("{line}");
                note = Some(line);
            }
        }
    }
    match (PackedWeights::open(weights_path), note) {
        (Ok(weights), note) => Ok(Chosen { weights, q8: None, note }),
        (Err(e), Some(line)) => Err(DecisionError::MissingModel(format!("no usable weights ({line}); {e}"))),
        (Err(e), None) => Err(e),
    }
}
