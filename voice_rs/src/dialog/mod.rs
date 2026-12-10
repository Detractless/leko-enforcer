//! What Maeve remembers inside one open pill thread: the last 12 turns and the block being built.
//! It lives in the `TurnContext`, so `stop`, `ptt_cancel` and `thread_end` empty it with the rest
//! of the context, a `hush` keeps it, and no timer clears it.

pub mod applied_edit;
pub mod block_draft;
pub mod block_sites;
pub mod block_step;
pub mod history;
pub mod spoken_length;

use leko_glide::scoring::Scorer;
use leko_glide::{route_turn, route_turn_with_state, DecisionError, TurnRouteOutcome};

pub use block_draft::BlockDraft;
pub use history::TurnHistory;

#[derive(Debug, Clone, Default)]
pub struct Dialog {
    pub history: TurnHistory,
    pub block: Option<BlockDraft>,
}

impl Dialog {
    pub fn is_empty(&self) -> bool {
        self.history.is_empty() && self.block.is_none()
    }

    /// Routes a turn. Empty history is exactly `route_turn`; otherwise the earlier turns are the
    /// GLiDE state and the utterance stays the words just said.
    pub fn route(&self, scorer: &dyn Scorer, text: &str) -> Result<TurnRouteOutcome, DecisionError> {
        if self.history.is_empty() {
            return route_turn(scorer, text, "tier1_outcome", "");
        }
        route_turn_with_state(scorer, &self.history.state_for(text), text, "tier1_outcome", "")
    }

    /// A finished turn joins the thread's history.
    pub fn note_turn(&mut self, user: &str, maeve: Option<&str>) {
        self.history.push(user, maeve.unwrap_or(""));
    }
}
