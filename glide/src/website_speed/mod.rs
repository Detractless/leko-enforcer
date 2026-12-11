//! Wave 1a website_mode order (AC-003). `sequential` asks the streaming tree and then the nsfw
//! tree one question at a time (2 forward passes on an ALLOW page, up to 6 on a BLOCK page).
//! `batched` asks both root questions in one forward round, then only the triggered follow-ups,
//! batched when both trees continue (1 to 3 rounds). Prompts, options, cuts and precedence are the
//! same in both. `LEKO_GLIDE_WEBSITE=sequential|batched` picks one; otherwise the measured default.

#[path = "message_vocabulary/cli_request.rs"]
pub mod cli_request;
pub mod custom_rules;
pub mod policy_packs;
pub mod safety_trees;
pub(crate) mod tree_rounds;

use crate::scoring::Scorer;
use crate::types::DecisionError;
use crate::website_verdict::{run_verdict_tree, VerdictTree};

/// Environment switch for the website_mode order.
pub const WEBSITE_MODE_ENV: &str = "LEKO_GLIDE_WEBSITE";

/// How website_mode asks the questions of its two verdict trees.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WebsiteMode {
    /// One question per forward pass, streaming tree first (the order before wave 1a).
    Sequential,
    /// Both trees advance together, one batched forward round per tree level.
    Batched,
}

/// The mode used when `LEKO_GLIDE_WEBSITE` is unset or not a known word. Batched only when the
/// AC-011 Mac measurement found it at most 0.97 of sequential on Metal and on CPU.
pub const DEFAULT_WEBSITE_MODE: WebsiteMode = WebsiteMode::Sequential;

impl WebsiteMode {
    /// The word `LEKO_GLIDE_WEBSITE` uses for this mode.
    pub fn name(self) -> &'static str {
        match self {
            Self::Sequential => "sequential",
            Self::Batched => "batched",
        }
    }
}

/// `sequential` or `batched` (any case, spaces trimmed) picks that mode; anything else, or no
/// switch, gives `DEFAULT_WEBSITE_MODE`.
pub fn choose_website_mode(switch: Option<&str>) -> WebsiteMode {
    match switch.map(|s| s.trim().to_ascii_lowercase()).as_deref() {
        Some("sequential") => WebsiteMode::Sequential,
        Some("batched") => WebsiteMode::Batched,
        _ => DEFAULT_WEBSITE_MODE,
    }
}

/// The mode from `LEKO_GLIDE_WEBSITE` in this process right now.
pub fn website_mode() -> WebsiteMode {
    choose_website_mode(std::env::var(WEBSITE_MODE_ENV).ok().as_deref())
}

/// `(blocked, [p1, p2, p3])` for each tree, in the order given. Any scorer error is returned
/// as is, with no result for either tree.
pub(crate) fn run_trees(
    scorer: &dyn Scorer,
    text: &str,
    trees: [&VerdictTree; 2],
    mode: WebsiteMode,
) -> Result<[(bool, Vec<f64>); 2], DecisionError> {
    match mode {
        WebsiteMode::Sequential => {
            let first = run_verdict_tree(scorer, text, trees[0])?;
            Ok([first, run_verdict_tree(scorer, text, trees[1])?])
        }
        WebsiteMode::Batched => tree_rounds::run_trees_batched(scorer, text, trees),
    }
}
