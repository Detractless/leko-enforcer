//! The reply thread and the corner menu. Pure state builds on every platform; the layers
//! are macOS only. The newest turn lives in the card flow, the earlier
//! turns here, and the menu state sits beside them so one reset clears both.

pub mod column_parts;
pub mod corner_menu;
pub mod glide_scroll;
pub mod hold_rule;
pub mod reply_thumbs;
pub mod settle_bubble;
pub mod turns;

#[cfg(target_os = "macos")]
pub mod bubble_layers;
#[cfg(target_os = "macos")]
pub mod corner_capsule;

use reply_thumbs::reply_ratings::{Rated, ReplyIds};

#[derive(Clone, Debug, Default)]
pub struct Thread {
    pub turns: turns::Turns,
    pub menu: corner_menu::CornerMenu,
    /// Counts the turns opened, so the view knows when a new one begins.
    pub serial: u64,
    /// A follow-up was cancelled by a hold: its late answers are dropped until the voice
    /// answers the new press.
    pub cancelled: bool,
    /// The id and rating of the reply on the card; an archived turn takes them along.
    pub live: Rated,
    /// Gives every reply its own id; kept when the card closes so ids never repeat.
    pub ids: ReplyIds,
    /// Counts thumb clicks, so the view redraws the thumbs.
    pub rating_rev: u64,
    /// The note the message box is asking for after a thumb click. `clear` keeps it so the
    /// window can still save a half-written note when the card closes.
    pub note: Option<reply_thumbs::reply_notes::NoteAsk>,
    /// The Rule Form or Rules Table under the newest reply; an archived turn leaves it behind.
    pub rules: crate::native::inline_rules::RuleViews,
}

impl Thread {
    /// The card closed: every earlier turn goes, the menu closes, the mute choice stays.
    pub fn clear(&mut self) {
        self.turns.clear();
        self.menu.reset();
        self.cancelled = false;
        self.live = Rated::default();
        self.rules.clear();
    }

    /// A reply landed on the card: it gets its own id, unrated.
    pub fn land(&mut self, at_ms: u64) { self.land_turn(at_ms, 0); }

    /// Like `land`, with the voice turn that made the reply (0 when unknown).
    pub fn land_turn(&mut self, at_ms: u64, turn_id: u64) { self.live = Rated { id: self.ids.next(at_ms), turn_id, ..Rated::default() }; }

    /// Keeps `turn` as an earlier turn, carrying the card reply's id and rating.
    pub fn archive(&mut self, mut turn: turns::Turn) {
        turn.rated = std::mem::take(&mut self.live);
        settle_bubble::keep(&mut turn, &self.rules);
        self.rules.clear();
        self.turns.push(turn);
    }

    /// Takes the newest earlier turn back onto the card, with its id and rating.
    pub fn unarchive(&mut self) -> Option<turns::Turn> {
        let turn = self.turns.pop_last()?;
        self.live = turn.rated.clone();
        Some(turn)
    }
}
