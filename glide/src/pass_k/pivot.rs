use std::sync::OnceLock;

use regex::Regex;

use crate::pass_k::prompts::{FILLER_WORDS, PIVOT_CUE_PATTERNS, STAGE_CANCELS, STANDALONE_CANCELS};

/// Result of deterministic pre-classifier pivot detection.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PivotExtraction {
    pub standalone_cancel: bool,
    pub cue: String,
    pub final_payload: String,
}

fn compiled_cues() -> &'static [Regex] {
    static CUES: OnceLock<Vec<Regex>> = OnceLock::new();
    CUES.get_or_init(|| {
        PIVOT_CUE_PATTERNS
            .iter()
            .map(|p| Regex::new(p).expect("valid Pass K pivot regex"))
            .collect()
    })
}

fn word_regex() -> &'static Regex {
    static WORD_RE: OnceLock<Regex> = OnceLock::new();
    WORD_RE.get_or_init(|| Regex::new(r"[\p{L}\p{N}_]+(?:['\u{2019}][\p{L}\p{N}_]+)?").expect("valid word regex"))
}

fn punct_regex() -> &'static Regex {
    static PUNCT_RE: OnceLock<Regex> = OnceLock::new();
    PUNCT_RE.get_or_init(|| Regex::new(r"[.!?,;:'\x22`()]+").expect("valid punct regex"))
}

fn ws_regex() -> &'static Regex {
    static WS_RE: OnceLock<Regex> = OnceLock::new();
    WS_RE.get_or_init(|| Regex::new(r"\s+").expect("valid ws regex"))
}

fn leading_filler_regex() -> &'static Regex {
    static FILL_RE: OnceLock<Regex> = OnceLock::new();
    FILL_RE
        .get_or_init(|| Regex::new(r"^(?:(?:uh+|um+|hmm+|hm|erm|well|please)[, ]+)+").expect("valid filler regex"))
}

/// Detect standalone cancels or mid-utterance pivot cues with at least 2 non-filler words prior.
pub fn extract_post_pivot_payload(text: &str) -> Option<PivotExtraction> {
    let lower = text.to_lowercase();
    let step1 = punct_regex().replace_all(&lower, " ");
    let step2 = ws_regex().replace_all(step1.trim(), " ");
    let normalized = leading_filler_regex().replace(&step2, "");
    if STANDALONE_CANCELS.contains(&normalized.as_ref()) {
        return Some(PivotExtraction {
            standalone_cancel: true,
            cue: normalized.into_owned(),
            final_payload: String::new(),
        });
    }

    let mut last_match: Option<(usize, String, usize)> = None;
    for re in compiled_cues() {
        for m in re.find_iter(text) {
            let prefix = &text[..m.start()];
            let meaningful_count = word_regex()
                .find_iter(prefix)
                .filter(|w| !FILLER_WORDS.contains(&w.as_str().to_lowercase().as_str()))
                .count();
            if meaningful_count >= 2 {
                let take = match &last_match {
                    None => true,
                    Some((prev_start, _, _)) => m.start() > *prev_start,
                };
                if take {
                    last_match = Some((m.start(), m.as_str().to_string(), m.end()));
                }
            }
        }
    }

    let (_, cue, end) = last_match?;
    let trim_chars: &[char] = &[' ', '\t', '-', '\u{2013}', '\u{2014}', ',', ':', ';', '.', '\'', '"'];
    let payload = text[end..].trim_start_matches(trim_chars).to_string();
    Some(PivotExtraction {
        standalone_cancel: false,
        cue,
        final_payload: payload,
    })
}

pub fn is_stage_cancel(payload: &str) -> bool {
    let trim_chars: &[char] = &[' ', '.', '!', '?'];
    let clean = payload.trim().to_lowercase();
    STAGE_CANCELS.contains(&clean.trim_matches(trim_chars))
}

pub fn with_payload(text: &str, payload: &str) -> String {
    format!(
        "Full utterance: \"{text}\"\nClean final request after discarding earlier taken-back words: \"{payload}\"\nUser: {payload}"
    )
}
