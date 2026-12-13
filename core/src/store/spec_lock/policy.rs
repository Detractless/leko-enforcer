//! The teacher policy file: the spec version and the 10 part hashes. It is compiled in, so a
//! build always carries the hashes the code was locked with. Core hashes its own 7 parts here;
//! voice hashes the other 3 (terms, ladder, dialogue) and compares them to the same file.

use std::collections::BTreeMap;
use std::sync::OnceLock;

use serde::Deserialize;
use sha2::{Digest, Sha256};

use super::gate_table::gate_text;
use super::kinds::part_text;

/// The policy file as shipped in the repo.
pub const POLICY_TEXT: &str = include_str!("../../../../docs/spec/teacher_policy.toml");

/// The 10 parts a hash is kept for, in file order.
pub const PART_NAMES: [&str; 10] =
    ["targets", "schedules", "usage", "seals", "passes", "penalty", "edit_gate", "terms", "ladder", "dialogue"];

#[derive(Clone, Debug, Default, Deserialize, PartialEq, Eq)]
pub struct Policy {
    #[serde(default)]
    pub spec_version: String,
    /// Words the reply checker accepts besides its closed list.
    #[serde(default)]
    pub extra_words: Vec<String>,
    #[serde(default)]
    pub hashes: BTreeMap<String, String>,
}

/// Reads a policy text. A broken text gives an empty policy, so no hash matches and nothing
/// learned reads as live.
pub fn parse(text: &str) -> Policy {
    toml::from_str(text).unwrap_or_default()
}

/// The compiled-in policy, parsed once.
pub fn compiled() -> &'static Policy {
    static POLICY: OnceLock<Policy> = OnceLock::new();
    POLICY.get_or_init(|| parse(POLICY_TEXT))
}

pub fn hash_text(text: &str) -> String {
    crate::services::snapshot_pin::hex(&Sha256::digest(text.as_bytes()))
}

/// The hashes of the 7 parts core owns, computed from the code now.
pub fn core_hashes() -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    for name in ["targets", "schedules", "usage", "seals", "passes", "penalty"] {
        out.insert(name.to_string(), hash_text(&part_text(name)));
    }
    out.insert("edit_gate".to_string(), hash_text(&gate_text()));
    out
}

/// The parts whose computed hash differs from the policy. Each is a part name with the new hash,
/// ready to paste into the file.
pub fn mismatches(policy: &Policy, computed: &BTreeMap<String, String>) -> Vec<(String, String)> {
    computed
        .iter()
        .filter(|(name, hash)| policy.hashes.get(*name) != Some(*hash))
        .map(|(name, hash)| (name.clone(), hash.clone()))
        .collect()
}
