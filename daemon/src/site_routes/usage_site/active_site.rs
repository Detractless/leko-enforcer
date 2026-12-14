//! The last web page the daemon judged, kept in memory for `GET /api/active-site`.
//! It never expires with age: only a newer page replaces it.

use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

use leko_core::services::usage_days::normalize_domain;
use serde_json::{json, Value};

#[derive(Default)]
pub struct ActiveSite {
    last: Mutex<Option<(String, u64)>>,
}

fn unix_ms() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |elapsed| elapsed.as_millis() as u64)
}

impl ActiveSite {
    /// Remember the site of `url`. Only http and https pages count: `chrome://`, `about:`,
    /// `file:` and anything else without a web host leave the last site as it was.
    pub fn record(&self, url: &str) {
        let trimmed = url.trim().to_lowercase();
        if !(trimmed.starts_with("http://") || trimmed.starts_with("https://")) {
            return;
        }
        let Some(domain) = normalize_domain(&trimmed) else { return };
        *self.last.lock().unwrap_or_else(|poisoned| poisoned.into_inner()) = Some((domain, unix_ms()));
    }

    /// `{"domain": "youtube.com", "seen_at": unix_ms}`, or `{"domain": null}` before any page.
    pub fn to_json(&self) -> Value {
        match &*self.last.lock().unwrap_or_else(|poisoned| poisoned.into_inner()) {
            Some((domain, seen_at)) => json!({ "domain": domain, "seen_at": seen_at }),
            None => json!({ "domain": null }),
        }
    }
}
