//! S0 stub of the packer: pack-q8 v2 lands after S0.

use std::path::Path;

use crate::types::DecisionError;

/// What one pack run wrote.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PackSummary {
    pub tensors: usize,
    pub quantized: usize,
    pub bytes: u64,
}

pub fn pack_q8_file(_input: &Path, _output: &Path) -> Result<PackSummary, DecisionError> {
    Err(DecisionError::Runtime("pack-q8 v2 is not implemented yet".into()))
}
