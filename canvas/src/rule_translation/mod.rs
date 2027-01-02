//! Turns the parts of one drawn rule into a rule the blocker can carry out. It is all or nothing:
//! every part the blocker cannot carry out is named, and then no rule comes out at all.

mod pass_seal_parts;
mod target_parts;
mod timing_parts;

use leko_core::app_catalog::InstalledApp;
use leko_core::models::{DeviceAction, Pass, Penalty, Schedule, Seal, Target};
use leko_core::{Moment, TechnologyManagementRule};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

/// One part of a drawn rule, as the page sends it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Part {
    #[serde(rename = "type")]
    pub kind: String,
    #[serde(default)]
    pub fields: Map<String, Value>,
    /// A condition such as "Limit reached".
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub test: Option<String>,
    /// Fields the user emptied and has not filled in yet.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub holes: Vec<String>,
    /// The part's name on the canvas.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub label: String,
}

/// A part the blocker cannot carry out, and why.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Missing {
    pub part: String,
    pub name: String,
    pub why: String,
}

/// Everything about a rule that the canvas decides.
#[derive(Clone, Debug, PartialEq)]
pub struct Translated {
    pub name: String,
    pub enabled: bool,
    pub target: Target,
    pub schedule: Schedule,
    pub penalty: Option<Penalty>,
    pub pass: Pass,
    pub seal: Seal,
    /// Plain sentences to show once the rule is saved.
    pub notes: Vec<String>,
}

/// `rule` is there only when nothing is missing and the drawing is finished.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Reading {
    pub missing: Vec<Missing>,
    pub rule: Option<Translated>,
}

/// What a part can be read against.
pub struct Around<'a> {
    pub apps: &'a [InstalledApp],
    pub moment: &'a Moment,
}

const LABEL_CHARS: usize = 80;

impl Part {
    fn text(&self, key: &str) -> &str {
        self.fields.get(key).and_then(Value::as_str).unwrap_or("").trim()
    }

    fn number(&self, key: &str) -> Option<u64> {
        let value = self.fields.get(key)?;
        value.as_u64().or_else(|| value.as_str().and_then(|text| text.trim().parse().ok()))
    }

    /// An amount and its unit, in seconds.
    fn seconds(&self, amount: &str, unit: &str) -> Option<u64> {
        let each = match self.text(unit) {
            "Seconds" => 1,
            "Minutes" => 60,
            "Hours" => 3_600,
            "Days" => 86_400,
            _ => return None,
        };
        self.number(amount)?.checked_mul(each)
    }

    fn missing(&self, why: impl Into<String>) -> Missing {
        let name = if self.label.trim().is_empty() { &self.kind } else { &self.label };
        Missing { part: self.kind.clone(), name: name.chars().take(LABEL_CHARS).collect(), why: why.into() }
    }

    fn whole_minutes(&self, amount: &str, unit: &str) -> Result<u32, Missing> {
        let seconds = self.seconds(amount, unit).ok_or_else(|| self.missing("has a length Leko can’t read."))?;
        match u32::try_from(seconds / 60) {
            Ok(minutes) if seconds % 60 == 0 => Ok(minutes),
            _ => Err(self.missing("needs a length in whole minutes.")),
        }
    }
}

/// The items of a comma separated field.
fn listed(text: &str) -> Vec<String> {
    text.split(',').map(str::trim).filter(|item| !item.is_empty()).map(str::to_string).collect()
}

fn is_community(kind: &str) -> bool {
    kind.starts_with("leko_community_")
}

/// Reads a whole drawn rule.
pub fn translate(parts: &[Part], around: &Around) -> Reading {
    let mut read = Collected::default();
    for part in parts {
        // A rule with an empty field is unfinished, not unsupported; the page says so itself.
        read.unfinished |= !part.holes.is_empty();
        if part.test.as_deref().is_some_and(|test| !test.trim().is_empty()) {
            read.missing.push(Missing {
                part: "condition".to_string(),
                name: "Condition".to_string(),
                why: "isn’t something Leko can check yet.".to_string(),
            });
        }
        if part.holes.is_empty() {
            if let Err(missing) = read.take(part, around) {
                read.missing.push(missing);
            }
        }
    }
    read.finish(parts)
}

#[derive(Default)]
struct Collected {
    missing: Vec<Missing>,
    unfinished: bool,
    name: String,
    enabled: bool,
    active: bool,
    target: Option<Target>,
    schedule: Schedule,
    timed: bool,
    penalty: Option<Penalty>,
    /// The penalty of a rule for the whole device.
    device_action: Option<DeviceAction>,
    pass: Option<Pass>,
    seal: Option<Seal>,
    notes: Vec<String>,
}

/// Puts `value` in its place, or names the part when that place is taken.
fn only_one<T>(place: &mut Option<T>, value: T, part: &Part, noun: &str) -> Result<(), Missing> {
    if place.is_some() {
        return Err(part.missing(format!("is one {noun} too many. Leko uses one per rule so far.")));
    }
    *place = Some(value);
    Ok(())
}

impl Collected {
    fn take(&mut self, part: &Part, around: &Around) -> Result<(), Missing> {
        match part.kind.as_str() {
            "leko_rule" => {
                self.name = part.text("NAME").to_string();
                self.enabled = part.text("ENABLED") != "Off";
            }
            "leko_manual" | "leko_scheduled" => self.active = true,
            "leko_linked" | "leko_triggered" => {
                return Err(part.missing("needs rules that start each other, which Leko can’t do yet."));
            }
            "leko_close" => only_one(&mut self.penalty, Penalty::ForceClosePenalty, part, "penalty")?,
            "leko_minimize" => only_one(&mut self.penalty, Penalty::ForceMinimize, part, "penalty")?,
            "leko_activate" | "leko_extend" | "leko_mute" => {
                return Err(part.missing("is a penalty Leko can’t carry out yet."));
            }
            "leko_no_pass" | "leko_no_seal" => {}
            "leko_always" | "leko_once" | "leko_routine" | "leko_pomodoro" => {
                if self.timed {
                    return Err(part.missing("is one schedule too many. Leko uses one per rule so far."));
                }
                self.schedule.time_based = timing_parts::when(part, around.moment)?;
                self.timed = true;
            }
            "leko_time_limit" | "leko_session_limit" => {
                let limit = timing_parts::limit(part)?;
                only_one(&mut self.schedule.usage_based, limit, part, "limit")?;
            }
            kind if kind.starts_with("leko_hide_") || kind.starts_with("leko_mod_") || kind == "leko_grayscale" => {
                return Err(part.missing("changes how pages or apps look, which Leko can’t do yet."));
            }
            "leko_lock" | "leko_logout" | "leko_restart" | "leko_shutdown" => self.act_on_device(part)?,
            _ => {
                self.act_on_device(part)?;
                if let Some(target) = target_parts::target(part, around, &mut self.notes) {
                    only_one(&mut self.target, target?, part, "target")?;
                } else if let Some(pass) = pass_seal_parts::pass(part, around) {
                    only_one(&mut self.pass, pass?, part, "pass")?;
                } else if let Some(seal) = pass_seal_parts::seal(part) {
                    only_one(&mut self.seal, seal?, part, "seal")?;
                } else {
                    return Err(part.missing("isn’t a part Leko knows how to enforce."));
                }
            }
        }
        Ok(())
    }

    fn act_on_device(&mut self, part: &Part) -> Result<(), Missing> {
        match target_parts::device_action(part) {
            Some(action) => only_one(&mut self.device_action, action?, part, "penalty"),
            None => Ok(()),
        }
    }

    /// Checks the parts against each other, then gives the rule or everything that is missing.
    fn finish(mut self, parts: &[Part]) -> Reading {
        let find = |wanted: &[&str]| parts.iter().find(|part| wanted.contains(&part.kind.as_str()));
        if let (Some(Target::WholeDevice { action }), Some(chosen)) = (&mut self.target, &self.device_action) {
            *action = chosen.clone();
        }
        if let Some(target) = &self.target {
            let limit = find(&["leko_time_limit", "leko_session_limit"]);
            if let Some(why) = target_parts::limit_refusal(target, self.schedule.usage_based.as_ref()) {
                self.missing.extend(limit.map(|part| part.missing(why)));
            }
            let on_apps = matches!(target, Target::SpecificApps { .. } | Target::AllowOnlyApps { .. });
            if self.penalty == Some(Penalty::ForceMinimize) && !on_apps && !target.is_whole_device() {
                self.missing.extend(find(&["leko_minimize"]).map(|part| part.missing("works on apps only.")));
            }
            if target.is_whole_device() {
                let extra = find(&["leko_close", "leko_minimize"]);
                self.missing.extend(extra.map(|part| part.missing("works on apps and websites only. The whole device needs Lock screen, Log out or Shut down.")));
                // The blocker repeats the action for as long as the rule is on, so without an end
                // the Mac could not be used again.
                if !self.timed || find(&["leko_always"]).is_some() {
                    let part = find(&["leko_device"]);
                    self.missing.extend(part.map(|part| part.missing("needs a schedule with an end, or your Mac would never open again.")));
                }
            } else if self.device_action.is_some() {
                let part = find(&["leko_lock", "leko_logout", "leko_shutdown"]);
                self.missing.extend(part.map(|part| part.missing("works on the whole device only.")));
            }
        }
        let whole = self.target.as_ref().is_some_and(Target::is_whole_device);
        let acts = if whole { self.device_action.is_some() } else { self.penalty.is_some() };
        let done = !self.unfinished && self.active && !self.name.is_empty() && acts;
        let rule = match self.target {
            Some(target) if done && self.missing.is_empty() => Some(Translated {
                name: self.name,
                enabled: self.enabled,
                target,
                schedule: self.schedule,
                penalty: self.penalty,
                pass: self.pass.unwrap_or_default(),
                seal: self.seal.unwrap_or_default(),
                notes: self.notes,
            }),
            _ => None,
        };
        Reading { missing: self.missing, rule }
    }
}

impl Translated {
    /// The rule as the blocker stores it.
    pub fn into_rule(self, id: String, stamp: &str) -> TechnologyManagementRule {
        TechnologyManagementRule {
            id,
            name: self.name,
            enabled: self.enabled,
            target: self.target,
            schedule: self.schedule,
            penalty: self.penalty,
            pass: self.pass,
            seal: self.seal,
            created_at: stamp.to_string(),
            updated_at: stamp.to_string(),
        }
    }
}
