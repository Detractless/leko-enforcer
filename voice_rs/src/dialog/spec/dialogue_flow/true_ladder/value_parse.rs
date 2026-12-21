//! Reads the typed answers of the value questions: routine days and hours, minutes a day and
//! sessions a day. An unclear input returns None, so the question asks again.

use leko_core::models::Window;

use crate::dialog::spoken_length::{small_number, unit_minutes};

fn tokens(text: &str) -> Vec<String> {
    text.to_lowercase()
        .split(|c: char| !(c.is_alphanumeric() || c == '.'))
        .map(|t| t.trim_matches('.'))
        .filter(|t| !t.is_empty())
        .map(str::to_string)
        .collect()
}

fn number(token: &str) -> Option<f64> {
    if token.chars().next().is_some_and(|c| c.is_ascii_digit()) {
        return token.parse().ok();
    }
    small_number(token)
}

/// Minutes a day: "45 minutes", "1 hour", "one and a half" is not read, a bare "30" is minutes.
/// A limit may be as long as `max` minutes (a day, a week or a month).
pub fn minutes_up_to(text: &str, max: u32) -> Option<u32> {
    let negative = regex::Regex::new(r"(?i)(?:^|\s)(?:[-−]\s*\d|minus\b|negative\b)").expect("valid negative amount regex");
    if negative.is_match(text) {
        return None;
    }
    let t = tokens(text);
    let from_unit = t.windows(2).find_map(|pair| Some(number(&pair[0])? * unit_minutes(&pair[1])?));
    let bare = || t.iter().find_map(|token| token.chars().all(|c| c.is_ascii_digit()).then(|| token.parse::<f64>().ok()).flatten());
    let value = from_unit.or_else(bare)?;
    (value >= 0.0 && value <= f64::from(max) && value.fract() == 0.0).then_some(value as u32)
}

/// Sessions a day: digits or a number word, at least one.
pub fn sessions(text: &str) -> Option<u32> {
    let value = tokens(text).iter().find_map(|token| number(token))?;
    (value >= 1.0 && value <= 100.0 && value.fract() == 0.0).then_some(value as u32)
}

/// Custom Pomodoro numbers in order: work minutes, break minutes, then cycles (4 when left out).
/// Work is 5 to 180, a break 1 to 60 and cycles 1 to 12; anything else is None.
pub fn pomodoro(text: &str) -> Option<(u32, u32, u32)> {
    let numbers: Vec<f64> = tokens(text).iter().filter_map(|token| number(token)).collect();
    let whole = |value: f64| (value.fract() == 0.0 && value >= 0.0).then_some(value as u32);
    let (work, rest) = (whole(*numbers.first()?)?, whole(*numbers.get(1)?)?);
    let cycles = numbers.get(2).map_or(Some(4), |value| whole(*value))?;
    let fits = (5..=180).contains(&work) && (1..=60).contains(&rest) && (1..=12).contains(&cycles);
    fits.then_some((work, rest, cycles))
}

const NAMES: [(&str, u32); 14] = [
    ("monday", 1), ("mon", 1), ("tuesday", 2), ("tue", 2), ("wednesday", 3), ("wed", 3), ("thursday", 4),
    ("thu", 4), ("friday", 5), ("fri", 5), ("saturday", 6), ("sat", 6), ("sunday", 7), ("sun", 7),
];

fn days_in(t: &[String]) -> Vec<u32> {
    let mut days: Vec<u32> = Vec::new();
    for token in t {
        let found: Vec<u32> = match token.as_str() {
            "weekdays" | "weekday" => (1..=5).collect(),
            "weekends" | "weekend" => vec![6, 7],
            "daily" | "everyday" => (1..=7).collect(),
            name => NAMES.iter().filter(|(n, _)| *n == name).map(|(_, d)| *d).collect(),
        };
        days.extend(found);
    }
    if t.windows(2).any(|pair| pair[0] == "every" && pair[1] == "day") {
        days.extend(1..=7);
    }
    days.sort_unstable();
    days.dedup();
    days
}

/// An hour word such as "9", "9am" or "5pm" with its optional meridiem: (hour, Some(is_pm)).
fn hour_of(token: &str, next: Option<&String>) -> Option<(u32, Option<bool>)> {
    let digits: String = token.chars().take_while(char::is_ascii_digit).collect();
    let suffix = &token[digits.len()..];
    let hour: u32 = digits.parse().ok()?;
    let meridiem = match (suffix, next.map(String::as_str)) {
        ("am", _) | ("", Some("am")) => Some(false),
        ("pm", _) | ("", Some("pm")) => Some(true),
        ("", _) => None,
        _ => return None,
    };
    Some((hour, meridiem))
}

fn minute_of(hour: u32, meridiem: Option<bool>) -> Option<u32> {
    if hour > 24 || (meridiem.is_some() && !(1..=12).contains(&hour)) {
        return None;
    }
    Some(match meridiem {
        Some(true) => (hour % 12 + 12) * 60,
        Some(false) => (hour % 12) * 60,
        None => hour * 60,
    })
}

/// Routine days and one window: "weekdays 9 to 5", "every day 8am to 6pm". Monday is 1.
pub fn routine(text: &str) -> Option<(Vec<u32>, Window)> {
    let t = tokens(text);
    let days = days_in(&t);
    let hours: Vec<(u32, Option<bool>)> =
        t.iter().enumerate().filter(|(_, tok)| tok.starts_with(|c: char| c.is_ascii_digit())).filter_map(|(i, tok)| hour_of(tok, t.get(i + 1))).collect();
    let (first, second) = (hours.first()?, hours.get(1)?);
    let start = minute_of(first.0, first.1)?;
    let mut end = minute_of(second.0, second.1)?;
    if end <= start && second.1.is_none() && second.0 <= 12 {
        end += 12 * 60;
    }
    (!days.is_empty() && start < end && end <= 24 * 60).then_some((days, Window { start_minute: start, end_minute: end }))
}
