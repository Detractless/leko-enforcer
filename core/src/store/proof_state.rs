//! Proof state: unseal requests, used typing challenges, password tries and the wall-clock
//! high-water mark, saved atomically next to the rules file as `STEM.proof-state.json`.
//! A missing file means nothing has started. A corrupt file is an error the caller reports;
//! it refuses unlocks and is never overwritten.

use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::error::{CoreError, CoreResult};

pub const PROOF_STATE_VERSION: u32 = 1;

/// When a countdown unlock was asked for: wall clock, uptime clock and boot id.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct UnsealRequest {
    pub wall_utc: String,
    pub uptime_ms: u64,
    pub boot: String,
}

/// Wrong partner password tries for one rule.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, Default)]
#[serde(deny_unknown_fields)]
pub struct PasswordTries {
    pub failures: u32,
    pub locked_until: Option<String>,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct ProofState {
    pub version: u32,
    #[serde(default)]
    pub unseal_requests: BTreeMap<String, UnsealRequest>,
    #[serde(default)]
    pub used_challenges: BTreeMap<String, String>,
    #[serde(default)]
    pub password_tries: BTreeMap<String, PasswordTries>,
    #[serde(default)]
    pub clock_mark: Option<String>,
}

impl Default for ProofState {
    fn default() -> Self {
        ProofState {
            version: PROOF_STATE_VERSION,
            unseal_requests: BTreeMap::new(),
            used_challenges: BTreeMap::new(),
            password_tries: BTreeMap::new(),
            clock_mark: None,
        }
    }
}

impl ProofState {
    /// Saves the first request only: asking again keeps the first start time.
    /// Returns true when this call started the countdown.
    pub fn request_unseal(&mut self, rule_id: &str, request: UnsealRequest) -> bool {
        if self.unseal_requests.contains_key(rule_id) {
            return false;
        }
        self.unseal_requests.insert(rule_id.to_string(), request);
        true
    }
}

/// `STEM.proof-state.json` next to the rules file.
pub fn proof_state_path(store_path: &Path) -> PathBuf {
    let stem = store_path
        .file_stem()
        .and_then(|value| value.to_str())
        .unwrap_or("rules");
    store_path.with_file_name(format!("{}.proof-state.json", stem))
}

/// Missing file: empty state. Empty, unreadable, unknown version or bad JSON: an error.
pub fn load_proof_state(path: &Path) -> CoreResult<ProofState> {
    if !path.exists() {
        return Ok(ProofState::default());
    }
    let bytes = fs::read(path).map_err(|error| CoreError::Io(error.to_string()))?;
    let state: ProofState = serde_json::from_slice(&bytes)
        .map_err(|error| CoreError::Parse(format!("proof state is corrupt: {}", error)))?;
    if state.version != PROOF_STATE_VERSION {
        return Err(CoreError::UnknownVersion(state.version));
    }
    Ok(state)
}

/// Writes a temp file, syncs it, then renames it over the old one.
pub fn save_proof_state(path: &Path, state: &ProofState) -> CoreResult<()> {
    let bytes = serde_json::to_vec_pretty(state).map_err(|error| CoreError::Parse(error.to_string()))?;
    let name = path
        .file_name()
        .and_then(|value| value.to_str())
        .ok_or_else(|| CoreError::InvalidInput("proof state path has no file name".to_string()))?;
    let temp = path.with_file_name(format!(".{}.tmp", name));
    let mut file = File::create(&temp).map_err(|error| CoreError::Io(error.to_string()))?;
    file.write_all(&bytes).map_err(|error| CoreError::Io(error.to_string()))?;
    file.sync_all().map_err(|error| CoreError::Io(error.to_string()))?;
    crate::store::atomic::commit_temp(&temp, path)
}

/// Loads, lets `change` edit the state, then saves. A corrupt file stops before `change`
/// runs, so it is never overwritten.
pub fn update_proof_state<T>(
    path: &Path,
    change: impl FnOnce(&mut ProofState) -> CoreResult<T>,
) -> CoreResult<T> {
    let _lock = crate::store::atomic::lock(path)?;
    let mut state = load_proof_state(path)?;
    let result = change(&mut state)?;
    save_proof_state(path, &state)?;
    Ok(result)
}
