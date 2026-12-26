//! The edit card: a rail over Name, Target, Schedule, Penalty, Seal and Pass (plus Status when the
//! payload has it). A locked field shows an 11 px lock at 0.52 opacity and never expands. An
//! editable row opens its choice pills inline. The bottom bar counts the staged changes.

use super::Edit;
use crate::native::inline_rules::card_shell::shell_layout::{bar, Btn, IconKind, Measure, Paint, Scene, BODY_PT, CARD_W, PAD_L, PAD_R, PAD_T, SMALL_PT};
use crate::native::inline_rules::card_shell::names_list::{count_line, value_h};
use crate::native::inline_rules::Hit;

pub const ROW_H: f64 = 32.0;
pub const PILL_H: f64 = 24.0;
pub const LOCK_OPACITY: f32 = 0.52;
const LABEL_X: f64 = PAD_L;
const LABEL_W: f64 = 84.0;
const VALUE_X: f64 = PAD_L + LABEL_W + 8.0;

/// "N changes ready", with the singular for one.
pub fn ready_note(n: usize) -> String { format!("{n} change{} ready", if n == 1 { "" } else { "s" }) }

/// The edit body, below the hairline.
pub fn body(m: Measure, edit: &Edit) -> Scene {
    let mut out = Scene::default();
    let value_w = CARD_W - PAD_R - VALUE_X - 20.0;
    let mut y = PAD_T - 3.0;
    for (i, field) in edit.fields.iter().enumerate() {
        let (_, lh) = m(&field.label, SMALL_PT, LABEL_W);
        // A long value wraps inside its room and makes the row taller.
        // A closed row shows the staged choice; an open one shows only its choices.
        let value = edit.shown_value(i);
        let vh = if value.is_empty() { 0.0 } else { value_h(m, &value, &field.names, value_w) };
        let row_h = ROW_H.max(vh + 12.0);
        out.text((LABEL_X, y + (row_h - lh) / 2.0, LABEL_W, lh), &field.label, SMALL_PT, Paint::Muted, 1.0, false, true);
        let vy = y + (row_h - vh) / 2.0;
        if !value.is_empty() && !count_line(m, &mut out, (VALUE_X, vy, value_w), &value, &field.names, false) {
            out.text((VALUE_X, vy, value_w, vh), &value, BODY_PT, Paint::Ink, 1.0, false, true);
        }
        if field.locked {
            out.icon(IconKind::Padlock, (CARD_W - PAD_R - 11.0, y + (row_h - 11.0) / 2.0, 11.0, 11.0), Paint::Muted, LOCK_OPACITY);
        }
        let row = ((0.0, y, CARD_W, row_h), Hit::FieldRow(i));
        y += row_h;
        if edit.is_open(i) {
            let mut x = VALUE_X;
            // With no value to show, the first choice sits beside the label.
            if value.is_empty() { y -= (row_h + PILL_H) / 2.0; }
            for (k, choice) in field.choices.iter().enumerate() {
                let w = (m(&choice.label, BODY_PT, 1.0e4).0 + 24.0).ceil();
                if x + w > CARD_W - PAD_R && x > VALUE_X { x = VALUE_X; y += PILL_H + 6.0; }
                let staged = edit.is_filled(field, choice);
                let (fill, stroke, ink) = if staged { (Paint::Ink, Paint::Ink, Paint::Fill) } else { (Paint::Clear, Paint::CloseBorder, Paint::Ink) };
                out.boxed((x, y, w, PILL_H), [PILL_H / 2.0; 4], fill, stroke, 1.0, "choice-pill");
                let (tw, th) = m(&choice.label, BODY_PT, 1.0e4);
                out.text((x + (w - tw) / 2.0, y + (PILL_H - th) / 2.0, tw + 2.0, th), &choice.label, BODY_PT, ink, 1.0, false, false);
                out.hits.push(((x, y, w, PILL_H), Hit::Choice(i, k)));
                x += w + 6.0;
            }
            y += PILL_H + 8.0;
        }
        // After its choices: the first area under a click wins, and a choice may sit on the row.
        out.hits.push(row);
    }
    let btns = [Btn { label: "Cancel".into(), primary: false, opacity: 1.0, hit: Hit::Bar(0) }, Btn { label: "Save Changes".into(), primary: true, opacity: 1.0, hit: Hit::Bar(1) }];
    out.h = y + bar(m, y, &ready_note(edit.staged), &btns, &mut out);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native::inline_rules::card_shell::shell_layout::{fake, Piece};
    use crate::native::inline_rules::edit_cards::{Choice, EditField};

    fn field(key: &str, locked: bool, choices: &[(&str, &str)]) -> EditField {
        let choices = choices.iter().map(|(c, l)| Choice { id: format!("set:{key}:{c}"), choice: c.to_string(), label: l.to_string() }).collect();
        EditField { field: key.into(), label: key.to_uppercase(), value: "value".into(), locked, choices, names: Default::default() }
    }

    fn edit(expanded: Option<usize>, staged: usize) -> Edit {
        Edit { fields: vec![field("name", false, &[]), field("target", true, &[("a", "A")]), field("penalty", false, &[("force_close_penalty", "Force Close"), ("force_minimize_penalty", "Force Minimize")])], staged, staged_picks: vec![], waiting: vec![], expanded }
    }

    fn texts(scene: &Scene) -> Vec<String> {
        scene.pieces.iter().filter_map(|p| match p { Piece::Text { text, .. } => Some(text.clone()), _ => None }).collect()
    }

    /// AC-007: locked rows do not expand, and the bottom bar counts the staged changes.
    #[test]
    fn locked_rows_do_not_expand_and_bottom_bar_counts_changes() {
        let locks: Vec<_> = body(&fake, &edit(None, 0)).pieces.into_iter().filter_map(|p| match p { Piece::Icon { kind: IconKind::Padlock, r, opacity, .. } => Some((r.2, opacity)), _ => None }).collect();
        assert_eq!(locks, vec![(11.0, 0.52)], "one lock for the one locked field");
        let closed = body(&fake, &edit(None, 0));
        assert!(!closed.hits.iter().any(|(_, h)| matches!(h, Hit::Choice(..))), "no pills until a row opens");
        let locked_open = body(&fake, &edit(Some(1), 0));
        assert!(!locked_open.hits.iter().any(|(_, h)| matches!(h, Hit::Choice(..))), "a locked row never expands");
        assert_eq!(locked_open.h, closed.h);
        let open = body(&fake, &edit(Some(2), 2));
        let pills: Vec<_> = open.hits.iter().filter(|(_, h)| matches!(h, Hit::Choice(2, _))).collect();
        assert_eq!(pills.len(), 2);
        assert!(open.h > closed.h);
        assert!(texts(&open).contains(&"2 changes ready".to_string()), "{:?}", texts(&open));
        assert_eq!(ready_note(1), "1 change ready");
        let primary = open.pieces.iter().any(|p| matches!(p, Piece::Box { fill: Paint::Ink, name: "bar-button", .. }));
        assert!(primary && texts(&open).contains(&"Save Changes".to_string()) && texts(&open).contains(&"Cancel".to_string()));
        assert_eq!(texts(&closed).iter().filter(|t| *t == "value").count(), 3, "a closed row shows its value");
        assert_eq!(texts(&open).iter().filter(|t| *t == "value").count(), 3, "a value that is no choice stays shown, so nothing is hidden");
    }

    /// The Description row shows all 200 characters wrapped, never cut, and the card with the other
    /// six rows and the bar stays well under the tallest bar.
    #[test]
    fn a_200_character_description_wraps_on_the_edit_card_and_the_card_stays_short() {
        let words = "ab cd ".repeat(32) + "ab cd ef";
        assert_eq!(words.chars().count(), 200);
        let mut fields: Vec<EditField> = ["name", "target", "schedule", "penalty", "seal", "pass"].iter().map(|k| field(k, false, &[])).collect();
        let mut note = field("description", false, &[]);
        (note.label, note.value) = ("Description (not saved)".into(), words.clone());
        fields.push(note);
        let long = body(&fake, &Edit { fields: fields.clone(), staged: 1, staged_picks: vec![], waiting: vec![], expanded: None });
        fields[6].value = "short".into();
        let short = body(&fake, &Edit { fields, staged: 0, staged_picks: vec![], waiting: vec![], expanded: None });
        assert!(texts(&long).contains(&words), "the whole description is one wrapped text");
        assert!(texts(&long).contains(&"Description (not saved)".to_string()), "a model's words are marked as not saved");
        assert!(long.h - short.h <= 6.0 * 15.0 && long.h < 400.0, "the row grows by its lines only: {} against {}", long.h, short.h);
        assert!(long.pieces.iter().all(|p| !matches!(p, Piece::Text { r, .. } if r.0 < 0.0 || r.0 + r.2 > CARD_W)), "inside the card");
    }

    fn penalty_card(value: &str, staged: &[(&str, &str)], expanded: Option<usize>) -> Edit {
        let mut f = field("penalty", false, &[("force_close_penalty", "Force Close"), ("force_minimize_penalty", "Force Minimize"), ("warn", "Warn")]);
        f.value = value.into();
        let staged_picks: Vec<_> = staged.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect();
        Edit { fields: vec![f], staged: staged_picks.len(), staged_picks, waiting: vec![], expanded }
    }

    fn filled(scene: &Scene) -> Vec<String> {
        let boxes: Vec<_> = scene.pieces.iter().filter_map(|p| match p { Piece::Box { fill: Paint::Ink, name: "choice-pill", r, .. } => Some(*r), _ => None }).collect();
        scene.pieces.iter().filter_map(|p| match p {
            Piece::Text { text, r, .. } if boxes.iter().any(|b| r.0 >= b.0 && r.0 <= b.0 + b.2 && r.1 >= b.1 && r.1 <= b.1 + b.3) => Some(text.clone()),
            _ => None,
        }).collect()
    }

    /// AC-004: an open row shows each choice once, the set one filled, and a pick closes it.
    #[test]
    fn an_open_row_shows_each_choice_once_and_a_pick_closes_it() {
        let count = |s: &Scene, t: &str| texts(s).iter().filter(|x| *x == t).count();
        let closed = body(&fake, &penalty_card("Force Close", &[], None));
        assert_eq!(count(&closed, "Force Close"), 1, "a closed row shows the value once");
        let open = body(&fake, &penalty_card("Force Close", &[], Some(0)));
        for label in ["Force Close", "Force Minimize", "Warn"] { assert_eq!(count(&open, label), 1, "{label} shows once: {:?}", texts(&open)); }
        assert_eq!(filled(&open), vec!["Force Close".to_string()], "the current value's choice is filled");
        let mid = |want: &str| open.pieces.iter().find_map(|p| match p { Piece::Text { r, text, .. } if text == want => Some(r.1 + r.3 / 2.0), _ => None }).unwrap();
        assert!((mid("PENALTY") - mid("Force Close")).abs() < 1.0, "the first choice sits beside the label");
        let order: Vec<Hit> = open.hits.iter().map(|(_, h)| *h).filter(|h| !matches!(h, Hit::Bar(_))).collect();
        assert_eq!(order, [Hit::Choice(0, 0), Hit::Choice(0, 1), Hit::Choice(0, 2), Hit::FieldRow(0)], "a click on a choice picks it, not the row");
        let staged = [("penalty", "force_minimize_penalty")];
        let open_staged = body(&fake, &penalty_card("Force Close", &staged, Some(0)));
        for label in ["Force Close", "Force Minimize", "Warn"] { assert_eq!(count(&open_staged, label), 1, "{label} shows once"); }
        assert_eq!(filled(&open_staged), vec!["Force Minimize".to_string()], "the staged choice is filled");
        let shut = body(&fake, &penalty_card("Force Close", &staged, None));
        assert_eq!((count(&shut, "Force Minimize"), count(&shut, "Force Close")), (1, 0), "a closed row shows the staged choice as its value");
        let odd = body(&fake, &penalty_card("Custom", &[], Some(0)));
        assert_eq!(count(&odd, "Custom"), 1, "a value that matches no choice stays shown");
        assert!(filled(&odd).is_empty());
        let mut e = penalty_card("Force Close", &[], Some(0));
        assert!(matches!(e.click(Hit::Choice(0, 1)), crate::native::inline_rules::Act::Send(_)));
        assert_eq!(e.expanded, None, "a pick closes the row");
    }
}
