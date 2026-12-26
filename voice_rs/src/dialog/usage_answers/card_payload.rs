//! The `usage_card` payload: the days the question named as one view, one more view for each of
//! those days so a click on a day bar never reads a file again, the limits and every word the
//! card shows. A view carries its sentence twice: `takeaway` is what Maeve says ("and") and
//! `shown` is what the card draws ("&"), cut in three so the time can be bold. Every sentence
//! comes from the dialogue file; the pill draws what this carries.

use std::path::Path;

use chrono::NaiveDate;
use leko_core::domain::ProofNow;
use serde_json::{json, Value};

use super::day_totals::{totals, Row, Totals};
use super::left_answer::{limits, Limit};
use super::period_words::{self, Period};
use super::spent_top_answers::site_lines;
use crate::dialog::spec;

const ROWS: usize = 5;
/// A row under this share of its list folds into the one "other" row.
const SMALL_PCT: u64 = 3;

fn row(name: &str, seconds: u64, opens: u32, total: u64, other: bool) -> Value {
    let time = period_words::short(seconds);
    let pct = ((seconds * 100 + total / 2) / total.max(1)).to_string();
    let note = if opens == 1 { spec::say("usage.row_note_one", &[]) } else { spec::say("usage.row_note", &[("n", &opens.to_string())]) };
    let detail = spec::say("usage.row_detail", &[("time", &time), ("pct", &pct)]);
    json!({"name": name, "seconds": seconds, "opens": opens, "time": time, "detail": detail, "note": note, "other": other})
}

/// The rows of one list: the top five that each hold 3% or more, then one row that adds up the
/// rest, so the list always adds up to its total. A single leftover is shown as itself.
fn rows(list: &[Row], other: &str) -> Value {
    let total: u64 = list.iter().map(|row| row.seconds).sum();
    let mut keep = list.iter().take(ROWS).enumerate().take_while(|(i, row)| *i == 0 || row.seconds * 100 >= total * SMALL_PCT).count();
    if list.len() == keep + 1 {
        keep += 1;
    }
    let mut out: Vec<Value> = list[..keep].iter().map(|r| row(&r.name, r.seconds, r.opens, total, false)).collect();
    let rest = &list[keep..];
    if !rest.is_empty() {
        let name = spec::say(other, &[("n", &rest.len().to_string())]);
        out.push(row(&name, rest.iter().map(|r| r.seconds).sum(), rest.iter().map(|r| r.opens).sum(), total, true));
    }
    Value::from(out)
}

/// One view: its sentence as said and as shown, the words under the ring and both lists. `when`
/// is the period as it sits in the sentence ("today", "on December 9"). A view with no use says
/// so plainly.
fn view(all: &Totals, when: &str, today: bool) -> Value {
    let none = if today { spec::say("usage.card_empty", &[]) } else { spec::say("usage.card_none", &[("period", when)]) };
    let spoken = period_words::spoken(all.mac);
    let said = if all.mac == 0 { none.clone() } else { spec::say("usage.takeaway", &[("time", &spoken), ("period", when)]) };
    let shown = match said.split_once(spoken.as_str()) {
        Some((lead, tail)) if all.mac > 0 => json!([lead, period_words::shown(all.mac), tail]),
        _ => json!([said, "", ""]),
    };
    let site_time = period_words::short(all.sites.iter().map(|site| site.seconds).sum());
    json!({
        "takeaway": said,
        "shown": shown,
        "empty": none,
        "captions": {"sites": spec::say("usage.caption_sites", &[("time", &site_time)]), "apps": spec::say("usage.caption_apps", &[("time", &period_words::short(all.mac))])},
        "sites": rows(&all.sites, "usage.other_sites"),
        "apps": rows(&all.apps, "usage.other_apps"),
    })
}

/// The view of one day of the period, with the label and height of its bar.
fn day(rules_path: &Path, date: NaiveDate, today: NaiveDate) -> Value {
    let one = totals(rules_path, &[date]);
    let when = spec::say("usage.period_day", &[("date", &date.format("%B %-d").to_string())]);
    let mut out = view(&one, &when, false);
    out["label"] = Value::from(date.format("%b %-d").to_string());
    (out["seconds"], out["time"], out["today"]) = (Value::from(one.mac), Value::from(period_words::short(one.mac)), Value::from(date == today));
    out
}

fn limit_row(limit: &Limit) -> Value {
    let (used, max) = (limit.used.to_string(), limit.max.to_string());
    let said = if limit.opens { spec::say("usage.limit_opens", &[("used", &used), ("max", &max)]) } else { spec::say("usage.limit_minutes", &[("used", &used), ("max", &max)]) };
    json!({"name": limit.name, "used": limit.used, "max": limit.max, "text": said})
}

/// The whole card payload over the days of `period`. A period of two or more days also carries
/// each day, for the day bars; the list opens on websites when any were used.
pub fn build(rules_path: &Path, now: &ProofNow, period: Period) -> Value {
    let dates = period_words::dates(period, now);
    let today = period_words::today(now);
    let all = totals(rules_path, &dates);
    let state = if all.unreadable { "unreadable" } else { "ok" };
    // A card that is fine carries the one site-recording note, when one is due; an unreadable one says so.
    let note = if state == "ok" { site_lines::card_note(rules_path, now, dates.contains(&today)).unwrap_or_default() } else { spec::say("usage.unreadable", &[]) };
    let held = limits(rules_path, now).unwrap_or_default();
    let days: Vec<Value> = if dates.len() < 2 || all.unreadable { Vec::new() } else { dates.iter().map(|date| day(rules_path, *date, today)).collect() };
    let n = dates.len().to_string();
    let when = period_words::say(period);
    let settle = match period {
        Period::Today => spec::say("usage.settle_today", &[]),
        Period::Last7 | Period::LastDays(_) => spec::say("usage.settle_days", &[("n", &n)]),
        _ => spec::say("usage.settle_period", &[("period", &when)]),
    };
    json!({
        "usage_card": {
            "scope": if all.sites.is_empty() { "apps" } else { "sites" },
            "day": Value::Null,
            "state": state,
            "note": note,
            "scopes": [spec::say("usage.scope_sites", &[]), spec::say("usage.scope_apps", &[])],
            "limits_title": spec::say("usage.limits_title", &[]),
            "days_title": spec::say("usage.days_title", &[]),
            "show_all": spec::say("usage.show_all_days", &[("n", &n)]),
            "all": view(&all, &when, period == Period::Today),
            "days": days,
            "limits": held.iter().map(limit_row).collect::<Vec<_>>(),
        },
        "settle": {"icon": "chart", "text": settle},
    })
}

/// The sentence of the view the card opens on, as Maeve says it.
pub fn opening_line(payload: &Value) -> String {
    let card = &payload["usage_card"];
    let state = card["state"].as_str().unwrap_or("ok");
    if state != "ok" {
        return card["note"].as_str().unwrap_or_default().to_string();
    }
    card["all"]["takeaway"].as_str().unwrap_or_default().to_string()
}
