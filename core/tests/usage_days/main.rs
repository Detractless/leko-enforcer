//! The per-day usage store: two maps per day, midnight rollover, 35 days, corrupt files, safe
//! writes, and the old usage state file.

use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};

use chrono::NaiveDate;
use leko_core::services::usage_days::{normalize_domain, write_atomic_with, DayFile, DayStore, DayTick};
use leko_core::services::{load_usage_state, save_usage_state};

static COUNTER: AtomicUsize = AtomicUsize::new(0);

fn temp_dir(label: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("leko-usage-days-{label}-{}-{}", std::process::id(), COUNTER.fetch_add(1, Ordering::SeqCst)));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn day(text: &str) -> NaiveDate {
    NaiveDate::parse_from_str(text, "%Y-%m-%d").unwrap()
}

fn tick<'a>(date: &str, app: Option<(&'a str, &'a str)>, site: Option<&'a str>, seconds: u64) -> DayTick<'a> {
    DayTick { date: day(date), unix: 1_765_800_000, app, site, seconds, app_opened: false, site_opened: false }
}

#[test]
fn apps_and_sites_are_kept_apart_and_never_added_twice() {
    let dir = temp_dir("apps");
    let mut store = DayStore::new(dir.join("usage-days"));
    let site = normalize_domain("https://WWW.YouTube.com/watch?v=1").expect("a web page has a site");
    assert_eq!(site, "youtube.com");
    for index in 0..1800 {
        let mut one = tick("2026-12-15", Some(("com.vivaldi.Vivaldi", "Vivaldi")), Some(&site), 2);
        one.app_opened = index == 0;
        one.site_opened = index == 0;
        store.add(&one).unwrap();
    }
    store.add(&tick("2026-12-15", Some(("com.apple.TextEdit", "TextEdit")), None, 30)).unwrap();
    store.flush().unwrap();
    let text = fs::read_to_string(dir.join("usage-days/2026-12-15.json")).unwrap();
    let file: DayFile = serde_json::from_str(&text).unwrap();
    assert_eq!(file.apps["com.vivaldi.Vivaldi"].seconds, 3600, "an hour in the browser");
    assert_eq!(file.apps["com.vivaldi.Vivaldi"].name, "Vivaldi");
    assert_eq!(file.apps["com.vivaldi.Vivaldi"].opens, 1);
    assert_eq!(file.sites["youtube.com"].seconds, 3600, "the same hour on the site");
    assert_eq!(file.sites["youtube.com"].opens, 1);
    assert_eq!(file.mac_total(), 3630, "the Mac total is the apps only, the site is not added again");
    let json: serde_json::Value = serde_json::from_str(&text).unwrap();
    assert!(json["apps"].is_object() && json["sites"].is_object());
    assert!(json["apps"]["com.vivaldi.Vivaldi"]["seconds"].is_u64());
    for (raw, want) in [
        ("http://Example.com:8080/a", Some("example.com")),
        ("www.reddit.com", Some("reddit.com")),
        ("https://user@www.news.ycombinator.com/", Some("news.ycombinator.com")),
        ("chrome://settings", None),
        ("about:blank", None),
        ("file:///Users/me/a.html", None),
        ("", None),
    ] {
        assert_eq!(normalize_domain(raw).as_deref(), want, "{raw}");
    }
}

#[test]
fn rollover_starts_a_new_day_and_keeps_35_days() {
    let dir = temp_dir("rollover");
    let days = dir.join("usage-days");
    fs::create_dir_all(&days).unwrap();
    let start = day("2026-12-31");
    for back in 0..40 {
        let date = start - chrono::Duration::days(back);
        fs::write(days.join(format!("{}.json", date.format("%Y-%m-%d"))), r#"{"apps":{},"sites":{}}"#).unwrap();
    }
    let mut store = DayStore::new(days.clone());
    store.add(&tick("2026-12-31", Some(("com.apple.Notes", "Notes")), None, 2)).unwrap();
    let count = |dir: &PathBuf| fs::read_dir(dir).unwrap().flatten().filter(|e| e.file_name().to_string_lossy().ends_with(".json")).count();
    assert_eq!(count(&days), 35, "the first day deletes the files older than 35 days");
    // The last two seconds before midnight and the first two after it land in different files.
    store.add(&tick("2026-12-31", Some(("com.apple.Notes", "Notes")), None, 2)).unwrap();
    store.add(&tick("2027-01-01", Some(("com.apple.Notes", "Notes")), None, 2)).unwrap();
    store.flush().unwrap();
    let old: DayFile = serde_json::from_slice(&fs::read(days.join("2026-12-31.json")).unwrap()).unwrap();
    let new: DayFile = serde_json::from_slice(&fs::read(days.join("2027-01-01.json")).unwrap()).unwrap();
    assert_eq!(old.apps["com.apple.Notes"].seconds, 4, "the minutes before midnight stay in the old day");
    assert_eq!(new.apps["com.apple.Notes"].seconds, 2, "the new day starts at midnight");
    assert_eq!(count(&days), 35, "after rollover the 36th day is gone");
    assert!(!days.join("2026-11-27.json").exists(), "35 days back from 2027-01-01 is deleted");
    assert!(days.join("2026-11-28.json").exists(), "34 days back is still kept");
}

#[test]
fn a_corrupt_day_file_is_set_aside_and_reported() {
    let dir = temp_dir("corrupt");
    let days = dir.join("usage-days");
    fs::create_dir_all(&days).unwrap();
    fs::write(days.join("2026-12-14.json"), r#"{"apps":{"a":{"name":"A","seconds":5,"opens":1}},"sites":{}}"#).unwrap();
    fs::write(days.join("2026-12-15.json"), "{ not json").unwrap();
    fs::write(days.join("2026-12-16.json"), "").unwrap();
    let mut store = DayStore::new(days.clone());
    store.add(&tick("2026-12-15", Some(("com.apple.Notes", "Notes")), None, 2)).unwrap();
    store.add(&tick("2026-12-16", Some(("com.apple.Notes", "Notes")), None, 2)).unwrap();
    store.flush().unwrap();
    assert_eq!(fs::read_to_string(days.join("2026-12-15.json.corrupt-1765800000")).unwrap(), "{ not json");
    assert_eq!(fs::read_to_string(days.join("2026-12-16.json.corrupt-1765800000")).unwrap(), "");
    let fresh: DayFile = serde_json::from_slice(&fs::read(days.join("2026-12-15.json")).unwrap()).unwrap();
    assert_eq!(fresh.apps["com.apple.Notes"].seconds, 2, "a fresh file replaced the corrupt one");
    assert_eq!(store.notices().len(), 2, "each set aside file is reported once: {:?}", store.notices());
    assert!(store.notices()[0].contains("2026-12-15.json") && store.notices()[0].contains("corrupt-1765800000"));
    let other: DayFile = serde_json::from_slice(&fs::read(days.join("2026-12-14.json")).unwrap()).unwrap();
    assert_eq!(other.apps["a"].seconds, 5, "other days are untouched");
}

#[test]
fn a_write_cut_off_halfway_leaves_the_last_good_day_readable() {
    let dir = temp_dir("cutoff");
    let days = dir.join("usage-days");
    let mut store = DayStore::new(days.clone());
    store.add(&tick("2026-12-15", Some(("com.apple.Notes", "Notes")), None, 10)).unwrap();
    store.flush().unwrap();
    let good = fs::read(days.join("2026-12-15.json")).unwrap();
    store.add(&tick("2026-12-15", Some(("com.apple.Notes", "Notes")), None, 10)).unwrap();
    let cut = store.flush_via(|path, bytes| {
        write_atomic_with(path, |file| {
            use std::io::Write;
            file.write_all(&bytes[..bytes.len() / 2])?;
            Err(std::io::Error::other("the disk is full"))
        })
    });
    assert!(cut.is_err(), "a cut off write is reported");
    assert_eq!(fs::read(days.join("2026-12-15.json")).unwrap(), good, "the last good day is untouched");
    let parsed: DayFile = serde_json::from_slice(&good).unwrap();
    assert_eq!(parsed.apps["com.apple.Notes"].seconds, 10);
    let leftovers: Vec<_> = fs::read_dir(&days).unwrap().flatten().map(|e| e.file_name().to_string_lossy().to_string()).collect();
    assert_eq!(leftovers, vec!["2026-12-15.json".to_string()], "no half written temp file is left");
    assert!(store.is_dirty(), "the failed day is still waiting to be written");
    assert!(store.notices().iter().any(|line| line.contains("disk is full")), "the error is logged");
    store.flush().unwrap();
    let after: DayFile = serde_json::from_slice(&fs::read(days.join("2026-12-15.json")).unwrap()).unwrap();
    assert_eq!(after.apps["com.apple.Notes"].seconds, 20, "the next write keeps both ticks");

    // The usage state file goes through the same safe write.
    let state_path = dir.join("rules.usage-state.json");
    let state = leko_core::services::UsageStateFile::default();
    save_usage_state(&state_path, &state).unwrap();
    assert!(!dir.join("rules.usage-state.tmp").exists(), "the temp file is renamed into place");
    assert_eq!(load_usage_state(&state_path).unwrap(), state);
}

#[test]
fn an_old_usage_state_file_loads_and_keeps_its_counters() {
    // Written by the usage state code of commit edd55e0: every field of every rule.
    let old = r#"{
  "version": 1,
  "rules": {
    "rule-a": {
      "rule_id": "rule-a",
      "period_key": "2026-12-14",
      "active_seconds": 1234,
      "sessions": 7,
      "session_open": true,
      "last_active_at": "2026-12-14T10:00:00Z",
      "away_since": null,
      "engagement_seconds": 90,
      "engagement_window_key": "2026-12-14",
      "last_engagement_at": "2026-12-14T09:59:00Z"
    },
    "rule-b": { "rule_id": "rule-b", "period_key": "2026-W50", "active_seconds": 60, "sessions": 1 }
  }
}"#;
    let dir = temp_dir("old-state");
    let path = dir.join("rules.usage-state.json");
    fs::write(&path, old).unwrap();
    let state = load_usage_state(&path).expect("an old usage state file loads");
    let a = &state.rules["rule-a"];
    assert_eq!((a.period_key.as_str(), a.active_seconds, a.sessions), ("2026-12-14", 1234, 7));
    assert!(a.session_open);
    assert_eq!(a.last_active_at.as_deref(), Some("2026-12-14T10:00:00Z"));
    assert_eq!((a.engagement_seconds, a.engagement_window_key.as_str()), (90, "2026-12-14"));
    let b = &state.rules["rule-b"];
    assert_eq!((b.period_key.as_str(), b.active_seconds, b.sessions), ("2026-W50", 60, 1));
    assert_eq!(state.rules.len(), 2);
    // Saving it again and loading it again changes nothing.
    save_usage_state(&path, &state).unwrap();
    assert_eq!(load_usage_state(&path).unwrap(), state);
}
