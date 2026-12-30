//! Hands a drawn rule to the blocker, and changes, switches or removes one it already has. Every
//! change runs under the rules lock and goes through the same seal check as the command line tool.

use std::path::Path;

use leko_core::app_catalog::InstalledApp;
use leko_core::domain::seal_eval::{countdown_wait, is_restart};
use leko_core::domain::ProofNow;
use leko_core::models::Seal;
use leko_core::seal_gate::gated_change::{gated, load_rules, next_rule_id, unsaved_reply, Change};
use leko_core::seal_gate::rule_replace::{replace, Replaced};
use leko_core::seal_gate::{pomodoro_start, unlock_start};
use leko_core::store::{lock, save_over, NativeStore};
use leko_core::TechnologyManagementRule;
use serde::Serialize;

use crate::rule_translation::{translate, Around, Part};
use crate::workspace_file::{Link, WorkspaceFile};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Outcome {
    Saved,
    Queued,
    Refused,
    NotWired,
    Failed,
}

/// What the page shows. `unlock` is true when waiting or a restart would open the seal.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Reply {
    pub outcome: Outcome,
    pub text: String,
    pub unlock: bool,
}

impl Reply {
    fn new(outcome: Outcome, text: impl Into<String>) -> Reply {
        Reply { outcome, text: text.into(), unlock: false }
    }

    fn refused(text: String, seal: &Seal) -> Reply {
        Reply { outcome: Outcome::Refused, text, unlock: countdown_wait(seal).is_some() || is_restart(seal) }
    }
}

/// The files and the moment one change works with.
pub struct Desk<'a> {
    pub canvas: &'a mut WorkspaceFile,
    pub rules_path: &'a Path,
    pub at: &'a ProofNow,
}

/// The place of the rule this drawn rule is linked to, if the blocker still has it.
pub fn linked_rule<'a>(canvas: &WorkspaceFile, store: &'a NativeStore, uid: &str) -> Option<(usize, &'a TechnologyManagementRule)> {
    let link = canvas.links().get(uid)?;
    store.rules.iter().enumerate().find(|(_, rule)| rule.id == link.rule_id)
}

/// The parts without their canvas names, so a renamed part never looks like a changed rule.
pub fn bare(parts: &[Part]) -> Vec<Part> {
    parts.iter().map(|part| Part { label: String::new(), ..part.clone() }).collect()
}

/// Whether an edit to this part of the rule is waiting for the seal's delay.
fn waits(rule: &TechnologyManagementRule, key: &str) -> bool {
    matches!(&rule.seal, Seal::QueuedDelaySeal { pending_edits, .. }
        if pending_edits.iter().any(|edit| edit.key == key && !edit.cancelled))
}

/// Runs `change` on the store under the lock, from reading to saving.
fn locked(rules_path: &Path, change: impl FnOnce(&mut NativeStore) -> Reply) -> Reply {
    let _lock = match lock(rules_path) {
        Ok(lock) => lock,
        Err(_) => return Reply::new(Outcome::Failed, "Another Leko program is saving right now, so nothing changed. Try again in a moment."),
    };
    match load_rules(rules_path) {
        Ok(mut store) => change(&mut store),
        Err(why) => Reply::new(Outcome::Failed, why),
    }
}

impl Desk<'_> {
    /// Hands the drawn rule over, or saves its changes when the blocker already has it.
    pub fn publish(&mut self, uid: &str, parts: &[Part], apps: &[InstalledApp]) -> Reply {
        let reading = translate(parts, &Around { apps, moment: &self.at.moment });
        if let Some(first) = reading.missing.first() {
            return Reply::new(Outcome::NotWired, format!("Nothing changed. {} {}", first.name, first.why));
        }
        let Some(rule) = reading.rule else {
            return Reply::new(Outcome::Failed, "Finish this rule before you enforce it.");
        };
        let notes = rule.notes.iter().map(|note| format!(" {note}")).collect::<String>();
        let name = rule.name.clone();
        let rule = rule.into_rule(String::new(), &self.at.moment.utc.to_rfc3339());
        let mut reply = locked(self.rules_path, |store| match linked_rule(self.canvas, store, uid).map(|(index, _)| index) {
            Some(index) => {
                let seal = store.rules[index].seal.clone();
                match replace(store, index, rule, self.rules_path, self.at) {
                    Replaced::Saved | Replaced::Unchanged => Reply::new(Outcome::Saved, format!("Leko now uses this version of {name}.")),
                    Replaced::Queued(text) => Reply::new(Outcome::Queued, text),
                    Replaced::Refused(text) => Reply::refused(text, &seal),
                    Replaced::Failed(text) => Reply::new(Outcome::Failed, text),
                }
            }
            None => self.add(store, uid, rule),
        });
        if matches!(reply.outcome, Outcome::Saved | Outcome::Queued) {
            reply.text.push_str(&notes);
            self.remember(uid, parts, &mut reply);
        }
        reply
    }

    /// Adds a new rule. The link is saved first: a link to no rule is harmless, while a rule with
    /// no link could not be reached from the canvas.
    fn add(&mut self, store: &mut NativeStore, uid: &str, mut rule: TechnologyManagementRule) -> Reply {
        rule.id = next_rule_id(store, self.rules_path);
        if let Err(error) = rule.validate() {
            return Reply::new(Outcome::Failed, format!("Nothing was saved: {error}."));
        }
        if let Err(why) = self.canvas.link(uid, Link { rule_id: rule.id.clone(), parts: Vec::new() }) {
            return Reply::new(Outcome::Failed, why);
        }
        let before = store.clone();
        let text = format!("Leko now has {}.", rule.name);
        store.rules.push(rule);
        if save_over(self.rules_path, &before, store).is_err() {
            let _ = self.canvas.unlink(uid);
            return Reply::new(Outcome::Failed, unsaved_reply());
        }
        Reply::new(Outcome::Saved, text)
    }

    /// Notes the parts as handed over, so a later change to the drawing is seen.
    fn remember(&mut self, uid: &str, parts: &[Part], reply: &mut Reply) {
        let Some(link) = self.canvas.links().get(uid).cloned() else { return };
        if let Err(why) = self.canvas.link(uid, Link { parts: bare(parts), ..link }) {
            reply.text = format!("{} {why}", reply.text);
        }
    }

    /// Finds the linked rule under the lock and lets `change` work on it.
    fn on_rule(&self, uid: &str, change: impl FnOnce(&mut NativeStore, usize) -> Reply) -> Reply {
        locked(self.rules_path, |store| match linked_rule(self.canvas, store, uid).map(|(index, _)| index) {
            Some(index) => change(store, index),
            None => Reply::new(Outcome::Failed, "Leko doesn’t have this rule, so there is nothing to change."),
        })
    }

    /// Turns the rule on or off.
    pub fn switch(&mut self, uid: &str, on: bool) -> Reply {
        let reply = self.on_rule(uid, |store, index| {
            let rule = store.rules[index].clone();
            if on {
                return self.switch_on(store, index);
            }
            if waits(&rule, "enabled") {
                return Reply::new(Outcome::Queued, format!("Turning off {} is already waiting for the seal’s delay.", rule.name));
            }
            let text = gated(store, &[index], Change::TurnOff, self.rules_path, self.at);
            self.after(uid, text, &rule, |now| if now.enabled { waits(now, "enabled").then_some(Outcome::Queued) } else { Some(Outcome::Saved) })
        });
        if matches!(reply.outcome, Outcome::Saved | Outcome::Queued) {
            if let Some(mut link) = self.canvas.links().get(uid).cloned() {
                if let Some(head) = link.parts.first_mut() {
                    head.fields.insert("ENABLED".to_string(), if on { "On" } else { "Off" }.into());
                    let _ = self.canvas.link(uid, link);
                }
            }
        }
        reply
    }

    /// Turning on only adds blocking. It also takes back a turning off that is still waiting.
    fn switch_on(&self, store: &mut NativeStore, index: usize) -> Reply {
        let before = store.clone();
        let rule = &mut store.rules[index];
        if let Seal::QueuedDelaySeal { pending_edits, .. } = &mut rule.seal {
            pending_edits.iter_mut().filter(|edit| edit.key == "enabled").for_each(|edit| edit.cancelled = true);
        }
        let text = format!("{} is on.", rule.name);
        if *store != before && save_over(self.rules_path, &before, store).is_err() {
            return Reply::new(Outcome::Failed, unsaved_reply());
        }
        if store.rules[index].enabled {
            return Reply::new(Outcome::Saved, text);
        }
        let text = gated(store, &[index], Change::TurnOn, self.rules_path, self.at);
        let on = load_rules(self.rules_path).is_ok_and(|saved| saved.rules.iter().any(|rule| rule.id == store.rules[index].id && rule.enabled));
        Reply::new(if on { Outcome::Saved } else { Outcome::Failed }, text)
    }

    /// Takes the rule away from the blocker. The drawing stays.
    pub fn remove(&mut self, uid: &str) -> Reply {
        let reply = self.on_rule(uid, |store, index| {
            let rule = store.rules[index].clone();
            if waits(&rule, "rule") {
                return Reply::new(Outcome::Queued, format!("Removing {} is already waiting for the seal’s delay.", rule.name));
            }
            let text = gated(store, &[index], Change::Delete, self.rules_path, self.at);
            self.after(uid, text, &rule, |now| waits(now, "rule").then_some(Outcome::Queued))
        });
        if reply.outcome == Outcome::Saved {
            let _ = self.canvas.unlink(uid);
        }
        reply
    }

    /// Reads back what the seal check really did, because its answer is only words. `judge` looks
    /// at the rule as it is saved now; no rule at all means it was removed.
    fn after(&self, uid: &str, text: String, was: &TechnologyManagementRule, judge: impl Fn(&TechnologyManagementRule) -> Option<Outcome>) -> Reply {
        let Ok(saved) = load_rules(self.rules_path) else { return Reply::new(Outcome::Failed, unsaved_reply()) };
        let outcome = match linked_rule(self.canvas, &saved, uid) {
            Some((_, now)) => judge(now),
            None => Some(Outcome::Saved),
        };
        match outcome {
            Some(outcome) => Reply::new(outcome, text),
            None if text == unsaved_reply() => Reply::new(Outcome::Failed, text),
            None => Reply::refused(text, &was.seal),
        }
    }

    /// Starts the wait or the restart that opens the seal.
    pub fn start_unlock(&mut self, uid: &str) -> Reply {
        self.on_rule(uid, |store, index| {
            Reply::new(Outcome::Saved, unlock_start::start(&store.rules[index], self.rules_path, self.at))
        })
    }

    /// Starts a Pomodoro session, which only adds blocking.
    pub fn start_session(&mut self, uid: &str) -> Reply {
        self.on_rule(uid, |store, index| {
            let text = pomodoro_start::start_on(store, vec![index], self.rules_path, &self.at.moment);
            let outcome = if text == unsaved_reply() { Outcome::Failed } else { Outcome::Saved };
            Reply::new(outcome, text)
        })
    }
}
