//! The spent and top replies, written from the day files. An app's time is read from the app
//! map and a site's from the site map; the two are never added, because a site's time is a view
//! inside its browser's time.

use std::path::Path;

use leko_core::domain::ProofNow;

use super::ask_reader::Target;
use super::day_totals::{totals, Row, Totals};
use super::period_words::{self, Period};
use crate::app_catalog::name_match::normalize;
use crate::dialog::spec;

/// The names a site answers to: the domain, its first label and its main label.
fn site_names(domain: &str) -> Vec<String> {
    let labels: Vec<&str> = domain.split('.').collect();
    let mut names = vec![normalize(domain), normalize(labels[0])];
    if labels.len() > 2 {
        names.push(normalize(labels[labels.len() - 2]));
    }
    names
}

/// The row a spoken name means: an app named exactly, else a site, else an app that starts so.
fn find<'a>(said: &str, all: &'a Totals) -> Option<&'a Row> {
    let said = normalize(said);
    all.apps
        .iter()
        .find(|app| normalize(&app.name) == said)
        .or_else(|| all.sites.iter().find(|site| site_names(&site.name).contains(&said)))
        .or_else(|| all.apps.iter().find(|app| normalize(&app.name).starts_with(&format!("{said} "))))
}

fn title(said: &str) -> String {
    if said.contains('.') {
        return said.to_string();
    }
    let word = |w: &str| w.chars().next().map(|c| c.to_uppercase().collect::<String>() + &w[c.len_utf8()..]).unwrap_or_default();
    said.split_whitespace().map(word).collect::<Vec<_>>().join(" ")
}

/// "How much time did I spend on X today?"
pub fn spent(target: &Target, period: Period, rules_path: &Path, now: &ProofNow) -> String {
    let all = totals(rules_path, &period_words::dates(period, now));
    if all.unreadable {
        return spec::say("usage.unreadable", &[]);
    }
    let when = period_words::say(period);
    let (name, seconds) = match target {
        Target::Mac => (spec::say("usage.mac_name", &[]), all.mac),
        Target::Name(said) => match find(said, &all) {
            Some(row) => (row.name.clone(), row.seconds),
            None => (title(said), 0),
        },
    };
    if seconds == 0 {
        return spec::say("usage.spent_none", &[("target", &name), ("period", &when)]);
    }
    spec::say("usage.spent", &[("time", &period_words::spoken(seconds)), ("target", &name), ("period", &when)])
}

fn listed(rows: &[Row]) -> String {
    rows.iter().map(|row| format!("{} {}", row.name, period_words::short(row.seconds))).collect::<Vec<_>>().join(", ")
}

/// Up to 10 rows with a minute or more, most time first, then how many more there are.
fn ten_listed(rows: &[Row]) -> String {
    let kept: Vec<Row> = rows.iter().filter(|row| row.seconds >= 60).cloned().collect();
    let shown = listed(&kept[..kept.len().min(10)]);
    match kept.len().saturating_sub(10) {
        0 => shown,
        more => format!("{shown}, {}", spec::say("usage.all_more", &[("n", &more.to_string())])),
    }
}

/// "What apps and sites do I use?": every app and every site with a minute or more, up to 10 of
/// each, and how many more there are. An unreadable day file is said so, never read as no use.
pub fn full_list(period: Period, rules_path: &Path, now: &ProofNow) -> String {
    let all = totals(rules_path, &period_words::dates(period, now));
    if all.unreadable {
        return spec::say("usage.unreadable", &[]);
    }
    let when = period_words::say(period);
    let (apps, sites) = (ten_listed(&all.apps), ten_listed(&all.sites));
    match (apps.is_empty(), sites.is_empty()) {
        (true, _) => spec::say("usage.top_none", &[("period", &when)]),
        (false, true) => spec::say("usage.all_apps_only", &[("period", &when), ("apps", &apps)]),
        _ => spec::say("usage.all", &[("period", &when), ("apps", &apps), ("sites", &sites)]),
    }
}

/// What a picked model asked its usage look-up for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Look {
    /// The Mac's total time.
    Total,
    /// What was used most.
    Most,
    /// Every app and site.
    All,
    /// One app or site by name.
    Name(String),
}

/// The reply to a usage look-up, after the user's message words (lowercase, one word each) have put
/// right what a small model gets wrong: the whole Mac for "and the whole Mac?" when it still looks
/// at the site from before, what was used most for "where does most of my time go", and the full
/// list for "what apps and sites do I use" when only the total was asked for.
pub fn look_up(look: Look, period: Period, words: &[String], rules_path: &Path, now: &ProofNow) -> String {
    let has = |list: &[&str]| words.iter().any(|word| list.contains(&word.as_str()));
    let mac = has(&["mac", "computer"]);
    let said = |site: &str| {
        let lower = site.to_lowercase();
        let first = lower.split(|c: char| !(c.is_alphanumeric() || c == '.')).find(|part| !part.is_empty()).and_then(|part| part.split('.').next());
        first.is_some_and(|first| words.iter().any(|word| word.split('.').next() == Some(first)))
    };
    let look = match look {
        Look::Name(site) if mac && !said(&site) => Look::Total,
        other => other,
    };
    match look {
        Look::Total if !mac && has(&["most"]) => top(period, rules_path, now),
        Look::Total if has(&["app", "apps", "site", "sites", "website", "websites"]) => full_list(period, rules_path, now),
        Look::Total => spent(&Target::Mac, period, rules_path, now),
        Look::Name(name) => spent(&Target::Name(name), period, rules_path, now),
        Look::Most => top(period, rules_path, now),
        Look::All => full_list(period, rules_path, now),
    }
}

/// "What did I use most this week?": the top 3 apps and the top site.
pub fn top(period: Period, rules_path: &Path, now: &ProofNow) -> String {
    let all = totals(rules_path, &period_words::dates(period, now));
    if all.unreadable {
        return spec::say("usage.unreadable", &[]);
    }
    let when = period_words::say(period);
    if all.apps.is_empty() {
        return spec::say("usage.top_none", &[("period", &when)]);
    }
    let apps = listed(&all.apps[..all.apps.len().min(3)]);
    match all.sites.first() {
        Some(site) => spec::say("usage.top", &[("period", &when), ("apps", &apps), ("site", &listed(std::slice::from_ref(site)))]),
        None => spec::say("usage.top_apps_only", &[("period", &when), ("apps", &apps)]),
    }
}
