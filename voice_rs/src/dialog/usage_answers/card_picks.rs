//! A pick on the held usage card: Today, 7 Days, Websites or Apps. The card is held whole in the
//! frame, so a pick only flips the view or the scope in it and sends it back in place; no file is
//! read and no new turn is spoken. A pick with no held card or an unknown id changes nothing.

use serde_json::Value;

use crate::dialog::actions::DialogueFrame;

/// The (field, value) a pick id sets; None for an id the card does not own.
pub fn parse(id: &str) -> Option<(&'static str, &'static str)> {
    match id {
        "view:today" => Some(("view", "today")),
        "view:week" => Some(("view", "week")),
        "scope:sites" => Some(("scope", "sites")),
        "scope:apps" => Some(("scope", "apps")),
        _ => None,
    }
}

/// Flips the held card and puts it in the frame payload as an in place answer. False when nothing
/// is held.
pub fn switch(frame: &mut DialogueFrame, field: &str, value: &str) -> bool {
    let Some(held) = frame.usage.as_mut() else { return false };
    held["usage_card"][field] = Value::from(value);
    let view = held["usage_card"]["view"].as_str().unwrap_or("today").to_string();
    let text = held["usage_card"]["settles"][view.as_str()].clone();
    held["settle"]["text"] = text;
    let mut out = held.clone();
    out["in_place"] = Value::from(true);
    frame.payload = Some(out);
    true
}
