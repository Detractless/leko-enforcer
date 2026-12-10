//! The reply thread and the corner menu. Pure state builds on every platform; the layers
//! and the clipboard are macOS only. The newest turn lives in the card flow, the earlier
//! turns here, and the menu state sits beside them so one reset clears both.

pub mod corner_menu;
pub mod glide_scroll;
pub mod hold_rule;
pub mod turns;

#[cfg(target_os = "macos")]
pub mod bubble_layers;
#[cfg(target_os = "macos")]
pub mod clipboard;
#[cfg(target_os = "macos")]
pub mod corner_capsule;

#[derive(Clone, Debug, Default)]
pub struct Thread {
    pub turns: turns::Turns,
    pub menu: corner_menu::CornerMenu,
    /// Counts the turns opened, so the view knows when a new one begins.
    pub serial: u64,
    /// A follow-up was cancelled by a hold: its late answers are dropped until the voice
    /// answers the new press.
    pub cancelled: bool,
}

impl Thread {
    /// The card closed: every earlier turn goes, the menu closes, the mute choice stays.
    pub fn clear(&mut self) {
        self.turns.clear();
        self.menu.reset();
        self.cancelled = false;
    }
}
