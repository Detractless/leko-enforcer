//! The block Maeve is building in the open thread: its sites and length, how a spoken
//! sentence edits it, and what she says back. Once the block is applied the draft keeps the id of
//! the rule so later follow ups go through core's edit gate.

use chrono::{DateTime, Utc};
use leko_core::models::{DeviceAction, Penalty, UsageLimit, Window};

use super::block_sites::named_sites;
use super::setup::InstalledApp;
use super::slots::Span;
use super::spoken_length::{parse_length, Length};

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
pub struct RuleDraft {
    pub sites: Vec<String>,
    pub minutes: Option<u32>,
    /// An end clock time ("until 5 pm") instead of minutes.
    pub until: Option<DateTime<Utc>>,
    /// "Until I turn it off": an always on rule.
    pub always_on: bool,
    /// Installed apps to block by bundle id.
    pub apps: Vec<InstalledApp>,
    /// Policy pack ids to block.
    pub packs: Vec<String>,
    /// Custom rule topics to block.
    pub topics: Vec<String>,
    /// A Pomodoro schedule instead of a length.
    pub pomodoro: bool,
    /// Allow-Only Apps or Allow-Only Websites: the sites and apps are the allowed list.
    pub allow_only: bool,
    /// Whole Device: what the device does.
    pub device: Option<DeviceAction>,
    /// A Routine Schedule: its days and window.
    pub routine: Option<(Vec<u32>, Window)>,
    /// A Usage-Based limit, with an Always On Schedule.
    pub usage: Option<UsageLimit>,
    /// The penalty an app rule gets; None means Force Close.
    pub penalty: Option<Penalty>,
    /// The name the user chose; None means the suggested name.
    pub name: Option<NameChoice>,
    /// Pomodoro work minutes, break minutes and cycles; None means 25, 5 and 4.
    pub pomodoro_cycle: Option<(u32, u32, u32)>,
    /// The id of the rule once the block is applied; None while it is only a draft.
    pub applied_rule_id: Option<String>,
    /// True once the user answered shared or separate for this limit; the answer is in `usage`.
    pub sharing_asked: bool,
    /// True while one step is asked again from the review stage; the draft returns to review after it.
    pub returning: bool,
    /// The step ("target", "schedule", "penalty" or "name") last asked again from the review
    /// stage, so the review card it returns to says what that answer set.
    pub reopened: Option<&'static str>,
    /// True when a model on this Mac started the draft and the app asked for its schedule: the next
    /// sentence is for the model again unless it names one of the question's buttons.
    pub asked_by_model: bool,
}

/// How the user chose to name a new rule.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NameChoice {
    /// The name made from the target.
    Suggested,
    /// "Rule NNN" with the number of the saved id.
    Default,
    /// A name the user typed or spoke.
    Typed(String),
}

impl RuleDraft {
    pub fn is_applied(&self) -> bool {
        self.applied_rule_id.is_some()
    }

    pub fn is_complete(&self) -> bool {
        self.has_target() && (self.pomodoro || self.routine.is_some() || self.usage.is_some() || self.span() != Span::Absent)
    }

    pub fn has_target(&self) -> bool {
        !self.sites.is_empty() || !self.apps.is_empty() || !self.packs.is_empty() || !self.topics.is_empty() || self.device.is_some()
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
}
