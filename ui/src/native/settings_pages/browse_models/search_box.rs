//! Plain rules for the Browse search box, the real text box that sits in the field: how high the
//! field is, where the box stands inside it, and how a paste is cut to one line of at most 200
//! characters. No drawing here, so each rule is checked fast.

use crate::native::model_strip::strip_sizes::BUTTON_PAD;

/// The field is this high: a border, a magnifier and the box.
pub const FIELD_H: f64 = 36.0;
/// The magnifier and its gap at the left of the field, past the field's own side padding.
pub const MAGNIFIER_W: f64 = 21.0;
/// The most a person can type or paste into the box.
pub const MAX_CHARS: usize = 200;

/// The box's room in bar coordinates, `(x, y, w, h)`, for a field row `field` (its own x, y, w, h):
/// right of the magnifier, as high as the field, with the field's side padding at both ends.
/// The text box centers its one line inside this room.
pub fn box_room(field: (f64, f64, f64, f64)) -> (f64, f64, f64, f64) {
    let left = BUTTON_PAD + MAGNIFIER_W;
    (field.0 + left, field.1, (field.2 - left - BUTTON_PAD).max(1.0), field.3)
}

/// Moves a room from bar coordinates to window coordinates, given where the bar's corner is.
pub fn in_window(room: (f64, f64, f64, f64), bar: (f64, f64)) -> (f64, f64, f64, f64) { (room.0 + bar.0, room.1 + bar.1, room.2, room.3) }

fn is_break(c: char) -> bool { matches!(c, '\n' | '\r' | '\u{2028}' | '\u{2029}') }

/// What the box may hold: one line of at most 200 characters. With a line break in it, the first
/// line that has words is kept, without the blank end it had; control marks become spaces or go.
/// Text with no break is kept as typed, so a space at its end stays while the user types.
pub fn one_line(text: &str) -> String {
    let line: String = if text.chars().any(is_break) {
        text.split(is_break).map(str::trim).find(|l| !l.is_empty()).unwrap_or("").to_string()
    } else {
        text.to_string()
    };
    line.chars().filter_map(|c| if c == '\t' { Some(' ') } else if c.is_control() { None } else { Some(c) }).take(MAX_CHARS).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::corner_column::page_width::WIDE_W;
    use crate::native::model_strip::strip_sizes::ROWS_X;
    use crate::native::settings_pages::browse_models::browse_rows::rows;
    use crate::native::settings_pages::browse_models::search_state::Browse;
    use crate::native::settings_pages::page_sizes::row_rect_of;

    #[test]
    fn the_box_sits_inside_the_field_and_long_text_stays_on_one_line() {
        // The field at the wide page's width is 36 points high and the box lies wholly inside it.
        let field = row_rect_of(&rows(&Browse::default()), 0).unwrap();
        assert_eq!((field.0, field.2, field.3), (ROWS_X, WIDE_W - 2.0 * ROWS_X, FIELD_H));
        let room = box_room(field);
        assert!(room.0 >= field.0 + BUTTON_PAD + MAGNIFIER_W, "the box starts right of the magnifier");
        assert!(room.0 + room.2 <= field.0 + field.2 - BUTTON_PAD + 1e-9, "the box ends inside the field's right padding");
        assert!((room.1, room.3) == (field.1, FIELD_H), "the box is as high as the field, so the first row is never covered");
        let placed = in_window(room, (-72.0, 300.0));
        assert_eq!((placed.0, placed.1, placed.2, placed.3), (room.0 - 72.0, room.1 + 300.0, room.2, room.3));
        // Text longer than the box stays one line of at most 200 characters: a paste with breaks or 5000 letters.
        for pasted in ["a".repeat(5000), format!("first line\n{}\nthird", "b".repeat(400)), "\n\n  name \r\n second".to_string(), "x\u{2028}y\u{2029}z".to_string()] {
            let one = one_line(&pasted);
            assert!(one.chars().count() <= MAX_CHARS && !one.chars().any(|c| c.is_control() || is_break(c)), "{pasted:.20}");
        }
        assert_eq!(one_line("\n\n  name \r\n second"), "name", "the first line with words is kept");
        assert_eq!(one_line("a\tb\u{7}c"), "a bc");
        assert_eq!(one_line("qwen "), "qwen ", "a space typed at the end stays");
        assert_eq!(one_line(""), "");
    }
}
