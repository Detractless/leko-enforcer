//! The website of the tab in front: a browser must be the front app, and the daemon must name the
//! page it judged last within 300 ms. Anything else is "no active site" and the caller falls back
//! to the normal site question.

use std::time::Duration;

use leko_core::io::judged_site::{daemon_addr, fetch_domain_from};

use crate::dialog::candidates::front_app;

const ANSWER_LIMIT: Duration = Duration::from_millis(300);

/// The domain of the front browser tab, or None when no browser is in front, the daemon does not
/// answer in time, it holds no page or the page is not a web address.
pub fn domain() -> Option<String> {
    if !front_app::browser_in_front() {
        return None;
    }
    let found = fetch_domain_from(&daemon_addr(), ANSWER_LIMIT)?;
    found.contains('.').then_some(found)
}
