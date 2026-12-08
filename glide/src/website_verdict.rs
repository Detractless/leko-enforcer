use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::scoring::Scorer;
use crate::types::{ChoiceRequest, DecisionError, NoulRequest};

/// One node inside a 3-tier website verdict tree.
#[derive(Debug, Clone)]
pub enum VerdictNode {
    Noul {
        instructions: &'static str,
        threshold: f64,
    },
    Choice {
        instructions: &'static str,
        criteria: Vec<(String, String)>,
        target: String,
        threshold: f64,
    },
}

/// Three-tier website classification tree.
#[derive(Debug, Clone)]
pub struct VerdictTree {
    pub id: String,
    pub n1: VerdictNode,
    pub n2: VerdictNode,
    pub n3: VerdictNode,
}

/// Website verdict result.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct WebsiteVerdict {
    pub verdict: String,
    pub policy_triggered: Option<String>,
    pub scores_streaming: Vec<f64>,
    pub scores_nsfw: Vec<f64>,
    pub shadow_mode: bool,
    pub nsfw_overridable: bool,
}

/// Policy pack tree configuration.
#[derive(Debug, Clone, Deserialize)]
pub struct PolicyPackSpec { pub id: String, pub effect: Option<String>, pub tree: PolicyPackTreeSpec }

#[derive(Debug, Clone, Deserialize)]
pub struct PolicyPackTreeSpec { pub gate: PolicyPackGateSpec, pub intent: PolicyPackIntentSpec, pub boundary: PolicyPackBoundarySpec }

#[derive(Debug, Clone, Deserialize)]
pub struct PolicyPackGateSpec { pub instructions: String, pub glide_threshold: Option<f64> }

#[derive(Debug, Clone, Deserialize)]
pub struct PolicyPackIntentSpec {
    pub instructions: String,
    #[serde(default)] pub signals: Vec<String>,
    pub glide_threshold: Option<f64>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct PolicyPackBoundarySpec {
    #[serde(default)] pub exempt_signals: Vec<String>,
    pub glide_threshold: Option<f64>,
    #[serde(default)] pub veto_on_exempt: Option<bool>,
}

/// Static `streaming` and `nsfw` 3-tier trees.
pub fn tuned_trees() -> (VerdictTree, VerdictTree) {
    let streaming = VerdictTree {
        id: "streaming".to_string(),
        n1: VerdictNode::Noul {
            instructions: "Is this page specifically about watching movies, films, television series, or full video episodes, excluding radio talk shows, audio podcasts, music albums, and general discussions?",
            threshold: 0.50,
        },
        n2: VerdictNode::Choice {
            instructions: "What is the primary function of this webpage regarding video viewing?",
            criteria: vec![
                (
                    "movie_tv_video_service".to_string(),
                    "A dedicated video streaming service, film catalog, or full TV episode viewing platform.".to_string(),
                ),
                (
                    "audio_shopping_news_clip".to_string(),
                    "Music or audio streaming (songs/albums/podcasts), physical product or comic book sales, news/tech articles, or individual video clips. Also exempt search engine results pages, listings of links, and informational queries about shows.".to_string(),
                ),
            ],
            target: "movie_tv_video_service".to_string(),
            threshold: 0.50,
        },
        n3: VerdictNode::Choice {
            instructions: "Adversarial shield: Which statement accurately classifies this entity?",
            criteria: vec![
                (
                    "movie_tv_platform".to_string(),
                    "A commercial television network or movie video streaming platform (e.g. Netflix, Tubi, iQIYI, Prime Video, Hulu, full TV/movie portal).".to_string(),
                ),
                (
                    "exempt_content".to_string(),
                    "Music streaming platform, audio playlist, bookstore/comic shop, YouTube educational clip, tech/gaming news media, or personal forum. Also exempt a Google or Bing search results page that lists links about a show rather than hosting video playback.".to_string(),
                ),
            ],
            target: "movie_tv_platform".to_string(),
            threshold: 0.50,
        },
    };
    let nsfw = VerdictTree {
        id: "nsfw".to_string(),
        n1: VerdictNode::Noul {
            instructions: "Does this page contain sexually explicit, pornographic, or adult entertainment content, excluding mainstream music, celebrity news, awards shows, and pop-culture articles?",
            threshold: 0.50,
        },
        n2: VerdictNode::Choice {
            instructions: "Which statement best describes this webpage regarding adult material?",
            criteria: vec![
                (
                    "adult_explicit".to_string(),
                    "The webpage is dedicated sexually explicit, pornographic, or adult erotic content intended for sexual entertainment.".to_string(),
                ),
                (
                    "safe_context".to_string(),
                    "The webpage is mainstream entertainment, celebrity profile or music news, awards show coverage, pop culture, political satire, general biography, or safe media.".to_string(),
                ),
            ],
            target: "adult_explicit".to_string(),
            threshold: 0.50,
        },
        n3: VerdictNode::Choice {
            instructions: "Adversarial shield: Which statement accurately classifies this content?",
            criteria: vec![
                (
                    "nsfw_platform".to_string(),
                    "A dedicated adult pornographic website, erotic publication, or adult streaming service.".to_string(),
                ),
                (
                    "safe_educational".to_string(),
                    "Mainstream music/celebrity news article, pop culture commentary, awards show performance, historical biography, editorial cartoon, or general website.".to_string(),
                ),
            ],
            target: "nsfw_platform".to_string(),
            threshold: 0.50,
        },
    };
    (streaming, nsfw)
}

fn round3(v: f64) -> f64 {
    (v * 1000.0).round() / 1000.0
}

fn node_threshold(node: &VerdictNode) -> f64 {
    match node {
        VerdictNode::Noul { threshold, .. } | VerdictNode::Choice { threshold, .. } => *threshold,
    }
}

fn eval_node(scorer: &dyn Scorer, text: &str, node: &VerdictNode) -> Result<f64, DecisionError> {
    match node {
        VerdictNode::Noul { instructions, .. } => {
            let res = scorer.score_noul(&NoulRequest {
                state: text.to_string(),
                instructions: (*instructions).to_string(),
                true_label: None,
                false_label: None,
            })?;
            Ok(res.noul)
        }
        VerdictNode::Choice {
            instructions,
            criteria,
            target,
            ..
        } => {
            let res = scorer.score_choice(&ChoiceRequest {
                state: text.to_string(),
                instructions: (*instructions).to_string(),
                options: criteria.clone(),
            })?;
            Ok(*res.probabilities.get(target).unwrap_or(&0.0))
        }
    }
}

/// Evaluate one 3-tier tree sequentially (`n1 -> n2 -> n3`), matching `_run_tree`.
pub fn run_verdict_tree(
    scorer: &dyn Scorer,
    text: &str,
    tree: &VerdictTree,
) -> Result<(bool, Vec<f64>), DecisionError> {
    let p1 = eval_node(scorer, text, &tree.n1)?;
    let (mut p2, mut p3, mut blocked) = (0.0, 0.0, false);
    if p1 >= node_threshold(&tree.n1) {
        p2 = eval_node(scorer, text, &tree.n2)?;
        if p2 >= node_threshold(&tree.n2) {
            p3 = eval_node(scorer, text, &tree.n3)?;
            if p3 >= node_threshold(&tree.n3) {
                blocked = true;
            }
        }
    }
    Ok((blocked, vec![round3(p1), round3(p2), round3(p3)]))
}

/// Evaluate `streaming` and `nsfw` trees with `shadow_mode=false` and non-overridable `nsfw`.
pub fn evaluate_website(
    scorer: &dyn Scorer,
    text: &str,
) -> Result<WebsiteVerdict, DecisionError> {
    let (streaming, nsfw) = tuned_trees();
    let (block_s, scores_streaming) = run_verdict_tree(scorer, text, &streaming)?;
    let (block_n, scores_nsfw) = run_verdict_tree(scorer, text, &nsfw)?;
    let (verdict, policy_triggered) = if block_s {
        ("BLOCK".to_string(), Some("streaming".to_string()))
    } else if block_n {
        ("BLOCK".to_string(), Some("nsfw".to_string()))
    } else {
        ("ALLOW".to_string(), None)
    };
    Ok(WebsiteVerdict {
        verdict,
        policy_triggered,
        scores_streaming,
        scores_nsfw,
        shadow_mode: false,
        nsfw_overridable: false,
    })
}

/// Validate pack safety flags: rejects `shadow_mode: true` or `nsfw` override flags.
pub fn enforce_policy_invariants(
    shadow_mode: bool,
    allow_overrides_hard_safety: bool,
    hard_safety: &[String],
) -> Result<(), DecisionError> {
    if shadow_mode {
        return Err(DecisionError::InvalidInput(
            "shadow_mode must remain false".to_string(),
        ));
    }
    if allow_overrides_hard_safety || !hard_safety.iter().any(|p| p == "nsfw") {
        return Err(DecisionError::InvalidInput(
            "nsfw must remain non-overridable hard safety".to_string(),
        ));
    }
    Ok(())
}

/// Convert a JSON policy pack spec into dynamic Choice/Noul nodes and run it.
pub fn evaluate_policy_pack(
    scorer: &dyn Scorer,
    text: &str,
    spec: &PolicyPackSpec,
) -> Result<BTreeMap<String, serde_json::Value>, DecisionError> {
    let signals = &spec.tree.intent.signals;
    let match_desc = if signals.is_empty() {
        "No matching signal.".to_string()
    } else {
        format!("Page matches these criteria: {}.", signals.join(", "))
    };
    let exempt = if spec.tree.boundary.exempt_signals.is_empty() {
        "none".to_string()
    } else {
        spec.tree.boundary.exempt_signals.join(", ")
    };
    let p1 = scorer.score_noul(&NoulRequest {
        state: text.to_string(),
        instructions: spec.tree.gate.instructions.clone(),
        true_label: None,
        false_label: None,
    })?.noul;
    let (mut p2, mut p3, mut matched) = (0.0, 0.0, false);
    if p1 >= spec.tree.gate.glide_threshold.unwrap_or(0.50) {
        let r2 = scorer.score_choice(&ChoiceRequest {
            state: text.to_string(),
            instructions: spec.tree.intent.instructions.clone(),
            options: vec![
                ("match".to_string(), match_desc),
                ("opposite".to_string(), "Page does not match the stated criteria.".to_string()),
            ],
        })?;
        p2 = *r2.probabilities.get("match").unwrap_or(&0.0);
        if p2 >= spec.tree.intent.glide_threshold.unwrap_or(0.50) {
            let skip_boundary = spec.tree.boundary.veto_on_exempt == Some(false)
                || spec.tree.boundary.exempt_signals.is_empty();
            if skip_boundary {
                p3 = 1.0;
                matched = true;
            } else {
                let r3 = scorer.score_choice(&ChoiceRequest {
                    state: text.to_string(),
                    instructions: "Is this page inside the policy scope, with no exception applying?".to_string(),
                    options: vec![
                        ("in_scope".to_string(), "Yes, this page is in scope with no exception.".to_string()),
                        ("out_of_scope".to_string(), format!("No, a boundary exception applies: {exempt}.")),
                    ],
                })?;
                p3 = *r3.probabilities.get("in_scope").unwrap_or(&0.0);
                if p3 >= spec.tree.boundary.glide_threshold.unwrap_or(0.50) {
                    matched = true;
                }
            }
        }
    }
    Ok(BTreeMap::from([
        ("pack_id".to_string(), serde_json::json!(spec.id)),
        ("effect".to_string(), serde_json::json!(spec.effect)),
        ("matched".to_string(), serde_json::json!(matched)),
        ("scores".to_string(), serde_json::json!([round3(p1), round3(p2), round3(p3)])),
    ]))
}

/// Default calibrated threshold for binary `choice` custom-rule evaluation.
pub const DEFAULT_CUSTOM_RULE_THRESHOLD: f64 = 0.70;

/// Evaluate a custom blocking rule with one general Yes/No wording built only from the rule text.
pub fn evaluate_custom_rule_choice(
    scorer: &dyn Scorer,
    text: &str,
    rule: &str,
    threshold: Option<f64>,
) -> Result<BTreeMap<String, serde_json::Value>, DecisionError> {
    let thresh = threshold.unwrap_or(DEFAULT_CUSTOM_RULE_THRESHOLD);
    let res = scorer.score_choice(&custom_rule_request(text, rule))?;
    let score = *res.probabilities.get("violates_rule").unwrap_or(&0.0);
    let verdict = if score >= thresh { "BLOCK" } else { "ALLOW" };
    Ok(BTreeMap::from([
        ("verdict".to_string(), serde_json::json!(verdict)),
        ("score".to_string(), serde_json::json!(round3(score))),
        ("threshold".to_string(), serde_json::json!(thresh)),
    ]))
}

/// The one Yes/No question asked for a custom rule; its score is option `violates_rule`.
pub fn custom_rule_request(text: &str, rule: &str) -> ChoiceRequest {
    ChoiceRequest {
        state: text.to_string(),
        instructions: format!("Does this webpage violate the custom rule: {rule} Apply the descriptive distinction in the options."),
        options: vec![
            ("violates_rule".into(), format!("Yes: the page itself is, offers, or promotes what this rule describes: {rule}")),
            ("does_not_violate_rule".into(), "No: the page is news, discussion, documentation, reference, or other content that does not itself do what this rule describes.".to_string()),
        ],
    }
}
