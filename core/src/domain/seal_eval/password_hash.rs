//! Partner passwords: PBKDF2-HMAC-SHA256 with a random 16-byte salt, saved as
//! `pbkdf2-sha256$ITERATIONS$SALT$HASH`, compared in constant time, and locked for 15 minutes
//! after 5 wrong tries. A raw value saved by an older version is checked once and rehashed.

use base64::engine::general_purpose::STANDARD_NO_PAD;
use base64::Engine;
use chrono::{DateTime, Duration, Utc};
use rand::RngCore;
use sha2::Sha256;

use crate::clock::Moment;
use crate::models::Seal;
use crate::store::proof_state::{PasswordTries, ProofState};

pub const PASSWORD_ITERATIONS: u32 = 600_000;
pub const MAX_WRONG_TRIES: u32 = 5;
pub const LOCK_MINUTES: i64 = 15;
const PREFIX: &str = "pbkdf2-sha256";
const SALT_BYTES: usize = 16;
const HASH_BYTES: usize = 32;

/// Hashes with a fresh random salt and the full iteration count.
pub fn hash_password(password: &str) -> String {
    let mut salt = [0u8; SALT_BYTES];
    rand::thread_rng().fill_bytes(&mut salt);
    hash_password_with(password, PASSWORD_ITERATIONS, &salt)
}

pub fn hash_password_with(password: &str, iterations: u32, salt: &[u8]) -> String {
    let mut out = [0u8; HASH_BYTES];
    pbkdf2::pbkdf2_hmac::<Sha256>(password.as_bytes(), salt, iterations.max(1), &mut out);
    format!("{}${}${}${}", PREFIX, iterations.max(1), STANDARD_NO_PAD.encode(salt), STANDARD_NO_PAD.encode(out))
}

/// True for a value in the salted hash format.
pub fn is_hashed(stored: &str) -> bool {
    stored.starts_with(&format!("{}$", PREFIX))
}

/// Compares every byte, so the time taken does not show where the first difference is.
pub fn constant_time_eq(left: &[u8], right: &[u8]) -> bool {
    let mut difference = (left.len() != right.len()) as u8;
    let longest = left.len().max(right.len());
    for index in 0..longest {
        let a = left.get(index).copied().unwrap_or(0);
        let b = right.get(index).copied().unwrap_or(0);
        difference |= a ^ b;
    }
    difference == 0
}

/// Checks an answer against a stored value. A malformed hash never matches.
pub fn verify_password(stored: &str, answer: &str) -> bool {
    if !is_hashed(stored) {
        return constant_time_eq(stored.as_bytes(), answer.as_bytes());
    }
    let parts: Vec<&str> = stored.split('$').collect();
    if parts.len() != 4 {
        return false;
    }
    let (Ok(iterations), Ok(salt), Ok(expected)) =
        (parts[1].parse::<u32>(), STANDARD_NO_PAD.decode(parts[2]), STANDARD_NO_PAD.decode(parts[3]))
    else {
        return false;
    };
    if iterations == 0 || expected.len() != HASH_BYTES {
        return false;
    }
    let mut out = [0u8; HASH_BYTES];
    pbkdf2::pbkdf2_hmac::<Sha256>(answer.as_bytes(), &salt, iterations, &mut out);
    constant_time_eq(&out, &expected)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PasswordCheck {
    Match,
    MatchNeedsRehash,
    Wrong { tries_left: u32 },
    Locked { until: String },
}

fn locked_until(tries: &PasswordTries, moment: &Moment) -> Option<String> {
    let until = tries.locked_until.as_deref()?;
    match DateTime::parse_from_rfc3339(until) {
        Ok(value) if moment.utc < value.with_timezone(&Utc) => Some(until.to_string()),
        Ok(_) => None,
        Err(_) => Some(until.to_string()),
    }
}

/// Checks a password for a rule and counts wrong tries in the proof state. The caller saves
/// the state. 5 wrong tries lock the rule for 15 minutes; a right answer clears the count.
pub fn check_password(rule_id: &str, stored: &str, answer: &str, state: &mut ProofState, moment: &Moment) -> PasswordCheck {
    let tries = state.password_tries.entry(rule_id.to_string()).or_default();
    if let Some(until) = locked_until(tries, moment) {
        return PasswordCheck::Locked { until };
    }
    if tries.locked_until.is_some() {
        *tries = PasswordTries::default();
    }
    let answer = answer.trim_end_matches(['\n', '\r']);
    if !answer.is_empty() && verify_password(stored, answer) {
        state.password_tries.remove(rule_id);
        return if is_hashed(stored) { PasswordCheck::Match } else { PasswordCheck::MatchNeedsRehash };
    }
    tries.failures += 1;
    if tries.failures >= MAX_WRONG_TRIES {
        let until = (moment.utc + Duration::minutes(LOCK_MINUTES)).to_rfc3339();
        tries.locked_until = Some(until.clone());
        tries.failures = 0;
        return PasswordCheck::Locked { until };
    }
    PasswordCheck::Wrong { tries_left: MAX_WRONG_TRIES - tries.failures }
}

/// The partner password inside a seal, its own or its custom verifier fallback's.
pub fn stored_password(seal: &Seal) -> Option<&str> {
    match seal {
        Seal::PartnerPasswordSeal { password_hash } => Some(password_hash),
        Seal::CustomVerifier { fallback_seal: Some(fallback), .. } => stored_password(fallback),
        _ => None,
    }
}

/// The same seal with any raw partner password replaced by a salted hash.
pub fn with_hashed_password(seal: &Seal) -> Seal {
    match seal {
        Seal::PartnerPasswordSeal { password_hash } if !is_hashed(password_hash) => {
            Seal::PartnerPasswordSeal { password_hash: hash_password(password_hash) }
        }
        Seal::CustomVerifier { spec, fallback_seal: Some(fallback) } => Seal::CustomVerifier {
            spec: spec.clone(),
            fallback_seal: Some(Box::new(with_hashed_password(fallback))),
        },
        other => other.clone(),
    }
}
