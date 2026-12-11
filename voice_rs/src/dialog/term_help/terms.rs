//! The seven Leko terms, compiled in from `docs/vocab/leko-terms.json`. The pill compiles the
//! same file, so the spoken definition and the tooltip always come from one source.

use std::sync::OnceLock;

use serde::Deserialize;

/// The tracked term file, read at build time.
pub const TERM_FILE: &str = include_str!("../../../../docs/vocab/leko-terms.json");

/// "target, schedule, seal, pass, policy pack, custom rule and Pomodoro".
pub const TERM_LIST: &str = "target, schedule, seal, pass, policy pack, custom rule and Pomodoro";

#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
pub struct Term {
    pub id: String,
    /// The singular form first, then the plural.
    pub forms: Vec<String>,
    pub spoken: String,
    pub tooltip: String,
    pub doc_anchor: String,
}

#[derive(Deserialize)]
struct TermFile {
    terms: Vec<Term>,
}

/// Every term in file order. The file is part of the build, so a bad file fails the first call
/// and the term tests.
pub fn all() -> &'static [Term] {
    static TERMS: OnceLock<Vec<Term>> = OnceLock::new();
    TERMS.get_or_init(|| serde_json::from_str::<TermFile>(TERM_FILE).expect("docs/vocab/leko-terms.json is valid").terms)
}

pub fn by_id(id: &str) -> Option<&'static Term> {
    all().iter().find(|t| t.id == id)
}

/// The term whose singular or plural form is exactly `words` (case-blind, already plain).
pub fn named(words: &str) -> Option<&'static Term> {
    let words = words.trim().to_lowercase();
    all().iter().find(|t| t.forms.iter().any(|f| f.to_lowercase() == words))
}

/// The terms named anywhere in `plain` as whole words, in file order.
pub fn mentioned(plain: &str) -> Vec<&'static Term> {
    let padded = format!(" {plain} ");
    all().iter().filter(|t| t.forms.iter().any(|f| padded.contains(&format!(" {} ", f.to_lowercase())))).collect()
}
