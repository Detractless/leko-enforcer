//! Reads the answer to ask_schedule and applies the rule for every target kind: a tapped option
//! by its `value`, or a spoken length such as "two hours" or "until 5 pm".

use super::draft_of;
use crate::dialog::actions::apply_block;
use crate::dialog::actions::turn_steps::TurnIn;
use crate::dialog::actions::DialogueFrame;
use crate::dialog::slots::{read_span, Span};
use crate::dialog::spec::{self, dialogue_flow::ask, pick_option};

/// What the user chose: a length, Pomodoro, or nothing readable.
enum Chosen {
    Span(Span),
    Pomodoro,
    Unclear,
    Nothing,
}

fn choice(input: &TurnIn) -> Chosen {
    if let Some(node) = spec::node("ask_schedule") {
        if let Some(value) = pick_option(&node, input.text).and_then(|option| option.value.clone()) {
            return match value.as_str() {
                "pomodoro" => Chosen::Pomodoro,
                "always_on" => Chosen::Span(Span::AlwaysOn),
                other => other
                    .strip_prefix("minutes:")
                    .and_then(|n| n.parse().ok())
                    .map_or(Chosen::Nothing, |minutes| Chosen::Span(Span::Minutes(minutes))),
            };
        }
    }
    match read_span(input.text, &input.now.moment) {
        Span::Absent => Chosen::Nothing,
        Span::Unclear => Chosen::Unclear,
        span => Chosen::Span(span),
    }
}

/// The answer to ask_schedule, or None after the second miss.
pub fn answer(frame: &mut DialogueFrame, input: &TurnIn) -> Option<String> {
    let mut draft = draft_of(frame);
    let chosen = choice(input);
    match chosen {
        Chosen::Span(span) => draft.set_span(span),
        Chosen::Pomodoro => draft.pomodoro = true,
        Chosen::Unclear | Chosen::Nothing => {
            frame.draft = Some(draft);
            if matches!(chosen, Chosen::Unclear) {
                frame.next_open = Some("ask_schedule".to_string());
                return Some(spec::say("errors.ask_length_again", &[]));
            }
            // Nothing readable: the usual routing sees the words (a topic switch, a question).
            return None;
        }
    }
    frame.open = None;
    if !draft.has_target() {
        frame.draft = Some(draft);
        return Some(ask(frame, "pick_site", &[]));
    }
    Some(apply_block::apply(frame, draft, input.rules_path, &input.now))
}
