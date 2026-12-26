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
    let dates = period_words::dates(period, now);
    let all = totals(rules_path, &dates);
    if all.unreadable {
        return spec::say("usage.unreadable", &[]);
    }
    let when = period_words::say(period);
    let today = period_words::today(now);
    let (includes_today, mut is_app) = (dates.contains(&today), matches!(target, Target::Mac));
    let (name, seconds) = match target {
        Target::Mac => (spec::say("usage.mac_name", &[]), all.mac),
        Target::Name(said) => match find(said, &all) {
            Some(row) => {
                is_app = all.apps.iter().any(|app| std::ptr::eq(app, row));
                (row.name.clone(), row.seconds)
            }
            None => {
                // A name with no time in the period that was an app in the last 30 days is an app.
                let month = totals(rules_path, &period_words::dates(Period::LastDays(30), now));
                is_app = find(said, &month).is_some_and(|row| month.apps.iter().any(|app| std::ptr::eq(app, row)));
                (title(said), 0)
            }
        },
    };
    // A site with no time, or an unknown name, may be missing because site time is not recorded.
    if seconds == 0 && !is_app {
        if let Some(line) = site_lines::missing_site(&all, rules_path, now, includes_today, today, &when) {
            return line;
        }
    }
    if seconds == 0 {
        return spec::say("usage.spent_none", &[("target", &name), ("period", &when)]);
    }
    let said = spec::say("usage.spent", &[("time", &period_words::spoken(seconds)), ("target", &name), ("period", &when)]);
    if is_app {
        return said;
    }
    match site_lines::live_note(rules_path, now, includes_today) {
        Some(note) => format!("{said} {note}"),
        None => said,
    }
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
    let dates = period_words::dates(period, now);
    let all = totals(rules_path, &dates);
    if all.unreadable {
        return spec::say("usage.unreadable", &[]);
    }
    let when = period_words::say(period);
    let (apps, sites) = (ten_listed(&all.apps), ten_listed(&all.sites));
    match (apps.is_empty(), sites.is_empty()) {
        (true, _) => spec::say("usage.top_none", &[("period", &when)]),
        (false, true) => {
            let said = spec::say("usage.all_apps_only", &[("period", &when), ("apps", &apps)]);
            apps_only_with_note(said, &all, rules_path, now, &dates, &when)
        }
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
    let dates = period_words::dates(period, now);
    let all = totals(rules_path, &dates);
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
        None => {
            let said = spec::say("usage.top_apps_only", &[("period", &when), ("apps", &apps)]);
            apps_only_with_note(said, &all, rules_path, now, &dates, &when)
        }
    }
}

/// An apps-only answer, with the reason there is no site when site time was not recorded.
fn apps_only_with_note(said: String, all: &Totals, rules_path: &Path, now: &ProofNow, dates: &[chrono::NaiveDate], when: &str) -> String {
    let today = period_words::today(now);
    match site_lines::missing_site(all, rules_path, now, dates.contains(&today), today, when) {
        Some(note) => format!("{said} {note}"),
        None => said,
    }
}

/// The sentences about site time that was not recorded. `live_note` and `card_note` are about
/// now, from the enforcer's status file: a missing, broken, half-written or old (over 10 seconds)
/// status says nothing, so no claim is made from it. `past_day_line` is about past days, worked
/// out from the day files alone. Every word comes from the `[usage]` words of the dialogue file.
pub mod site_lines {
    use std::path::Path;

    use chrono::NaiveDate;
    use leko_core::domain::ProofNow;
    use leko_core::enforcement::browser_guard::guard_files::{read_json, status_path, GuardStatus};
    use leko_core::enforcement::browser_guard::guard_speech::{join_names, speakable_name};

    use super::Totals;
    use crate::dialog::spec;

    /// The names of the running browsers with no connected extension, each once; empty when there
    /// are none or when nothing is known. The status file is only read.
    fn without_extension(rules_path: &Path, now: &ProofNow) -> Vec<String> {
        let Some(support) = rules_path.parent().filter(|folder| !folder.as_os_str().is_empty()) else { return Vec::new() };
        let Some(status) = read_json::<GuardStatus>(&status_path(support)).ok() else { return Vec::new() };
        let mut names: Vec<String> = Vec::new();
        for entry in status.without_extension(now.moment.utc.timestamp_millis()) {
            let name = speakable_name(&entry.name);
            if !names.contains(&name) {
                names.push(name);
            }
        }
        names
    }

    fn say_for(key: &str, rules_path: &Path, now: &ProofNow, includes_today: bool) -> Option<String> {
        let names = without_extension(rules_path, now);
        (includes_today && !names.is_empty()).then(|| spec::say(key, &[("browsers", &join_names(&names))]))
    }

    /// For a period that holds today: site time is not being recorded in each running browser
    /// that has no connected extension. None when every browser is connected or unknown.
    pub fn live_note(rules_path: &Path, now: &ProofNow, includes_today: bool) -> Option<String> {
        say_for("usage.site_not_recorded", rules_path, now, includes_today)
    }

    /// The same fact in the short form the card shows as its one note line: one browser by name,
    /// more than one as a count, so the line always fits the card.
    pub fn card_note(rules_path: &Path, now: &ProofNow, includes_today: bool) -> Option<String> {
        match without_extension(rules_path, now).len() {
            0 | 1 => say_for("usage.site_card_note", rules_path, now, includes_today),
            many => includes_today.then(|| spec::say("usage.site_card_note_many", &[("n", &many.to_string())])),
        }
    }

    /// "No site time was recorded" for a period with no site at all in which a past day had
    /// browser time of 10 minutes or more. Today is left out: only the status can speak for it.
    pub fn past_day_line(all: &Totals, today: NaiveDate, when: &str) -> Option<String> {
        if !all.sites.is_empty() || !all.unrecorded.iter().any(|date| *date != today) {
            return None;
        }
        Some(spec::say("usage.site_day_not_recorded", &[("period", when)]))
    }

    /// The answer for a site with no time: the live note, else the past day line.
    pub fn missing_site(all: &Totals, rules_path: &Path, now: &ProofNow, includes_today: bool, today: NaiveDate, when: &str) -> Option<String> {
        live_note(rules_path, now, includes_today).or_else(|| past_day_line(all, today, when))
    }
}
