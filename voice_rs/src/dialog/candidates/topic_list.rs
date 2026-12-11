//! The one parser for the topics of a custom rule, whether said, typed or uploaded: one topic per
//! line or comma, comments dropped, duplicates removed, 2 to 60 characters each, at most 20.

/// The most topics one list may add.
pub const MAX_TOPICS: usize = 20;

const MIN_CHARS: usize = 2;
const MAX_CHARS: usize = 60;

/// Words that can open a spoken topic without being part of it.
const LEAD: &[&str] = &["block", "anything", "about", "the", "topic", "a", "custom", "rule", "for"];

/// `text` without its lead words and outer punctuation.
fn without_lead(text: &str) -> String {
    let mut words: Vec<&str> = text.split_whitespace().collect();
    while words.first().is_some_and(|w| LEAD.contains(&w.to_lowercase().as_str())) {
        words.remove(0);
    }
    words.join(" ").trim_matches(|c: char| !c.is_alphanumeric()).to_string()
}

/// The topics in `text`. `strip_lead` drops spoken lead words ("block anything about cats").
pub fn parse(text: &str, strip_lead: bool) -> Vec<String> {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let mut topics: Vec<String> = Vec::new();
    for line in text.lines() {
        let line = line.split('#').next().unwrap_or("");
        for entry in line.split(',') {
            let topic = if strip_lead { without_lead(entry) } else { entry.trim().to_string() };
            let chars = topic.chars().count();
            let seen = topics.iter().any(|known| known.to_lowercase() == topic.to_lowercase());
            if (MIN_CHARS..=MAX_CHARS).contains(&chars) && !seen && topics.len() < MAX_TOPICS {
                topics.push(topic);
            }
        }
    }
    topics
}
