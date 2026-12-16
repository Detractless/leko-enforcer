//! Short plain spoken lines for the browser guard: the grace warning, the close notice, the
//! protection status and the repair summary. Browser names only, never bundle ids; no dashes.

//! Every sentence here is a key in the `[browser]` section of `voice_rs/dialogue/maeve.toml`.

use super::guard_files::{BrowserProtection, GuardEvent, GuardEventKind, GuardStatus};
use crate::domain::dialogue_lookup::say;

/// A name that is safe to say aloud: a bundle id (dots, no spaces) or an empty name becomes
/// the dialogue's `browser.browser_fallback`, so an id such as com.openai.codex is never read out.
pub fn speakable_name(name: &str) -> String {
    let name = name.trim();
    if name.is_empty() || (name.contains('.') && !name.contains(' ')) {
        say("browser.browser_fallback", &[])
    } else {
        name.to_string()
    }
}

/// Upper-case the first letter, for a name that starts a sentence ("a browser" becomes "A browser").
fn sentence_start(text: String) -> String {
    let mut chars = text.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().chain(chars).collect(),
        None => text,
    }
}

/// "A", "A and B", "A, B and C".
pub fn join_names(names: &[String]) -> String {
    match names {
        [] => String::new(),
        [one] => one.clone(),
        [rest @ .., last] => say("browser.join_and", &[("first", &rest.join(", ")), ("second", last)]),
    }
}

/// The spoken line for one guard event.
pub fn event_line(event: &GuardEvent) -> String {
    let browser = speakable_name(&event.name);
    let stem = match event.kind {
        GuardEventKind::Closed => return sentence_start(say("browser.closed", &[("browser", &browser)])),
        GuardEventKind::ClosedPrivate => return sentence_start(say("browser.closed_private", &[("browser", &browser)])),
        GuardEventKind::Restored => return sentence_start(say("browser.restored", &[("browser", &browser)])),
        GuardEventKind::RestoredPrivate => return sentence_start(say("browser.restored_private", &[("browser", &browser)])),
        GuardEventKind::Warning => "browser.warning",
        GuardEventKind::WarningPrivate => "browser.warning_private",
    };
    let left = event.seconds_left.max(1);
    let key = if left == 1 { format!("{stem}_one") } else { stem.to_string() };
    sentence_start(say(&key, &[("browser", &browser), ("seconds", &left.to_string())]))
}

/// The key for a one-or-many sentence: `browser.protected_one` or `browser.protected_many`.
fn count_key(stem: &str, names: &[String]) -> String {
    format!("browser.{stem}_{}", if names.len() == 1 { "one" } else { "many" })
}

fn names_line(stem: &str, names: &[String]) -> String {
    sentence_start(say(&count_key(stem, names), &[("browsers", &join_names(names))]))
}

/// The spoken answer to "is my browser protected", from the enforcer's status file. `None` means
/// the status file is missing, bad or too old.
pub fn status_line(status: Option<&GuardStatus>, now_ms: i64) -> String {
    let Some(status) = status.filter(|status| status.is_current(now_ms)) else {
        return say("browser.cannot_check", &[]);
    };
    if status.browsers.is_empty() {
        return say("browser.none_running", &[]);
    }
    let pick = |wanted: &[BrowserProtection]| -> Vec<String> {
        status.browsers.iter().filter(|entry| wanted.contains(&entry.protection)).map(|entry| speakable_name(&entry.name)).collect()
    };
    let protected = pick(&[BrowserProtection::Protected]);
    let unprotected = pick(&[BrowserProtection::Unprotected, BrowserProtection::Closing]);
    let starting = pick(&[BrowserProtection::StartingUp]);
    let mut sentences = Vec::new();
    if !protected.is_empty() {
        sentences.push(names_line("protected", &protected));
    }
    if !unprotected.is_empty() {
        sentences.push(names_line("unprotected", &unprotected));
    }
    if !starting.is_empty() {
        sentences.push(names_line("starting", &starting));
    }
    sentences.join(" ")
}

/// The spoken and printed summary of a host manifest repair.
pub fn repair_line(written: &[String], unchanged: &[String]) -> String {
    match (written.is_empty(), unchanged.is_empty()) {
        (true, true) => say("browser.repair_none", &[]),
        (true, false) => say("browser.repair_already", &[("browsers", &join_names(unchanged))]),
        (false, true) => say("browser.repair_fixed", &[("browsers", &join_names(written))]),
        (false, false) => say(
            "browser.repair_fixed_and_already",
            &[("written", &join_names(written)), ("unchanged", &join_names(unchanged))],
        ),
    }
}
