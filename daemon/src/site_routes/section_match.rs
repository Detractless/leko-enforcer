//! Section entries: a site entry with a path, such as `youtube.com/shorts` or `reddit.com/r/nba`,
//! blocks only that section. On YouTube, Reddit and X the entry and the page are compared by
//! route, so `m.youtube.com/shorts/ID`, `old.reddit.com/r/NBA/comments/1` and
//! `twitter.com/explore` are caught. On other sites the entry is a host and path prefix.

use super::{host_and_segments, route_of, RouteKind, SiteRoute};
use crate::evaluate::EvaluationRecord;

/// One enforced rule's section entry, as the daemon reads it from the rules file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SectionRule {
    pub rule_id: String,
    pub rule_name: String,
    pub entry: String,
}

/// True when a site entry names a path, not just a domain, as in `youtube.com/shorts`. A pasted
/// page link with a scheme, as in `https://news.example/a`, still means the whole site, as it did
/// before sections existed, unless it names a YouTube, Reddit or X section other than home.
pub fn is_section_entry(site: &str) -> bool {
    let site = site.trim().to_ascii_lowercase();
    if site.starts_with("http://") || site.starts_with("https://") {
        return route_of(&site).is_some_and(|route| route.kind != RouteKind::Home);
    }
    host_and_segments(&site).is_some_and(|(_, segments)| !segments.is_empty())
}

/// True when the entry's route covers the page's route: the same route, or a subreddit that
/// holds the post, or a profile that wrote the status. An entry with no name covers every name.
fn covers(entry: &SiteRoute, page: &SiteRoute) -> bool {
    if entry.site != page.site {
        return false;
    }
    let same_name = entry.name.is_none() || entry.name == page.name;
    let same_kind = entry.kind == page.kind
        || matches!((entry.kind, page.kind), (RouteKind::Subreddit, RouteKind::Post) | (RouteKind::Profile, RouteKind::Status));
    same_kind && same_name
}

/// True when the page URL falls inside the section entry.
pub fn matches_section(entry: &str, url: &str) -> bool {
    if !is_section_entry(entry) {
        return false;
    }
    if let Some(entry_route) = route_of(entry) {
        return route_of(url).is_some_and(|page| covers(&entry_route, &page));
    }
    let (Some((entry_host, entry_path)), Some((host, path))) = (host_and_segments(entry), host_and_segments(url)) else {
        return false;
    };
    let same_host = host == entry_host || host.ends_with(&format!(".{entry_host}"));
    same_host && path.len() >= entry_path.len() && path[..entry_path.len()] == entry_path[..]
}

/// The first enforced section rule that holds this page.
pub fn blocking_section<'a>(sections: &'a [SectionRule], url: &str) -> Option<&'a SectionRule> {
    sections.iter().find(|section| matches_section(&section.entry, url))
}

/// The BLOCK record for a section hit, decided before GLiDE and naming the rule.
pub fn section_record(url: &str, domain: &str, rule: &SectionRule, latency_ms: f64) -> EvaluationRecord {
    EvaluationRecord {
        url: url.to_string(),
        domain: domain.to_string(),
        verdict: "BLOCK".to_string(),
        policy_triggered: Some(rule.rule_name.clone()),
        shadow_mode: false,
        nsfw_overridable: false,
        latency_ms,
        cached: false,
    }
}
