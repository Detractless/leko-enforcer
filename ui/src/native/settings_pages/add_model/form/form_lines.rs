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
        "file_gone" => "No file at that path",
        "not_a_file" => "That is a folder, not a model file",
        "bad_path" => "Start the path with / or ~/",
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

/// What a row draws as its hint: the faint words of a text row that holds nothing. The Key row has
/// none, and a row with words has none.
pub fn hint_for(field: Field, value: &str) -> &'static str { if field.is_text() && value.is_empty() { field.hint() } else { "" } }

/// What the page needs to draw one row's hint: the row's name (the hint starts after it), the hint
/// (empty when none shows) and whether the row is the File row, which has the folder mark.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RowHint { pub title: &'static str, pub hint: &'static str, pub file: bool }

/// One row's text: its name, then its value. A long value shows its end, where the typing is, cut
/// to fit the bar; a long path (File row) shows its end with three dots first, and leaves the room
/// of the folder mark. The key is `dots` dots and nothing else. A row with nothing in it is only its
/// name: the hint is drawn after it by the page. Nothing is painted for a caret: the real text box has its own.
pub fn row_text(field: Field, value: &str, dots: usize) -> String {
    let shown = if field == Field::Key { "\u{2022}".repeat(dots.min(MAX_DOTS)) } else { value.to_string() };
    if shown.is_empty() && field.is_text() { return field.title().to_string(); }
    let head = format!("{}: ", field.title());
    let room = if field == Field::File { line_room() - super::folder_mark::MARK_ROOM } else { line_room() };
    let chars: Vec<char> = shown.chars().collect();
    let cut = |from: usize| { let t: String = chars[from..].iter().collect(); if from > 0 && field == Field::File { format!("...{t}") } else { t } };
    let tail = (0..=chars.len()).map(cut).find(|t| name_width(&format!("{head}{t}")) <= room).unwrap_or_default();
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
        let want = [(Field::Model, "as the service names it"), (Field::Address, "https://..."), (Field::Name, "shown in your list"), (Field::Command, "as you type it in Terminal"), (Field::Link, "name or link"), (Field::File, "path to a .gguf file"), (Field::Key, "")];
        for (field, hint) in want { assert_eq!(field.hint(), hint, "{field:?}"); }
        for field in [Field::Service, Field::Address, Field::Model, Field::Key, Field::Name, Field::Command, Field::Link, Field::File, Field::Send] {
            assert!(!field.hint().contains("Type a message"), "{field:?}");
        }
        // The Key row shows no hint, and the rows with a box are exactly the text rows that have one.
        assert!(Field::Key.hint().is_empty());
        for field in [Field::Address, Field::Model, Field::Name, Field::Command, Field::Link, Field::File] { assert!(field.is_text() && !field.hint().is_empty(), "{field:?}"); }
    }

    #[test]
    fn every_empty_text_row_gives_its_hint_and_a_filled_row_or_the_key_row_gives_none() {
        use crate::native::settings_pages::add_model::form::{form_fields::Way, form_state::Form};
        let want = [(Field::Model, "as the service names it"), (Field::Address, "https://..."), (Field::Name, "shown in your list"), (Field::Command, "as you type it in Terminal"), (Field::Link, "name or link"), (Field::File, "path to a .gguf file")];
        for (field, hint) in want {
            assert_eq!(hint_for(field, ""), hint, "{field:?} empty");
            assert_eq!(hint_for(field, "x"), "", "{field:?} with words");
        }
        assert_eq!((hint_for(Field::Key, ""), hint_for(Field::Service, ""), hint_for(Field::Send, "")), ("", "", ""), "the Key row, the service and Add have none");
        // Whole forms, whichever row has the cursor: every empty text row gives its hint, the Key row none.
        for way in [Way::Key, Way::Tool, Way::Hub, Way::File] {
            let mut f = Form::new(way);
            for at in 0..f.rows().len() {
                f.tap(at);
                for (i, (row, fact)) in f.rows().iter().zip(f.hints()).enumerate() {
                    assert_eq!((fact.title, fact.file), (row.title(), *row == Field::File), "{way:?} lit {at} row {i}");
                    assert_eq!(fact.hint, if row.is_text() && *row != Field::Key { row.hint() } else { "" }, "{way:?} lit {at} row {i}: the hint does not depend on the lit row");
                }
            }
        }
        // A row that has words gives none; the others still do.
        let mut f = Form::new(Way::Tool);
        f.tap(0);
        f.paste("My tool");
        assert_eq!(f.hints().iter().map(|h| h.hint).collect::<Vec<_>>(), ["", "as you type it in Terminal", ""]);
        // Empty rows draw only their name; a row with words draws "Name: words".
        assert_eq!(f.lines()[1], "Command");
        assert_eq!(f.lines()[0], "Name: My tool");
    }

    #[test]
    fn a_long_path_is_cut_at_its_start_so_the_file_name_shows() {
        use crate::native::settings_pages::add_model::form::folder_mark::MARK_ROOM;
        let room = line_room() - MARK_ROOM;
        let short = "/data/a.gguf";
        assert_eq!(row_text(Field::File, short, 0), format!("File: {short}"), "a path that fits is whole");
        let long = format!("/Users/made-up/{}/models/the-model-file-q4.gguf", "deep-folder/".repeat(12));
        let shown = row_text(Field::File, &long, 0);
        assert!(shown.starts_with("File: ..."), "the dots come first: {shown}");
        assert!(shown.ends_with("the-model-file-q4.gguf"), "the file name shows: {shown}");
        assert!(name_width(&shown) <= room, "it keeps clear of the folder mark: {} against {room}", name_width(&shown));
        let tail = shown.trim_start_matches("File: ...");
        assert!(long.ends_with(tail) && !long.starts_with(tail), "what shows is the end of the path: {tail}");
        assert!(name_width(&format!("File: ...{}", &long[long.len() - tail.len() - 1..])) > room, "as much of the end as fits");
        // Other rows keep the old cut: the end, with no dots.
        let name = row_text(Field::Name, &"w".repeat(100), 0);
        assert!(name.starts_with("Name: w") && !name.contains("...") && name_width(&name) <= line_room());
        // Through a whole form, with no box in the row.
        use crate::native::settings_pages::add_model::form::{form_fields::Way, form_state::Form};
        let mut f = Form::new(Way::File);
        f.tap(0);
        f.paste(&long);
        assert!(f.lines()[0].starts_with("File: ...") && f.lines()[0].ends_with("q4.gguf"));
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
        let codes = ["bad_name", "not_found", "gated", "no_gguf", "split_files", "no_memory", "no_room", "no_limits", "no_runner", "bad_answer", "bad_file", "no_file", "file_gone", "not_a_file", "bad_path"];
        let lines: Vec<String> = codes.iter().map(|c| reason_line(c, &[])).collect();
        for (i, line) in lines.iter().enumerate() {
            assert!(line != GENERAL && !lines[..i].contains(line), "{}: {line}", codes[i]);
            assert_eq!(&fit(line), line, "{} is cut on the bar", codes[i]);
        }
    }
}
