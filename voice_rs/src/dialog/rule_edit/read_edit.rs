//! Reads one spoken edit sentence into what it changes: a rename, a penalty, a schedule (always
//! on, a length, routine hours or a Pomodoro), a usage limit, the sites or apps of the target or
//! the action of a Whole Device rule. A sentence that names no change reads as nothing.

use leko_core::models::{DeviceAction, Penalty, Period, Sharing, UsageLimit, Window};
use leko_core::Moment;

use crate::dialog::block_sites::named_sites;
use crate::dialog::setup::InstalledApp;
use crate::dialog::slots::{read_aim, read_span, Span};
use crate::dialog::spec::dialogue_flow::guided_finish::clean_typed_name;
use crate::dialog::spec::dialogue_flow::value_parse;

/// One change to one rule.
#[derive(Debug, Clone, PartialEq)]
pub enum Edit {
    Rename(String),
    Enabled(bool),
    Penalty(Penalty),
    /// Always On, a length from now or until a clock time.
    Span(Span),
    Routine(Vec<u32>, Window),
    Pomodoro(u32, u32, u32),
    Usage(UsageLimit),
    Sharing(Sharing),
    Sites { sites: Vec<String>, remove: bool },
    Apps { apps: Vec<InstalledApp>, remove: bool },
    Device(DeviceAction),
}

/// The field of the Rule Form an edit changes.
pub fn field_of(edit: &Edit) -> &'static str {
    match edit {
        Edit::Rename(_) => "name",
        Edit::Enabled(_) => "enabled",
        Edit::Penalty(_) => "penalty",
        Edit::Sharing(_) => "sharing",
        Edit::Span(_) | Edit::Routine(..) | Edit::Pomodoro(..) | Edit::Usage(_) => "schedule",
        Edit::Sites { .. } | Edit::Apps { .. } | Edit::Device(_) => "target",
    }
}

fn words(text: &str) -> Vec<String> {
    text.to_lowercase().split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).map(str::to_string).collect()
}

fn period_of(words: &[String]) -> Period {
    let has = |w: &str| words.iter().any(|x| x == w);
    if has("weekly") || has("week") {
        Period::Weekly
    } else if has("monthly") || has("month") {
        Period::Monthly
    } else {
        Period::Daily
    }
}

/// The new name in "rename X to Y", "call it Y", "name it Y" or a bare "Y" when `bare` is set.
fn read_name(text: &str, bare: bool) -> Option<String> {
    let lower = text.to_ascii_lowercase();
    let after = [" to ", "call it ", "name it ", "called ", "named "]
        .iter()
        .filter_map(|cue| lower.rfind(cue).map(|at| at + cue.len()))
        .max()
        .or_else(|| lower.starts_with("call it ").then_some(8));
    let raw = match after {
        Some(at) => &text[at..],
        None if bare => text,
        None => return None,
    };
    Some(clean_typed_name(raw)).filter(|name| !name.is_empty())
}

fn read_penalty(text: &str, w: &[String], bare: bool) -> Option<Penalty> {
    let has = |word: &str| w.iter().any(|x| x == word);
    let named = has("penalty") || has("force") || bare;
    let lower = text.to_lowercase();
    if named && (lower.contains("minimize") || lower.contains("minimise")) {
        Some(Penalty::ForceMinimize)
    } else if named && (has("close") || lower.contains("force close")) {
        Some(Penalty::ForceClosePenalty)
    } else {
        None
    }
}

fn read_device(w: &[String]) -> Option<DeviceAction> {
    let has = |word: &str| w.iter().any(|x| x == word);
    match () {
        _ if has("lock") => Some(DeviceAction::LockScreen),
        _ if has("log") && has("off") || has("logoff") => Some(DeviceAction::Logoff),
        _ if has("restart") => Some(DeviceAction::Restart),
        _ if has("shut") || has("shutdown") => Some(DeviceAction::Shutdown),
        _ => None,
    }
}

fn read_usage(text: &str, w: &[String]) -> Option<UsageLimit> {
    if !w.iter().any(|x| x == "limit") {
        return None;
    }
    let period = period_of(w);
    if w.iter().any(|x| x == "session" || x == "sessions") {
        return value_parse::sessions(text).map(|max_sessions| UsageLimit::SessionLimit { max_sessions, period });
    }
    value_parse::minutes_up_to(text, 31 * 24 * 60).map(|minutes| UsageLimit::TimeLimit { minutes, period, sharing: Default::default() })
}

/// Reads the edit a sentence asks for. With `field` set (edit mode after a jump) the sentence is
/// read as a value of that field; without it a change word names the field.
pub fn read(text: &str, field: Option<&str>, apps: &[InstalledApp], now: &Moment) -> Option<Edit> {
    let w = words(text);
    let has = |word: &str| w.iter().any(|x| x == word);
    if field == Some("name") {
        return read_name(text, true).map(Edit::Rename);
    }
    if field.is_none() && (has("rename") || has("call") || has("name") || has("called")) {
        return read_name(text, false).map(Edit::Rename);
    }
    if matches!(field, None | Some("penalty")) {
        if let Some(penalty) = read_penalty(text, &w, field.is_some()) {
            return Some(Edit::Penalty(penalty));
        }
    }
    if matches!(field, None | Some("sharing")) {
        if has("separate") || has("separately") || has("own") || has("each") {
            return Some(Edit::Sharing(Sharing::Separate));
        }
        if has("shared") || has("share") || has("together") || has("one") {
            return Some(Edit::Sharing(Sharing::Shared));
        }
    }
    if matches!(field, None | Some("schedule")) {
        if let Some(limit) = read_usage(text, &w) {
            return Some(Edit::Usage(limit));
        }
        if has("pomodoro") {
            let (work, rest, cycles) = value_parse::pomodoro(text).unwrap_or((25, 5, 4));
            return Some(Edit::Pomodoro(work, rest, cycles));
        }
        if let Some((days, window)) = value_parse::routine(text) {
            return Some(Edit::Routine(days, window));
        }
        let always = has("always") || text.to_lowercase().contains("always on");
        match read_span(text, now) {
            Span::Absent | Span::Unclear if !always => {}
            Span::Absent | Span::Unclear | Span::AlwaysOn => return Some(Edit::Span(Span::AlwaysOn)),
            span => return Some(Edit::Span(span)),
        }
    }
    if matches!(field, None | Some("target")) {
        if let Some(action) = read_device(&w) {
            return Some(Edit::Device(action));
        }
        let remove = has("remove") || has("drop") || has("without");
        let sites = named_sites(text);
        if !sites.is_empty() {
            return Some(Edit::Sites { sites, remove });
        }
        let aim = read_aim(text, apps);
        if !aim.apps.is_empty() {
            return Some(Edit::Apps { apps: aim.apps, remove });
        }
    }
    None
}
