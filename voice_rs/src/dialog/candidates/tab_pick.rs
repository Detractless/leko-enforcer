//! Choosing the two tab candidates from the recent page rows: the page checked last, and the
//! busiest other site that no enabled rule already blocks.

use std::collections::BTreeMap;
use std::path::Path;

use leko_core::models::Target;

use super::history_tail::{Row, RECENT_ROWS};
use super::Candidates;

/// The sites of every enabled website rule. An unreadable rules file blocks nothing.
fn blocked_sites(rules_path: &Path) -> Vec<String> {
    let Ok(store) = leko_core::store::atomic::load(rules_path) else { return Vec::new() };
    store
        .rules
        .iter()
        .filter(|rule| rule.enabled)
        .flat_map(|rule| match &rule.target {
            Target::SpecificWebsites { sites } => sites.clone(),
            _ => Vec::new(),
        })
        .map(|site| site.trim().to_lowercase().trim_start_matches("www.").to_string())
        .collect()
}

/// True when a rule on a whole site (no path) covers `domain` or a subdomain of it.
fn covered(blocked: &[String], domain: &str) -> bool {
    blocked.iter().any(|site| !site.contains('/') && (domain == site || domain.ends_with(&format!(".{site}"))))
}

/// The candidates for `rows` (oldest first), `rules_path` naming the rules that already block.
pub fn choose(rows: &[Row], rules_path: &Path) -> Candidates {
    let rows = &rows[rows.len().saturating_sub(RECENT_ROWS)..];
    let active = rows.last().filter(|row| row.web).map(|row| row.domain.clone());
    let blocked = blocked_sites(rules_path);
    // (rows seen, position of the newest one) per domain.
    let mut seen: BTreeMap<&str, (usize, usize)> = BTreeMap::new();
    for (at, row) in rows.iter().enumerate().filter(|(_, row)| row.web) {
        let entry = seen.entry(row.domain.as_str()).or_insert((0, at));
        *entry = (entry.0 + 1, at);
    }
    let most_used = seen
        .into_iter()
        .filter(|(domain, _)| active.as_deref() != Some(*domain) && !covered(&blocked, domain))
        .max_by_key(|(_, (count, newest))| (*count, *newest))
        .map(|(domain, _)| domain.to_string());
    Candidates { active, most_used }
}
