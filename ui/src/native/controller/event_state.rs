//! Rule-on events in the pill: a "blocked" event and an "enforced" event show the same state,
//! and the flash text names the rule instead of saying "Blocked".

#[cfg(test)]
mod tests {
    use crate::state::Machine;
    use serde_json::json;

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

    /// AC-014: "blocked and enforced events show the same pill state"
    #[test]
    fn blocked_and_enforced_events_show_the_same_pill_state() {
        assert_eq!(shown("blocked", Some("Study")), shown("enforced", Some("Study")));
        assert_eq!(shown("enforced", Some("Study")), ("blocked".to_string(), "Study is on".to_string(), 92, 28));
        assert_eq!(shown("blocked", None).1, "Rule is on");
        assert_eq!(shown("enforced", Some("A very long rule name")).1, "Rule is on");
        println!("blocked and enforced events show the same pill state: ok");
    }
}
