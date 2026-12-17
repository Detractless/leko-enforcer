//! A typing challenge Leko issues itself: random text with a nonce, used once, good for
//! 10 minutes, and refused when the answer comes faster than 15 characters per second.
//! The pace limit is human typing speed; it says nothing about any AI model.

use chrono::{DateTime, Utc};
use rand::Rng;

use crate::clock::Moment;
use crate::models::TypingMode;

pub const CHALLENGE_LIFETIME_SECONDS: i64 = 600;
pub const MAX_CHARS_PER_SECOND: u64 = 15;
const MIN_LENGTH: u32 = 4;
const MAX_LENGTH: u32 = 2_000;
const LETTERS: &[u8] = b"abcdefghjkmnpqrstuvwxyz23456789";
const WORDS: &[&str] = &[
    "focus", "quiet", "steady", "river", "garden", "window", "morning", "patience", "simple", "honest",
    "breathe", "walk", "notice", "slowly", "choose", "return", "attention", "present", "kind", "clear",
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TypingFailure {
    Empty,
    Wrong,
    Reused,
    Expired,
    TooFast,
}

impl TypingFailure {
    pub fn message(self) -> &'static str {
        match self {
            TypingFailure::Empty => "No answer was typed, so the challenge failed.",
            TypingFailure::Wrong => "The answer did not match the challenge.",
            TypingFailure::Reused => "This challenge was already used. Ask for a new one.",
            TypingFailure::Expired => "The challenge is older than 10 minutes. Ask for a new one.",
            TypingFailure::TooFast => "The answer came faster than a person can type. Type it by hand.",
        }
    }
}

#[derive(Clone, Debug)]
pub struct TypingChallenge {
    pub nonce: String,
    pub text: String,
    pub issued_at: DateTime<Utc>,
    used: bool,
}

fn random_nonce() -> String {
    let bytes: [u8; 16] = rand::thread_rng().gen();
    bytes.iter().map(|byte| format!("{:02x}", byte)).collect()
}

fn random_letters(length: usize) -> String {
    let mut rng = rand::thread_rng();
    (0..length).map(|_| LETTERS[rng.gen_range(0..LETTERS.len())] as char).collect()
}

fn random_words(length: usize) -> String {
    let mut rng = rand::thread_rng();
    let mut text = String::new();
    while text.len() < length {
        if !text.is_empty() {
            text.push(' ');
        }
        text.push_str(WORDS[rng.gen_range(0..WORDS.len())]);
    }
    text.truncate(length);
    // A cut right after a space would end the text on that space: end on a letter instead,
    // so the challenge is always exactly `length` characters.
    if text.ends_with(' ') {
        text.pop();
        text.push('a');
    }
    text
}

impl TypingChallenge {
    /// A fresh challenge for a typing seal: random letters, or random words for exact text.
    pub fn issue(mode: TypingMode, length: u32, now: &Moment) -> Self {
        let length = length.clamp(MIN_LENGTH, MAX_LENGTH) as usize;
        let text = match mode {
            TypingMode::RandomText => random_letters(length),
            TypingMode::ExactText => random_words(length),
        };
        Self::with_text(&text, now)
    }

    /// A challenge to type back a given text, such as a free-text task.
    pub fn with_text(text: &str, now: &Moment) -> Self {
        TypingChallenge { nonce: random_nonce(), text: text.trim().to_string(), issued_at: now.utc, used: false }
    }

    /// The shortest time a person needs to type the text at 15 characters per second.
    pub fn min_elapsed_ms(&self) -> i64 {
        (self.text.chars().count() as u64 * 1000 / MAX_CHARS_PER_SECOND) as i64
    }

    /// Checks one answer. The challenge is used up by any answer, right or wrong.
    pub fn check(&mut self, answer: &str, now: &Moment) -> Result<(), TypingFailure> {
        if self.used {
            return Err(TypingFailure::Reused);
        }
        self.used = true;
        let answer = answer.trim_end_matches(['\n', '\r']).trim();
        if answer.is_empty() {
            return Err(TypingFailure::Empty);
        }
        let elapsed_ms = (now.utc - self.issued_at).num_milliseconds();
        if elapsed_ms > CHALLENGE_LIFETIME_SECONDS * 1000 || elapsed_ms < 0 {
            return Err(TypingFailure::Expired);
        }
        if answer != self.text {
            return Err(TypingFailure::Wrong);
        }
        if elapsed_ms < self.min_elapsed_ms() {
            return Err(TypingFailure::TooFast);
        }
        Ok(())
    }
}
