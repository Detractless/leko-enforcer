//! Reply text as reveal tokens: each word keeps its trailing spaces and carries a weight
//! that sets how long it stays on screen while the reply is read out.

use serde_json::Value;

#[derive(Clone, Debug, PartialEq)]
pub struct Token {
    pub text: String,
    pub weight: f64,
}

pub fn token_weight(token: &str) -> f64 {
    let t = token.trim();
    let letters = t.chars().filter(|c| c.is_ascii_alphabetic()).count() as f64;
    let digits = t.chars().filter(|c| c.is_ascii_digit()).count() as f64;
    let pause = match t.chars().last() {
        Some('.' | '!' | '?') => 4.2,
        Some(',' | ';' | ':') => 2.0,
        _ => 0.0,
    };
    1.6 + letters + digits * 2.2 + pause
}

/// Splits like the JS regex `/\S+\s*/g`: each word keeps its trailing spaces.
pub fn tokenize(text: &str) -> Vec<Token> {
    let mut out: Vec<Token> = Vec::new();
    let mut cur = String::new();
    for ch in text.chars() {
        let ends_in_space = cur.chars().last().is_some_and(char::is_whitespace);
        if !ch.is_whitespace() && ends_in_space {
            out.push(Token { weight: token_weight(&cur), text: std::mem::take(&mut cur) });
        }
        if !ch.is_whitespace() || !cur.is_empty() { cur.push(ch); }
    }
    if !cur.is_empty() { out.push(Token { weight: token_weight(&cur), text: cur }); }
    out
}

/// The `word_timings_ms` list of a voice message, empty when it has none.
pub fn timings_of(event: &Value) -> Vec<f64> {
    event.get("word_timings_ms").and_then(Value::as_array)
        .map(|a| a.iter().filter_map(Value::as_f64).collect()).unwrap_or_default()
}
