//! The guided setup rail: a 1 px line with a 12 px node per step. A finished step is a filled ink
//! node with a check; the active step is a hollow node with an ink border. Only finished steps and
//! the active step show, in the order asked. At the review stage the bottom bar offers Cancel and
//! a primary Save Rule.

use super::Setup;
use crate::native::inline_rules::card_shell::shell_layout::{bar, Btn, IconKind, Measure, Paint, Scene, BODY_PT, PAD_B, PAD_L, PAD_R, PAD_T, SMALL_PT, CARD_W};
use crate::native::inline_rules::card_shell::names_list::{count_line, value_h};
use crate::native::inline_rules::Hit;

pub const NODE: f64 = 12.0;
/// The widest a label may get before it wraps.
const LABEL_W: f64 = 80.0;
/// The least space between a label and its value.
pub const VALUE_GAP: f64 = 24.0;

/// The setup body, below the hairline. Each label hugs its node; each value is right-aligned so it
/// ends on the right padding, the same edge as the bar buttons, and wraps there when long.
pub fn body(m: Measure, setup: &Setup) -> Scene {
    let mut out = Scene::default();
    let label_x = PAD_L + NODE + 10.0;
    let mut y = PAD_T;
    let mut prev: Option<f64> = None;
    for (i, step) in setup.steps.iter().enumerate() {
        let shown = if step.chosen { step.value.as_str() } else { "Pending" };
        let (lw, lh) = m(&step.label, SMALL_PT, LABEL_W);
        let label_w = lw.ceil().min(LABEL_W);
        let value_x = label_x + label_w + VALUE_GAP;
        let value_w = CARD_W - PAD_R - value_x;
        let vh = value_h(m, shown, &step.names, value_w);
        let row_h = (vh.max(lh) + 8.0).max(24.0);
        let node = (PAD_L, y + 3.0, NODE, NODE);
        if let Some(top) = prev { out.line((PAD_L + 5.5, top, 1.0, node.1 - top), Paint::CloseBorder); }
        prev = Some(node.1 + NODE);
        if step.chosen {
            out.boxed(node, [NODE / 2.0; 4], Paint::Ink, Paint::Ink, 1.0, "node-done");
            out.icon(IconKind::Check, (node.0 + 2.0, node.1 + 2.0, NODE - 4.0, NODE - 4.0), Paint::Fill, 1.0);
        } else {
            out.boxed(node, [NODE / 2.0; 4], Paint::Clear, Paint::Ink, 1.0, "node-active");
        }
        out.text((label_x, y + 3.0, label_w, lh), &step.label, SMALL_PT, Paint::Muted, 1.0, false, true);
        if !count_line(m, &mut out, (value_x, y + 2.0, value_w), shown, &step.names, true) {
            out.text((value_x, y + 2.0, value_w, vh), shown, BODY_PT, if step.chosen { Paint::Ink } else { Paint::Muted }, 1.0, true, true);
        }
        out.hits.push(((PAD_L, y, CARD_W - PAD_L - PAD_R, row_h), Hit::Step(i)));
        y += row_h;
    }
    out.h = y + PAD_B;
    if setup.review {
        let btns = [Btn { label: "Cancel".into(), primary: false, opacity: 1.0, hit: Hit::Bar(0) }, Btn { label: "Save Rule".into(), primary: true, opacity: 1.0, hit: Hit::Bar(1) }];
        out.h = y + bar(m, y, "", &btns, &mut out);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native::inline_rules::card_shell::shell_layout::{fake, Piece, R};
    use crate::native::inline_rules::rule_setup::Step;

    fn step(field: &str, value: &str, chosen: bool) -> Step { Step { field: field.into(), label: field.to_uppercase(), value: value.into(), chosen, names: Default::default() } }

    fn names(scene: &Scene, wanted: &str) -> usize {
        scene.pieces.iter().filter(|p| matches!(p, Piece::Box { name, .. } if *name == wanted)).count()
    }

    /// AC-002: the rail shows done and active steps only, plus the review bar.
    #[test]
    fn rail_shows_done_and_active_steps_only_and_review_bar() {
        let setup = Setup { steps: vec![step("target", "Websites: youtube.com", true), step("schedule", "Always On", true), step("penalty", "", false)], review: false };
        let scene = body(&fake, &setup);
        assert_eq!((names(&scene, "node-done"), names(&scene, "node-active")), (2, 1));
        let checks = scene.pieces.iter().filter(|p| matches!(p, Piece::Icon { kind: IconKind::Check, paint: Paint::Fill, .. })).count();
        assert_eq!(checks, 2, "a check in each done node");
        let nodes: Vec<_> = scene.pieces.iter().filter_map(|p| match p { Piece::Box { r, fill, stroke, name, .. } if name.starts_with("node") => Some((r.2, r.3, *fill, *stroke)), _ => None }).collect();
        assert_eq!(nodes[0], (12.0, 12.0, Paint::Ink, Paint::Ink));
        assert_eq!(nodes[2], (12.0, 12.0, Paint::Clear, Paint::Ink));
        let rails = scene.pieces.iter().filter(|p| matches!(p, Piece::Line { r, paint: Paint::CloseBorder } if r.2 == 1.0)).count();
        assert_eq!(rails, 2, "one 1 px connector between each pair of nodes");
        assert_eq!(scene.hits.iter().filter(|(_, h)| matches!(h, Hit::Step(_))).count(), 3);
        assert!(!scene.hits.iter().any(|(_, h)| matches!(h, Hit::Bar(_))), "no bar before the review");
        let review = body(&fake, &Setup { steps: setup.steps[..2].to_vec(), review: true });
        let primary = review.pieces.iter().any(|p| matches!(p, Piece::Box { fill: Paint::Ink, name: "bar-button", .. }));
        let texts: Vec<&str> = review.pieces.iter().filter_map(|p| match p { Piece::Text { text, .. } => Some(text.as_str()), _ => None }).collect();
        assert!(primary && texts.contains(&"Cancel") && texts.contains(&"Save Rule"), "{texts:?}");
        assert_eq!(names(&review, "node-active"), 0, "the review has no active step");
    }

    /// Values, "Pending" included, end on the card's right padding and keep clear of their label.
    #[test]
    fn values_end_on_the_right_edge_and_keep_clear_of_their_label() {
        let long = "Websites: youtube.com, reddit.com, twitch.tv, x.com, instagram.com, tiktok.com, netflix.com";
        let setup = Setup { steps: vec![step("target", "Music", true), step("schedule", long, true), step("penalty", "", false)], review: false };
        let scene = body(&fake, &setup);
        let texts: Vec<(R, &str, bool)> = scene.pieces.iter().filter_map(|p| match p { Piece::Text { r, text, right, .. } => Some((*r, text.as_str(), *right)), _ => None }).collect();
        assert_eq!(texts.len(), 6, "a label and a value per step");
        for pair in texts.chunks(2) {
            let ((lr, label, label_right), (vr, value, value_right)) = (pair[0], pair[1]);
            assert!(!label_right && value_right, "labels sit left, values sit right: {label} {value}");
            assert_eq!(lr.0, PAD_L + NODE + 10.0, "{label} hugs its node");
            assert_eq!(vr.0 + vr.2, CARD_W - PAD_R, "{value} ends on the right padding");
            assert!(vr.0 >= lr.0 + lr.2 + VALUE_GAP, "{value} keeps {VALUE_GAP} pt from {label}");
        }
        assert_eq!(texts[5].1, "Pending");
        let (wrapped, one_line) = (texts[3].0 .3, texts[1].0 .3);
        assert!(wrapped > one_line, "a long value wraps instead of being cut");
    }
}
