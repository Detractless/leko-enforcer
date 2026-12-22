//! Usage questions answered from the day files and the rule counters, with no Teacher call: how
//! much time went to an app or site, what was used most, how much of a limit is left, and the
//! usage card. Everything said comes from the `[usage]` words of the dialogue file.

pub mod ask_reader;
pub mod card_payload;
pub mod card_picks;
pub mod day_totals;
pub mod left_answer;
pub mod period_words;
pub mod spent_top_answers;

use std::path::Path;

use leko_core::domain::ProofNow;

use super::actions::DialogueFrame;
use crate::app_catalog::name_match::normalize;
use ask_reader::Ask;

/// The reply to a usage question in `text`, or None when the words are about anything else. A
/// card question also holds the card in the frame and sets its payload. An open question or draft
/// keeps its turn, and so does a run with no rules path.
pub fn answer(frame: &mut DialogueFrame, text: &str, rules_path: &Path, now: &ProofNow) -> Option<String> {
    if rules_path.as_os_str().is_empty() || frame.is_open() {
        return None;
    }
    let text = normalize(text);
    let held = frame.usage.is_some();
    let reply = match ask_reader::read(&text).or_else(|| held.then(|| ask_reader::follow_up(&text)).flatten())? {
        Ask::Spent { target, period } => spent_top_answers::spent(&target, period, rules_path, now),
        Ask::Top { period } => spent_top_answers::top(period, rules_path, now),
        Ask::Left { words } => left_answer::answer(&words, rules_path, now),
        Ask::Card { period } => {
            let payload = card_payload::build(rules_path, now, period);
            let line = card_payload::opening_line(&payload);
            frame.usage = Some(payload.clone());
            frame.payload = Some(payload);
            frame.next_open = Some("usage_card".to_string());
            line
        }
    };
    Some(reply)
}
