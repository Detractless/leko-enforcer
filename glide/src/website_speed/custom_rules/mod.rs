//! Wave 2 `custom_rules` mode (AC-009, AC-010): every custom website rule for one page in a single
//! `score_batch` call, instead of one forward pass per rule. A rule with no descriptions asks the
//! exact question `custom_rule_request` builds; a description replaces only that rule's option
//! text. Rules keep their order, and the first one at or over its threshold blocks.

use serde::{Deserialize, Serialize};

use crate::scoring::{BatchAnswer, BatchQuestion, Scorer};
use crate::types::{ChoiceRequest, DecisionError};
use crate::website_verdict::{custom_rule_request, round3, DEFAULT_CUSTOM_RULE_THRESHOLD};

/// Option key whose probability is a rule's score.
const VIOLATES: &str = "violates_rule";

/// One custom website rule as the daemon sends it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CustomRuleSpec {
    #[serde(alias = "custom_website_rule")]
    pub rule: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub yes_description: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub no_description: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub threshold: Option<f64>,
}

impl CustomRuleSpec {
    /// A rule with no descriptions and the default threshold.
    pub fn plain(rule: &str) -> Self {
        Self { rule: rule.to_string(), yes_description: None, no_description: None, threshold: None }
    }

    /// The cut this rule blocks at: its own threshold, else `DEFAULT_CUSTOM_RULE_THRESHOLD`.
    pub fn cut(&self) -> f64 {
        self.threshold.unwrap_or(DEFAULT_CUSTOM_RULE_THRESHOLD)
    }
}

/// The outcome for one page: `blocked_index` is the first rule at or over its cut.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct CustomRulesVerdict {
    pub verdict: &'static str,
    pub blocked_index: Option<usize>,
    pub scores: Vec<f64>,
    pub thresholds: Vec<f64>,
}

fn described(text: &Option<String>) -> Option<&str> {
    text.as_deref().map(str::trim).filter(|t| !t.is_empty())
}

/// The question for one rule. Without descriptions it is `custom_rule_request(text, rule)`;
/// a non-blank description becomes `Yes: {description}` or `No: {description}`.
pub fn custom_rules_request(text: &str, spec: &CustomRuleSpec) -> ChoiceRequest {
    let mut req = custom_rule_request(text, &spec.rule);
    if let Some(yes) = described(&spec.yes_description) {
        req.options[0].1 = format!("Yes: {yes}");
    }
    if let Some(no) = described(&spec.no_description) {
        req.options[1].1 = format!("No: {no}");
    }
    req
}

/// Raw `violates_rule` probability per rule, in order, from one `score_batch` call. No rules
/// means no forward pass.
pub fn score_custom_rules(scorer: &dyn Scorer, text: &str, specs: &[CustomRuleSpec]) -> Result<Vec<f64>, DecisionError> {
    if specs.is_empty() {
        return Ok(Vec::new());
    }
    let questions: Vec<BatchQuestion> =
        specs.iter().map(|spec| BatchQuestion::Choice(custom_rules_request(text, spec))).collect();
    let answers = scorer.score_batch(&questions)?;
    if answers.len() != questions.len() {
        let msg = format!("scorer gave {} answers for {} rules", answers.len(), questions.len());
        return Err(DecisionError::Runtime(msg));
    }
    answers
        .iter()
        .map(|answer| match answer {
            BatchAnswer::Choice(res) => Ok(*res.probabilities.get(VIOLATES).unwrap_or(&0.0)),
            BatchAnswer::Noul(_) => Err(DecisionError::Runtime("scorer answered a rule with yes/no".to_string())),
        })
        .collect()
}

/// BLOCK at the first rule whose raw score reaches its cut, else ALLOW. Scores are reported
/// rounded to 3 places, the same as the `custom_rule` mode.
pub fn evaluate_custom_rules(
    scorer: &dyn Scorer,
    text: &str,
    specs: &[CustomRuleSpec],
) -> Result<CustomRulesVerdict, DecisionError> {
    let raw = score_custom_rules(scorer, text, specs)?;
    let thresholds: Vec<f64> = specs.iter().map(CustomRuleSpec::cut).collect();
    let blocked_index = raw.iter().zip(&thresholds).position(|(score, cut)| score >= cut);
    Ok(CustomRulesVerdict {
        verdict: if blocked_index.is_some() { "BLOCK" } else { "ALLOW" },
        blocked_index,
        scores: raw.iter().map(|&s| round3(s)).collect(),
        thresholds,
    })
}
