//! "What can you do?": the real actions in at most two sentences, in canonical words, with a
//! fixed example and nothing taken from the user's rules.

use crate::dialog::spec;

const ASKS: &[&str] = &[
    "what can you do", "what can you help with", "what can you help me with", "what do you do", "what are you able to do",
    "what can i ask you", "what can i ask", "what can i say", "what are your features", "how can you help", "how can you help me",
];

/// True when the plain sentence asks what Maeve can do.
pub fn asks(plain: &str) -> bool {
    let text = plain.strip_prefix("maeve ").unwrap_or(plain);
    let text = text.strip_prefix("so ").unwrap_or(text);
    ASKS.iter().any(|a| text == *a || text.strip_prefix(a).is_some_and(|rest| matches!(rest.trim(), "" | "maeve" | "for me" | "here")))
}

/// The capability reply: the same words for every setup, with no rule or target of the user's.
pub fn reply() -> String {
    spec::say("general.capability", &[])
}
