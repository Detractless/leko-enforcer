//! "What can you do?": the real actions in at most two sentences, with one of the user's own
//! rules as the example when there is one.

use crate::dialog::block_sites::say_site;
use crate::dialog::setup::LiveSetupSnapshot;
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

/// The capability reply, with a real rule as the example when the setup has one.
pub fn reply(snap: &LiveSetupSnapshot) -> String {
    if snap.unreadable {
        return spec::say("general.capability", &[]);
    }
    let on = || snap.rules.iter().filter(|v| v.enabled);
    if let Some((view, site)) = on().find_map(|v| v.sites.first().map(|s| (v, s))) {
        return spec::say("general.capability_with_site", &[("rule", &view.name), ("site", &say_site(site))]);
    }
    match on().chain(snap.rules.iter()).next() {
        Some(view) => spec::say("general.capability_with_rule", &[("rule", &view.name)]),
        None => spec::say("general.capability", &[]),
    }
}
