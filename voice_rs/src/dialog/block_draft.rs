//! The block Maeve is building in the open thread: its sites and length, how a spoken
//! sentence edits it, and what she says back. Once the block is applied the draft keeps the id of
//! the rule so later follow ups go through core's edit gate.

use chrono::{DateTime, Utc};

use super::block_sites::{named_sites, say_sites};
use super::setup::InstalledApp;
use super::slots::Span;
use super::spoken_length::{parse_length, say_minutes, Length};

pub const ASK_START: &str = "Sure. Which site should I block, and for how long?";
pub const ASK_SITE: &str = "Which site should I block?";
pub const ASK_LENGTH: &str = "How long should I block it? Say two hours or 90 minutes.";
pub const ASK_LENGTH_AGAIN: &str = "I couldn't read that length. Say two hours or 90 minutes.";
pub const ASK_HOW_LONG: &str = "For how long, or until you turn it off?";
pub const ASK_ANYTHING: &str = "I didn't catch a site or a length. Try YouTube for two hours.";

const ADD: &[&str] = &["add", "also", "too", "plus"];
const REMOVE: &[&str] = &["remove", "drop", "without", "except"];
const OFF: &[&str] = &["off", "disable", "pause"];

/// What one sentence says about the block.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Said {
    pub sites: Vec<String>,
    pub length: Length,
    pub add: bool,
    pub remove: bool,
    pub off: bool,
}

impl Said {
    pub fn read(text: &str) -> Said {
        let lower = text.to_lowercase();
        let words: Vec<&str> = lower.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).collect();
        let has = |list: &[&str]| words.iter().any(|w| list.contains(w));
        Said {
            sites: named_sites(text),
            length: parse_length(text),
            add: has(ADD),
            remove: has(REMOVE),
            off: has(OFF) || lower.contains("stop blocking"),
        }
    }

    pub fn says_nothing(&self) -> bool {
        self.sites.is_empty() && self.length == Length::Absent && !self.off
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BlockDraft {
    pub sites: Vec<String>,
    pub minutes: Option<u32>,
    /// An end clock time ("until 5 pm") instead of minutes.
    pub until: Option<DateTime<Utc>>,
    /// "Until I turn it off": an always on rule.
    pub always_on: bool,
    /// Installed apps to block by bundle id.
    pub apps: Vec<InstalledApp>,
    /// The id of the rule once the block is applied; None while it is only a draft.
    pub applied_rule_id: Option<String>,
}

impl BlockDraft {
    pub fn is_applied(&self) -> bool {
        self.applied_rule_id.is_some()
    }

    pub fn is_complete(&self) -> bool {
        self.has_target() && self.span() != Span::Absent
    }

    pub fn has_target(&self) -> bool {
        !self.sites.is_empty() || !self.apps.is_empty()
    }

    /// The length the draft holds, `Span::Absent` when none was said yet.
    pub fn span(&self) -> Span {
        match (self.minutes, self.until, self.always_on) {
            (Some(minutes), _, _) => Span::Minutes(minutes),
            (None, Some(at), _) => Span::Until(at),
            (None, None, true) => Span::AlwaysOn,
            _ => Span::Absent,
        }
    }

    /// A clear length replaces the one held; an unclear or absent one changes nothing.
    pub fn set_span(&mut self, span: Span) {
        let (minutes, until, always_on) = match span {
            Span::Minutes(m) => (Some(m), None, false),
            Span::Until(at) => (None, Some(at), false),
            Span::AlwaysOn => (None, None, true),
            Span::Unclear | Span::Absent => return,
        };
        (self.minutes, self.until, self.always_on) = (minutes, until, always_on);
    }

    /// The next question for a draft that is not complete.
    pub fn ask_missing(&self) -> &'static str {
        if self.has_target() { ASK_HOW_LONG } else { ASK_SITE }
    }

    /// Edits a pending draft. Edits are free until the block is applied. A correction replaces
    /// the length, it never adds to it, and a length that cannot be read changes nothing.
    pub fn edit(&mut self, said: &Said) {
        if said.remove {
            self.sites.retain(|site| !said.sites.contains(site));
        } else if said.add {
            for site in &said.sites {
                if !self.sites.contains(site) {
                    self.sites.push(site.clone());
                }
            }
        } else if !said.sites.is_empty() {
            self.sites = said.sites.clone();
        }
        if let Length::Minutes(minutes) = said.length {
            self.set_span(Span::Minutes(minutes));
        }
    }

    /// The next thing Maeve says about the pending draft.
    pub fn reply(&self, said: &Said) -> String {
        if said.length == Length::Unclear {
            return ASK_LENGTH_AGAIN.to_string();
        }
        match (self.sites.is_empty(), self.minutes) {
            (true, _) => ASK_SITE.to_string(),
            (false, None) => ASK_LENGTH.to_string(),
            (false, Some(minutes)) => {
                format!("Block {} for {}? Say yes to confirm.", say_sites(&self.sites), say_minutes(minutes))
            }
        }
    }
}
