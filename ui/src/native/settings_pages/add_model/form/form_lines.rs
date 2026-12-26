//! The plain words of the add forms: each row's text, the line of each state and one line for each
//! reason an add can fail. Every line is cut to fit the bar. A key shows only as dots.

use super::form_fields::Field;
use crate::native::model_strip::strip_sizes::name_width;
use crate::native::settings_pages::one_model::info_lines::narrow_room as line_room;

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
        "key_chars" => "A key has only plain letters, numbers and signs",
        "no_model" if close.is_empty() => "No model with that name",
        "no_model" => return format!("No model with that name. Try {}", close.join(", ")),
        "offline" => "No connection",
        "slow" => "The service was too slow",
        "bad_address" | "not_https" => "The address must start with https",
        "missing_field" | "bad_field" => FILL_IN,
        "bad_name" => "That is not a Hugging Face name or link",
        "not_found" => "Hugging Face has no model with that name",
        "gated" => "That model needs a login on Hugging Face",
        "no_gguf" => "That model has no GGUF file to use",
        "split_files" => "That model comes in several parts",
        "no_memory" => "Too big for the memory of this Mac",
        "no_room" => "Not enough free space for that model",
        "no_limits" => "Could not check the room on this Mac",
        "no_runner" => "Needs llama.cpp on this Mac",
        "bad_answer" => "Hugging Face gave no usable answer",
        "bad_file" => "That file is not a model this app can use",
        "no_file" => "Choose a file first",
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

/// One row's text: its name, then its value. A long value shows its end, where the typing is, cut
/// to fit the bar. The key is `dots` dots and nothing else. Nothing is painted for a caret: the
/// real text box has its own.
pub fn row_text(field: Field, value: &str, dots: usize) -> String {
    let shown = if field == Field::Key { "\u{2022}".repeat(dots.min(MAX_DOTS)) } else { value.to_string() };
    let head = format!("{}: ", field.title());
    let chars: Vec<char> = shown.chars().collect();
    let tail = (0..=chars.len()).map(|from| chars[from..].iter().collect::<String>())
        .find(|t| name_width(&format!("{head}{t}")) <= line_room()).unwrap_or_default();
    format!("{head}{tail}")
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

    #[test]
    fn each_form_row_has_its_own_hint_and_none_says_type_a_message() {
        let want = [(Field::Model, "as the service names it"), (Field::Address, "https://..."), (Field::Name, "shown in your list"), (Field::Command, "as you type it in Terminal"), (Field::Link, "name or link"), (Field::Key, "")];
        for (field, hint) in want { assert_eq!(field.hint(), hint, "{field:?}"); }
        for field in [Field::Service, Field::Address, Field::Model, Field::Key, Field::Name, Field::Command, Field::Link, Field::File, Field::Send] {
            assert!(!field.hint().contains("Type a message"), "{field:?}");
        }
        // The Key row shows no hint, and the rows with a box are exactly the text rows that have one.
        assert!(Field::Key.hint().is_empty());
        for field in [Field::Address, Field::Model, Field::Name, Field::Command, Field::Link] { assert!(field.is_text() && !field.hint().is_empty(), "{field:?}"); }
    }

    #[test]
    fn no_row_paints_a_bar_character() {
        use crate::native::settings_pages::add_model::form::{form_fields::Way, form_state::Form};
        for field in [Field::Service, Field::Address, Field::Model, Field::Key, Field::Name, Field::Command, Field::Link, Field::File] {
            for value in ["", "abc", &"long text ".repeat(40)] {
                let line = row_text(field, value, 5);
                assert!(!line.contains('|'), "{field:?}: {line}");
                assert!(line.starts_with(field.title()) && name_width(&line) <= line_room(), "a row shows its name first and fits the bar: {line}");
            }
        }
        assert!(row_text(Field::Name, &"w".repeat(100), 0).ends_with('w'), "a long text shows its end");
        // Whole forms: the lit row, a box in it or not, a typed row and a failed one.
        for way in [Way::Key, Way::Tool, Way::Hub, Way::File] {
            for boxed in [false, true] {
                let mut f = Form::new(way);
                f.boxed = boxed;
                f.key(0, Some('a'), false);
                f.key(36, None, false);
                assert!(f.lines().iter().all(|l| !l.contains('|')), "{way:?} boxed {boxed}: {:?}", f.lines());
            }
        }
    }

    #[test]
    fn each_refusal_of_a_local_model_has_its_own_line_and_fits_the_bar() {
        let codes = ["bad_name", "not_found", "gated", "no_gguf", "split_files", "no_memory", "no_room", "no_limits", "no_runner", "bad_answer", "bad_file", "no_file"];
        let lines: Vec<String> = codes.iter().map(|c| reason_line(c, &[])).collect();
        for (i, line) in lines.iter().enumerate() {
            assert!(line != GENERAL && !lines[..i].contains(line), "{}: {line}", codes[i]);
            assert_eq!(&fit(line), line, "{} is cut on the bar", codes[i]);
        }
    }
}
