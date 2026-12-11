//! Reads what the pill writes to stdout. A plain action sends its word; a footer answer sends
//! the whole line, so the option id and the typed text or path are not lost.

use std::io::{BufRead, BufReader, Read};
use std::sync::mpsc::Sender;

use serde_json::Value;

use super::line::is_footer_line;

/// What the main loop gets for one pill line: the footer line itself, or the action word.
pub fn action_of(line: &str) -> Option<String> {
    if is_footer_line(line) {
        return Some(line.to_string());
    }
    let value: Value = serde_json::from_str(line).ok()?;
    value.get("action").and_then(Value::as_str).map(str::to_string)
}

/// Forwards every line of the pill's stdout until it closes.
pub fn forward(stdout: impl Read, tx: Sender<String>) {
    for line in BufReader::new(stdout).lines().map_while(Result::ok) {
        if let Some(action) = action_of(&line) {
            let _ = tx.send(action);
        }
    }
}
