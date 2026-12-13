//! The Leko ladder terms, compiled in from `docs/vocab/leko-terms.json`. The pill compiles the
//! same file, so the spoken definition and the tooltip always come from one source.

use std::sync::OnceLock;

use serde::Deserialize;

/// The tracked term file, read at build time.
pub const TERM_FILE: &str = include_str!("../../../../docs/vocab/leko-terms.json");

/// The five pillar terms Maeve offers when asked what she can explain. The rest of the ladder
/// is reached by name.
const PILLARS: [&str; 6] = ["rule", "target", "schedule", "penalty", "pass", "seal"];

/// "rule, target, schedule, penalty, pass and seal", built from the term file.
pub fn term_list() -> String {
    let names: Vec<String> = PILLARS.iter().filter_map(|id| by_id(id)).map(|t| t.forms[0].to_lowercase()).collect();
    match names.split_last() {
        Some((last, rest)) if !rest.is_empty() => format!("{} and {last}", rest.join(", ")),
        _ => names.join(""),
    }
}

/// A form as plain words: "Time-Based" reads "time based", and "one" reads "1" the way the
/// turn text does.
fn flat(form: &str) -> String {
    let lower = form.to_lowercase().replace('-', " ");
    lower.split(' ').map(|w| if w == "one" { "1" } else { w }).collect::<Vec<_>>().join(" ")
}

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
    let words = flat(words.trim());
    all().iter().find(|t| t.forms.iter().any(|f| flat(f) == words))
}

/// The terms named anywhere in `plain` as whole words, in file order. A longer term wins over
/// a pillar it contains, so "countdown seal" is not also "seal".
pub fn mentioned(plain: &str) -> Vec<&'static Term> {
    let padded = format!(" {plain} ");
    let hits = |t: &Term| -> Vec<String> {
        t.forms.iter().map(|f| flat(f)).filter(|f| padded.contains(&format!(" {f} "))).collect()
    };
    let found: Vec<(&Term, Vec<String>)> = all().iter().map(|t| (t, hits(t))).filter(|(_, h)| !h.is_empty()).collect();
    let inside = |small: &str, big: &str| big != small && format!(" {big} ").contains(&format!(" {small} "));
    found
        .iter()
        .filter(|(_, mine)| !mine.iter().all(|m| found.iter().any(|(_, other)| other.iter().any(|o| inside(m, o)))))
        .map(|(t, _)| *t)
        .collect()
}
