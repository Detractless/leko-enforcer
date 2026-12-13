//! What Maeve says when the router calls a request unsupported: a boundary reply for the web,
//! another device or notifications, else the general one. This runs only after the router, so a
//! sentence the router understands as a rule is never refused here.

use crate::dialog::spec;

use super::phrases::{lists, plain_words};

/// The dialogue key for the unsupported request `text`.
pub fn unsupported_key(text: &str) -> &'static str {
    let lower = text.to_lowercase();
    let words = plain_words(text);
    let has = |kind: &str| {
        lists().get(&format!("boundary.{kind}")).is_some_and(|keys| {
            keys.iter().any(|key| if key.contains('.') || key.contains(':') { lower.contains(key.as_str()) } else { words.contains(key.as_str()) })
        })
    };
    if has("online") {
        "boundary.online"
    } else if has("device") {
        "boundary.device"
    } else if has("notifications") {
        "boundary.notifications"
    } else {
        "general.unsupported"
    }
}

/// The reply to an unsupported request.
pub fn unsupported_reply(text: &str) -> String {
    spec::say(unsupported_key(text), &[])
}
