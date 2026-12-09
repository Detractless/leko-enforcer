//! Short plain spoken lines for the browser guard: the grace warning, the close notice, the
//! protection status and the repair summary. Browser names only, never bundle ids; no dashes.

use super::guard_files::{BrowserProtection, GuardEvent, GuardEventKind, GuardStatus};

/// "A", "A and B", "A, B and C".
pub fn join_names(names: &[String]) -> String {
    match names {
        [] => String::new(),
        [one] => one.clone(),
        [rest @ .., last] => format!("{} and {last}", rest.join(", ")),
    }
}

/// The spoken line for one guard event.
pub fn event_line(event: &GuardEvent) -> String {
    match event.kind {
        GuardEventKind::Warning => format!(
            "{} is not protected by Leko. It will close in {} seconds unless the Leko extension is on.",
            event.name,
            event.seconds_left.max(1)
        ),
        GuardEventKind::Closed => format!("{} was closed because the Leko extension was not on.", event.name),
    }
}

fn verb(names: &[String]) -> &'static str {
    if names.len() == 1 {
        "is"
    } else {
        "are"
    }
}

/// The spoken answer to "is my browser protected", from the enforcer's status file. `None` means
/// the status file is missing, bad or too old.
pub fn status_line(status: Option<&GuardStatus>, now_ms: i64) -> String {
    let Some(status) = status.filter(|status| status.is_current(now_ms)) else {
        return "I cannot check browser protection right now. The Leko enforcer is not running.".to_string();
    };
    if status.browsers.is_empty() {
        return "No browsers are running right now.".to_string();
    }
    let pick = |wanted: &[BrowserProtection]| -> Vec<String> {
        status.browsers.iter().filter(|entry| wanted.contains(&entry.protection)).map(|entry| entry.name.clone()).collect()
    };
    let protected = pick(&[BrowserProtection::Protected]);
    let unprotected = pick(&[BrowserProtection::Unprotected, BrowserProtection::Closing]);
    let starting = pick(&[BrowserProtection::StartingUp]);
    let mut sentences = Vec::new();
    if !protected.is_empty() {
        sentences.push(format!("{} {} protected.", join_names(&protected), verb(&protected)));
    }
    if !unprotected.is_empty() {
        sentences.push(format!("{} {} not protected.", join_names(&unprotected), verb(&unprotected)));
    }
    if !starting.is_empty() {
        sentences.push(format!("{} {} starting up.", join_names(&starting), verb(&starting)));
    }
    sentences.join(" ")
}

/// The spoken and printed summary of a host manifest repair.
pub fn repair_line(written: &[String], unchanged: &[String]) -> String {
    match (written.is_empty(), unchanged.is_empty()) {
        (true, true) => "No supported browsers are installed, so there was nothing to fix.".to_string(),
        (true, false) => format!("Browser protection was already set up for {}.", join_names(unchanged)),
        (false, true) => format!("Fixed browser protection for {}.", join_names(written)),
        (false, false) => format!(
            "Fixed browser protection for {}. It was already set up for {}.",
            join_names(written),
            join_names(unchanged)
        ),
    }
}
