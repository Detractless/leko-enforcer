//! What Maeve remembers inside one open pill thread: the last 12 turns and the dialogue frame
//! (the waiting question, the block being built and the last rule touched). Only a short summary
//! of the open frame reaches the router, never the turns themselves. It lives in the
//! `TurnContext`, so `stop`, `ptt_cancel` and `thread_end` empty it with the rest of the context,
//! a `hush` keeps it, and the 50 second frame timer drops the waiting parts.

pub mod actions;
pub mod applied_edit;
pub mod rule_draft;
pub mod rule_form {
    //! The Rule Form and rules table payloads and the one-turn shortcut reader.
    pub mod card_payloads;
    pub mod description_entry;
    pub mod draft_jump;
    pub mod payload;
    pub mod review_step;
    pub mod shortcut;
    pub mod target_ids;
}
pub mod rule_edit {
    //! Editing a rule of any type by spoken sentence or in edit mode.
    pub mod build_edit;
    pub mod describe_call;
    pub mod description_edit;
    pub mod edit_turn;
    pub mod read_edit;
    pub mod resume_chip;
    pub mod staged_edits;
    pub mod undo_chips;
}
pub mod block_sites;
pub mod block_step;
pub mod candidates;
pub mod quick_add;
pub mod history;
pub mod model_calls;
pub mod setup;
pub mod slots;
pub mod spec;
pub mod spoken_length;
pub mod term_help;
pub mod usage_answers;

use leko_glide::scoring::Scorer;
use leko_glide::{route_turn_in_frame, DecisionError, TurnRouteOutcome};

use block_sites::say_sites;
use spoken_length::say_minutes;

/// The longest frame summary Stage 0 sees.
pub const FRAME_CHARS: usize = 160;

pub use actions::DialogueFrame;
pub use rule_draft::RuleDraft;
pub use history::TurnHistory;

#[derive(Debug, Clone, Default)]
pub struct Dialog {
    pub history: TurnHistory,
    pub frame: DialogueFrame,
}

impl Dialog {
    pub fn is_empty(&self) -> bool {
        self.history.is_empty() && !self.frame.is_open()
    }

    /// Routes a turn with only the block draft as the open frame.
    pub fn route(&self, scorer: &dyn Scorer, text: &str) -> Result<TurnRouteOutcome, DecisionError> {
        self.route_in(scorer, text, None)
    }

    /// Routes a turn. With no open frame this is exactly `route_turn`; with one, Stage 0 first
    /// sees a short summary of it. The raw chat log never reaches the router.
    pub fn route_in(&self, scorer: &dyn Scorer, text: &str, pending: Option<&str>) -> Result<TurnRouteOutcome, DecisionError> {
        route_turn_in_frame(scorer, self.frame_summary(pending).as_deref(), text)
    }

    /// A command asked politely ("Can you block YouTube for an hour?") that the first route took
    /// for a question is routed once more without its opener. Only a sentence that starts like a
    /// command and names a site, an app or a saved rule gets the second route, and only a change
    /// result replaces the first one.
    pub fn route_again(&self, scorer: &dyn Scorer, first: &TurnRouteOutcome, text: &str, input: &actions::turn_steps::TurnIn) -> Result<Option<(String, TurnRouteOutcome)>, DecisionError> {
        let settled = first.weak_moment_abort || matches!(first.predicted.as_str(), "change_state" | "follow_up");
        let (rest, asked) = block_step::drop_opener(text);
        if settled || !asked || !actions::setup_answers::names_target(&rest, input) {
            return Ok(None);
        }
        let again = self.route_in(scorer, &rest, None)?;
        Ok((again.predicted == "change_state").then_some((rest, again)))
    }

    /// The open frame in at most `FRAME_CHARS` characters: the block being built or applied,
    /// or a change waiting for a yes, plus Maeve's last words. None when nothing is open.
    pub fn frame_summary(&self, pending: Option<&str>) -> Option<String> {
        let waiting = self.frame.pending_question.as_ref().map(|q| q.summary());
        let pending = pending.map(str::to_string).or(waiting);
        let what = match (&self.frame.draft, pending.as_deref().filter(|p| !p.trim().is_empty())) {
            (Some(draft), _) => {
                let mut targets = draft.sites.clone();
                targets.extend(draft.apps.iter().map(|a| format!("the {} app", a.name)));
                let mut what = match targets.is_empty() {
                    true => "A new block".to_string(),
                    false => format!("A block of {}", say_sites(&targets)),
                };
                if let (false, Some(minutes)) = (targets.is_empty(), draft.minutes) {
                    what.push_str(&format!(" for {}", say_minutes(minutes)));
                }
                let state = if draft.is_applied() { "was applied earlier in this thread" } else { "is being built" };
                format!("{what} {state}.")
            }
            (None, Some(change)) => format!("A change is waiting for a yes: {}.", change.trim()),
            (None, None) => return None,
        };
        let last = self.history.turns().last().map(|t| t.maeve.clone()).filter(|m| !m.is_empty());
        let text = match last {
            Some(maeve) => format!("{what} Maeve just said: {maeve}"),
            None => what,
        };
        Some(text.chars().take(FRAME_CHARS).collect())
    }

    /// A finished turn joins the thread's history.
    pub fn note_turn(&mut self, user: &str, maeve: Option<&str>) {
        self.history.push(user, maeve.unwrap_or(""));
    }
}
