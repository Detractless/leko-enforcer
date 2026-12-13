//! Questions about the setup, answered from the live snapshot: "Is YouTube blocked?" tells a
//! whole-site block from a section block, an off rule, a schedule that is not active and a pass;
//! "What rules do I have?" names up to three rules that are on with their seals.

use std::path::Path;

use leko_core::domain::ProofNow;

use super::turn_off::host_of;
use super::{joined, DialogueFrame, PendingQuestion};
use crate::dialog::block_sites::{named_sites, say_site};
use crate::dialog::rule_form::payload;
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

/// "What rules do I have?": one concise sentence, and the rules table in the reply card. The rules
/// are never listed in the text. With no rules the sentence says so and the table is empty.
pub fn rule_list(frame: &mut DialogueFrame, snap: &LiveSetupSnapshot) -> String {
    if snap.unreadable {
        return spec::say("errors.unreadable", &[]);
    }
    let rules: Vec<_> = snap.rules.iter().map(|view| view.rule.clone()).collect();
    let locked: Vec<bool> = snap.rules.iter().map(|view| view.sealed_now).collect();
    frame.payload = Some(payload::rules_table_gated(&rules, &locked));
    let on = rules.iter().filter(|rule| rule.enabled).count();
    if on == 0 {
        // One short sentence that also offers a rule; the table beside it is empty or all off.
        frame.pending_question = Some(PendingQuestion::OfferStart);
        return ask(frame, if rules.is_empty() { "offer_first_rule" } else { "offer_rule_none_on" }, &[]);
    }
    let total = if rules.len() == 1 {
        spec::say("status.count_one", &[])
    } else {
        spec::say("status.count_many", &[("n", &rules.len().to_string())])
    };
    spec::say("status.table_summary", &[("total", &total), ("on", &on.to_string())])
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
