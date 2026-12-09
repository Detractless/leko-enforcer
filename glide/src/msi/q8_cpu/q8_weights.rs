//! S0 stub of the `.glidem-q8` loader: the v1 file is rejected so the engine runs FP16 until the
//! v2 loader lands. Same public surface as the real loader.

use std::path::Path;

use crate::msi::gemm_q8::layout::Q8Matrix;
use crate::msi::packed_weights::{PackedWeights, TensorKind};
use crate::types::DecisionError;

pub struct Q8Weights {
    _private: (),
}

impl Q8Weights {
    pub fn open(path: &Path) -> Result<Self, DecisionError> {
        Err(DecisionError::CorruptModel(format!(
            "q8 file {} is format v1; re-run pack-q8",
            path.display()
        )))
    }

    pub fn check_source(&self, _fp16_path: &Path, _fp16: &PackedWeights) -> Result<(), DecisionError> {
        Ok(())
    }

    pub fn matrix(&self, _layer: i32, _kind: TensorKind) -> Result<Q8Matrix<'_>, DecisionError> {
        Err(DecisionError::CorruptModel("q8 matrices are not available in S0".into()))
    }

    pub fn norm_f32(&self, _layer: i32, _kind: TensorKind) -> Result<&[f32], DecisionError> {
        Err(DecisionError::CorruptModel("q8 norms are not available in S0".into()))
    }

    pub fn file_bytes(&self) -> usize {
        0
    }
}
