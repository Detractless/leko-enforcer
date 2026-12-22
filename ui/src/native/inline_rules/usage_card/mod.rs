//! The usage card: Maeve's sentence, then where the time went (a Websites or Apps list beside a
//! ring) and, for more than one day, a bar per day, with the limits below. The days come from the
//! question. The whole payload arrives at once, so a pick sends one `footer_pick` and the reply
//! swaps the card in place. Parsing and clicks live here; the rectangles are in `usage_layout`
//! and `usage_rows`.

pub mod usage_layout;
pub mod usage_rows;
#[cfg(test)]
mod usage_fixtures;

use super::{pick_line, Act, Hit};
use serde_json::Value;

/// One row of a list: the name, its short time, the two lines of its tip and the seconds that
/// size its ring slice. `other` marks the row that sums the small ones.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Row { pub name: String, pub time: String, pub detail: String, pub note: String, pub seconds: u64, pub other: bool }

/// What one stretch of days shows: the whole period, or one picked day.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Span {
    /// The sentence in three parts: the lead, the time (drawn bold) and the tail.
    pub shown: [String; 3],
    /// The same sentence in one piece.
    pub said: String,
    /// The one line shown in place of an empty list.
    pub empty: String,
    /// The ring's caption and the rows of each scope: apps first, then sites.
    pub captions: [String; 2],
    pub rows: [Vec<Row>; 2],
}

/// One day of the day bars, with what the card shows once it is picked.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Day { pub label: String, pub time: String, pub seconds: u64, pub today: bool, pub span: Span }

/// One limit rule with its used and allowed counts.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Limit { pub name: String, pub used: u64, pub max: u64, pub text: String }

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Usage {
    pub sites: bool,
    /// The picked day, as a place in `days`; None shows the whole period.
    pub day: Option<usize>,
    pub readable: bool,
    pub note: String,
    /// The switch's two words: Websites, then Apps.
    pub scopes: [String; 2],
    pub limits_title: String,
    pub days_title: String,
    pub show_all: String,
    pub all: Span,
    /// One entry per day of the period; empty when the period is one day.
    pub days: Vec<Day>,
    pub limits: Vec<Limit>,
}

fn text(v: &Value, key: &str) -> String { v.get(key).and_then(Value::as_str).unwrap_or_default().to_string() }

fn list(v: &Value) -> &[Value] { v.as_array().map(Vec::as_slice).unwrap_or_default() }

fn rows(v: &Value) -> Vec<Row> {
    list(v).iter().map(|r| Row { name: text(r, "name"), time: text(r, "time"), detail: text(r, "detail"), note: text(r, "note"), seconds: r["seconds"].as_u64().unwrap_or(0), other: r["other"] == true }).collect()
}

fn span(v: &Value) -> Span {
    let mut shown = [0, 1, 2].map(|i| v["shown"][i].as_str().unwrap_or_default().to_string());
    if shown.iter().all(String::is_empty) { shown[0] = text(v, "takeaway"); }
    Span { said: shown.concat(), shown, empty: text(v, "empty"), captions: [text(&v["captions"], "apps"), text(&v["captions"], "sites")], rows: [rows(&v["apps"]), rows(&v["sites"])] }
}

/// The card of a `reply_card` event; None when it carries no `usage_card`.
pub fn parse(event: &Value) -> Option<Usage> {
    let card = event.get("usage_card")?;
    let days: Vec<Day> = list(&card["days"]).iter().map(|d| Day { label: text(d, "label"), time: text(d, "time"), seconds: d["seconds"].as_u64().unwrap_or(0), today: d["today"] == true, span: span(d) }).collect();
    Some(Usage {
        sites: card["scope"] == "sites",
        day: card["day"].as_u64().map(|i| i as usize).filter(|i| *i < days.len()),
        readable: card["state"] == "ok",
        note: text(card, "note"),
        scopes: [0, 1].map(|i| card["scopes"][i].as_str().unwrap_or_default().to_string()),
        limits_title: text(card, "limits_title"),
        days_title: text(card, "days_title"),
        show_all: text(card, "show_all"),
        all: span(&card["all"]),
        days,
        limits: list(&card["limits"]).iter().map(|l| Limit { name: text(l, "name"), used: l["used"].as_u64().unwrap_or(0), max: l["max"].as_u64().unwrap_or(0), text: text(l, "text") }).collect(),
    })
}

/// The parts of a sentence cut after its first `words` words.
pub fn revealed(parts: &[String; 3], words: usize) -> [String; 3] {
    let whole = parts.concat();
    let (mut end, mut seen, mut in_word) = (0, 0, false);
    for (i, ch) in whole.char_indices() {
        if seen == words { break; }
        if ch.is_whitespace() && in_word { seen += 1; }
        in_word = !ch.is_whitespace();
        if seen < words { end = i + ch.len_utf8(); }
    }
    let mut start = 0;
    [0, 1, 2].map(|i| {
        let from = start;
        start += parts[i].len();
        parts[i][..end.saturating_sub(from).min(parts[i].len())].to_string()
    })
}

/// The headline while Maeve's reply appears: as many words of the card's own sentence as `body`
/// has said of the `spoken` words, and the whole sentence once all were said. The card's sentence
/// may differ from the reply (a pick changed it), so it is never the reply's own text.
pub fn headline(parts: &[String; 3], body: &str, spoken: usize) -> [String; 3] {
    let said = body.split_whitespace().count();
    if said >= spoken { parts.clone() } else { revealed(parts, said) }
}

impl Usage {
    /// The stretch of days on screen: the picked day, or the whole period.
    pub fn span(&self) -> &Span { self.day.and_then(|i| self.days.get(i)).map_or(&self.all, |d| &d.span) }

    /// What Maeve's prompt says: the sentence of what is shown, or the note when unreadable.
    pub fn takeaway(&self) -> &str { if self.readable { &self.span().said } else { &self.note } }

    /// The sentence in its three parts; None when the usage could not be read.
    pub fn parts(&self) -> Option<&[String; 3]> { self.readable.then(|| &self.span().shown) }

    /// The rows of the days and scope on screen.
    pub fn shown(&self) -> &[Row] { &self.span().rows[self.sites as usize] }

    /// The most rows any pick can list, so the card keeps one height while picks change.
    pub fn most_rows(&self) -> usize {
        std::iter::once(&self.all).chain(self.days.iter().map(|d| &d.span)).flat_map(|s| s.rows.iter().map(Vec::len)).max().unwrap_or(0).max(1)
    }

    /// A pick: 0 Websites, 1 Apps, 2 every day again, 3 and up a day bar (the picked bar again
    /// shows every day). It goes to the voice side, which changes the card and answers in place.
    pub fn click(&self, hit: Hit) -> Act {
        let id = match hit {
            Hit::Pill(0) => "scope:sites".to_string(),
            Hit::Pill(1) => "scope:apps".to_string(),
            Hit::Pill(n) if n == 2 || self.day.is_some_and(|d| d + 3 == n) => "day:all".to_string(),
            Hit::Pill(n) if n - 3 < self.days.len() => format!("day:{}", n - 3),
            _ => return Act::None,
        };
        Act::Send(pick_line("usage_card", &id))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The stuck headline: the sentence on the card follows the card, not the reply being said.
    #[test]
    fn the_headline_follows_the_card_while_the_reply_appears() {
        let parts = ["You've used your Mac for ".to_string(), "10 hours & 31 minutes".to_string(), " today.".to_string()];
        assert_eq!(revealed(&parts, 0), ["", "", ""]);
        assert_eq!(revealed(&parts, 3), ["You've used your", "", ""]);
        assert_eq!(revealed(&parts, 7), ["You've used your Mac for ", "10 hours", ""]);
        assert_eq!(revealed(&parts, 8), ["You've used your Mac for ", "10 hours &", ""]);
        assert_eq!(revealed(&parts, 99), parts);
        let spoken = "You've used your Mac for 10 hours and 31 minutes today.";
        let words = spoken.split_whitespace().count();
        assert_eq!(headline(&parts, "You've used your Mac for 10 hours and", words)[1], "10 hours &", "the sign stands where the voice says and");
        assert_eq!(headline(&parts, spoken, words), parts);
        // A pick swapped the card's sentence after the reply was said: the new one shows in full.
        let picked = ["You've used your Mac for ".to_string(), "2 hours & 1 minute".to_string(), " on December 9.".to_string()];
        assert_eq!(headline(&picked, spoken, words), picked);
        assert_eq!(headline(&picked, "", 0), picked, "a card with no spoken reply shows its sentence");
    }
}
