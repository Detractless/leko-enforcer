use std::fs;

use chrono::Duration;
use leko_core::domain::seal_eval::{TypingChallenge, TypingFailure};
use leko_core::domain::{allow_edit, task_verifier, EditDecision, SealProof};
use leko_core::io::snapshot::AddonSnapshot;
use leko_core::models::{Seal, TypingMode};
use leko_core::services::{verify_rule_spec, AddonRunner, Challenge, Verification};
use leko_core::Moment;
use sha2::{Digest, Sha256};

use crate::{at, sealed, temp_dir, weaken};

fn later(moment: &Moment, milliseconds: i64) -> Moment {
    Moment { utc: moment.utc + Duration::milliseconds(milliseconds), zone: moment.zone }
}

#[test]
fn typing_needs_the_issued_challenge_once_within_ten_minutes_at_human_pace() {
    let start = at("2026-03-02T10:00:00Z");
    let first = TypingChallenge::issue(TypingMode::RandomText, 30, &start);
    let second = TypingChallenge::issue(TypingMode::RandomText, 30, &start);
    assert_eq!(first.text.chars().count(), 30);
    assert_eq!(first.nonce.len(), 32);
    assert_ne!(first.text, second.text, "each challenge is random");
    assert_ne!(first.nonce, second.nonce);
    assert_eq!(first.min_elapsed_ms(), 2_000, "30 characters at 15 per second");

    let mut pasted = first.clone();
    assert_eq!(pasted.check(&first.text, &later(&start, 300)), Err(TypingFailure::TooFast));
    let mut typed = first.clone();
    assert_eq!(typed.check(&format!("{}\n", first.text), &later(&start, 2_500)), Ok(()));
    assert_eq!(typed.check(&first.text, &later(&start, 3_000)), Err(TypingFailure::Reused));

    let mut wrong = second.clone();
    assert_eq!(wrong.check("not the text", &later(&start, 5_000)), Err(TypingFailure::Wrong));
    let mut empty = second.clone();
    assert_eq!(empty.check("", &later(&start, 5_000)), Err(TypingFailure::Empty));
    let mut stale = second.clone();
    assert_eq!(stale.check(&second.text, &later(&start, 600_001)), Err(TypingFailure::Expired));

    let words = TypingChallenge::issue(TypingMode::ExactText, 40, &start);
    assert!(words.text.len() <= 40 && words.text.contains(' '));

    let rule = sealed(Seal::TypingSeal { mode: TypingMode::RandomText, length: 30 });
    assert_eq!(allow_edit(&rule, &weaken(), &start, &SealProof::default()), EditDecision::Blocked);
    let proven = SealProof { typing_ok: true, ..SealProof::default() };
    assert_eq!(allow_edit(&rule, &weaken(), &start, &proven), EditDecision::Allowed);
}

struct Satisfied;
impl AddonRunner for Satisfied {
    fn run(&self, _snapshot: &AddonSnapshot, _config: &serde_json::Value, _challenge: &Challenge) -> Result<bool, String> {
        Ok(true)
    }
}

fn hex(bytes: &[u8]) -> String {
    Sha256::digest(bytes).iter().map(|byte| format!("{:02x}", byte)).collect()
}

#[test]
fn a_task_seal_runs_its_spec_or_asks_the_task_text_back() {
    let addons = temp_dir("task-addons");
    fs::write(addons.join("chores.bin"), b"chore checker").unwrap();
    let spec_text = format!(r#"{{"addon_id":"chores","sha256":"{}","config":{{}}}}"#, hex(b"chore checker"));
    let spec = task_verifier(&spec_text).expect("a JSON task spec is a verifier spec");
    assert_eq!(verify_rule_spec(&spec, &addons, Some(&Satisfied)), Verification::Satisfied);
    assert_eq!(verify_rule_spec(&spec, &addons, None), Verification::NotSatisfied, "no runner in the spec stays locked");
    let missing = temp_dir("task-empty");
    assert_eq!(verify_rule_spec(&spec, &missing, Some(&Satisfied)), Verification::NotSatisfied);

    let free_text = "Write three goals for today";
    assert!(task_verifier(free_text).is_none());
    let start = at("2026-03-02T10:00:00Z");
    let mut challenge = TypingChallenge::with_text(free_text, &start);
    assert_eq!(challenge.text, free_text);
    assert_eq!(challenge.check(free_text, &later(&start, 2_000)), Ok(()));
    let mut lazy = TypingChallenge::with_text(free_text, &start);
    assert_eq!(lazy.check("done", &later(&start, 2_000)), Err(TypingFailure::Wrong));

    let rule = sealed(Seal::TaskSeal { task_spec: free_text.into() });
    assert_eq!(allow_edit(&rule, &weaken(), &start, &SealProof::default()), EditDecision::Blocked);
    let proven = SealProof { task_ok: true, ..SealProof::default() };
    assert_eq!(allow_edit(&rule, &weaken(), &start, &proven), EditDecision::Allowed);
}
