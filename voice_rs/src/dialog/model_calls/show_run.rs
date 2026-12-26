//! Runs a model's show call with the cards Instant shows: the rules table with its count line, the
//! card of one rule, or the usage card with the opening line Instant says. The reply is the app's
//! own line and the model's words are dropped. Nothing here saves anything or asks a model again.

use std::path::Path;

use crate::dialog::actions::setup_answers::rule_list;
use crate::dialog::setup::LiveSetupSnapshot;
use crate::dialog::actions::turn_steps::TurnIn;
use crate::dialog::actions::DialogueFrame;
use crate::dialog::rule_form::{description_entry, payload};
use crate::dialog::spec;
use crate::dialog::usage_answers::card_payload;

use super::shown_card::Shown;

/// Puts the card of rule `id` in the frame and returns the line that opens it; None when the rule
/// is gone. A model's show call and a click on a row of the rules table both end here.
pub fn rule_card(frame: &mut DialogueFrame, snap: &LiveSetupSnapshot, id: &str, rules_path: &Path) -> Option<String> {
    let view = snap.rule(id)?;
    let card = payload::rule_view(&view.rule, view.sealed_now);
    frame.payload = Some(description_entry::with_saved(card, &view.rule, rules_path, None));
    frame.shown_rule_ids = vec![id.to_string()];
    frame.last_rule_id = Some(id.to_string());
    Some(spec::say("status.show_rule", &[("name", &view.name)]))
}

/// Puts the card in the frame and returns the app's line for it. A rules file or a day file that
/// cannot be read is said plainly and no card is shown; no rule at all gives the offer to make one.
pub fn run(shown: &Shown, frame: &mut DialogueFrame, input: &TurnIn) -> String {
    let snap = input.snap();
    match shown {
        Shown::Rules => rule_list(frame, &snap),
        Shown::Rule(id) => {
            if snap.unreadable {
                return spec::say("errors.unreadable", &[]);
            }
            rule_card(frame, &snap, id, input.rules_path).unwrap_or_else(|| spec::say("edit.rule_gone", &[]))
        }
        Shown::Usage(period) => {
            let card = card_payload::build(input.rules_path, &input.now, *period);
            if card["usage_card"]["state"] != "ok" {
                return spec::say("usage.unreadable", &[]);
            }
            let line = card_payload::opening_line(&card);
            frame.usage = Some(card.clone());
            frame.payload = Some(card);
            frame.next_open = Some("usage_card".to_string());
            line
        }
    }
}
