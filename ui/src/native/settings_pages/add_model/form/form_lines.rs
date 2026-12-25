//! The plain words of the add forms: each row's text, the line of each state and one line for each
//! reason an add can fail. Every line is cut to fit the bar. A key shows only as dots.

use super::form_fields::Field;
use crate::native::model_strip::strip_sizes::name_width;
use crate::native::settings_pages::one_model::info_lines::line_room;

pub const ADD: &str = "Add";
pub const CHECKING: &str = "Checking";
pub const FILL_IN: &str = "Fill in every row";
const GENERAL: &str = "That model could not be added";
/// The most dots a key shows as, however long it is.
const MAX_DOTS: usize = 24;

/// The one line for a reason code the helper gives. An unknown code gets the general line.
pub fn reason_line(why: &str, close: &[String]) -> String {
    let line = match why {
        "bad_key" | "key_refused" | "no_key" => "That key was refused",
        "no_model" if close.is_empty() => "No model with that name",
        "no_model" => return format!("No model with that name. Try {}", close.join(", ")),
        "offline" => "No connection",
        "slow" => "The service was too slow",
        "bad_address" | "not_https" => "The address must start with https",
        "missing_field" | "bad_field" => FILL_IN,
        "tool_missing" => "That command was not found",
        "tool_not_run" | "tool_failed" | "empty" => "That command did not run",
        "redirect" | "too_big" | "limit" | "service_error" => "That service did not answer well",
        "list_broken" | "list_save" | "keychain" => "Could not save it on this Mac",
        _ => GENERAL,
    };
    line.to_string()
}

/// `text` as it is drawn: whole when it fits the bar, else cut with three dots on the end.
pub fn fit(text: &str) -> String {
    let room = line_room();
    if name_width(text) <= room { return text.to_string(); }
    let chars: Vec<char> = text.chars().collect();
    (0..chars.len()).rev().map(|n| format!("{}...", chars[..n].iter().collect::<String>().trim_end()))
        .find(|t| name_width(t) <= room).unwrap_or_else(|| "...".to_string())
}

/// One row's text: its name, then its value; the lit text row ends in a bar for the caret. A long
/// value shows its end, where the typing is. The key is `dots` dots and nothing else.
pub fn row_text(field: Field, value: &str, dots: usize, lit: bool) -> String {
    let shown = if field == Field::Key { "\u{2022}".repeat(dots.min(MAX_DOTS)) } else { value.to_string() };
    let caret = if lit && field.is_text() { "|" } else { "" };
    let head = format!("{}: ", field.title());
    let chars: Vec<char> = shown.chars().collect();
    let tail = (0..=chars.len()).map(|from| chars[from..].iter().collect::<String>())
        .find(|t| name_width(&format!("{head}{t}{caret}")) <= line_room()).unwrap_or_default();
    format!("{head}{tail}{caret}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_reason_has_its_plain_line_and_an_unknown_one_the_general_line() {
        assert_eq!(reason_line("key_refused", &[]), "That key was refused");
        assert_eq!(reason_line("no_model", &[]), "No model with that name");
        assert_eq!(reason_line("no_model", &["gpt-4o".to_string()]), "No model with that name. Try gpt-4o");
        assert_eq!(reason_line("offline", &[]), "No connection");
        assert_eq!(reason_line("tool_missing", &[]), "That command was not found");
        assert_eq!(reason_line("never_heard_of_it", &[]), GENERAL);
    }
}
