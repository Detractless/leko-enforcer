//! Pure Rust site routes: names the part of YouTube, Reddit or X a URL points at, so a rule
//! can block one section and the verdict cache can tell an SPA route change apart. Case,
//! trailing slashes, query strings and mobile or legacy hosts do not change the route.

pub mod section_match;
pub mod usage_site;

use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};

/// The three sites with named routes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Site {
    YouTube,
    Reddit,
    X,
}

/// The kind of page inside a site.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RouteKind {
    Home,
    Watch,
    Shorts,
    Search,
    Channel,
    Subreddit,
    Post,
    Profile,
    Status,
    Explore,
}

/// One route. `name` is the channel, subreddit or profile, lower case, when the route has one;
/// a Reddit post carries its subreddit and an X status its profile.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct SiteRoute {
    pub site: Site,
    pub kind: RouteKind,
    pub name: Option<String>,
}

impl SiteRoute {
    fn new(site: Site, kind: RouteKind, name: Option<&str>) -> Self {
        Self { site, kind, name: name.map(str::to_lowercase) }
    }

    /// A short stable label such as `youtube/shorts` or `reddit/post/nba`.
    pub fn label(&self) -> String {
        let base = format!("{:?}/{:?}", self.site, self.kind).to_lowercase();
        match &self.name {
            Some(name) => format!("{base}/{name}"),
            None => base,
        }
    }
}

/// Host and lower-case path segments of a URL or a bare `host/path` entry. The scheme, the
/// query, the fragment, empty segments and a leading `www.` are dropped.
pub fn host_and_segments(url_or_entry: &str) -> Option<(String, Vec<String>)> {
    let raw = url_or_entry.trim();
    let with_scheme = if raw.contains("://") { raw.to_string() } else { format!("https://{raw}") };
    let parsed = url::Url::parse(&with_scheme).ok()?;
    let host = parsed.host_str()?.trim_end_matches('.').to_lowercase();
    let host = host.strip_prefix("www.").unwrap_or(&host).to_string();
    let segments = parsed
        .path_segments()
        .map(|parts| parts.filter(|part| !part.is_empty()).map(str::to_lowercase).collect())
        .unwrap_or_default();
    Some((host, segments))
}

fn site_of(host: &str) -> Option<Site> {
    let bare = ["m.", "music.", "mobile.", "old.", "new.", "np."]
        .iter()
        .find_map(|prefix| host.strip_prefix(prefix))
        .unwrap_or(host);
    match bare {
        "youtube.com" | "youtu.be" => Some(Site::YouTube),
        "reddit.com" | "redd.it" => Some(Site::Reddit),
        "x.com" | "twitter.com" => Some(Site::X),
        _ => None,
    }
}

fn youtube(host: &str, segments: &[&str]) -> Option<SiteRoute> {
    use RouteKind::*;
    let at = |kind, name| Some(SiteRoute::new(Site::YouTube, kind, name));
    if host == "youtu.be" {
        return if segments.is_empty() { at(Home, None) } else { at(Watch, None) };
    }
    match segments {
        [] => at(Home, None),
        ["watch", ..] => at(Watch, None),
        ["shorts", ..] => at(Shorts, None),
        ["results", ..] | ["search", ..] => at(Search, None),
        ["channel" | "c" | "user", name, ..] => at(Channel, Some(name)),
        [handle, ..] if handle.starts_with('@') && handle.len() > 1 => at(Channel, Some(&handle[1..])),
        _ => None,
    }
}

fn reddit(host: &str, segments: &[&str]) -> Option<SiteRoute> {
    use RouteKind::*;
    let at = |kind, name| Some(SiteRoute::new(Site::Reddit, kind, name));
    if host == "redd.it" {
        return if segments.is_empty() { at(Home, None) } else { at(Post, None) };
    }
    match segments {
        [] => at(Home, None),
        ["search", ..] => at(Search, None),
        ["comments", ..] => at(Post, None),
        ["r", name, "comments", ..] => at(Post, Some(name)),
        ["r", name, "search", ..] => at(Search, Some(name)),
        ["r", name, ..] => at(Subreddit, Some(name)),
        _ => None,
    }
}

/// X paths that are app pages, never a profile name.
const X_APP_PAGES: &[&str] = &["i", "settings", "messages", "notifications", "compose", "login", "logout", "signup", "tos", "privacy"];

fn x(segments: &[&str]) -> Option<SiteRoute> {
    use RouteKind::*;
    let at = |kind, name| Some(SiteRoute::new(Site::X, kind, name));
    match segments {
        [] | ["home", ..] => at(Home, None),
        ["explore", ..] | ["search", ..] => at(Explore, None),
        [page, ..] if X_APP_PAGES.contains(page) => None,
        [handle, "status", ..] => at(Status, Some(handle)),
        [handle, ..] => at(Profile, Some(handle)),
    }
}

/// The route of a URL on YouTube, Reddit or X; `None` for every other site and for pages of
/// those sites that have no named route.
pub fn route_of(url: &str) -> Option<SiteRoute> {
    let (host, segments) = host_and_segments(url)?;
    let site = site_of(&host)?;
    let parts: Vec<&str> = segments.iter().map(String::as_str).collect();
    match site {
        Site::YouTube => youtube(host.trim_start_matches("m.").trim_start_matches("music."), &parts),
        Site::Reddit => reddit(&host, &parts),
        Site::X => x(&parts),
    }
}

/// The cache key with the page route mixed in, so a `/watch` verdict is never reused for a
/// `/shorts` page with the same title and text. The Facts Blob and the GLiDE input are untouched.
pub fn with_route(rules_key: u64, url: &str) -> u64 {
    let Some(route) = route_of(url) else { return rules_key };
    let mut h = DefaultHasher::new();
    rules_key.hash(&mut h);
    route.label().hash(&mut h);
    h.finish()
}
