//! Voice custom website rules and policy packs, driven through the same change and inspect
//! entry the voice turn uses, each test on its own temp rules file.

mod browser_guard_voice;
mod custom_rules;
mod listing;
mod packs;

use std::path::{Path, PathBuf};

use leko_core::domain::pack_rule;
use leko_core::models::{policy_pack, Pass, Penalty, Schedule, Seal, Target};
use leko_core::store::native_json::NativeStore;
use leko_core::TechnologyManagementRule;

pub const LONG_SEAL: Seal = Seal::CountdownSeal { wait_seconds: 3600, unseal_requested_at: None };
pub const STAMP: &str = "2026-01-01T00:00:00Z";

pub fn rules_file(rules: Vec<TechnologyManagementRule>) -> (tempfile::TempDir, PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("rules.json");
    leko_core::store::atomic::save(&path, &NativeStore { version: 1, rules }).unwrap();
    (dir, path)
}

/// A change turn, as the router hands it to the core command runner.
pub fn say(text: &str, rules_path: &Path) -> String {
    leko_voice::turn_context::execute_core_command("change_state", text, rules_path, Path::new(""))
        .unwrap_or_else(|| panic!("no reply to {text:?}"))
}

/// An inspect turn, as the router hands it to the core command runner.
pub fn ask(text: &str, rules_path: &Path) -> String {
    leko_voice::turn_context::execute_core_command("inspect_state", text, rules_path, Path::new(""))
        .unwrap_or_else(|| panic!("no reply to {text:?}"))
}

pub fn saved(rules_path: &Path) -> Vec<TechnologyManagementRule> {
    leko_core::store::atomic::load(rules_path).unwrap().rules
}

pub fn custom_rule(id: &str, text: &str, seal: Seal) -> TechnologyManagementRule {
    TechnologyManagementRule {
        id: id.into(),
        name: text.into(),
        enabled: true,
        target: Target::CustomWebsiteRule { text: text.into(), yes_description: None, no_description: None },
        schedule: Schedule::default(),
        penalty: Some(Penalty::ForceClosePenalty),
        pass: Pass::default(),
        seal,
        created_at: STAMP.into(),
        updated_at: STAMP.into(),
    }
}

pub fn site_rule(id: &str, target: Target) -> TechnologyManagementRule {
    TechnologyManagementRule { id: id.into(), name: format!("Rule {id}"), target, ..custom_rule(id, "x", Seal::NoSeal) }
}

pub fn pack(id: &str, seal: Seal) -> TechnologyManagementRule {
    let mut rule = pack_rule(id, policy_pack(id).unwrap().spoken, STAMP);
    rule.seal = seal;
    rule
}

pub fn pack_on(rules_path: &Path, id: &str) -> bool {
    saved(rules_path).iter().any(|rule| rule.id == format!("pack-{id}") && rule.enabled)
}

/// A Maeve reply for this feature: at most 2 sentences and 25 words, no em or en dash, and no
/// snake_case id.
pub fn assert_plain(reply: &str) {
    let words = reply.split_whitespace().count();
    let chars: Vec<char> = reply.chars().collect();
    let sentences = chars
        .iter()
        .enumerate()
        .filter(|(index, c)| matches!(c, '.' | '?' | '!') && chars.get(index + 1).map_or(true, |next| next.is_whitespace()))
        .count();
    assert!(words <= 25, "{words} words: {reply}");
    assert!(sentences <= 2, "{sentences} sentences: {reply}");
    assert!(!reply.contains('\u{2014}') && !reply.contains('\u{2013}'), "dash in: {reply}");
    assert!(!reply.contains('_'), "snake_case id in: {reply}");
    assert!(!reply.contains('{') && !reply.contains('['), "JSON in: {reply}");
}
