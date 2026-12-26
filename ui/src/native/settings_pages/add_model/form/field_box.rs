//! The plain rules of the real text box that sits in the lit text row of an add form: what the
//! box may hold (one line, the field's own limit, no line break in the Key row) and which
//! keys leave it for the form. No drawing here, so each rule is checked fast.

use super::form_fields::{push_all, Field};
use super::form_state::Form;

const TAB: u16 = 48;
const RETURN: u16 = 36;
const ENTER: u16 = 76;
const ESC: u16 = 53;
const DOWN: u16 = 125;
const UP: u16 = 126;

/// What `field` keeps of the words in its box: one line (a line break reads as a space), cut to the
/// field's limit. A key keeps every printable letter and loses its line breaks (they are no part of a key).
pub fn reconcile(field: Field, in_box: &str) -> String {
    let flat: String = in_box.chars().map(|c| if field != Field::Key && matches!(c, '\n' | '\r' | '\u{2028}' | '\u{2029}') { ' ' } else { c }).collect();
    let mut kept = String::new();
    push_all(field, &mut kept, &flat);
    kept
}

/// True when the open box takes this key itself (letters, Left, Right, select all, copy, paste ...).
/// Tab, Return, Up, Down and Esc leave the box: the form moves, sends or steps back.
pub fn left_to_box(form: &Form, code: u16) -> bool { form.boxed && !matches!(code, TAB | RETURN | ENTER | ESC | DOWN | UP) }

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native::settings_pages::add_model::form::form_fields::Way;
    use crate::native::settings_pages::add_model::form::form_state::Step;

    fn tool_form() -> Form {
        let mut f = Form::new(Way::Tool);
        (f.boxed, f.rest) = (true, false);
        f
    }

    #[test]
    fn tab_return_and_the_arrows_leave_the_box_for_the_next_row() {
        let mut f = tool_form();
        // Letters, Left, Right, and the key codes of select all, copy and paste are the box's own.
        for code in [0u16, 8, 9, 12, 123, 124, 51] { assert!(left_to_box(&f, code), "key {code} goes to the box"); }
        // Tab, Return and the arrows leave it; Esc too, so the page steps back.
        for code in [TAB, RETURN, ENTER, ESC, DOWN, UP] { assert!(!left_to_box(&f, code), "key {code} leaves the box"); }
        assert!(!left_to_box(&Form::new(Way::Tool), 0), "with no box a letter is the form's");
        // The form takes the keys that left: Tab and Down go to the next row, Up and Shift-Tab back, nothing is typed.
        assert_eq!((f.key(TAB, None, false), f.focus), (Step::Stay, 1));
        assert_eq!((f.key(UP, None, false), f.focus), (Step::Stay, 0));
        assert_eq!((f.key(DOWN, None, false), f.focus), (Step::Stay, 1));
        assert_eq!((f.key(TAB, None, true), f.focus), (Step::Stay, 0));
        assert_eq!(f.from_box(Field::Name, "tool"), "tool");
        assert_eq!((f.key(RETURN, None, false), f.focus), (Step::Stay, 1), "Return on a middle row goes on to the next row");
        assert_eq!(f.from_box(Field::Command, "/usr/bin/true"), "/usr/bin/true");
        assert!(matches!(f.key(RETURN, None, false), Step::Send(p) if p.contains("/usr/bin/true")), "Return on the last row sends");
        assert_eq!(f.key(ESC, None, false), Step::Leave, "Esc steps back");
        assert!(f.lines().iter().all(|l| !l.contains('\t')), "Tab typed nothing");
    }

    #[test]
    fn typed_and_pasted_text_keeps_each_fields_limit() {
        for field in [Field::Name, Field::Model, Field::Address, Field::Command, Field::Link, Field::Key] {
            let kept = reconcile(field, &"a".repeat(5000));
            assert_eq!(kept.chars().count(), field.limit(), "{field:?}: a paste of 5000 letters is cut to the limit");
            let broken = reconcile(field, &format!("first\nsecond\r\nthird{}", "b".repeat(2000)));
            assert!(broken.chars().count() <= field.limit() && !broken.chars().any(char::is_control), "{field:?}: one line only");
        }
        assert_eq!(reconcile(Field::Name, "one\ntwo"), "one two", "a line break reads as a space");
        assert_eq!(reconcile(Field::Name, "qwen "), "qwen ", "a space typed at the end stays");
        assert_eq!(reconcile(Field::Key, "  sk-a\"b c\n"), "  sk-a\"b c", "a key keeps every printable letter, and only its line break goes");
        // Typed one letter at a time, the form stops at the limit and the box is told what it holds now.
        let mut f = tool_form();
        let mut shown = String::new();
        for _ in 0..80 { shown.push('x'); shown = f.from_box(Field::Name, &shown); }
        assert_eq!(shown.chars().count(), Field::Name.limit());
        assert_eq!(f.lines()[0], "Name:", "under the box the row paints only its name and colon");
        assert_eq!(f.from_box(Field::Name, &"y".repeat(5000)).chars().count(), Field::Name.limit());
    }
}
