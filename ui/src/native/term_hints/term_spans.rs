//! Finds the Leko terms in a reply: whole words only, any case, plurals and two-word terms
//! included. The words and their hover text come from the one term file voice uses too.

use serde::Deserialize;
use std::sync::OnceLock;

/// The shared term file, compiled in. Voice reads the same file for its spoken definitions.
pub const TERM_FILE: &str = include_str!("../../../../docs/vocab/leko-terms.json");

#[derive(Debug, Deserialize)]
pub struct Term {
    pub id: String,
    pub forms: Vec<String>,
    pub tooltip: String,
    /// False for a term Maeve can explain but the pill never underlines ("rule", which is too
    /// common a word). A term with no `underline` field is underlined, as the older terms are.
    #[serde(default = "underlined")]
    pub underline: bool,
}

fn underlined() -> bool {
    true
}

#[derive(Deserialize)]
struct TermFile {
    terms: Vec<Term>,
}

/// One found term: byte range in the text, the same range in UTF-16 units, and which term.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Span {
    pub start: usize,
    pub end: usize,
    pub utf16: (usize, usize),
    pub term: usize,
}

/// Every term, parsed once. A broken file gives no terms, so the pill shows plain text.
pub fn terms() -> &'static [Term] {
    static TERMS: OnceLock<Vec<Term>> = OnceLock::new();
    TERMS.get_or_init(|| serde_json::from_str::<TermFile>(TERM_FILE).map(|f| f.terms).unwrap_or_default())
}

fn is_word(c: char) -> bool { c.is_alphanumeric() || c == '_' }

/// Matches `form` at byte `at` of `text`, case-blind, with any run of spaces between its
/// words. Returns the end byte of the match.
fn match_at(text: &str, at: usize, form: &str) -> Option<usize> {
    let mut pos = at;
    for (i, word) in form.split(' ').enumerate() {
        if i > 0 {
            let gap = text[pos..].len() - text[pos..].trim_start().len();
            if gap == 0 { return None; }
            pos += gap;
        }
        let rest = &text[pos..];
        let len = word.len();
        if rest.len() < len || !rest.is_char_boundary(len) || !rest[..len].eq_ignore_ascii_case(word) { return None; }
        pos += len;
    }
    Some(pos)
}

/// Every whole-word term in `text`, left to right, never overlapping. At one spot the longest
/// form wins, so "policy packs" is one span and "passes" never stops at "pass".
pub fn find(text: &str) -> Vec<Span> {
    let all = terms();
    let mut out = Vec::new();
    let mut prev: Option<char> = None;
    let mut skip_to = 0;
    let mut utf16_at = 0;
    for (at, c) in text.char_indices() {
        let starts_word = at >= skip_to && is_word(c) && !prev.is_some_and(is_word);
        if starts_word {
            let best = all.iter().enumerate()
                .filter(|(_, term)| term.underline)
                .flat_map(|(t, term)| term.forms.iter().map(move |f| (t, f)))
                .filter_map(|(t, f)| match_at(text, at, f).map(|end| (t, end)))
                .filter(|&(_, end)| !text[end..].chars().next().is_some_and(is_word))
                .max_by_key(|&(_, end)| end);
            if let Some((term, end)) = best {
                let len16 = text[at..end].encode_utf16().count();
                out.push(Span { start: at, end, utf16: (utf16_at, utf16_at + len16), term });
                skip_to = end;
            }
        }
        utf16_at += c.len_utf16();
        prev = Some(c);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn found(text: &str) -> Vec<(&str, &str)> {
        find(text).iter().map(|s| (&text[s.start..s.end], terms()[s.term].id.as_str())).collect()
    }

    /// "a term marked no underline is not underlined and older terms still are"
    #[test]
    fn a_term_marked_no_underline_is_not_underlined_and_older_terms_still_are() {
        let rule = terms().iter().find(|t| t.id == "rule").expect("rule is in the shared file");
        assert!(!rule.underline, "the file marks rule as not underlined");
        assert!(terms().iter().filter(|t| t.id != "rule").all(|t| t.underline), "every older term has no flag and is underlined");
        assert_eq!(found("Your rule and your rules stay plain."), vec![]);
        assert_eq!(found("A rule has a target and a Seal."), vec![("target", "target"), ("Seal", "seal")]);
        println!("a term marked no underline is not underlined and older terms still are: ok");
    }

    /// AC-021: "terms and plurals are found as whole words only"
    #[test]
    fn terms_and_plurals_are_found_as_whole_words_only() {
        let file: serde_json::Value = serde_json::from_str(TERM_FILE).unwrap();
        assert_eq!(terms().len(), file["terms"].as_array().unwrap().len(), "the count comes from the file");
        assert!(terms().len() >= 23, "every ladder term parses");
        assert_eq!(found("A Pass, two passes, and a Seal."), vec![("Pass", "pass"), ("passes", "pass"), ("Seal", "seal")]);
        assert_eq!(found("Your password and passport are targeted, sealed and passed."), vec![]);
        assert_eq!(found("Targets and SCHEDULES."), vec![("Targets", "target"), ("SCHEDULES", "schedule")]);
        assert_eq!(
            found("Turn on a policy pack or two policy packs."),
            vec![("policy pack", "topic_detected_websites"), ("policy packs", "topic_detected_websites")]
        );
        assert_eq!(found("A custom\nrule wraps, a customrule does not."), vec![("custom\nrule", "custom_website_rule")]);
        assert_eq!(found("pomodoros (pomodoro)"), vec![("pomodoros", "pomodoro_schedule"), ("pomodoro", "pomodoro_schedule")]);
        assert_eq!(found("a policy, a pack, encompass, bypass, subtarget"), vec![]);
        assert_eq!(found("A Countdown Seal and a Time-Based Penalty."), vec![("Countdown Seal", "countdown_seal"), ("Time-Based", "time_based"), ("Penalty", "penalty")]);
        assert_eq!(found("Blocking apps and websites, plain apps and websites."), vec![]);
        assert_eq!(found(""), vec![]);
        // UTF-16 offsets line up with Core Text after characters outside the basic plane.
        let text = "\u{1F600} é seal";
        let span = find(text)[0];
        assert_eq!((span.utf16, &text[span.start..span.end]), ((5, 9), "seal"));
        println!("terms and plurals are found as whole words only: ok");
    }
}
