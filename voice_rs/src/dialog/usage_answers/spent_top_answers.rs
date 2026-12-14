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
