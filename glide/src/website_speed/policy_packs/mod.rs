//! Policy packs (AC-004 to AC-007): 15 named topic packs plus the nsfw and streaming packs (which run their own trees, see
//! `safety_trees`), each asked as its own contrastive
//! two option question, scored with every custom rule for the page in ONE `score_batch` call.
//! A block pack matches at 0.70 or more. A matched allow pack sets aside only the matched block
//! packs on its own list; it never sets aside a custom rule or the website check (nsfw and
//! streaming, which no allow pack can ever set aside). The winner is the first blocking custom rule or the strongest remaining block
//! pack, whichever has the higher probability; a custom rule wins a tie.

mod allow_wording;
mod block_wording;

use std::collections::BTreeMap;

use serde::Serialize;

use crate::scoring::{BatchAnswer, BatchQuestion, Scorer};
use crate::types::{ChoiceRequest, DecisionError};
use crate::website_speed::custom_rules::{custom_rules_request, CustomRuleSpec};
use crate::website_speed::safety_trees::{evaluate_website_for, SafetyTrees};
use crate::website_verdict::{round3, WebsiteVerdict, DEFAULT_CUSTOM_RULE_THRESHOLD};

pub use allow_wording::ALLOW_PACKS;
pub use block_wording::BLOCK_PACKS;

/// Every pack blocks or allows at the same cut as a custom rule.
pub const POLICY_PACK_THRESHOLD: f64 = DEFAULT_CUSTOM_RULE_THRESHOLD;
/// Option keys of every pack question; the first one's probability is the pack's score.
pub const PACK_YES_KEY: &str = "violates_rule";
pub const PACK_NO_KEY: &str = "does_not_violate_rule";

/// Whether a matched pack blocks the page or sets aside some block packs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PackEffect {
    Block,
    Allow,
}

/// One pack: its id, the name a person hears, its rule sentence, its contrastive Yes and No
/// option text, and (allow packs only) the block packs it sets aside.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PackWording {
    pub id: &'static str,
    pub spoken: &'static str,
    pub effect: PackEffect,
    pub rule: &'static str,
    pub yes: &'static str,
    pub no: &'static str,
    pub exempts: &'static [&'static str],
}

/// All 17 packs in catalog order: the 11 block packs, then the 6 allow packs.
pub fn policy_packs() -> impl Iterator<Item = &'static PackWording> {
    BLOCK_PACKS.iter().chain(ALLOW_PACKS.iter())
}

/// The pack with this id, or an invalid input error for an id outside the catalog.
pub fn find_pack(id: &str) -> Result<&'static PackWording, DecisionError> {
    policy_packs()
        .find(|pack| pack.id == id)
        .ok_or_else(|| DecisionError::InvalidInput(format!("unknown policy pack: {id}")))
}

/// The packs for these ids, in request order with repeats dropped. Any unknown id is an error.
pub fn resolve_packs(ids: &[String]) -> Result<Vec<&'static PackWording>, DecisionError> {
    let mut packs: Vec<&'static PackWording> = Vec::with_capacity(ids.len());
    for id in ids {
        let pack = find_pack(id.trim())?;
        if !packs.iter().any(|seen| seen.id == pack.id) {
            packs.push(pack);
        }
    }
    Ok(packs)
}

/// The two option question for one pack, in the same shape as a custom rule question.
pub fn pack_request(text: &str, pack: &PackWording) -> ChoiceRequest {
    let verb = match pack.effect {
        PackEffect::Block => "violate",
        PackEffect::Allow => "match",
    };
    ChoiceRequest {
        state: text.to_string(),
        instructions: format!("Does this webpage {verb} the rule: {} Apply the descriptive distinction in the options.", pack.rule),
        options: vec![(PACK_YES_KEY.to_string(), pack.yes.to_string()), (PACK_NO_KEY.to_string(), pack.no.to_string())],
    }
}

/// Raw Yes probability per pack and per rule, in order, from ONE `score_batch` call. Packs come
/// first in the batch; each question keeps its own softmax.
pub fn score_packs_and_rules(
    scorer: &dyn Scorer,
    text: &str,
    packs: &[&PackWording],
    rules: &[CustomRuleSpec],
) -> Result<(Vec<f64>, Vec<f64>), DecisionError> {
    if packs.is_empty() && rules.is_empty() {
        return Ok((Vec::new(), Vec::new()));
    }
    let questions: Vec<BatchQuestion> = packs
        .iter()
        .map(|pack| BatchQuestion::Choice(pack_request(text, pack)))
        .chain(rules.iter().map(|spec| BatchQuestion::Choice(custom_rules_request(text, spec))))
        .collect();
    let answers = scorer.score_batch(&questions)?;
    if answers.len() != questions.len() {
        let msg = format!("scorer gave {} answers for {} questions", answers.len(), questions.len());
        return Err(DecisionError::Runtime(msg));
    }
    let mut raw = Vec::with_capacity(answers.len());
    for answer in &answers {
        match answer {
            BatchAnswer::Choice(res) => raw.push(*res.probabilities.get(PACK_YES_KEY).unwrap_or(&0.0)),
            BatchAnswer::Noul(_) => return Err(DecisionError::Runtime("scorer answered a pack with yes/no".to_string())),
        }
    }
    let rule_raw = raw.split_off(packs.len());
    Ok((raw, rule_raw))
}

/// The outcome for one page with packs active. `blocked_index` is set only when a custom rule
/// wins; `policy_triggered` only when a block pack wins (or the website check blocks).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct PackRulesVerdict {
    pub verdict: &'static str,
    pub blocked_index: Option<usize>,
    pub policy_triggered: Option<String>,
    pub scores: Vec<f64>,
    pub thresholds: Vec<f64>,
    pub pack_scores: BTreeMap<String, f64>,
    pub exempted: Vec<String>,
    pub shadow_mode: bool,
    pub nsfw_overridable: bool,
}

/// Applies the composition rules to raw scores already in hand.
pub fn compose_pack_verdict(
    packs: &[&PackWording],
    pack_raw: &[f64],
    rules: &[CustomRuleSpec],
    rule_raw: &[f64],
) -> PackRulesVerdict {
    let matched = |i: usize| pack_raw[i] >= POLICY_PACK_THRESHOLD;
    let allows: Vec<&PackWording> =
        (0..packs.len()).filter(|&i| packs[i].effect == PackEffect::Allow && matched(i)).map(|i| packs[i]).collect();
    let mut exempted = Vec::new();
    let mut best_pack: Option<(usize, f64)> = None;
    for i in (0..packs.len()).filter(|&i| packs[i].effect == PackEffect::Block && matched(i)) {
        if allows.iter().any(|allow| allow.exempts.contains(&packs[i].id)) {
            exempted.push(packs[i].id.to_string());
        } else if best_pack.is_none_or(|(_, best)| pack_raw[i] > best) {
            best_pack = Some((i, pack_raw[i]));
        }
    }
    let thresholds: Vec<f64> = rules.iter().map(CustomRuleSpec::cut).collect();
    let rule_hit = rule_raw.iter().zip(&thresholds).position(|(score, cut)| score >= cut);
    let (blocked_index, policy_triggered) = match (rule_hit, best_pack) {
        (Some(r), Some((_, pack_p))) if rule_raw[r] >= pack_p => (Some(r), None),
        (Some(_), Some((i, _))) | (None, Some((i, _))) => (None, Some(packs[i].id.to_string())),
        (Some(r), None) => (Some(r), None),
        (None, None) => (None, None),
    };
    let blocks = blocked_index.is_some() || policy_triggered.is_some();
    PackRulesVerdict {
        verdict: if blocks { "BLOCK" } else { "ALLOW" },
        blocked_index,
        policy_triggered,
        scores: rule_raw.iter().map(|&s| round3(s)).collect(),
        thresholds,
        pack_scores: packs.iter().zip(pack_raw).map(|(p, &s)| (p.id.to_string(), round3(s))).collect(),
        exempted,
        shadow_mode: false,
        nsfw_overridable: false,
    }
}

/// Scores the named packs and the rules for one page in one batch, then composes the verdict.
pub fn evaluate_packs_and_rules(
    scorer: &dyn Scorer,
    text: &str,
    pack_ids: &[String],
    rules: &[CustomRuleSpec],
) -> Result<PackRulesVerdict, DecisionError> {
    let safety = SafetyTrees::from_ids(pack_ids);
    let scored_ids: Vec<String> = pack_ids.iter().filter(|id| !matches!(id.trim(), "nsfw" | "streaming")).cloned().collect();
    let packs = resolve_packs(&scored_ids)?;
    if safety.nsfw || safety.streaming {
        let website = evaluate_website_for(scorer, text, safety)?;
        if website.verdict == "BLOCK" {
            return Ok(with_website_check(&website, compose_pack_verdict(&packs, &vec![0.0; packs.len()], rules, &vec![0.0; rules.len()])));
        }
    }
    let (pack_raw, rule_raw) = score_packs_and_rules(scorer, text, &packs, rules)?;
    Ok(compose_pack_verdict(&packs, &pack_raw, rules, &rule_raw))
}

/// Puts the website check in front of the pack verdict: a website BLOCK stays BLOCK no matter
/// which allow packs matched, and reports the website policy that fired.
pub fn with_website_check(website: &WebsiteVerdict, packs: PackRulesVerdict) -> PackRulesVerdict {
    if website.verdict != "BLOCK" {
        return packs;
    }
    PackRulesVerdict {
        verdict: "BLOCK",
        blocked_index: None,
        policy_triggered: website.policy_triggered.clone(),
        shadow_mode: false,
        nsfw_overridable: false,
        ..packs
    }
}
