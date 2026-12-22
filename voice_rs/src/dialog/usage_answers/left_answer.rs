//! What is left on the Time Limit and Session Limit rules. Every number comes from the rule's own
//! counter in the usage state file, the same one enforcement reads, never from the day files, so
//! the answer agrees with what will happen. A counter of an older period counts as unused.

use std::path::Path;

use leko_core::domain::ProofNow;
use leko_core::models::{Period, UsageLimit};
use leko_core::services::limit_sharing::{separate_sites, site_key};
use leko_core::services::{budget_period_key, load_usage_state, usage_state_path};

use super::period_words::{self, Period as Span};
use crate::app_catalog::name_match::normalize;
use crate::dialog::spec;
use crate::seal_gate::load_rules;

/// One limit rule with what its counter holds now.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Limit {
    /// The rule's name, or "<rule> on <site>" for one site of a separate rule.
    pub name: String,
    /// The rule's own name, so "time left on <rule>" finds every site of a separate rule.
    pub rule: String,
    /// Opens (a Session Limit) rather than minutes (a Time Limit).
    pub opens: bool,
    pub used: u32,
    pub max: u32,
    pub period: Span,
}

impl Limit {
    pub fn left(&self) -> u32 {
        self.max.saturating_sub(self.used)
    }
}

/// The enabled limit rules, or None when the rules or the counters cannot be read.
pub fn limits(rules_path: &Path, now: &ProofNow) -> Option<Vec<Limit>> {
    let store = load_rules(rules_path).ok()?;
    let state = load_usage_state(&usage_state_path(rules_path)).ok()?;
    let mut out = Vec::new();
    for rule in store.rules.iter().filter(|rule| rule.enabled) {
        let Some(limit) = rule.schedule.usage_based.as_ref() else { continue };
        // A separate rule has one counter per site, so each site gets its own line.
        let sites = separate_sites(rule);
        let counters: Vec<(String, String)> = if sites.is_empty() {
            vec![(rule.name.clone(), rule.id.clone())]
        } else {
            sites.iter().map(|site| (format!("{} on {site}", rule.name), site_key(&rule.id, site))).collect()
        };
        for (name, key) in counters {
            let counter = state.rules.get(&key).filter(|c| c.period_key == budget_period_key(rule, &now.moment));
            let (opens, used, max, period) = match limit {
                UsageLimit::TimeLimit { minutes, period, .. } => (false, counter.map_or(0, |c| (c.active_seconds / 60) as u32), *minutes, *period),
                UsageLimit::SessionLimit { max_sessions, period } => (true, counter.map_or(0, |c| c.sessions), *max_sessions, *period),
            };
            let period = match period {
                Period::Daily => Span::Today,
                Period::Weekly => Span::ThisWeek,
                Period::Monthly => Span::ThisMonth,
            };
            out.push(Limit { name, rule: rule.name.clone(), opens, used, max, period });
        }
    }
    Some(out)
}

fn line(limit: &Limit) -> String {
    let (rule, period) = (limit.name.as_str(), period_words::say(limit.period));
    let (left, max) = (limit.left(), limit.max.to_string());
    match (limit.opens, left) {
        (false, 0) => spec::say("usage.left_time_none", &[("rule", rule), ("period", &period)]),
        (false, _) => spec::say("usage.left_time", &[("rule", rule), ("left", &period_words::spoken(left as u64 * 60)), ("period", &period)]),
        (true, 0) => spec::say("usage.left_opens_none", &[("rule", rule), ("period", &period)]),
        (true, _) => spec::say("usage.left_opens", &[("rule", rule), ("left", &left.to_string()), ("max", &max), ("period", &period)]),
    }
}

/// The reply to a left question: one line per limit rule, or only the rule the words name.
pub fn answer(words: &str, rules_path: &Path, now: &ProofNow) -> String {
    let Some(all) = limits(rules_path, now) else { return spec::say("usage.unreadable", &[]) };
    if all.is_empty() {
        // Limit rules that are saved but off are not called missing.
        let off = load_rules(rules_path).is_ok_and(|store| store.rules.iter().any(|rule| rule.schedule.usage_based.is_some()));
        return spec::say(if off { "usage.left_all_off" } else { "usage.left_none" }, &[]);
    }
    let named = |name: &str| {
        let said = normalize(name);
        !said.is_empty() && format!(" {words} ").contains(&format!(" {said} "))
    };
    // "time left on chatgpt" or "on chatgpt.com" finds that one site of a separate rule.
    let site_said = |limit: &Limit| {
        let site = limit.name.strip_prefix(&format!("{} on ", limit.rule));
        site.is_some_and(|site| named(site) || named(site.split('.').next().unwrap_or(site)))
    };
    let site_named: Vec<&Limit> = all.iter().filter(|limit| site_said(limit)).collect();
    let picked: Vec<&Limit> = if site_named.is_empty() { all.iter().filter(|limit| named(&limit.rule)).collect() } else { site_named };
    let lines: Vec<String> = if picked.is_empty() { all.iter().map(line).collect() } else { picked.into_iter().map(line).collect() };
    lines.join(" ")
}
