//! Turns a complete block draft into rules at once: one website rule for its sites and sections,
//! one app rule for its installed apps, each with a schedule that starts now. A new block only
//! adds limits, so it needs no seal check; the save goes through the store's atomic save.

use std::path::Path;

use chrono::{DateTime, Duration, Utc};
use leko_core::domain::ProofNow;
use leko_core::models::{Pass, Penalty, Schedule, Seal, Target, TimeBasedSchedule};
use leko_core::store::native_json::NativeStore;
use leko_core::TechnologyManagementRule as Rule;

use super::undo_step::save_noted;
use super::{joined, DialogueFrame};
use crate::dialog::block_draft::BlockDraft;
use crate::dialog::block_sites::say_sites;
use crate::dialog::slots::{say_span, Span};
use crate::seal_gate::load_rules;

pub const NOT_MADE: &str = "I couldn't make that block, so nothing was saved.";

/// A free rule id in the `rule-N` style the other voice rules use.
pub fn free_id(store: &NativeStore) -> String {
    let mut number = store.rules.len() + 1;
    while store.rules.iter().any(|rule| rule.id == format!("rule-{number}")) {
        number += 1;
    }
    format!("rule-{number}")
}

/// The schedule for `span`, starting at `now`.
pub fn schedule_for(span: Span, now: &ProofNow) -> Option<TimeBasedSchedule> {
    let start = now.moment.utc;
    let end: DateTime<Utc> = match span {
        Span::Minutes(minutes) => start + Duration::minutes(i64::from(minutes)),
        Span::Until(at) => at,
        Span::AlwaysOn => return Some(TimeBasedSchedule::AlwaysOnSchedule),
        Span::Unclear | Span::Absent => return None,
    };
    Some(TimeBasedSchedule::OneTimeSchedule { start_at: start.to_rfc3339(), end_at: end.to_rfc3339() })
}

/// What the draft blocks, said the way the user said it.
pub fn draft_targets(draft: &BlockDraft) -> String {
    let mut items = Vec::new();
    if !draft.sites.is_empty() {
        items.push(say_sites(&draft.sites));
    }
    items.extend(draft.apps.iter().map(|app| format!("the {} app", app.name)));
    joined(&items)
}

fn new_rule(id: String, name: String, target: Target, time_based: TimeBasedSchedule, now: &ProofNow) -> Rule {
    let stamp = now.moment.utc.to_rfc3339();
    Rule {
        id,
        name,
        enabled: true,
        target,
        schedule: Schedule { time_based, usage_based: None },
        penalty: Some(Penalty::ForceClosePenalty),
        pass: Pass::NoPass,
        seal: Seal::NoSeal,
        created_at: stamp.clone(),
        updated_at: stamp,
    }
}

/// Saves the draft's rules and returns the reply, such as "Blocked YouTube for 1 hour, until
/// 3:42 PM." The website rule's id becomes the frame's `last_rule_id`.
pub fn apply(frame: &mut DialogueFrame, mut draft: BlockDraft, rules_path: &Path, now: &ProofNow) -> String {
    let before = match load_rules(rules_path) {
        Ok(store) => store,
        Err(reply) => return reply.to_string(),
    };
    let Some(time_based) = schedule_for(draft.span(), now) else {
        return draft.ask_missing().to_string();
    };
    let mut after = before.clone();
    let mut ids = Vec::new();
    if !draft.sites.is_empty() {
        let name = format!("Block {}", say_sites(&draft.sites));
        let target = Target::SpecificWebsites { sites: draft.sites.clone() };
        let rule = new_rule(free_id(&after), name, target, time_based.clone(), now);
        ids.push(rule.id.clone());
        after.rules.push(rule);
    }
    if !draft.apps.is_empty() {
        let names: Vec<String> = draft.apps.iter().map(|app| app.name.clone()).collect();
        let target = Target::SpecificApps { apps: draft.apps.iter().map(|app| app.bundle_id.clone()).collect() };
        let rule = new_rule(free_id(&after), format!("Block the {} app", joined(&names)), target, time_based, now);
        ids.push(rule.id.clone());
        after.rules.push(rule);
    }
    if ids.is_empty() || after.rules.iter().any(|rule| ids.contains(&rule.id) && rule.validate().is_err()) {
        return NOT_MADE.to_string();
    }
    if let Err(reply) = save_noted(frame, rules_path, &before, &after) {
        return reply.to_string();
    }
    let targets = draft_targets(&draft);
    let span = say_span(draft.span(), now);
    draft.applied_rule_id = ids.first().cloned();
    frame.last_rule_id = ids.first().cloned();
    frame.draft = Some(draft);
    frame.pending_question = None;
    format!("Blocked {targets} {span}.")
}
