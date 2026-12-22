//! Reads the words of a usage question: how much time was spent on something, what was used
//! most, how much of a limit is left, or a request to show the usage card. The words are matched
//! after `name_match::normalize`, so a spoken and a typed question read the same.

use super::period_words::{self, Period};

/// What a spent question is about.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Target {
    /// The whole Mac.
    Mac,
    /// An app or a site, as the user named it.
    Name(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Ask {
    Spent { target: Target, period: Period },
    Top { period: Period },
    /// A left question; the words are kept to find a named rule.
    Left { words: String },
    /// The usage card over the days the question names.
    Card { period: Period },
}

/// Words that mean the user is talking about a rule or a change, not about usage.
const RULE_TALK: &[&str] = &["block", "seal", "pass", "delete", "create", "add ", "change", "turn", "schedule", "unlock", "allow"];

/// Words that make a sentence with "usage" in it a rule request or a term question.
const NOT_THE_CARD: &[&str] = &["limit", "rule", "mean", "explain", "define", "based", "what is usage", "whats usage"];

const PERIOD_PHRASES: &[&str] = &[
    "so far this week", "this week", "last 7 days", "past 7 days", "last seven days", "past seven days", "past week", "this month", "yesterday", "today", "7 days", "seven days",
];

const MAC_WORDS: &[&str] = &["mac", "my mac", "the mac", "computer", "my computer", "the computer", "everything", "it", "total", "screen"];

fn has(text: &str, words: &[&str]) -> bool {
    words.iter().any(|w| text.contains(w))
}

fn starts(text: &str, words: &[&str]) -> bool {
    words.iter().any(|w| text.starts_with(w))
}

/// The target named after a marker word, with the period and filler words taken off.
fn target_of(text: &str) -> Target {
    let mut rest = format!(" {text} ");
    if let Some((phrase, _)) = period_words::last_days(text) {
        rest = rest.replace(&format!(" {phrase} "), " ");
    }
    for phrase in PERIOD_PHRASES {
        rest = rest.replace(&format!(" {phrase} "), " ");
    }
    rest = rest.replace(" dot ", ".");
    let at = [" on ", " in ", " using ", " with ", " at ", " use ", " used "].iter().filter_map(|m| rest.rfind(m).map(|i| i + m.len())).max();
    let named = at.map(|i| rest[i..].trim().to_string()).unwrap_or_default();
    let mut words: Vec<&str> = named.split_whitespace().collect();
    while words.first().is_some_and(|w| matches!(*w, "the" | "my" | "any")) && words.len() > 1 {
        words.remove(0);
    }
    while words.last().is_some_and(|w| matches!(*w, "app" | "site" | "website" | "page" | "the" | "over" | "in" | "for" | "during")) && words.len() > 1 {
        words.pop();
    }
    let name = words.join(" ");
    if name.is_empty() || MAC_WORDS.contains(&name.as_str()) { Target::Mac } else { Target::Name(name) }
}

/// The usage question in `text` (already normalized), or None for any other words.
pub fn read(text: &str) -> Option<Ask> {
    let period = period_words::read(text);
    let limit_words = ["time", "limit", "limits", "opens", "sessions", "minutes", "budget", "allowance", "much"];
    if has(text, &["left", "remaining", "remain"]) && has(text, &limit_words) && !has(text, &RULE_TALK[..4]) {
        return Some(Ask::Left { words: text.to_string() });
    }
    if has(text, RULE_TALK) {
        return None;
    }
    let using = ["use", "used", "spend", "spent", "time", "apps", "sites", "websites", "app", "site"];
    if (has(text, &["most"]) && has(text, &using)) || has(text, &["top apps", "top sites", "top websites", "top app", "top site"]) {
        return Some(Ask::Top { period });
    }
    let how_much = has(text, &["how much time", "how long", "how many hours", "how many minutes", "how much did i"]);
    if how_much && has(text, &["spend", "spent", "use", "used", " on ", "was i", "am i", "have i", "did i"]) {
        return Some(Ask::Spent { target: target_of(text), period });
    }
    // Any other talk of usage shows the card, however the sentence opens or ends. A limit, a
    // rule or the meaning of the word is a rule request or a term question instead.
    let about_usage = text.split_whitespace().any(|word| word == "usage") || text.contains("screen time");
    (about_usage && !has(text, NOT_THE_CARD)).then_some(Ask::Card { period })
}

/// A follow-up while the usage card is held: "what about the last 10 days" asks for the same card
/// over those days. Only words that open so and name a period count, and never talk of a rule.
pub fn follow_up(text: &str) -> Option<Ask> {
    let named = period_words::last_days(text).is_some() || has(text, PERIOD_PHRASES);
    let opens = starts(text, &["what about", "how about"]);
    (opens && named && !has(text, RULE_TALK) && !has(text, &["rule"])).then(|| Ask::Card { period: period_words::read(text) })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_follow_up_needs_an_opening_and_a_period() {
        assert_eq!(follow_up("what about like for the last seven days or last 10 days"), Some(Ask::Card { period: Period::Last7 }));
        assert_eq!(follow_up("how about the past 10 days"), Some(Ask::Card { period: Period::LastDays(10) }));
        assert_eq!(follow_up("what about yesterday"), Some(Ask::Card { period: Period::Yesterday }));
        assert_eq!((follow_up("what about my rules today"), follow_up("what about lunch"), follow_up("block it for the last 10 days")), (None, None, None));
    }

    #[test]
    fn any_talk_of_usage_shows_the_card_and_a_limit_or_a_rule_does_not() {
        let card = |period| Some(Ask::Card { period });
        assert_eq!(read("last 10 days of usage"), card(Period::LastDays(10)));
        assert_eq!(read("can you show what my usage looks like"), card(Period::Today));
        assert_eq!(read("how has my usage been so far like when i go to websites or apps what does that usage look like"), card(Period::Today));
        assert_eq!(read("what does my usage look like for the last 5 days"), card(Period::LastDays(5)));
        assert_eq!(read("what does my usage look like for the past 7 days"), card(Period::Last7));
        assert_eq!(read("my screen time yesterday"), card(Period::Yesterday));
        for other in [
            "i think i might want to limit my usage for something can you help with that", "block usage of youtube",
            "what is a usage limit", "what does usage mean", "what is usage", "add a usage rule", "what is a usage based schedule",
        ] {
            assert_eq!(read(other), None, "{other}");
        }
    }

    fn name(s: &str) -> Target {
        Target::Name(s.to_string())
    }

    #[test]
    fn the_four_kinds_and_their_targets() {
        assert_eq!(read("how much time did i spend on youtube today"), Some(Ask::Spent { target: name("youtube"), period: Period::Today }));
        assert_eq!(read("how long was i on the slack app yesterday"), Some(Ask::Spent { target: name("slack"), period: Period::Yesterday }));
        assert_eq!(read("how much time did i spend on youtube dot com this month"), Some(Ask::Spent { target: name("youtube.com"), period: Period::ThisMonth }));
        assert_eq!(read("how much time did i spend on my mac today"), Some(Ask::Spent { target: Target::Mac, period: Period::Today }));
        assert_eq!(read("what did i use most this week"), Some(Ask::Top { period: Period::ThisWeek }));
        assert!(matches!(read("how much time is left on my limits"), Some(Ask::Left { .. })));
        assert_eq!(read("show my usage"), Some(Ask::Card { period: Period::Today }));
        assert_eq!(read("how is my usage this week"), Some(Ask::Card { period: Period::ThisWeek }));
        assert_eq!(read("show my usage for the last 10 days"), Some(Ask::Card { period: Period::LastDays(10) }));
        assert_eq!(read("show my usage for the last seven days"), Some(Ask::Card { period: Period::Last7 }));
        assert_eq!(read("how long does the seal last"), None);
        assert_eq!(read("block youtube"), None);
    }
}
