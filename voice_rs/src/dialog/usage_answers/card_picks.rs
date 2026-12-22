//! A pick on the held usage card: Websites or Apps, one day of the period ("day:3") or all of its
//! days again ("day:all"). The card is held whole in the frame, so a pick only sets the scope or
//! the day in it and sends it back in place; no file is read and no new turn is spoken. A pick
//! with no held card, an unknown id or a day the card does not hold changes nothing.

use serde_json::Value;

use crate::dialog::actions::DialogueFrame;

/// The (field, value) a pick id sets; None for an id the card does not own.
pub fn parse(id: &str) -> Option<(&'static str, String)> {
    match id.split_once(':')? {
        ("scope", value @ ("sites" | "apps")) => Some(("scope", value.to_string())),
        ("day", "all") => Some(("day", "all".to_string())),
        ("day", n) if n.len() <= 2 && n.parse::<u8>().is_ok() => Some(("day", n.to_string())),
        _ => None,
    }
}

/// Sets the scope or the day of the held card and puts it in the frame payload as an in place
/// answer. False when nothing is held or the day is not one of the card's.
pub fn switch(frame: &mut DialogueFrame, field: &str, value: &str) -> bool {
    let Some(held) = frame.usage.as_mut() else { return false };
    let card = &mut held["usage_card"];
    match (field, value.parse::<usize>()) {
        ("day", Ok(n)) if n < card["days"].as_array().map_or(0, Vec::len) => card["day"] = Value::from(n),
        ("day", Ok(_)) => return false,
        ("day", Err(_)) => card["day"] = Value::Null,
        _ => card[field] = Value::from(value),
    }
    let mut out = held.clone();
    out["in_place"] = Value::from(true);
    frame.payload = Some(out);
    true
}
