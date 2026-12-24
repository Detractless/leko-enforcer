//! The set-up page of each tool. The addresses are one fixed table; only an address from the table
//! is ever handed to the system `open` command, and an id with no entry opens nothing. The same
//! page is not opened twice within a few seconds, so two quick taps open one page.

use std::collections::HashMap;
use std::process::{Command, Stdio};
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// One https address per tool: the vendor's own page about its command line tool. The Gemini entry
/// is the page of the `agy` command the app starts.
pub const PAGES: [(&str, &str); 3] = [
    ("claude", "https://docs.anthropic.com/en/docs/claude-code/overview"),
    ("gemini", "https://antigravity.google/"),
    ("codex", "https://developers.openai.com/codex/cli"),
];

/// The command that opens an address. A test points `LEKO_OPEN_COMMAND` at a stand-in.
const OPEN_ENV: &str = "LEKO_OPEN_COMMAND";
const AGAIN: Duration = Duration::from_secs(5);

static RECENT: Mutex<Option<HashMap<String, Instant>>> = Mutex::new(None);

/// The address of the tool's set-up page, or None when the table has no entry for `id`.
pub fn page_of(id: &str) -> Option<&'static str> {
    PAGES.iter().find(|(tool, _)| *tool == id).map(|(_, url)| *url)
}

/// Forgets the pages opened lately (tests).
pub fn forget_recent() {
    if let Ok(mut recent) = RECENT.lock() {
        *recent = None;
    }
}

/// Opens the set-up page of `id` once. Returns the address handed to the command, or None when the
/// id has no entry, the page was opened a moment ago or the command did not start.
pub fn open_page(id: &str) -> Option<&'static str> {
    let url = page_of(id)?;
    {
        let mut guard = RECENT.lock().ok()?;
        let recent = guard.get_or_insert_with(HashMap::new);
        if recent.get(id).is_some_and(|at| at.elapsed() < AGAIN) {
            return None;
        }
        recent.insert(id.to_string(), Instant::now());
    }
    let command = std::env::var(OPEN_ENV).ok().filter(|c| !c.trim().is_empty()).unwrap_or_else(|| "open".to_string());
    match Command::new(&command).arg(url).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status() {
        Ok(_) => Some(url),
        Err(why) => {
            eprintln!("[leko-voice] model: the set-up page of {id} was not opened: {why}");
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_fixed_https_set_up_pages_are_ever_opened() {
        assert_eq!(PAGES.len(), 3);
        for (id, url) in PAGES {
            assert!(url.starts_with("https://") && !url.contains(char::is_whitespace), "{id}: {url}");
            assert_eq!(page_of(id), Some(url));
        }
        for other in ["", "instant", "Claude", "claude ", "https://example.com", "../claude", "claude;rm"] {
            assert_eq!(page_of(other), None, "{other:?} has no entry");
        }
        // An id with no entry reaches no command at all, so nothing is opened.
        forget_recent();
        assert_eq!(open_page("https://example.com"), None);
        assert_eq!(open_page("instant"), None);
    }
}
