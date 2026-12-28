//! Rule-on events in the pill: a "blocked" event and an "enforced" event show the same state,
//! and the flash text names the rule instead of saying "Blocked". The flash is for a pill at
//! rest: a rule that fires while the card is open or a turn runs closes and interrupts nothing.

use super::Controller;

impl Controller {
    /// True while the card is open or a turn runs (a hold, listening, thinking, speaking). The
    /// enforcer reports a rule every second while its app stays up, so a rule event then is dropped.
    pub(super) fn in_use(&self) -> bool {
        self.card.active || self.local_pressed || matches!(self.state.as_str(), "held" | "listening" | "thinking" | "speaking")
    }
}

#[cfg(test)]
mod tests {
    use super::Controller;
    use crate::state::Machine;
    use serde_json::json;

    /// A rule that fires every second must not close the card the user opened or the turn on it.
    #[test]
    fn a_rule_event_leaves_an_open_card_and_a_running_turn_alone() {
        for event in ["blocked", "enforced"] {
            // An empty card opened by a click stays open, at rest.
            let mut c = Controller::new(false);
            c.click_down(1000.0);
            c.pointer_up(1050.0);
            assert!(c.card.active, "the click opens the card");
            for n in 0..5 {
                c.handle_message(&json!({"state": event, "rule_name": "Study"}), 2000.0 + 1000.0 * n as f64);
            }
            assert!(c.card.active && c.card.visible(), "{event} closed the open card");
            assert_eq!(c.state, "idle", "{event} flashed over an open card");

            // A card with a reply keeps its turn.
            let mut c = Controller::new(false);
            c.handle_message(&json!({"state": "thinking", "query": "show my rules"}), 1000.0);
            c.handle_message(&json!({"type": "reply_card", "text": "You have one rule."}), 1500.0);
            c.handle_message(&json!({"state": "idle"}), 1600.0);
            let turns = c.thread.turns.len();
            c.handle_message(&json!({"state": event}), 2000.0);
            assert!(c.card.active && c.thread.turns.len() == turns, "{event} dropped the reply card");

            // A turn that is listening or thinking is not cut short.
            for busy in ["listening", "thinking"] {
                let mut c = Controller::new(false);
                c.handle_message(&json!({"state": busy}), 1000.0);
                c.handle_message(&json!({"state": event}), 1100.0);
                assert_eq!(c.state, busy, "{event} cut {busy} short");
            }

            // A pill at rest still flashes the rule.
            let mut c = Controller::new(false);
            c.handle_message(&json!({"state": event, "rule_name": "Study"}), 1000.0);
            assert_eq!((c.state.as_str(), c.rule_label.as_str()), ("blocked", "Study is on"));
        }
        // An error still ends the card, as before.
        let mut c = Controller::new(false);
        c.click_down(1000.0);
        c.pointer_up(1050.0);
        c.handle_message(&json!({"state": "error"}), 2000.0);
        assert_eq!(c.state, "error");
    }

    /// The state, text and size the pill shows for one rule-on event.
    fn shown(event: &str, name: Option<&str>) -> (String, String, u32, u32) {
        let mut machine = Machine::new(false);
        let mut value = json!({ "event": event });
        if let Some(name) = name {
            value["rule_name"] = json!(name);
        }
        let snap = machine.apply_value(&value, 100.0, 0.0);
        (snap.state, snap.text, snap.width, snap.height)
    }

    /// Checks: "blocked and enforced events show the same pill state"
    #[test]
    fn blocked_and_enforced_events_show_the_same_pill_state() {
        assert_eq!(shown("blocked", Some("Study")), shown("enforced", Some("Study")));
        assert_eq!(shown("enforced", Some("Study")), ("blocked".to_string(), "Study is on".to_string(), 55, 55));
        assert_eq!(shown("blocked", None).1, "Rule is on");
        assert_eq!(shown("enforced", Some("A very long rule name")).1, "Rule is on");
        println!("blocked and enforced events show the same pill state: ok");
    }
}
