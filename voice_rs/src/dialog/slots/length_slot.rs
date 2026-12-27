//! The length of a block: a number of minutes, until a clock time, until turned off, unclear
//! (asked about once, never defaulted) or not said at all.

use chrono::{DateTime, Duration, Timelike, Utc};
use leko_core::Moment;

use crate::dialog::setup::rule_view::clock_time;
use crate::dialog::spec;
use crate::dialog::spoken_length::{parse_length, say_minutes, Length};
use leko_core::domain::ProofNow;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Span {
    Minutes(u32),
    Until(DateTime<Utc>),
    AlwaysOn,
    Unclear,
    Absent,
}

const ALWAYS: &[&str] = &[
    "until i turn it off", "until you turn it off", "until i turn them off", "until i say so", "until i stop it",
    "until further notice", "always on", "no end", "all the time", "around the clock", "24 7",
];
/// One word that means always on. Heard only where a length was asked for: in a free sentence
/// "I always open it" is not a length.
const ALWAYS_WORDS: &[&str] = &["always", "forever", "permanently", "indefinitely"];

/// True when one of `phrases` stands in `text` as whole words: right after a "not" when `denied`,
/// and not after one otherwise.
fn says_one_of(text: &str, phrases: &[&str], denied: bool) -> bool {
    let plain: String = text.to_lowercase().chars().map(|c| if c.is_alphanumeric() { c } else { ' ' }).collect();
    let words: Vec<&str> = plain.split_whitespace().collect();
    phrases.iter().any(|phrase| {
        let run: Vec<&str> = phrase.split(' ').collect();
        // "isn't" and "don't" leave a lone "t" before the phrase.
        words.windows(run.len()).enumerate().any(|(at, heard)| heard == run.as_slice() && (at > 0 && matches!(words[at - 1], "not" | "t" | "never")) == denied)
    })
}

/// True when the answer to a length question says always on, also by one word ("forever").
pub fn says_always(text: &str) -> bool {
    says_one_of(text, ALWAYS, false) || says_one_of(text, ALWAYS_WORDS, false)
}

/// True when the answer names always on only to refuse it ("not always", "not all the time").
pub fn denies_always(text: &str) -> bool {
    !says_always(text) && (says_one_of(text, ALWAYS, true) || says_one_of(text, ALWAYS_WORDS, true))
}

/// The next local `hour:minute` after `now`. With no am or pm the nearer of the two is used.
fn next_clock(now: &Moment, hour: u32, minute: u32, half: Option<&str>) -> Option<DateTime<Utc>> {
    let local = now.utc.with_timezone(&now.zone);
    let hours: Vec<u32> = match half {
        Some(h) if h.starts_with('p') => vec![hour % 12 + 12],
        Some(_) => vec![hour % 12],
        None => vec![hour % 12, hour % 12 + 12],
    };
    let mut best: Option<DateTime<Utc>> = None;
    for h in hours {
        for day in 0..2 {
            let date = local.date_naive() + Duration::days(day);
            let Some(naive) = date.and_hms_opt(h, minute, 0) else { continue };
            let Some(at) = naive.and_local_timezone(now.zone).earliest() else { continue };
            let at = at.with_timezone(&Utc);
            if at > now.utc && best.is_none_or(|b| at < b) {
                best = Some(at);
            }
        }
    }
    best
}

/// Reads the length in `text` at `now`.
pub fn read_span(text: &str, now: &Moment) -> Span {
    let lower = text.to_lowercase();
    if says_one_of(text, ALWAYS, false) {
        return Span::AlwaysOn;
    }
    if lower.contains("until") {
        let Ok(re) = regex::Regex::new(r"\buntil (\d{1,2})(?::(\d\d))? ?(am|pm|a\.m\.|p\.m\.)?") else {
            return Span::Unclear;
        };
        let Some(c) = re.captures(&lower) else { return Span::Unclear };
        let hour: u32 = c[1].parse().unwrap_or(99);
        let minute: u32 = c.get(2).and_then(|m| m.as_str().parse().ok()).unwrap_or(0);
        if !(1..=12).contains(&hour) || minute > 59 {
            return Span::Unclear;
        }
        return next_clock(now, hour, minute, c.get(3).map(|m| m.as_str())).map_or(Span::Unclear, Span::Until);
    }
    match parse_length(text) {
        Length::Minutes(m) => Span::Minutes(m),
        Length::Unclear => Span::Unclear,
        Length::Absent => Span::Absent,
    }
}

/// "for 1 hour, until 3:42 PM", "until 5:00 PM" or "until you turn it off".
pub fn say_span(span: Span, now: &ProofNow) -> String {
    match span {
        Span::Minutes(m) => {
            let end = now.moment.utc + Duration::minutes(i64::from(m));
            spec::say("rules.span.for_until", &[("minutes", &say_minutes(m)), ("time", &clock_time(end, now))])
        }
        Span::Until(at) => {
            spec::say("rules.span.until", &[("time", &clock_time(at.with_nanosecond(0).unwrap_or(at), now))])
        }
        _ => spec::say("rules.span.always", &[]),
    }
}
