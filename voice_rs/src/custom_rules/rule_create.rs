//! Saves a spoken custom website rule: one enabled CustomWebsiteRule with the topic as its
//! text, a free id and the real time. A blank topic or a repeated one saves nothing.

use std::path::Path;

use crate::seal_gate::next_rule_id;
use leko_core::models::{Pass, Penalty, Schedule, Seal, Target};
use leko_core::store::native_json::NativeStore;
use leko_core::{Moment, TechnologyManagementRule};

use super::pack_change::{custom_text, short_topic};
use crate::dialog::spec;

const REPLY_WORDS: usize = 8;

/// Adds the rule to the store. Returns the reply and whether the store changed.
pub fn create(store: &mut NativeStore, topic: &str, now: &Moment, rules_path: &Path) -> (String, bool) {
    let topic = topic.trim();
    if topic.is_empty() {
        return (spec::say("custom.ask_topic", &[]), false);
    }
    let spoken = short_topic(topic, REPLY_WORDS);
    let same = store
        .rules
        .iter()
        .any(|rule| custom_text(rule).is_some_and(|text| text.trim().to_lowercase() == topic.to_lowercase()));
    if same {
        return (spec::say("custom.already_exists", &[("topic", &spoken)]), false);
    }
    let stamp = now.utc.to_rfc3339();
    let rule = TechnologyManagementRule {
        id: next_rule_id(store, rules_path),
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
        return (spec::say("custom.not_made", &[]), false);
    }
    store.rules.push(rule);
    (spec::say("custom.saved", &[("topic", &spoken)]), true)
}
