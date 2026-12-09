use serde_json::Value;

use crate::clock::Moment;
use crate::domain::seal_eval::seal_satisfied;
use crate::domain::SealProof;
use crate::io::snapshot::{AddonSnapshot, SnapshotStore};
use crate::models::{CustomVerifierSpec, Seal};
use crate::services::nonce::{Nonce, NonceGuard};
use crate::services::runner::Challenge;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verification {
    Satisfied,
    NotSatisfied,
}

pub trait AddonRunner {
    fn run(&self, snapshot: &AddonSnapshot, config: &Value, challenge: &Challenge)
        -> Result<bool, String>;
}

pub struct VerifierHook<'a> {
    snapshots: &'a SnapshotStore,
    guard: &'a mut NonceGuard,
}

impl<'a> VerifierHook<'a> {
    pub fn new(snapshots: &'a SnapshotStore, guard: &'a mut NonceGuard) -> Self {
        VerifierHook { snapshots, guard }
    }

    pub fn evaluate(
        &mut self,
        spec: &CustomVerifierSpec,
        runner: Option<&dyn AddonRunner>,
        nonce: &Nonce,
    ) -> Verification {
        if self.guard.consume(nonce).is_err() {
            return Verification::NotSatisfied;
        }
        let Some(snapshot) = self.snapshots.get(&spec.addon_id) else {
            return Verification::NotSatisfied;
        };
        if snapshot.sha256 != spec.sha256 || !self.snapshots.verify(spec) {
            return Verification::NotSatisfied;
        }
        let Some(runner) = runner else {
            return Verification::NotSatisfied;
        };
        let challenge = Challenge {
            challenge_id: format!("challenge-{}", nonce.0),
            nonce: nonce.0.clone(),
        };
        match runner.run(snapshot, &spec.config, &challenge) {
            Ok(true) => Verification::Satisfied,
            _ => Verification::NotSatisfied,
        }
    }
}

pub fn apply_fallback(
    result: Verification,
    fallback: Option<&Seal>,
    moment: &Moment,
    proof: &SealProof,
) -> bool {
    match result {
        Verification::Satisfied => true,
        Verification::NotSatisfied => fallback
            .map(|seal| seal_satisfied(seal, moment, proof))
            .unwrap_or(false),
    }
}

/// Where a rules file keeps its pinned verifier add-ons: `addons` next to it.
pub fn addon_dir_for(store_path: &std::path::Path) -> std::path::PathBuf {
    store_path.parent().unwrap_or_else(|| std::path::Path::new(".")).join("addons")
}

/// Runs a rule's own verifier spec: pins `ADDON.bin` from `addon_dir` against the spec's sha256,
/// then runs the spec's recipe (prompt recipes refused) or executable with a fresh nonce.
/// A missing add-on, a changed sha, no runner or any failure is NotSatisfied.
pub fn verify_rule_spec(
    spec: &CustomVerifierSpec,
    addon_dir: &std::path::Path,
    runner_override: Option<&dyn AddonRunner>,
) -> Verification {
    let mut snapshots = SnapshotStore::new(addon_dir);
    if snapshots.pin(spec).is_err() {
        return Verification::NotSatisfied;
    }
    // A process add-on always runs the pinned file itself, never a path the config names.
    let mut spec = spec.clone();
    if spec.config.get("recipe").is_none() {
        let pinned = addon_dir.join(format!("{}.bin", spec.addon_id)).to_string_lossy().to_string();
        match spec.config.as_object_mut() {
            Some(config) => {
                config.insert("executable".to_string(), serde_json::Value::String(pinned));
            }
            None => spec.config = serde_json::json!({ "executable": pinned }),
        }
    }
    let spec = &spec;
    let recipe_runner;
    let process_runner = crate::services::runner::ProcessRunner::default();
    let runner: &dyn AddonRunner = match runner_override {
        Some(runner) => runner,
        None => match spec.config.get("recipe") {
            Some(value) => {
                let text = value.as_str().map(str::to_string).unwrap_or_else(|| value.to_string());
                match crate::services::recipe::parse(&text) {
                    Ok(recipe) if recipe.kind != "prompt" => {
                        recipe_runner = crate::services::runner::RecipeRunner { recipe };
                        &recipe_runner
                    }
                    _ => return Verification::NotSatisfied,
                }
            }
            None => &process_runner,
        },
    };
    let mut guard = NonceGuard::default();
    let nonce = crate::services::nonce::NonceIssuer::new().issue();
    VerifierHook::new(&snapshots, &mut guard).evaluate(spec, Some(runner), &nonce)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn both_pass_and_seal_share_the_fail_closed_hook() {
        let satisfied = apply_fallback(Verification::Satisfied, None,
            &Moment::parse("2026-01-01T00:00:00Z", chrono_tz::UTC).unwrap(), &SealProof::default());
        assert!(satisfied);
        let locked = apply_fallback(Verification::NotSatisfied, None,
            &Moment::parse("2026-01-01T00:00:00Z", chrono_tz::UTC).unwrap(), &SealProof::default());
        assert!(!locked);
        let fallback = Seal::NoSeal;
        let escaped = apply_fallback(Verification::NotSatisfied, Some(&fallback),
            &Moment::parse("2026-01-01T00:00:00Z", chrono_tz::UTC).unwrap(), &SealProof::default());
        assert!(escaped);
    }

    #[test]
    fn fallback_seal_is_used_only_when_present() {
        let moment = Moment::parse("2026-01-01T00:00:00Z", chrono_tz::UTC).unwrap();
        let proof = SealProof::default();
        assert!(!apply_fallback(Verification::NotSatisfied, None, &moment, &proof));
        assert!(apply_fallback(Verification::NotSatisfied, Some(&Seal::NoSeal), &moment, &proof));
    }
}
