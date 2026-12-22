//! The edit card: a rail over Name, Target, Schedule, Penalty, Seal and Pass (plus Status when the
//! payload has it). A locked field shows an 11 px lock at 0.52 opacity and never expands. An
//! editable row opens its choice pills inline. The bottom bar counts the staged changes.

use super::Edit;
use crate::native::inline_rules::card_shell::shell_layout::{bar, Btn, IconKind, Measure, Paint, Scene, BODY_PT, CARD_W, PAD_L, PAD_R, PAD_T, SMALL_PT};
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
        let (_, vh) = m(&field.value, BODY_PT, value_w);
        let row_h = ROW_H.max(vh + 12.0);
        out.text((LABEL_X, y + (row_h - lh) / 2.0, LABEL_W, lh), &field.label, SMALL_PT, Paint::Muted, 1.0, false, true);
        out.text((VALUE_X, y + (row_h - vh) / 2.0, value_w, vh), &field.value, BODY_PT, Paint::Ink, 1.0, false, true);
        if field.locked {
            out.icon(IconKind::Padlock, (CARD_W - PAD_R - 11.0, y + (row_h - 11.0) / 2.0, 11.0, 11.0), Paint::Muted, LOCK_OPACITY);
        }
        out.hits.push(((0.0, y, CARD_W, row_h), Hit::FieldRow(i)));
        y += row_h;
        if edit.expanded == Some(i) && !field.locked && !field.choices.is_empty() {
            let mut x = VALUE_X;
            for (k, choice) in field.choices.iter().enumerate() {
                let w = (m(&choice.label, BODY_PT, 1.0e4).0 + 24.0).ceil();
                if x + w > CARD_W - PAD_R && x > VALUE_X { x = VALUE_X; y += PILL_H + 6.0; }
                let staged = edit.is_staged(&field.field, &choice.choice);
                let (fill, stroke, ink) = if staged { (Paint::Ink, Paint::Ink, Paint::Fill) } else { (Paint::Clear, Paint::CloseBorder, Paint::Ink) };
                out.boxed((x, y, w, PILL_H), [PILL_H / 2.0; 4], fill, stroke, 1.0, "choice-pill");
                let (tw, th) = m(&choice.label, BODY_PT, 1.0e4);
                out.text((x + (w - tw) / 2.0, y + (PILL_H - th) / 2.0, tw + 2.0, th), &choice.label, BODY_PT, ink, 1.0, false, false);
                out.hits.push(((x, y, w, PILL_H), Hit::Choice(i, k)));
                x += w + 6.0;
            }
            y += PILL_H + 8.0;
        }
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
        EditField { field: key.into(), label: key.to_uppercase(), value: "value".into(), locked, choices }
    }

    fn edit(expanded: Option<usize>, staged: usize) -> Edit {
        Edit { fields: vec![field("name", false, &[]), field("target", true, &[("a", "A")]), field("penalty", false, &[("force_close_penalty", "Force Close"), ("force_minimize_penalty", "Force Minimize")])], staged, staged_picks: vec![], expanded }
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
    }
}
