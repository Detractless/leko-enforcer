//! A website time limit set to "separate" keeps one counter per site, in the same usage file,
//! under the key `rule_id::site`. A shared rule keeps its one counter under the rule id.

use crate::clock::Moment;
use crate::domain::{decide_tracked, PassState};
use crate::models::{Pass, Sharing, Target, TechnologyManagementRule, UsageLimit};
use crate::services::usage_state::{advance_rule_usage, domain_usage, UsageStateFile};

/// True for a website time limit whose sites each get their own full limit.
pub fn is_separate(rule: &TechnologyManagementRule) -> bool {
    matches!(
        (&rule.schedule.usage_based, &rule.target),
        (
            Some(UsageLimit::TimeLimit { sharing: Sharing::Separate, .. }),
            Target::SpecificWebsites { .. }
        )
    )
}

fn plain(site: &str) -> String {
    let lower = site.trim().to_ascii_lowercase();
    lower.trim_start_matches("www.").trim_end_matches('.').to_string()
}

/// The counter key of one site of a separate rule: the domain without `www.`.
pub fn site_key(rule_id: &str, site: &str) -> String {
    format!("{rule_id}::{}", plain(site))
}

/// The sites of a separate rule as written on the rule; section entries (a path) are left out.
pub fn separate_sites(rule: &TechnologyManagementRule) -> Vec<String> {
    match (&rule.target, is_separate(rule)) {
        (Target::SpecificWebsites { sites }, true) => {
            sites.iter().filter(|site| !site.contains('/')).cloned().collect()
        }
        _ => Vec::new(),
    }
}

fn host_covered_by(host: &str, site: &str) -> bool {
    let host = plain(host);
    let site = plain(site);
    !site.is_empty() && (host == site || host.ends_with(&format!(".{site}")))
}

/// The most specific site of a separate rule that `host` falls under.
fn site_for_host(rule: &TechnologyManagementRule, host: &str) -> Option<String> {
    separate_sites(rule)
        .into_iter()
        .filter(|site| host_covered_by(host, site))
        .max_by_key(|site| plain(site).len())
}

/// The key of the counter that `host` draws from under this rule: the site's own counter for a
/// separate rule, the rule id otherwise.
pub fn counter_key(rule: &TechnologyManagementRule, host: Option<&str>) -> String {
    if !is_separate(rule) {
        return rule.id.clone();
    }
    match host.and_then(|host| site_for_host(rule, host)) {
        Some(site) => site_key(&rule.id, &site),
        None => rule.id.clone(),
    }
}

/// One tick for a separate rule: only the site under `host` earns time; every other site
/// counter just closes its open stretch. Nothing is added to the rule's shared counter.
pub fn advance_separate(
    state: &mut UsageStateFile,
    rule: &TechnologyManagementRule,
    moment: &Moment,
    host: Option<&str>,
    pass_is_active: bool,
    debounce_seconds: u64,
    max_gap_seconds: u64,
) {
    let active = host.and_then(|host| site_for_host(rule, host));
    for site in separate_sites(rule) {
        let mut copy = rule.clone();
        copy.id = site_key(&rule.id, &site);
        copy.pass = Pass::NoPass;
        let on = active.as_deref() == Some(site.as_str());
        advance_rule_usage(state, &copy, moment, on, false, pass_is_active, debounce_seconds, max_gap_seconds);
    }
}

/// The sites of a separate rule that have used up their own limit right now.
pub fn spent_sites(
    rule: &TechnologyManagementRule,
    state: &UsageStateFile,
    pass: &PassState,
    moment: &Moment,
) -> Vec<String> {
    separate_sites(rule)
        .into_iter()
        .filter(|site| {
            let (usage, _, open) = domain_usage(state, &site_key(&rule.id, site));
            decide_tracked(rule, moment, &usage, open, pass).enforced
        })
        .collect()
}
