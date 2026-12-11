//! The one site list parser, for typed text and uploaded files alike. It splits on newlines,
//! commas and semicolons, drops comments, blank lines, line ends and a byte order mark, cleans
//! each entry to `host` or `host/path`, removes duplicates and keeps section targets with their path.

use crate::dialog::actions::joined;
use crate::dialog::block_sites::named_sites;
use crate::dialog::spec;

/// The most sites one list may add.
pub const MAX_SITES: usize = 200;

/// How many sites the schedule question and the bubble name before "and N more".
const SHOWN: usize = 3;

/// What a list held.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Parsed {
    /// Clean, unique sites in the order given, at most `MAX_SITES`.
    pub sites: Vec<String>,
    /// Entries that were not a domain or a domain path, as written.
    pub rejected: Vec<String>,
    /// True when the list held more than `MAX_SITES` sites.
    pub truncated: bool,
}

impl Parsed {
    /// How many entries were skipped.
    pub fn skipped(&self) -> usize {
        self.rejected.len()
    }
}

/// The text of `line` before its first `#`.
fn without_comment(line: &str) -> &str {
    line.split('#').next().unwrap_or("")
}

fn host_ok(host: &str) -> bool {
    let labels: Vec<&str> = host.split('.').collect();
    let tld_ok = labels.last().is_some_and(|tld| tld.len() >= 2 && tld.chars().all(|c| c.is_ascii_alphabetic() || c == '-'));
    labels.len() >= 2
        && tld_ok
        && labels.iter().all(|label| {
            !label.is_empty()
                && !label.starts_with('-')
                && !label.ends_with('-')
                && label.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
        })
}

/// One entry cleaned to `host` or `host/path`, or None when it is not a site.
pub fn clean_entry(entry: &str) -> Option<String> {
    let lower = entry.trim().trim_matches(|c| c == '"' || c == '\'').to_lowercase();
    if lower.is_empty() || lower.contains(char::is_whitespace) {
        return None;
    }
    let rest = lower.split_once("://").map_or(lower.as_str(), |(_, rest)| rest);
    let rest = rest.split(['?', '#']).next().unwrap_or("");
    let rest = rest.strip_prefix("www.").unwrap_or(rest).trim_end_matches('/');
    let (host, path) = rest.split_once('/').unwrap_or((rest, ""));
    let path_ok = path.chars().all(|c| c.is_ascii_alphanumeric() || "-_./~%".contains(c)) && !path.contains("//");
    (host_ok(host) && path_ok).then(|| rest.to_string())
}

/// Parses a whole list. Header rows and other junk land in `rejected`.
pub fn parse(text: &str) -> Parsed {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let mut out = Parsed::default();
    for line in text.lines() {
        for entry in without_comment(line).split([',', ';']).map(str::trim).filter(|e| !e.is_empty()) {
            match clean_entry(entry) {
                Some(site) if out.sites.contains(&site) => {}
                Some(_) if out.sites.len() >= MAX_SITES => out.truncated = true,
                Some(site) => out.sites.push(site),
                None => out.rejected.push(entry.to_string()),
            }
        }
    }
    out
}

/// The sites typed into a box: every valid entry, plus any spoken site name among the rest
/// ("youtube" for youtube.com). The second value is true when the list held real domains.
pub fn typed(text: &str) -> (Vec<String>, bool) {
    let parsed = parse(text);
    let listed = !parsed.sites.is_empty();
    let mut sites = parsed.sites;
    for rejected in &parsed.rejected {
        for site in named_sites(rejected) {
            if !sites.contains(&site) {
                sites.push(site);
            }
        }
    }
    (sites, listed)
}

/// A short way to say `sites`: all of them up to three, else the first two and a count.
pub fn short_list(sites: &[String]) -> String {
    if sites.len() <= SHOWN {
        return joined(sites);
    }
    let shown = sites[..2].join(", ");
    let more = (sites.len() - 2).to_string();
    spec::say("errors.list_short", &[("shown", &shown), ("more", &more)])
}
