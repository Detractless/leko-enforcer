//! Reads a spoken block length into minutes. It never guesses: a length it cannot read is
//! `Unclear` and Maeve asks again.

/// The longest block voice sets: one day.
pub const MAX_MINUTES: u32 = 24 * 60;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Length {
    /// A readable length, in minutes.
    Minutes(u32),
    /// The sentence talks about a length but it cannot be read as one.
    Unclear,
    /// The sentence says nothing about a length.
    Absent,
}

const UNSUPPORTED: &[&str] = &[
    "day", "days", "week", "weeks", "month", "months", "year", "years", "forever", "while", "tonight",
    "tomorrow", "until", "always", "indefinitely",
];

/// The words and numbers of a sentence, lower case, with the punctuation gone.
pub(super) fn tokens(text: &str) -> Vec<String> {
    text.to_lowercase()
        .split(|c: char| !(c.is_alphanumeric() || c == '.'))
        .map(|t| t.trim_matches('.'))
        .filter(|t| !t.is_empty())
        .map(str::to_string)
        .collect()
}

pub(super) fn unit_minutes(token: &str) -> Option<f64> {
    match token {
        "hour" | "hours" | "hr" | "hrs" => Some(60.0),
        "minute" | "minutes" | "min" | "mins" => Some(1.0),
        _ => None,
    }
}

pub(super) fn small_number(token: &str) -> Option<f64> {
    const ONES: [&str; 20] = [
        "zero", "one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten", "eleven", "twelve",
        "thirteen", "fourteen", "fifteen", "sixteen", "seventeen", "eighteen", "nineteen",
    ];
    if let Some(at) = ONES.iter().position(|w| *w == token) {
        return Some(at as f64);
    }
    let tens = ["twenty", "thirty", "forty", "fifty", "sixty", "seventy", "eighty", "ninety"];
    tens.iter().position(|w| *w == token).map(|at| (at as f64 + 2.0) * 10.0)
}

/// The number that ends at `end` (inclusive): digits, a number word, or "forty five".
fn number_ending_at(t: &[String], end: usize) -> Option<f64> {
    let last = &t[end];
    if last.chars().next().is_some_and(|c| c.is_ascii_digit()) {
        return last.parse::<f64>().ok();
    }
    let ones = small_number(last)?;
    if end >= 1 && ones < 10.0 && ones > 0.0 {
        if let Some(tens) = small_number(&t[end - 1]).filter(|v| *v >= 20.0 && v % 10.0 == 0.0) {
            return Some(tens + ones);
        }
    }
    Some(ones)
}

/// How many units the words before the unit at `i` say.
fn quantity_before(t: &[String], i: usize) -> Option<f64> {
    if i == 0 {
        return None;
    }
    let prev = t[i - 1].as_str();
    if prev == "half" {
        return Some(0.5);
    }
    if matches!(prev, "a" | "an") {
        return Some(if i >= 2 && t[i - 2] == "half" { 0.5 } else { 1.0 });
    }
    number_ending_at(t, i - 1)
}

/// "two and a half hours": the whole number, then "and a half", then the unit.
fn spoken_and_a_half(t: &[String], i: usize) -> Option<f64> {
    if i >= 4 && t[i - 1] == "half" && t[i - 2] == "a" && t[i - 3] == "and" {
        return number_ending_at(t, i - 4).map(|n| n + 0.5);
    }
    None
}

/// Reads the length in `text`.
pub fn parse_length(text: &str) -> Length {
    let t = tokens(text);
    let Some(i) = t.iter().position(|w| unit_minutes(w).is_some()) else {
        let talks_length = t.iter().any(|w| UNSUPPORTED.contains(&w.as_str()));
        return if talks_length { Length::Unclear } else { Length::Absent };
    };
    let unit = unit_minutes(&t[i]).unwrap_or(1.0);
    let mut quantity = spoken_and_a_half(&t, i).or_else(|| quantity_before(&t, i));
    if unit == 60.0 && t.get(i + 1..i + 4).is_some_and(|w| w == ["and", "a", "half"]) {
        quantity = quantity.map(|q| q + 0.5);
    }
    let Some(quantity) = quantity else {
        return Length::Unclear;
    };
    let minutes = quantity * unit;
    if minutes.fract() != 0.0 || minutes < 1.0 || minutes > f64::from(MAX_MINUTES) {
        return Length::Unclear;
    }
    Length::Minutes(minutes as u32)
}

/// "2 hours", "90 minutes", "1 hour and 30 minutes".
pub fn say_minutes(minutes: u32) -> String {
    let (hours, rest) = (minutes / 60, minutes % 60);
    let hour_text = |h: u32| format!("{h} hour{}", if h == 1 { "" } else { "s" });
    let minute_text = |m: u32| format!("{m} minute{}", if m == 1 { "" } else { "s" });
    match (hours, rest) {
        (0, m) => minute_text(m),
        (h, 0) => hour_text(h),
        (h, m) => format!("{} and {}", hour_text(h), minute_text(m)),
    }
}
