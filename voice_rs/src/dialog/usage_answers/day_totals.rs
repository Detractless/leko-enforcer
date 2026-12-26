//! Adds the day files of a period. A day with no file counts as no use; a file that exists but
//! cannot be read marks the whole total unreadable, so a broken file never shows up as zero use.
//! Apps and sites are kept apart: a site's time is a view inside its browser's app time and is
//! never added to it.

use std::collections::BTreeMap;
use std::path::Path;

use chrono::NaiveDate;
use leko_core::enforcement::browser_guard::fold_to_browser;
use leko_core::services::usage_days::{days_dir, DayFile, DayStore};

/// One app or site with its time and opens over the period.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    pub name: String,
    pub seconds: u64,
    pub opens: u32,
}

/// What the day files of a period hold.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Totals {
    /// A day file exists and cannot be read; every other field is empty then.
    pub unreadable: bool,
    /// The Mac's time: app seconds only.
    pub mac: u64,
    /// The Mac's time of each date asked for, in order.
    pub per_day: Vec<u64>,
    /// Apps, most time first.
    pub apps: Vec<Row>,
    /// Sites, most time first.
    pub sites: Vec<Row>,
    /// The dates with 10 minutes or more in browsers and no site at all: no site time was recorded.
    pub unrecorded: Vec<NaiveDate>,
}

/// Browser time of this much with no site means the site time was not recorded.
const UNRECORDED_BROWSER_SECONDS: u64 = 600;

/// One day: no file is an empty day; a file that does not read or parse is None.
fn read_day(store: &DayStore, date: NaiveDate) -> Option<DayFile> {
    let path = store.day_path(date);
    if !path.exists() {
        return Some(DayFile::default());
    }
    serde_json::from_slice(&std::fs::read(path).ok()?).ok()
}

/// The name an app row shows. The day file stores only the last part of the app's id ("app",
/// "mac"), so the app list's name for the id wins; an id no list has seen falls back to the part
/// before a tail that names no app, and a stored name in small letters gets a capital.
fn shown_name(id: &str, stored: &str) -> String {
    if let Some(name) = crate::app_catalog::app_list::name_of(id) {
        return name;
    }
    let mut parts = id.rsplit('.');
    let tail = parts.next().unwrap_or(id);
    let plain = matches!(tail.to_lowercase().as_str(), "app" | "mac" | "macos" | "desktop" | "client");
    let name = if stored == tail && plain { parts.next().unwrap_or(stored) } else { stored };
    let mut letters = name.chars();
    match letters.next() {
        Some(first) if name == name.to_lowercase() => first.to_uppercase().collect::<String>() + letters.as_str(),
        _ => name.to_string(),
    }
}

fn ranked(rows: BTreeMap<String, Row>) -> Vec<Row> {
    let mut list: Vec<Row> = rows.into_values().filter(|row| row.seconds > 0).collect();
    list.sort_by(|a, b| b.seconds.cmp(&a.seconds).then_with(|| a.name.cmp(&b.name)));
    list
}

/// The totals of `dates` from the day files next to `rules_path`.
pub fn totals(rules_path: &Path, dates: &[NaiveDate]) -> Totals {
    let store = DayStore::new(days_dir(rules_path));
    let (mut apps, mut sites): (BTreeMap<String, Row>, BTreeMap<String, Row>) = Default::default();
    let mut out = Totals::default();
    for date in dates {
        let Some(day) = read_day(&store, *date) else { return Totals { unreadable: true, ..Totals::default() } };
        let mac = day.mac_total();
        out.mac += mac;
        out.per_day.push(mac);
        let browser: u64 = day.apps.iter().filter(|(id, _)| fold_to_browser(id).is_some()).map(|(_, app)| app.seconds).sum();
        if browser >= UNRECORDED_BROWSER_SECONDS && day.sites.is_empty() {
            out.unrecorded.push(*date);
        }
        for (id, app) in day.apps {
            let name = shown_name(&id, &app.name);
            let row = apps.entry(id).or_insert_with(|| Row { name: name.clone(), seconds: 0, opens: 0 });
            (row.name, row.seconds, row.opens) = (name, row.seconds + app.seconds, row.opens + app.opens);
        }
        for (domain, site) in day.sites {
            let row = sites.entry(domain.clone()).or_insert_with(|| Row { name: domain, seconds: 0, opens: 0 });
            (row.seconds, row.opens) = (row.seconds + site.seconds, row.opens + site.opens);
        }
    }
    (out.apps, out.sites) = (ranked(apps), ranked(sites));
    out
}

#[cfg(test)]
mod tests {
    use super::shown_name;

    #[test]
    fn an_app_row_never_shows_a_bare_id_tail() {
        // Ids no app list holds, so only the fallback answers.
        assert_eq!(shown_name("zz.FluidApp.app", "app"), "FluidApp");
        assert_eq!(shown_name("zz.loyal.mac", "mac"), "Loyal");
        assert_eq!(shown_name("zz.apple.finder", "finder"), "Finder");
        assert_eq!(shown_name("zz.vivaldi.Vivaldi", "Vivaldi"), "Vivaldi");
        assert_eq!(shown_name("zz.t3tools.t3code", "T3 Code"), "T3 Code");
    }
}
