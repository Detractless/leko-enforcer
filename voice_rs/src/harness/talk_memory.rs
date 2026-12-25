//! The last few messages of the talk, so "turn that one off" can be understood. It lives in the
//! running app only, is forgotten after 15 quiet minutes, and is sent only with a message that
//! goes to a picked model. Below it: what the plain words of one message say, to hold a small model
//! to them.

use std::collections::VecDeque;
use std::time::{Duration, Instant};

use serde_json::{json, Value};

use super::rule_lines::DAYS;
use crate::dialog::spoken_length::{parse_length, Length};

/// How many messages are kept, the user's and the app's together.
pub const KEPT_MESSAGES: usize = 6;
/// How long the talk may be quiet before it is forgotten.
pub const QUIET_SECS: u64 = 900;
/// The longest one message is kept.
const LINE_CHARS: usize = 600;

#[derive(Debug, Clone, Default)]
pub struct Talk {
    lines: VecDeque<(&'static str, String)>,
    last: Option<Instant>,
}

/// One line of at most `LINE_CHARS` characters.
fn cut(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(LINE_CHARS).collect()
}

impl Talk {
    fn forget_if_quiet(&mut self, now: Instant) {
        if self.last.is_some_and(|last| now.saturating_duration_since(last) >= Duration::from_secs(QUIET_SECS)) {
            self.lines.clear();
            self.last = None;
        }
    }

    /// Keeps one finished turn: what the user said and what the app answered.
    pub fn note(&mut self, user: &str, reply: Option<&str>, now: Instant) {
        self.forget_if_quiet(now);
        for (who, text) in [("user", Some(user)), ("assistant", reply)] {
            let line = cut(text.unwrap_or_default());
            if !line.is_empty() {
                self.lines.push_back((who, line));
                self.last = Some(now);
            }
        }
        while self.lines.len() > KEPT_MESSAGES {
            self.lines.pop_front();
        }
    }

    /// The talk as it is sent, oldest first; empty after a long quiet time.
    pub fn lines(&mut self, now: Instant) -> Vec<Value> {
        self.forget_if_quiet(now);
        self.lines.iter().map(|(who, text)| json!({"from": who, "text": text})).collect()
    }
}

/// Words that say when or for how long, besides a length, a clock time and the name of a day.
const TIME_WORDS: &[&str] = &[
    "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten", "eleven", "twelve", "noon", "midnight", "day", "days", "daily", "today",
    "tonight", "tomorrow", "weekday", "weekdays", "weekend", "weekends", "always", "forever", "until", "permanently", "completely", "entirely",
    "indefinitely",
];
const TIME_PHRASES: [&str; 3] = ["all the time", "for good", "from now on"];
/// Words beside a length that make it more than "for 45 minutes".
const NOT_PLAIN: &[&str] = &[
    "at", "from", "to", "until", "till", "am", "pm", "more", "longer", "extra", "another", "less", "shorter", "every", "each", "per", "daily", "day",
    "limit", "tomorrow", "tonight", "last", "past", "ago", "weekday", "weekdays", "weekend", "weekends", "always", "spent", "spend", "waste", "wasted",
];
/// Words that ask for a change, also inside a question.
const CHANGE_WORDS: &[&str] = &[
    "block", "unblock", "add", "turn", "make", "set", "delete", "remove", "seal", "pass", "rename", "call", "change", "stop", "start", "pause", "lift",
    "take", "put", "leave", "keep", "extend", "allow", "drop", "move", "lock", "unlock", "switch",
];

/// The words of a message in lower case; "x.com" and "17:30" stay whole.
pub fn words_of(text: &str) -> Vec<String> {
    let parts = text.to_lowercase();
    let words = parts.split(|c: char| !(c.is_alphanumeric() || c == '.' || c == ':')).map(|word| word.trim_matches(['.', ':']));
    words.filter(|word| !word.is_empty()).map(str::to_string).collect()
}

/// The days named in `words`, 1 for Monday.
pub fn days_in(words: &[String]) -> Vec<u32> {
    let named = |day: &str| words.iter().any(|word| word.trim_end_matches('s').eq_ignore_ascii_case(day));
    (1..=7).zip(DAYS).filter(|(_, day)| named(day)).map(|(number, _)| number).collect()
}

/// True for "Monday to Friday", but not for "add Saturday to it".
pub fn day_range(words: &[String]) -> bool {
    let day = |at: usize| !days_in(&words[at..=at]).is_empty();
    (2..words.len()).any(|at| day(at - 2) && matches!(words[at - 1].as_str(), "to" | "through" | "till" | "until") && day(at))
}

/// The words put days beside the ones a rule has: "add Saturday", "on Sunday too".
pub fn adds_days(words: &[String]) -> bool {
    let has = |list: &[&str]| words.iter().any(|word| list.contains(&word.as_str()));
    let beside = ["also on", "as well"].iter().any(|two| words.windows(2).any(|pair| pair.join(" ") == *two)) || words.last().is_some_and(|word| word == "too");
    (beside || has(&["add", "include", "plus"])) && !has(&["only", "just", "instead", "without", "except", "not", "no", "remove", "skip", "out"])
}

/// What the words want of a rule they turn: on for "block it again", off for "unblock it". None when
/// they say neither.
pub fn wants_on(words: &[String]) -> Option<bool> {
    let has = |list: &[&str]| words.iter().any(|word| list.contains(&word.as_str()));
    // Not the "block" of "end the YouTube block".
    let block = words.windows(2).any(|pair| pair[0] == "block" && matches!(pair[1].as_str(), "it" | "that" | "them" | "those" | "again"));
    match (block, has(&["unblock"])) {
        (true, false) if !has(&["off", "stop", "don", "dont", "not", "no", "never", "lift", "let", "allow", "pause", "without", "remove", "past", "open"]) => Some(true),
        (false, true) if !has(&["on", "don", "dont", "not", "no", "never"]) => Some(false),
        _ => None,
    }
}

/// "9", "17:30" and "5pm", but not "9gag.com".
fn is_number(word: &str) -> bool {
    word.starts_with(|c: char| c.is_ascii_digit()) && word.trim_end_matches(char::is_alphabetic).chars().all(|c| c.is_ascii_digit() || c == ':')
}

/// True when `text` says when or for how long: "9", "5pm", "an hour", "on Mondays", "always".
pub fn names_time(text: &str) -> bool {
    let (words, low) = (words_of(text), text.to_lowercase());
    !days_in(&words).is_empty()
        || matches!(parse_length(text), Length::Minutes(_))
        || TIME_PHRASES.iter().any(|phrase| low.contains(phrase))
        || words.iter().any(|word| TIME_WORDS.contains(&word.as_str()) || is_number(word))
}

/// The minutes of a message that names one plain length, as "for 45 minutes" does.
pub fn plain_length(message: &str) -> Option<u32> {
    let words = words_of(message);
    let units = words.iter().filter(|word| matches!(word.as_str(), "hour" | "hours" | "hr" | "hrs" | "minute" | "minutes" | "min" | "mins")).count();
    let numbers = words.iter().filter(|word| is_number(word)).count();
    let more = !days_in(&words).is_empty() || words.iter().any(|word| NOT_PLAIN.contains(&word.as_str()));
    match parse_length(message) {
        Length::Minutes(minutes) if units == 1 && numbers <= 1 && !more => Some(minutes),
        _ => None,
    }
}

/// The clock times the message puts in the later half of the day, as minutes of the morning: 600 for
/// "10 at night". One it also names without that, as in "10 to 10 at night", is left out.
pub fn late_clocks(words: &[String]) -> Vec<u32> {
    let read = |(at, word): (usize, &String)| {
        let digits = word.trim_end_matches(char::is_alphabetic);
        let (hour, minute) = digits.split_once(':').unwrap_or((digits, "0"));
        let clock = hour.parse::<u32>().ok().filter(|hour| (1..12).contains(hour))? * 60 + minute.parse::<u32>().ok().filter(|m| *m < 60)?;
        let mut after = words[at + 1..].iter().take(4).take_while(|next| !is_number(next) && !next.starts_with("hour") && !next.starts_with("min"));
        // "1 at night" is right as it is.
        let late = |next: &String| matches!(next.as_str(), "pm" | "p.m" | "evening" | "afternoon") || (next == "night" && clock >= 360);
        Some((clock, word.ends_with("pm") || after.any(late)))
    };
    let clocks: Vec<(u32, bool)> = words.iter().enumerate().filter_map(read).collect();
    clocks.iter().filter(|(clock, late)| *late && !clocks.contains(&(*clock, false))).map(|(clock, _)| *clock).collect()
}

/// The user only asks whether they should do it.
pub fn doubts(message: &str) -> bool {
    let words = message.to_lowercase();
    ["should i ", "should we ", "i wonder", "thinking out loud"].iter().any(|ask| words.contains(ask))
}

/// A plain question with no word of a change in it: "And what rules do I have now?".
pub fn only_question(message: &str) -> bool {
    let words = words_of(message);
    let mut from = words.iter().map(String::as_str).skip_while(|word| ["and", "so", "ok", "okay", "hey", "hi", "hello", "but", "then"].contains(word));
    let asks = match (from.next(), from.next()) {
        (Some("what" | "how"), Some("about")) => false,
        (Some("do" | "did"), next) => matches!(next, Some("i" | "we" | "my")),
        (first, _) => matches!(first, Some("what" | "which" | "when" | "who" | "where" | "how" | "is" | "are" | "does")),
    };
    asks && !words.iter().any(|word| CHANGE_WORDS.contains(&word.as_str()))
}
