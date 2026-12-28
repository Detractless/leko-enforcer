//! Asks the daemon which web page was judged last. One plain HTTP GET with a hard 300 ms limit,
//! so a slow or missing daemon never holds up a tick.

use std::time::Duration;

pub use leko_core::io::judged_site::{daemon_addr, fetch_domain_from};

pub const DAEMON_ANSWER_LIMIT: Duration = Duration::from_millis(300);

/// The last page domain the daemon holds, or `None` when it has none or does not answer in time.
pub fn fetch_domain() -> Option<String> {
    fetch_domain_from(&daemon_addr(), DAEMON_ANSWER_LIMIT)
}
