//! The usage card: a Today and 7 Days view of what the Mac was used for, with Websites and Apps
//! pills and the limits below. The whole payload (both views) arrives at once, so a pill sends one
//! `footer_pick` and the reply swaps the view in place. Parsing and clicks live here; the
//! rectangles are in `usage_layout` and `usage_rows`.

pub mod usage_layout;
pub mod usage_rows;
#[cfg(test)]
mod usage_fixtures;

use super::{pick_line, Act, Hit};
use serde_json::Value;

/// One bar row: the name, the right column and the seconds that size the bar.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Row { pub name: String, pub detail: String, pub seconds: u64 }

/// One day of the week strip.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Day { pub label: String, pub time: String, pub seconds: u64, pub today: bool }

/// One limit rule with its used and allowed counts.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Limit { pub name: String, pub used: u64, pub max: u64, pub text: String }

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Usage {
    pub week: bool,
    pub sites: bool,
    pub readable: bool,
    pub note: String,
    pub empty_row: String,
    pub limits_title: String,
    /// The takeaway line of each view: today first, then the week.
    pub takeaways: [String; 2],
    /// The rows of each view and scope, indexed `[week][sites]`.
    pub rows: [[Vec<Row>; 2]; 2],
    pub days: Vec<Day>,
    pub limits: Vec<Limit>,
}

fn text(v: &Value, key: &str) -> String { v.get(key).and_then(Value::as_str).unwrap_or_default().to_string() }

fn rows(v: &Value) -> Vec<Row> {
    let list = v.as_array().map(Vec::as_slice).unwrap_or_default();
    list.iter().map(|r| Row { name: text(r, "name"), detail: text(r, "detail"), seconds: r["seconds"].as_u64().unwrap_or(0) }).collect()
}

/// The card of a `reply_card` event; None when it carries no `usage_card`.
pub fn parse(event: &Value) -> Option<Usage> {
    let card = event.get("usage_card")?;
    let days = card["week"]["days"].as_array().map(Vec::as_slice).unwrap_or_default();
    Some(Usage {
        week: card["view"] == "week",
        sites: card["scope"] == "sites",
        readable: card["state"] == "ok",
        note: text(card, "note"),
        empty_row: text(card, "empty_row"),
        limits_title: text(card, "limits_title"),
        takeaways: [text(&card["takeaways"], "today"), text(&card["takeaways"], "week")],
        rows: [[rows(&card["today"]["apps"]), rows(&card["today"]["sites"])], [rows(&card["week"]["apps"]), rows(&card["week"]["sites"])]],
        days: days.iter().map(|d| Day { label: text(d, "label"), time: text(d, "time"), seconds: d["seconds"].as_u64().unwrap_or(0), today: d["today"] == true }).collect(),
        limits: card["limits"].as_array().map(Vec::as_slice).unwrap_or_default().iter().map(|l| Limit { name: text(l, "name"), used: l["used"].as_u64().unwrap_or(0), max: l["max"].as_u64().unwrap_or(0), text: text(l, "text") }).collect(),
    })
}

impl Usage {
    /// What Maeve's prompt says: the takeaway of the view shown, or the note when unreadable.
    pub fn takeaway(&self) -> &str { if self.readable { &self.takeaways[self.week as usize] } else { &self.note } }

    /// The rows of the view and scope on screen.
    pub fn shown(&self) -> &[Row] { &self.rows[self.week as usize][self.sites as usize] }

    /// A pill: 0 Today, 1 7 Days, 2 Websites, 3 Apps. The pick goes to the voice side, which
    /// flips the view and answers in place.
    pub fn click(&self, hit: Hit) -> Act {
        let id = match hit { Hit::Pill(0) => "view:today", Hit::Pill(1) => "view:week", Hit::Pill(2) => "scope:sites", Hit::Pill(3) => "scope:apps", _ => return Act::None };
        Act::Send(pick_line("usage_card", id))
    }
}
