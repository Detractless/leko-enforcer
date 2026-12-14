//! Test payloads for the usage card, shaped like the voice side's `usage_card` reply.

use serde_json::{json, Value};

fn rows(names: &[&str]) -> Value {
    let list: Vec<Value> = names.iter().enumerate().map(|(i, n)| {
        let seconds = 14_400 - 2_000 * i as u64;
        json!({ "name": n, "seconds": seconds, "opens": 3, "time": format!("{}h", seconds / 3600), "detail": format!("{}h {}m · 3 opens", seconds / 3600, seconds % 3600 / 60) })
    }).collect();
    Value::from(list)
}

/// A payload on `view` ("today" or "week") and `scope` ("apps" or "sites"): six apps, two sites,
/// seven days with one empty, and two limits.
pub fn event(view: &str, scope: &str) -> Value {
    let labels = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];
    let days: Vec<Value> = labels.iter().enumerate().map(|(i, l)| {
        let seconds = if i == 2 { 0 } else { 3_600 * (i as u64 + 1) };
        json!({ "label": l, "seconds": seconds, "time": format!("{}h", seconds / 3600), "today": i == 6 })
    }).collect();
    let apps = rows(&["Vivaldi", "Xcode", "Slack", "Notes", "Mail", "Preview"]);
    let sites = rows(&["youtube.com", "github.com"]);
    json!({
        "usage_card": {
            "view": view, "scope": scope, "state": "ok", "note": "",
            "empty_row": "No usage yet today.", "limits_title": "Active Limits",
            "takeaways": { "today": "You've used your Mac for 4 hours today.", "week": "You've used your Mac for 10 hours over the last 7 days." },
            "settles": { "today": "Showed today's usage.", "week": "Showed 7-day usage." },
            "today": { "apps": apps, "sites": sites },
            "week": { "days": days, "apps": apps, "sites": sites },
            "limits": [
                { "name": "Social", "used": 18, "max": 30, "text": "18/30m" },
                { "name": "Games", "used": 3, "max": 5, "text": "3/5 opens" }
            ],
        },
        "settle": { "icon": "chart", "text": if view == "week" { "Showed 7-day usage." } else { "Showed today's usage." } },
    })
}

/// The same card with nothing used and no limits.
pub fn empty() -> Value {
    json!({ "usage_card": {
        "view": "today", "scope": "apps", "state": "ok", "note": "", "empty_row": "No usage yet today.", "limits_title": "Active Limits",
        "takeaways": { "today": "No usage yet today.", "week": "No usage yet this week." },
        "today": { "apps": [], "sites": [] }, "week": { "days": [], "apps": [], "sites": [] }, "limits": [],
    }, "settle": { "icon": "chart", "text": "Showed today's usage." } })
}

/// The card when the day files could not be read.
pub fn unreadable() -> Value {
    json!({ "usage_card": {
        "view": "today", "scope": "apps", "state": "unreadable", "note": "I couldn't read your usage.",
        "takeaways": { "today": "", "week": "" }, "today": { "apps": [], "sites": [] },
        "week": { "days": [], "apps": [], "sites": [] }, "limits": [],
    }, "settle": { "icon": "chart", "text": "Showed today's usage." } })
}
