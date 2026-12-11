//! The conversation boundary: what a turn may write, and when the context is kept or emptied.
//!
//! Every reset (`stop`, `ptt_cancel`, `thread_end`) bumps the conversation number and empties the
//! context. `hush` only kills the live turn. A turn result is taken only when it comes from the
//! live turn of the live conversation; anything else is dropped and writes nothing.

pub mod mute_setting;
pub mod pill_actions;

use std::path::Path;

use crate::dialog::setup::AppCatalog;
use crate::turn_context::TurnContext;

/// The two numbers a turn carries from its start to its result.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TurnTag {
    pub conversation: u64,
    pub turn: u64,
}

/// The state behind one running conversation: numbers, kept context and the mute flag.
#[derive(Debug)]
pub struct Conversation {
    number: u64,
    live: Option<TurnTag>,
    ctx: TurnContext,
    muted: bool,
}

impl Conversation {
    pub fn new(muted: bool) -> Conversation {
        Conversation { number: 1, live: None, ctx: TurnContext::default(), muted }
    }

    /// Loads the mute flag from the pill config (voice on when it is missing or bad).
    /// The installed apps are scanned in the background, never on a turn.
    pub fn from_config(pill_config_path: &Path) -> Conversation {
        let mut conversation = Conversation::new(mute_setting::load(pill_config_path).muted);
        conversation.ctx.apps = AppCatalog::system();
        conversation.ctx.apps.refresh_in_background();
        conversation
    }

    pub fn number(&self) -> u64 {
        self.number
    }

    /// The context the next turn starts from.
    pub fn context(&self) -> &TurnContext {
        &self.ctx
    }

    /// A turn starts. Any turn that was live before is dead from now on.
    pub fn begin_turn(&mut self, turn: u64) -> TurnTag {
        let tag = TurnTag { conversation: self.number, turn };
        self.live = Some(tag);
        tag
    }

    /// True when `turn` is the live turn of the live conversation.
    pub fn accepts(&self, turn: u64) -> bool {
        self.live.is_some_and(|tag| tag.conversation == self.number && tag.turn == turn)
    }

    pub fn accepts_tag(&self, tag: TurnTag) -> bool {
        self.live == Some(tag) && tag.conversation == self.number
    }

    /// The live turn is over (it said its last word). Nothing more from it is taken.
    pub fn end_turn(&mut self, tag: TurnTag) {
        if self.accepts_tag(tag) {
            self.live = None;
        }
    }

    /// The turn finished with a fresh context. Returns false and writes nothing for a dead turn.
    pub fn complete(&mut self, tag: TurnTag, fresh: TurnContext) -> bool {
        if !self.accepts_tag(tag) {
            return false;
        }
        self.ctx = fresh;
        self.live = None;
        true
    }

    /// `hush`: the live turn dies, the context stays.
    pub fn hush(&mut self) {
        self.live = None;
    }

    /// `stop`, `ptt_cancel`, `thread_end`: the live turn dies, the context is empty, a new
    /// conversation number starts.
    pub fn reset(&mut self) {
        self.live = None;
        let mut fresh = TurnContext::default();
        fresh.clock = self.ctx.clock.clone();
        fresh.apps = self.ctx.apps.clone();
        self.ctx = fresh;
        self.ctx.apps.refresh_in_background();
        self.number += 1;
    }

    pub fn muted(&self) -> bool {
        self.muted
    }

    /// `mute_on` / `mute_off`: the flag changes in memory at once, then the choice is saved.
    pub fn set_muted(&mut self, muted: bool, pill_config_path: &Path) -> mute_setting::Saved {
        self.muted = muted;
        mute_setting::save(pill_config_path, muted)
    }
}
