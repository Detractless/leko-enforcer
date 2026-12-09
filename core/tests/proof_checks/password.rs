use leko_core::domain::seal_eval::password_hash::{
    constant_time_eq, hash_password_with, is_hashed, stored_password, PASSWORD_ITERATIONS,
};
use leko_core::domain::seal_eval::{check_password, hash_password, verify_password, with_hashed_password, PasswordCheck};
use leko_core::models::Seal;
use leko_core::store::proof_state::ProofState;
use leko_core::store::{load, save, NativeStore};

use crate::{at, sealed, temp_dir};

#[test]
fn partner_password_is_salted_hashed_checked_in_constant_time_and_rate_limited() {
    let full = hash_password("open sesame");
    let parts: Vec<&str> = full.split('$').collect();
    assert_eq!(parts.len(), 4);
    assert_eq!(parts[0], "pbkdf2-sha256");
    assert_eq!(parts[1], PASSWORD_ITERATIONS.to_string());
    assert!(!full.contains("open sesame"));
    assert!(verify_password(&full, "open sesame"));
    assert!(!verify_password(&full, "open sesame "));

    let one = hash_password_with("same", 1_000, b"salt-one-16bytes");
    let two = hash_password_with("same", 1_000, b"salt-two-16bytes");
    assert_ne!(one, two, "two rules with the same password do not share a hash");
    assert!(!verify_password("pbkdf2-sha256$1000$bad", "same"), "a malformed hash never matches");
    assert!(constant_time_eq(b"abc", b"abc"));
    assert!(!constant_time_eq(b"abc", b"abd"));
    assert!(!constant_time_eq(b"abc", b"abcd"));

    let mut state = ProofState::default();
    let start = at("2026-03-02T10:00:00Z");
    for left in (1..=4).rev() {
        assert_eq!(check_password("rule-1", &one, "guess", &mut state, &start), PasswordCheck::Wrong { tries_left: left });
    }
    let locked = check_password("rule-1", &one, "guess", &mut state, &start);
    assert_eq!(locked, PasswordCheck::Locked { until: "2026-03-02T10:15:00+00:00".into() });
    assert!(matches!(check_password("rule-1", &one, "same", &mut state, &at("2026-03-02T10:14:59Z")), PasswordCheck::Locked { .. }),
        "even the right password waits out the lock");
    assert_eq!(check_password("rule-1", &one, "same", &mut state, &at("2026-03-02T10:15:00Z")), PasswordCheck::Match);
    assert!(state.password_tries.get("rule-1").is_none(), "a right answer clears the count");
    assert_eq!(check_password("rule-2", &one, "", &mut state, &start), PasswordCheck::Wrong { tries_left: 4 }, "empty input fails");

    let raw = Seal::PartnerPasswordSeal { password_hash: "letmein".into() };
    let hashed = with_hashed_password(&raw);
    let stored = stored_password(&hashed).unwrap();
    assert!(is_hashed(stored) && verify_password(stored, "letmein"));
}

#[test]
fn a_legacy_raw_password_is_checked_once_and_rehashed_atomically() {
    let directory = temp_dir("legacy-password");
    let path = directory.join("rules.json");
    let mut store = NativeStore::empty();
    store.rules.push(sealed(Seal::PartnerPasswordSeal { password_hash: "hunter2".into() }));
    save(&path, &store).unwrap();

    let mut loaded = load(&path).expect("an old rule with a raw password still loads");
    let mut state = ProofState::default();
    let moment = at("2026-03-02T10:00:00Z");
    let raw = stored_password(&loaded.rules[0].seal).unwrap().to_string();
    assert_eq!(check_password("rule-1", &raw, "wrong", &mut state, &moment), PasswordCheck::Wrong { tries_left: 4 });
    assert_eq!(check_password("rule-1", &raw, "hunter2", &mut state, &moment), PasswordCheck::MatchNeedsRehash);

    loaded.rules[0].seal = with_hashed_password(&loaded.rules[0].seal);
    save(&path, &loaded).unwrap();
    assert!(!directory.join(".rules.json.tmp").exists(), "the save renames its temp file into place");
    let reloaded = load(&path).unwrap();
    let rehashed = stored_password(&reloaded.rules[0].seal).unwrap().to_string();
    assert!(is_hashed(&rehashed));
    assert!(!std::fs::read_to_string(&path).unwrap().contains("hunter2"), "the raw password is gone from disk");
    assert_eq!(check_password("rule-1", &rehashed, "hunter2", &mut state, &moment), PasswordCheck::Match);
}
