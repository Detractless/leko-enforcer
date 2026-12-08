//! Custom website rules for one page. The caller's list comes first with the caller's threshold,
//! then the active rules from the live rules file with the glide default. All of them are scored
//! in one glide `custom_rules` batch call, and the first rule in order that blocks wins.

pub mod rules_file;

use std::collections::hash_map::DefaultHasher;
use std::collections::HashSet;
use std::hash::{Hash, Hasher};

use serde_json::{json, Value};

use crate::workers::{WorkerConfig, WorkerPool};

/// Names the built-in website policy the glide worker applies. Change it when that policy
/// changes, so verdicts cached under the old policy stop matching.
pub const WEBSITE_POLICY_TAG: &str = "glide-website-policy-1";

/// The env var the glide worker reads to pick its website scoring order.
const WEBSITE_MODE_ENV: &str = "LEKO_GLIDE_WEBSITE";

/// One rule as glide scores it. `threshold: None` means the glide default (0.70).
#[derive(Debug, Clone, PartialEq)]
pub struct RuleToScore {
    pub text: String,
    pub yes_description: Option<String>,
    pub no_description: Option<String>,
    pub threshold: Option<f64>,
}

impl RuleToScore {
    /// A rule with no descriptions.
    pub fn plain(text: &str, threshold: Option<f64>) -> Self {
        Self { text: text.to_string(), yes_description: None, no_description: None, threshold }
    }
}

/// The result of scoring the merged rules for one page.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RulesOutcome {
    /// No rule reached its threshold, or there were no rules (and no glide call).
    Allow,
    /// A rule blocked; holds `custom_rule:RULE_TEXT`.
    Block(String),
    /// The worker failed or answered something unusable. The page is allowed but not cached.
    Failed,
}

/// Caller rules first (with the caller threshold), then file rules. Text is trimmed, blank
/// rules are skipped and the same text is kept once, at its first place.
pub fn merge_rules(caller: &[String], caller_threshold: Option<f64>, file_rules: &[RuleToScore]) -> Vec<RuleToScore> {
    let callers = caller.iter().map(|text| RuleToScore::plain(text.trim(), caller_threshold));
    let files = file_rules.iter().map(|rule| RuleToScore { text: rule.text.trim().to_string(), ..rule.clone() });
    let mut seen = HashSet::new();
    callers.chain(files).filter(|rule| !rule.text.is_empty() && seen.insert(rule.text.clone())).collect()
}

/// The one glide request for all rules: `{"mode":"custom_rules","text":..,"rules":[..]}`.
pub fn batch_request(text: &str, rules: &[RuleToScore]) -> Value {
    let rows: Vec<Value> = rules
        .iter()
        .map(|rule| {
            let mut row = json!({ "rule": rule.text });
            if let Some(yes) = &rule.yes_description {
                row["yes_description"] = json!(yes);
            }
            if let Some(no) = &rule.no_description {
                row["no_description"] = json!(no);
            }
            if let Some(threshold) = rule.threshold {
                row["threshold"] = json!(threshold);
            }
            row
        })
        .collect();
    json!({ "mode": "custom_rules", "text": text, "rules": rows })
}

/// Score every rule in one call. No rules means no call.
pub fn score_rules(workers: &WorkerPool, text: &str, rules: &[RuleToScore]) -> RulesOutcome {
    if rules.is_empty() {
        return RulesOutcome::Allow;
    }
    let Ok(score) = workers.score_glide(&batch_request(text, rules)) else {
        return RulesOutcome::Failed;
    };
    match (score.verdict.as_deref(), score.blocked_index) {
        (Some("ALLOW"), None) => RulesOutcome::Allow,
        (Some("BLOCK"), Some(at)) if at < rules.len() => RulesOutcome::Block(format!("custom_rule:{}", rules[at].text)),
        _ => RulesOutcome::Failed,
    }
}

fn hash_threshold(threshold: Option<f64>, h: &mut DefaultHasher) {
    threshold.map(f64::to_bits).hash(h);
}

/// Everything that can change a verdict for the same page text: the built-in website policy
/// (tag, worker binary and its file stamp, execution provider, model folder, website mode env),
/// the caller's raw rule list and threshold, and each merged rule's text, descriptions and threshold.
pub fn rules_hash(cfg: &WorkerConfig, caller: &[String], caller_threshold: Option<f64>, merged: &[RuleToScore]) -> u64 {
    let mut h = DefaultHasher::new();
    WEBSITE_POLICY_TAG.hash(&mut h);
    cfg.glide_bin.hash(&mut h);
    let stamp = std::fs::metadata(&cfg.glide_bin).ok().map(|m| (m.len(), m.modified().ok()));
    stamp.hash(&mut h);
    cfg.glide_ep.hash(&mut h);
    cfg.glide_model_dir.hash(&mut h);
    std::env::var(WEBSITE_MODE_ENV).ok().hash(&mut h);
    caller.hash(&mut h);
    hash_threshold(caller_threshold, &mut h);
    merged.len().hash(&mut h);
    for rule in merged {
        rule.text.hash(&mut h);
        rule.yes_description.hash(&mut h);
        rule.no_description.hash(&mut h);
        hash_threshold(rule.threshold, &mut h);
    }
    h.finish()
}
