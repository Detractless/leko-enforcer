//! Questions about the setup, answered from the live snapshot: "Is YouTube blocked?" tells a
//! whole-site block from a section block, an off rule, a schedule that is not active and a pass;
//! "What rules do I have?" names up to three rules that are on with their seals.

use std::path::Path;

use leko_core::domain::ProofNow;

use super::turn_off::host_of;
use super::{capitalized, joined, rule_targets, DialogueFrame, PendingQuestion};
use crate::dialog::block_sites::{named_sites, say_site};
use crate::dialog::setup::{LiveSetupSnapshot, RuleView};
use crate::seal_gate::UNREADABLE;

pub const NO_RULES: &str = "You have no rules yet. Want me to make one?";
pub const NONE_ON: &str = "You have no rules on right now. Want me to make one?";
const RULE_WORDS: &[&str] = &["rule", "rules", "blocks", "setup"];

fn on_host(site: &str, host: &str) -> bool {
    let h = host_of(site);
    h == host || h.ends_with(&format!(".{host}"))
}

fn minutes_left(view: &RuleView, now: &ProofNow) -> Option<i64> {
    let end = view.pass_ends?;
    let secs = (end - now.moment.utc).num_seconds();
    (secs > 0).then(|| (secs + 59) / 60)
}

/// "Is YouTube blocked?" for one site.
pub fn is_blocked(site: &str, snap: &LiveSetupSnapshot, now: &ProofNow) -> String {
    if snap.unreadable {
        return UNREADABLE.to_string();
    }
    let host = host_of(site);
    let said = say_site(host);
    let covering = snap.covering(host);
    let live: Vec<&&RuleView> = covering.iter().filter(|v| v.enabled && v.active_now).collect();
    if let Some((view, left)) = live.iter().find_map(|v| minutes_left(v, now).map(|m| (v, m))) {
        let unit = if left == 1 { "minute" } else { "minutes" };
        return format!("{said} is open for {left} more {unit} on a pass from {}.", view.name);
    }
    if let Some(view) = live.iter().find(|v| v.sites.iter().any(|s| on_host(s, host))) {
        return format!("All of {said} is blocked by {}.", view.name);
    }
    if let Some(view) = live.first() {
        let sections: Vec<String> = view.sections.iter().filter(|s| on_host(s, host)).map(|s| say_site(s)).collect();
        return format!("Only {} is blocked, by {}. The rest of {said} is open.", joined(&sections), view.name);
    }
    if let Some(view) = covering.iter().find(|v| v.enabled) {
        return format!("{} covers {said}, but its schedule is not active right now.", view.name);
    }
    if let Some(view) = covering.first() {
        return format!("{} covers {said}, but it is off.", view.name);
    }
    format!("Nothing blocks {said} right now.")
}

fn sealed_words(view: &RuleView) -> &'static str {
    if view.sealed_now {
        "sealed"
    } else {
        "not sealed"
    }
}

/// "What rules do I have?": up to three rules that are on, each with its target and seal,
/// then the count of the rest. With none it offers to make one.
pub fn rule_list(frame: &mut DialogueFrame, snap: &LiveSetupSnapshot) -> String {
    if snap.unreadable {
        return UNREADABLE.to_string();
    }
    let on: Vec<&RuleView> = snap.rules.iter().filter(|r| r.enabled).collect();
    if on.is_empty() {
        frame.pending_question = Some(PendingQuestion::OfferStart);
        return if snap.rules.is_empty() { NO_RULES } else { NONE_ON }.to_string();
    }
    let count = if on.len() == 1 { "1 rule".to_string() } else { format!("{} rules", on.len()) };
    let mut items: Vec<String> =
        on.iter().take(3).map(|v| format!("{} blocks {}, {}", v.name, rule_targets(v, snap), sealed_words(v))).collect();
    if on.len() > 3 {
        items.push(format!("plus {} more", on.len() - 3));
    }
    format!("You have {count} on. {}.", capitalized(&items.join("; ")))
}

/// An inspect turn: pack and custom rule lists first, then a named site, then the rule list.
/// None when the sentence asks about none of these.
pub fn inspect(frame: &mut DialogueFrame, text: &str, snap: &LiveSetupSnapshot, rules_path: &Path, now: &ProofNow) -> Option<String> {
    if let Some(reply) = crate::custom_rules::list(text, rules_path) {
        return Some(reply);
    }
    let lower = text.to_lowercase();
    if lower.contains("pass") && !lower.contains("block") {
        return None;
    }
    if let Some(site) = named_sites(text).first() {
        return Some(is_blocked(site, snap, now));
    }
    let words: Vec<&str> = lower.split(|c: char| !c.is_alphanumeric()).collect();
    if words.iter().any(|w| RULE_WORDS.contains(w)) {
        return Some(rule_list(frame, snap));
    }
    None
}
