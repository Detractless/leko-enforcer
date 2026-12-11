//! The sites a sentence names. A section such as YouTube Shorts stays whole: it is never
//! collapsed to the whole site.

/// (spoken words, stored target, words Maeve says back). Longer phrases come first.
const KNOWN: &[(&str, &str, &str)] = &[
    ("explore page on x", "x.com/explore", "the Explore page on X"),
    ("youtube shorts", "youtube.com/shorts", "YouTube Shorts"),
    ("instagram reels", "instagram.com/reels", "Instagram Reels"),
    ("hacker news", "news.ycombinator.com", "Hacker News"),
    ("youtube", "youtube.com", "YouTube"),
    ("reddit", "reddit.com", "Reddit"),
    ("twitter", "x.com", "X"),
    ("instagram", "instagram.com", "Instagram"),
    ("tiktok", "tiktok.com", "TikTok"),
    ("facebook", "facebook.com", "Facebook"),
    ("netflix", "netflix.com", "Netflix"),
    ("twitch", "twitch.tv", "Twitch"),
    ("discord", "discord.com", "Discord"),
];

/// "the gaming subreddit", "r slash gaming" and "r/gaming", as (position, `reddit.com/r/NAME`).
/// Each match is blanked in `rest` so "subreddit" is never read as Reddit itself.
fn subreddits(rest: &mut String) -> Vec<(usize, String)> {
    let patterns = [r"\bthe ([a-z0-9_]+) subreddit\b", r"\br(?: slash |/)([a-z0-9_]+)"];
    let mut found = Vec::new();
    for pattern in patterns {
        let Ok(re) = regex::Regex::new(pattern) else { continue };
        let hits: Vec<(usize, usize, String)> =
            re.captures_iter(rest).filter_map(|c| Some((c.get(0)?.start(), c.get(0)?.end(), c[1].to_string()))).collect();
        for (start, end, name) in hits {
            found.push((start, format!("reddit.com/r/{name}")));
            rest.replace_range(start..end, &" ".repeat(end - start));
        }
    }
    found
}

/// The sites named in `text`, in the order said, with no repeats.
pub fn named_sites(text: &str) -> Vec<String> {
    let mut rest = text.to_lowercase();
    let mut found: Vec<(usize, String)> = subreddits(&mut rest);
    for (words, target, _) in KNOWN {
        while let Some(at) = rest.find(words) {
            found.push((at, (*target).to_string()));
            rest.replace_range(at..at + words.len(), &" ".repeat(words.len()));
        }
    }
    for (at, token) in rest.split_whitespace().map(|t| (rest.find(t).unwrap_or(0), t)) {
        let clean = token.trim_matches(|c: char| !(c.is_alphanumeric() || c == '/' || c == '-'));
        let host = clean.split('/').next().unwrap_or("");
        if host.contains('.') && !host.ends_with('.') && host.len() > 3 && !host.starts_with('.') {
            found.push((at, clean.to_string()));
        }
    }
    found.sort_by_key(|(at, _)| *at);
    let mut sites: Vec<String> = Vec::new();
    for (_, site) in found {
        if !sites.contains(&site) {
            sites.push(site);
        }
    }
    sites
}

/// How Maeve says a stored site: "YouTube Shorts" for a known target, the target as it is
/// otherwise.
pub fn say_site(site: &str) -> String {
    if let Some(name) = site.strip_prefix("reddit.com/r/") {
        return format!("the {name} subreddit");
    }
    KNOWN.iter().find(|(_, target, _)| *target == site).map_or_else(|| site.to_string(), |(_, _, said)| (*said).to_string())
}

/// "A", "A and B", "A, B and C".
pub fn say_sites(sites: &[String]) -> String {
    let said: Vec<String> = sites.iter().map(|s| say_site(s)).collect();
    match said.split_last() {
        None => String::new(),
        Some((last, [])) => last.clone(),
        Some((last, head)) => format!("{} and {last}", head.join(", ")),
    }
}
