//! The shape of one day file and the rule for naming a site.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

/// One Mac app on one day.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct AppDay {
    pub name: String,
    pub seconds: u64,
    pub opens: u32,
}

/// One website on one day. Site time is a view inside a browser's app time, never added to it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SiteDay {
    pub seconds: u64,
    pub opens: u32,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct DayFile {
    #[serde(default)]
    pub apps: BTreeMap<String, AppDay>,
    #[serde(default)]
    pub sites: BTreeMap<String, SiteDay>,
}

impl DayFile {
    /// The Mac total for the day: app seconds only, so a site is never counted a second time.
    pub fn mac_total(&self) -> u64 {
        self.apps.values().map(|app| app.seconds).sum()
    }
}

/// A site name for the day file: the host of an http or https page (or a bare host), lowercased,
/// with `www.` and any port removed. Browser pages, files and other schemes give `None`.
pub fn normalize_domain(raw: &str) -> Option<String> {
    let text = raw.trim().to_lowercase();
    let rest = match text.split_once("://") {
        Some((scheme, rest)) if scheme == "http" || scheme == "https" => rest,
        Some(_) => return None,
        None => {
            let after_colon = text.split_once(':').map(|(_, after)| after);
            let is_port = after_colon.is_none_or(|after| {
                let port = after.split('/').next().unwrap_or_default();
                !port.is_empty() && port.chars().all(|c| c.is_ascii_digit())
            });
            if !is_port {
                return None;
            }
            text.as_str()
        }
    };
    let host = rest.split(['/', '?', '#']).next().unwrap_or_default();
    let host = host.rsplit('@').next().unwrap_or_default();
    let host = host.split(':').next().unwrap_or_default().trim_end_matches('.');
    let host = host.strip_prefix("www.").unwrap_or(host);
    let valid = !host.is_empty() && !host.starts_with('.') && host.chars().all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-');
    valid.then(|| host.to_string())
}
