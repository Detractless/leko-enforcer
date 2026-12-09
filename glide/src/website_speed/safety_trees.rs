//! The nsfw and streaming trees as opt-in packs. Each tree runs only when its pack is on; with
//! both off nothing is asked and the page is allowed. Both on uses the normal website order.

use crate::scoring::Scorer;
use crate::types::DecisionError;
use crate::website_speed::{website_mode, WebsiteMode};
use crate::website_verdict::{evaluate_website_with, run_verdict_tree, tuned_trees, WebsiteVerdict};

/// Which of the two trees to run, from the active pack ids.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct SafetyTrees {
    pub nsfw: bool,
    pub streaming: bool,
}

impl SafetyTrees {
    /// Reads the ids `nsfw` and `streaming`; every other id is ignored.
    pub fn from_ids<S: AsRef<str>>(ids: &[S]) -> Self {
        let has = |name: &str| ids.iter().any(|id| id.as_ref().trim() == name);
        Self { nsfw: has("nsfw"), streaming: has("streaming") }
    }
}

/// The website verdict for only the trees that are on. A tree that is off is not run and its
/// scores are empty. No allow pack can change this verdict: it never sees them.
pub fn evaluate_website_for(scorer: &dyn Scorer, text: &str, trees: SafetyTrees) -> Result<WebsiteVerdict, DecisionError> {
    evaluate_website_for_with(scorer, text, trees, website_mode())
}

/// `evaluate_website_for` with the question order given.
pub fn evaluate_website_for_with(
    scorer: &dyn Scorer,
    text: &str,
    trees: SafetyTrees,
    mode: WebsiteMode,
) -> Result<WebsiteVerdict, DecisionError> {
    if trees.nsfw && trees.streaming {
        return evaluate_website_with(scorer, text, mode);
    }
    let (streaming, nsfw) = tuned_trees();
    let (mut blocked, mut triggered) = (false, None);
    let mut scores_streaming = Vec::new();
    let mut scores_nsfw = Vec::new();
    if trees.streaming {
        let (hit, scores) = run_verdict_tree(scorer, text, &streaming)?;
        scores_streaming = scores;
        if hit {
            blocked = true;
            triggered = Some("streaming".to_string());
        }
    }
    if trees.nsfw {
        let (hit, scores) = run_verdict_tree(scorer, text, &nsfw)?;
        scores_nsfw = scores;
        if hit {
            blocked = true;
            triggered = Some("nsfw".to_string());
        }
    }
    Ok(WebsiteVerdict {
        verdict: if blocked { "BLOCK" } else { "ALLOW" }.to_string(),
        policy_triggered: triggered,
        scores_streaming,
        scores_nsfw,
        shadow_mode: false,
        nsfw_overridable: false,
    })
}
