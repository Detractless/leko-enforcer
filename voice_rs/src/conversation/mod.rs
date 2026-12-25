//! The conversation boundary: what a turn may write, and when the context is kept or emptied.
//!
//! Every reset (`stop`, `ptt_cancel`, `thread_end`) bumps the conversation number and empties the
//! context. `hush` only kills the live turn. A turn result is taken only when it comes from the
//! live turn of the live conversation; anything else is dropped and writes nothing.

pub mod footer;
pub mod mute_setting;
pub mod pill_actions;
pub mod rule_footer {
    pub mod rule_action;
}
pub mod time_style;

use std::path::Path;

use serde_json::Value;

use crate::dialog::setup::AppCatalog;
use crate::dialog::spec;
use crate::turn_context::TurnContext;

/// The footer of the question `ctx` has open: its options, with the generated lists filled in.
/// Every app is offered: running apps first, then A to Z (the catalog list is already A to Z).
pub fn footer_of(ctx: &TurnContext) -> Value {
    let items = |source: &str| -> Vec<String> {
        match source {
            "apps" => {
                let mut apps = ctx.apps.apps().to_vec();
                apps.sort_by_key(|app| !app.running);
                apps.into_iter().map(|app| app.name).collect()
            }
            "which_apps" => ctx.dialog.frame.which_apps.iter().map(|app| app.name.clone()).collect(),
            "packs" => leko_core::models::POLICY_PACKS
                .iter()
                .filter(|pack| pack.kind == leko_core::models::PackKind::Block)
                .map(|pack| pack.display_name().to_string())
                .collect(),
            tab => ctx.dialog.frame.candidates.domain_of(tab).map(str::to_string).into_iter().collect(),
        }
    };
    let mut footer = spec::footer_for(ctx.dialog.frame.open.as_deref(), &items);
    crate::dialog::rule_edit::undo_chips::tune(&mut footer, &ctx.dialog.frame);
    if footer["node"].is_string() {
        // The pill takes the buttons away when this many seconds have passed.
        footer["ttl_s"] = Value::from(ctx.question_secs_left().unwrap_or(crate::turn_context::QUESTION_TTL_SECS));
    }
    footer
}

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
        spec::start_live();
        let mut conversation = Conversation::new(mute_setting::load(pill_config_path).muted);
        let support = pill_config_path.parent().unwrap_or_else(|| Path::new("."));
        conversation.ctx.apps = AppCatalog::system(support);
        conversation.ctx.apps.start();
        conversation
    }

    /// The live program's start: like `from_config`, and every list of lines starts at its own
    /// per-launch offset so a restart does not always open with the same words.
    pub fn launched(pill_config_path: &Path) -> Conversation {
        spec::spec_lists::start_launch_rotation();
        crate::times_and_lists::mac_clock_style::watch();
        crate::teacher::warm_up(pill_config_path.parent().unwrap_or_else(|| Path::new(".")));
        Conversation::from_config(pill_config_path)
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
        spec::set_footer(footer_of(&fresh));
        crate::dialog::rule_form::payload::set(fresh.dialog.frame.payload.clone());
        // The footer is set before the context moves in, so a card sent next carries it.
        crate::teacher::note_reply_turn(fresh.turn_count);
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
        spec::set_footer(spec::empty_footer());
        crate::dialog::rule_form::payload::set(None);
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
