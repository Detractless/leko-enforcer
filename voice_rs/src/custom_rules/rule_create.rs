//! Saves a spoken custom website rule: one enabled CustomWebsiteRule with the topic as its
//! text, a free id and the real time. A blank topic or a repeated one saves nothing.

use leko_core::models::{Pass, Penalty, Schedule, Seal, Target};
use leko_core::store::native_json::NativeStore;
use leko_core::{Moment, TechnologyManagementRule};

use super::pack_change::{custom_text, short_topic};

/// The reply when a custom rule was asked for with no topic.
pub const ASK_TOPIC: &str = "What topic should I block? Nothing was saved.";
const ID_WORDS: usize = 6;
const ID_CHARS: usize = 48;
const REPLY_WORDS: usize = 8;

/// Lowercase ASCII letters and digits joined by single dashes, like the CLI's custom rule ids.
fn slug(text: &str) -> String {
    let mut out = String::new();
    for value in text.split_whitespace().take(ID_WORDS).collect::<Vec<_>>().join(" ").chars() {
        if value.is_ascii_alphanumeric() {
            out.push(value.to_ascii_lowercase());
        } else if !out.is_empty() && !out.ends_with('-') {
            out.push('-');
        }
    }
    let mut cut: String = out.chars().take(ID_CHARS).collect();
    while cut.ends_with('-') {
        cut.pop();
    }
    if cut.is_empty() { "custom-rule".to_string() } else { cut }
}

/// The slug, or slug-2, slug-3 and so on when it is taken.
fn free_id(store: &NativeStore, base: &str) -> String {
    let taken = |id: &str| store.rules.iter().any(|rule| rule.id == id);
    if !taken(base) {
        return base.to_string();
    }
    (2..).map(|number| format!("{base}-{number}")).find(|id| !taken(id)).unwrap_or_else(|| base.to_string())
}

/// Adds the rule to the store. Returns the reply and whether the store changed.
pub fn create(store: &mut NativeStore, topic: &str, now: &Moment) -> (String, bool) {
    let topic = topic.trim();
    if topic.is_empty() {
        return (ASK_TOPIC.to_string(), false);
    }
    let spoken = short_topic(topic, REPLY_WORDS);
    let same = store
        .rules
        .iter()
        .any(|rule| custom_text(rule).is_some_and(|text| text.trim().to_lowercase() == topic.to_lowercase()));
    if same {
        return (format!("A rule for {spoken} already exists, so nothing changed."), false);
    }
    let stamp = now.utc.to_rfc3339();
    let rule = TechnologyManagementRule {
        id: free_id(store, &slug(topic)),
        name: topic.to_string(),
        enabled: true,
        target: Target::CustomWebsiteRule { text: topic.to_string(), yes_description: None, no_description: None },
        schedule: Schedule::default(),
        penalty: Some(Penalty::ForceClosePenalty),
        pass: Pass::default(),
        seal: Seal::NoSeal,
        created_at: stamp.clone(),
        updated_at: stamp,
    };
    if rule.validate().is_err() {
        return ("I couldn't make that rule, so nothing was saved.".to_string(), false);
    }
    store.rules.push(rule);
    (format!("Saved a rule blocking sites about {spoken}."), true)
}
