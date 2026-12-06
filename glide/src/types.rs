use std::collections::BTreeMap;
use std::fmt;
use std::path::PathBuf;
use std::time::Duration;

/// Execution provider selection for GLiDE inference (MSI Metal/CPU default, optional ORT fallback).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExecutionProvider {
    Cpu,
    CoreMl,
    MsiMetal,
    MsiCpu,
    #[cfg(feature = "ort-fallback")]
    OrtCpu,
}

impl ExecutionProvider {
    /// Default execution provider for the current platform (`MsiMetal` on macOS arm64, `MsiCpu` elsewhere).
    pub fn default_for_platform() -> Self {
        if cfg!(all(target_os = "macos", target_arch = "aarch64")) {
            Self::MsiMetal
        } else {
            Self::MsiCpu
        }
    }

    /// Parse `LEKO_GLIDE_EP` or CLI strings into an execution provider.
    pub fn parse(raw: &str) -> Result<Self, DecisionError> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "" | "auto" => Ok(Self::default_for_platform()),
            "metal" | "msi-metal" | "msimetal" => Ok(Self::MsiMetal),
            "msi-cpu" | "msicpu" => Ok(Self::MsiCpu),
            "cpu" | "cpuexecutionprovider" => Ok(Self::Cpu),
            "coreml" | "coremlexecutionprovider" => {
                note_coreml_alias();
                Ok(Self::CoreMl)
            }
            #[cfg(feature = "ort-fallback")]
            "ort" | "ort-cpu" => Ok(Self::OrtCpu),
            other => Err(DecisionError::InvalidInput(format!(
                "unsupported execution provider: {other}"
            ))),
        }
    }

    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Cpu => "MsiCpu",
            Self::CoreMl | Self::MsiMetal => "MsiMetal",
            Self::MsiCpu => "MsiCpu",
            #[cfg(feature = "ort-fallback")]
            Self::OrtCpu => "CPUExecutionProvider",
        }
    }

    pub fn uses_metal(&self) -> bool {
        matches!(self, Self::MsiMetal | Self::CoreMl)
            && cfg!(all(target_os = "macos", target_arch = "aarch64"))
    }
}

/// `coreml` is an old name kept so old configs still start. Core ML is not used: it runs the
/// same MsiMetal path as `metal`. Says so once per process on stderr.
fn note_coreml_alias() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        eprintln!("leko-glide: execution provider \"coreml\" is an old name; it runs MsiMetal, not Core ML");
    });
}

/// Weight variant stored inside the resolved model directory.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModelVariant {
    MsiFp16,
    Int8,
    Fp16,
    Fp32,
}

impl ModelVariant {
    pub fn filename(&self) -> &'static str {
        match self {
            Self::MsiFp16 => "glide-0.4b-fp16.glidem",
            Self::Int8 => "model_int8.onnx",
            Self::Fp16 => "model_fp16.onnx",
            Self::Fp32 => "model_fp32.onnx",
        }
    }

    pub fn parse(raw: &str) -> Result<Self, DecisionError> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "msi" | "msi_fp16" | "glidem" => Ok(Self::MsiFp16),
            "int8" => Ok(Self::Int8),
            "fp16" => Ok(Self::Fp16),
            "fp32" => Ok(Self::Fp32),
            other => Err(DecisionError::InvalidInput(format!(
                "unsupported model variant: {other}"
            ))),
        }
    }
}

/// Runtime configuration for loading and unloading GLiDE ONNX models.
#[derive(Debug, Clone)]
pub struct GlideConfig {
    pub model_dir: Option<PathBuf>,
    pub model_filename: Option<String>,
    pub execution_provider: ExecutionProvider,
    pub idle_timeout: Option<Duration>,
    pub keep_model_warm: bool,
    pub verify_sha256: bool,
    pub intra_threads: usize,
}

impl Default for GlideConfig {
    fn default() -> Self {
        Self {
            model_dir: None,
            model_filename: None,
            execution_provider: ExecutionProvider::default_for_platform(),
            idle_timeout: Some(Duration::from_secs(30)),
            keep_model_warm: true,
            verify_sha256: true,
            intra_threads: 4,
        }
    }
}

/// Metadata parsed from `decision_config.json`.
#[derive(Debug, Clone, serde::Deserialize, serde::Serialize)]
pub struct DecisionConfig {
    pub format_version: u32,
    pub backbone: String,
    pub pooling: String,
    pub max_len: usize,
    pub trunc_head: usize,
    pub temperature: f64,
    pub model_name: String,
    pub codes: Vec<String>,
    #[serde(default)]
    pub token_ids: Vec<u32>,
}

/// One entry inside `manifest.json`.
#[derive(Debug, Clone, serde::Deserialize, serde::Serialize)]
pub struct ManifestFileEntry {
    pub role: String,
    pub bytes: u64,
    pub sha256: String,
}

/// Model integrity manifest written by offline ONNX export tooling.
#[derive(Debug, Clone, serde::Deserialize, serde::Serialize)]
pub struct ModelManifest {
    pub format_version: u32,
    pub model_name: String,
    #[serde(default)]
    pub selected_variant: Option<String>,
    pub files: BTreeMap<String, ManifestFileEntry>,
}

/// Structured input for a `choice` question preserving option insertion order.
#[derive(Debug, Clone)]
pub struct ChoiceRequest {
    pub state: String,
    pub instructions: String,
    pub options: Vec<(String, String)>,
}

/// Structured input for a `noul` question (`true` vs `false`).
#[derive(Debug, Clone)]
pub struct NoulRequest {
    pub state: String,
    pub instructions: String,
    pub true_label: Option<String>,
    pub false_label: Option<String>,
}

/// Scored `choice` output matching GLiDE `decision` semantics.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct ChoiceResult {
    pub predicted: String,
    pub probabilities: BTreeMap<String, f64>,
    pub margin: f64,
    pub latency_ms: f64,
}

/// Scored `noul` output matching GLiDE `noul` semantics.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct NoulResult {
    pub noul: f64,
    pub confidence: f64,
    pub latency_ms: f64,
}

/// Errors produced by `leko-glide` prompt, tokenizer, lifecycle, or runtime checks.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DecisionError {
    InvalidInput(String),
    MissingModel(String),
    CorruptModel(String),
    Runtime(String),
}

impl fmt::Display for DecisionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidInput(msg) => write!(f, "invalid input: {msg}"),
            Self::MissingModel(msg) => write!(f, "missing model: {msg}"),
            Self::CorruptModel(msg) => write!(f, "corrupt model: {msg}"),
            Self::Runtime(msg) => write!(f, "runtime error: {msg}"),
        }
    }
}

impl std::error::Error for DecisionError {}
