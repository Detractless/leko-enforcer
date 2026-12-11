//! The target of a block: websites and sections, installed apps, or a pack or custom rule
//! sentence that the custom rule flow answers whole. A name that is both an installed app and a
//! known website is a clash to ask about; a name that is neither is never guessed.

use crate::dialog::block_sites::named_sites;
use crate::dialog::setup::InstalledApp;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Aim {
    pub sites: Vec<String>,
    pub apps: Vec<InstalledApp>,
    /// An installed app whose name is also a known website, with that site.
    pub clash: Option<(InstalledApp, String)>,
    /// A name after "block" that is neither an installed app nor a known site, as said.
    pub unknown: Option<String>,
    /// A pack or custom rule sentence for `custom_rules::handle`.
    pub delegate: bool,
}

impl Aim {
    pub fn is_empty(&self) -> bool {
        self.sites.is_empty() && self.apps.is_empty() && self.clash.is_none()
    }
}

/// Words that can follow "block" without naming anything.
const FILLER: &[&str] = &[
    "it", "them", "that", "this", "something", "some", "stuff", "things", "a", "an", "the", "me", "my", "site", "sites",
    "website", "websites", "app", "apps", "for", "please", "now", "too", "also", "again", "one", "thing", "out", "off",
    "on", "and", "to", "of", "i", "want", "can", "you", "everything", "anything", "all", "rule", "new",
];

/// Words that end the name part of a block sentence.
const STOP: &[&str] = &["for", "until", "till", "during", "from", "starting", "right", "now"];

fn plain_words(text: &str) -> Vec<String> {
    text.split(|c: char| !(c.is_alphanumeric() || c == '\'' || c == '.'))
        .map(|w| w.trim_matches('.'))
        .filter(|w| !w.is_empty())
        .map(str::to_string)
        .collect()
}

/// True when `name` appears in `lower` as whole words.
fn says_name(lower: &str, name: &str) -> bool {
    let name = name.to_lowercase();
    let mut from = 0;
    while let Some(at) = lower[from..].find(&name).map(|a| a + from) {
        let before = lower[..at].chars().next_back().is_none_or(|c| !c.is_alphanumeric());
        let after = lower[at + name.len()..].chars().next().is_none_or(|c| !c.is_alphanumeric());
        if before && after {
            return true;
        }
        from = at + name.len();
    }
    false
}

/// The name said after "block", as said, with filler and the length part left out.
fn unknown_after_block(text: &str) -> Option<String> {
    let words = plain_words(text);
    let start = words.iter().position(|w| w.eq_ignore_ascii_case("block"))? + 1;
    let named: Vec<&String> = words[start..]
        .iter()
        .take_while(|w| !STOP.contains(&w.to_lowercase().as_str()) && !w.chars().all(|c| c.is_ascii_digit()))
        .filter(|w| !FILLER.contains(&w.to_lowercase().as_str()))
        .collect();
    (!named.is_empty()).then(|| named.iter().map(|w| w.as_str()).collect::<Vec<_>>().join(" "))
}

/// Reads the target in `text`, with `apps` as the installed apps.
pub fn read_aim(text: &str, apps: &[InstalledApp]) -> Aim {
    let sites = named_sites(text);
    // "the gaming subreddit" names a section of Reddit, not the gaming pack.
    let says_subreddit = sites.iter().any(|s| s.starts_with("reddit.com/r/"));
    if !says_subreddit && crate::custom_rules::claims(text) {
        return Aim { delegate: true, ..Aim::default() };
    }
    let lower = text.to_lowercase();
    let mut aim = Aim { sites, ..Aim::default() };
    for app in apps.iter().filter(|a| a.name.chars().count() >= 3 && says_name(&lower, &a.name)) {
        let site = named_sites(&app.name).into_iter().next().filter(|s| aim.sites.contains(s));
        match site {
            Some(site) if aim.clash.is_none() => {
                aim.sites.retain(|s| s != &site);
                aim.clash = Some((app.clone(), site));
            }
            _ if !aim.apps.iter().any(|a| a.bundle_id == app.bundle_id) => aim.apps.push(app.clone()),
            _ => {}
        }
    }
    if aim.is_empty() {
        aim.unknown = unknown_after_block(text);
    }
    aim
}
