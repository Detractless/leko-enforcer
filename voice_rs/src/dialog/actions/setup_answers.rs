//! Questions about the setup, answered from the live snapshot: "Is YouTube blocked?" tells a
//! whole-site block from a section block, an off rule, a schedule that is not active and a pass;
//! "What rules do I have?" names up to three rules that are on with their seals.

use std::path::Path;

use leko_core::domain::ProofNow;

use super::turn_off::host_of;
use super::{capitalized, joined, rule_targets, DialogueFrame, PendingQuestion};
use crate::dialog::block_sites::{named_sites, say_site};
use crate::dialog::setup::{LiveSetupSnapshot, RuleView};
use crate::dialog::spec::{self, dialogue_flow::ask};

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
        return spec::say("errors.unreadable", &[]);
    }
    let host = host_of(site);
    let said = say_site(host);
    let covering = snap.covering(host);
    let live: Vec<&&RuleView> = covering.iter().filter(|v| v.enabled && v.active_now).collect();
    if let Some((view, left)) = live.iter().find_map(|v| minutes_left(v, now).map(|m| (v, m))) {
        let unit = spec::say(if left == 1 { "status.unit_minute" } else { "status.unit_minutes" }, &[]);
        let left = left.to_string();
        return spec::say("status.pass_open", &[("site", &said), ("left", &left), ("unit", &unit), ("rule", &view.name)]);
    }
    if let Some(view) = live.iter().find(|v| v.sites.iter().any(|s| on_host(s, host))) {
        return spec::say("status.blocked_all", &[("site", &said), ("rule", &view.name)]);
    }
    if let Some(view) = live.first() {
        let sections: Vec<String> = view.sections.iter().filter(|s| on_host(s, host)).map(|s| say_site(s)).collect();
        return spec::say("status.blocked_section", &[("sections", &joined(&sections)), ("rule", &view.name), ("site", &said)]);
    }
    if let Some(view) = covering.iter().find(|v| v.enabled) {
        return spec::say("status.schedule_inactive", &[("rule", &view.name), ("site", &said)]);
    }
    if let Some(view) = covering.first() {
        return spec::say("status.rule_off", &[("rule", &view.name), ("site", &said)]);
    }
    spec::say("status.nothing_blocks", &[("site", &said)])
}

fn sealed_words(view: &RuleView) -> String {
    spec::say(if view.sealed_now { "status.state_sealed" } else { "status.state_unsealed" }, &[])
}

/// An old rule name without "Block " and without a "the X app" wrapper.
fn clean_name(name: &str) -> &str {
    let name = name.strip_prefix("Block ").unwrap_or(name);
    let name = name.strip_prefix("the ").unwrap_or(name);
    let name = name.strip_prefix("application ").unwrap_or(name);
    name.strip_suffix(" app").unwrap_or(name)
}

/// The shown name of each rule: cleaned, and " (2)", " (3)" on a name that comes again.
fn shown_names(rules: &[&RuleView]) -> Vec<String> {
    let mut seen: Vec<String> = Vec::new();
    rules
        .iter()
        .map(|v| {
            let clean = clean_name(&v.name);
            let same = seen.iter().filter(|s| s.eq_ignore_ascii_case(clean)).count();
            seen.push(clean.to_string());
            if same == 0 { clean.to_string() } else { format!("{clean} ({})", same + 1) }
        })
        .collect()
}

/// "What rules do I have?": up to three rules that are on, each with its target and seal,
/// then the count of the rest. With none it offers to make one.
pub fn rule_list(frame: &mut DialogueFrame, snap: &LiveSetupSnapshot) -> String {
    if snap.unreadable {
        return spec::say("errors.unreadable", &[]);
    }
    let on: Vec<&RuleView> = snap.rules.iter().filter(|r| r.enabled).collect();
    if on.is_empty() {
        frame.pending_question = Some(PendingQuestion::OfferStart);
        let node = if snap.rules.is_empty() { "offer_first_rule" } else { "offer_rule_none_on" };
        return ask(frame, node, &[]);
    }
    let count = if on.len() == 1 {
        spec::say("status.count_one", &[])
    } else {
        spec::say("status.count_many", &[("n", &on.len().to_string())])
    };
    let names = shown_names(&on);
    let mut items: Vec<String> = on
        .iter()
        .zip(&names)
        .take(3)
        .map(|(v, name)| {
            let (target, state) = (rule_targets(v, snap), sealed_words(v));
            if name.eq_ignore_ascii_case(&target) {
                let on = spec::say(if v.sealed_now { "status.state_on_sealed" } else { "status.state_on" }, &[]);
                return spec::say("status.list_item_named_for_target", &[("name", name), ("state", &on)]);
            }
            // The dash is a slot so that no word file holds the character itself.
            spec::say("status.list_item", &[("name", name), ("dash", "\u{2014}"), ("target", &target), ("state", &state)])
        })
        .collect();
    if on.len() > 3 {
        items.push(spec::say("status.list_more", &[("more", &(on.len() - 3).to_string())]));
    }
    spec::say("status.list_header", &[("count", &count), ("items", &capitalized(&items.join("; ")))])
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
