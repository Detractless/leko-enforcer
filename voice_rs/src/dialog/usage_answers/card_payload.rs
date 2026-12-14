//! The `usage_card` payload: both views (today and the last 7 days), the limits and the words
//! the card shows, built once so a switch on the pill never reads a file again. Every sentence
//! comes from the dialogue file; the pill draws what this carries.

use std::path::Path;

use leko_core::domain::ProofNow;
use serde_json::{json, Value};

use super::day_totals::{totals, Row, Totals};
use super::left_answer::{limits, Limit};
use super::period_words::{self, Period};
use crate::dialog::spec;

const ROWS: usize = 5;

/// The right column of a row: "1h 12m · 6 opens".
fn detail(row: &Row) -> String {
    let (time, n) = (period_words::short(row.seconds), row.opens.to_string());
    if row.opens == 1 { spec::say("usage.row_detail_one", &[("time", &time)]) } else { spec::say("usage.row_detail", &[("time", &time), ("n", &n)]) }
}

fn rows(list: &[Row]) -> Value {
    let top: Vec<Value> = list
        .iter()
        .take(ROWS)
        .map(|row| json!({"name": row.name, "seconds": row.seconds, "opens": row.opens, "time": period_words::short(row.seconds), "detail": detail(row)}))
        .collect();
    Value::from(top)
}

fn view(all: &Totals) -> Value {
    json!({"apps": rows(&all.apps), "sites": rows(&all.sites)})
}

fn week_days(all: &Totals, now: &ProofNow) -> Value {
    let dates = period_words::dates(Period::Last7, now);
    let today = period_words::today(now);
    let days: Vec<Value> = dates
        .iter()
        .zip(all.per_day.iter())
        .map(|(date, seconds)| json!({"label": date.format("%a").to_string(), "seconds": seconds, "time": period_words::short(*seconds), "today": *date == today}))
        .collect();
    Value::from(days)
}

fn limit_row(limit: &Limit) -> Value {
    let (used, max) = (limit.used.to_string(), limit.max.to_string());
    let said = if limit.opens { spec::say("usage.limit_opens", &[("used", &used), ("max", &max)]) } else { spec::say("usage.limit_minutes", &[("used", &used), ("max", &max)]) };
    json!({"name": limit.name, "used": limit.used, "max": limit.max, "text": said})
}

/// The takeaway line of a view; a view with no use says so plainly.
fn takeaway(key: &str, empty: &str, seconds: u64) -> String {
    if seconds == 0 {
        return spec::say(empty, &[]);
    }
    spec::say(key, &[("time", &period_words::spoken(seconds))])
}

/// The whole card payload. `week` picks the view it opens on.
pub fn build(rules_path: &Path, now: &ProofNow, week: bool) -> Value {
    let today = totals(rules_path, &period_words::dates(Period::Today, now));
    let last7 = totals(rules_path, &period_words::dates(Period::Last7, now));
    let state = if today.unreadable || last7.unreadable { "unreadable" } else { "ok" };
    let notes = if state == "ok" { String::new() } else { spec::say("usage.unreadable", &[]) };
    let held = limits(rules_path, now).unwrap_or_default();
    let take_today = takeaway("usage.takeaway_today", "usage.card_empty", today.mac);
    let take_week = takeaway("usage.takeaway_week", "usage.card_empty_week", last7.mac);
    let (settle_today, settle_week) = (spec::say("usage.settle_today", &[]), spec::say("usage.settle_week", &[]));
    json!({
        "usage_card": {
            "view": if week { "week" } else { "today" },
            "scope": "apps",
            "state": state,
            "note": notes,
            "empty_row": spec::say("usage.card_empty", &[]),
            "limits_title": spec::say("usage.limits_title", &[]),
            "takeaways": {"today": take_today, "week": take_week},
            "settles": {"today": settle_today, "week": settle_week},
            "today": view(&today),
            "week": {"days": week_days(&last7, now), "apps": rows(&last7.apps), "sites": rows(&last7.sites)},
            "limits": held.iter().map(limit_row).collect::<Vec<_>>(),
        },
        "settle": {"icon": "chart", "text": if week { settle_week } else { settle_today }},
    })
}

/// The takeaway of the view the card opens on, which is also what Maeve says.
pub fn opening_line(payload: &Value) -> String {
    let card = &payload["usage_card"];
    let state = card["state"].as_str().unwrap_or("ok");
    if state != "ok" {
        return card["note"].as_str().unwrap_or_default().to_string();
    }
    let view = card["view"].as_str().unwrap_or("today");
    card["takeaways"][view].as_str().unwrap_or_default().to_string()
}
