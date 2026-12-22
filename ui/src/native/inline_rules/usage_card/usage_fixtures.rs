//! Test payloads for the usage card, shaped like the voice side's `usage_card` reply.

use serde_json::{json, Value};

fn rows(names: &[&str]) -> Value {
    let total: u64 = (0..names.len() as u64).map(|i| 14_400 - 2_000 * i).sum();
    let list: Vec<Value> = names.iter().enumerate().map(|(i, n)| {
        let seconds = 14_400 - 2_000 * i as u64;
        let time = format!("{}h {}m", seconds / 3600, seconds % 3600 / 60);
        json!({ "name": n, "seconds": seconds, "opens": 3, "time": time, "detail": format!("{time} · {}%", seconds * 100 / total), "note": "switched to 3 times", "other": n.contains(" other ") })
    }).collect();
    Value::from(list)
}

/// What one stretch of days shows: its sentence in three parts and its two lists.
fn view(shown: [&str; 3], empty: &str, apps: &[&str], sites: &[&str]) -> Value {
    json!({
        "takeaway": shown.concat().replace('&', "and"), "shown": shown, "empty": empty,
        "captions": { "sites": "6h 50m on websites", "apps": "10h 0m in apps" },
        "apps": rows(apps), "sites": rows(sites),
    })
}

/// A payload over `period` ("today", or "week" for seven days with one empty) on `scope` ("apps"
/// or "sites"): five apps and an other row, two sites and two limits. No day is picked.
pub fn event(period: &str, scope: &str) -> Value {
    let week = period == "week";
    let days: Vec<Value> = (0..if week { 7 } else { 0 }).map(|i: u64| {
        let (seconds, date) = (if i == 2 { 0 } else { 3_600 * (i + 1) }, 4 + i);
        let gone = format!("No usage on December {date}.");
        let (time, tail) = (format!("{} hours & 5 minutes", i + 1), format!(" on December {date}."));
        let mut day = if i == 2 { view([&gone, "", ""], &gone, &[], &[]) } else { view(["You've used your Mac for ", &time, &tail], &gone, &["Vivaldi", "Xcode"], &["youtube.com"]) };
        for (key, value) in [("label", json!(format!("Dec {date}"))), ("seconds", json!(seconds)), ("time", json!(format!("{}h 5m", i + 1))), ("today", json!(i == 6))] { day[key] = value; }
        day
    }).collect();
    let tail = if week { " over the last 7 days." } else { " today." };
    json!({
        "usage_card": {
            "scope": scope, "day": null, "state": "ok", "note": "", "scopes": ["Websites", "Apps"],
            "limits_title": "Active Limits", "days_title": "Screen time by day", "show_all": "Show all 7 days",
            "all": view(["You've used your Mac for ", "10 hours & 31 minutes", tail], "No usage yet today.", &["Vivaldi", "Xcode", "Slack", "Notes", "Mail", "2 other apps"], &["youtube.com", "github.com"]),
            "days": days,
            "limits": [
                { "name": "Social", "used": 18, "max": 30, "text": "18/30m" },
                { "name": "Games", "used": 3, "max": 5, "text": "3/5 opens" }
            ],
        },
        "settle": { "icon": "chart", "text": if week { "Showed 7-day usage." } else { "Showed today's usage." } },
    })
}

/// The same card with nothing used and no limits.
pub fn empty() -> Value {
    json!({ "usage_card": {
        "scope": "apps", "day": null, "state": "ok", "note": "", "scopes": ["Websites", "Apps"], "limits_title": "Active Limits",
        "all": view(["No usage yet today.", "", ""], "No usage yet today.", &[], &[]), "days": [], "limits": [],
    }, "settle": { "icon": "chart", "text": "Showed today's usage." } })
}

/// The card when the day files could not be read.
pub fn unreadable() -> Value {
    json!({ "usage_card": {
        "scope": "apps", "day": null, "state": "unreadable", "note": "I couldn't read your usage.", "scopes": ["Websites", "Apps"],
        "all": view(["I couldn't read your usage.", "", ""], "", &[], &[]), "days": [], "limits": [],
    }, "settle": { "icon": "chart", "text": "Showed today's usage." } })
}
