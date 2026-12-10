//! One dialog turn about a block: start a draft, edit it, confirm it into a rule, or send a
//! follow up on an applied block to the edit gate. Scope is block sites and length only.

use std::path::Path;

use leko_core::domain::ProofNow;
use leko_core::io::SystemClock;
use leko_core::models::{Pass, Penalty, Schedule, Seal, Target, TimeBasedSchedule};
use leko_core::store::native_json::NativeStore;
use leko_core::{Clock, Moment, TechnologyManagementRule};

use super::applied_edit::{plus_minutes, run};
use super::block_draft::{BlockDraft, Said, ASK_ANYTHING, ASK_START};
use super::block_sites::say_sites;
use super::spoken_length::{say_minutes, small_number, unit_minutes, Length};
use crate::replies::REPLY_CANCEL;
use crate::seal_gate::unlock_start::proof_now;
use crate::seal_gate::{load_rules, UNSAVED};

const YES: &[&str] = &["yes", "yes please", "yep", "yeah", "confirm", "go ahead", "do it", "sounds good", "yes confirm"];
const NO: &[&str] = &["no", "nope", "no thanks", "cancel", "cancel that", "never mind", "forget it", "scratch that"];
const LENGTH_FILLER: &[&str] = &["for", "about", "make", "it", "just", "only", "a", "an", "half", "and", "maybe", "um", "uh"];
const VAGUE: &[&str] = &["something", "a site", "a website", "some sites", "some websites", "some stuff"];

fn plain(text: &str) -> String {
    text.to_lowercase().split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).collect::<Vec<_>>().join(" ")
}

fn real_time() -> Option<ProofNow> {
    let zone = "UTC".parse().ok()?;
    Some(proof_now(&SystemClock::new(zone).moment()))
}

/// A free rule id, in the same `rule-N` style as the plain site rules.
fn free_id(store: &NativeStore) -> String {
    let mut number = store.rules.len() + 1;
    while store.rules.iter().any(|rule| rule.id == format!("rule-{number}")) {
        number += 1;
    }
    format!("rule-{number}")
}

/// Turns the complete draft into a rule. A new block only adds limits, so it needs no seal check.
fn apply(draft: &mut BlockDraft, rules_path: &Path, now: &Moment) -> String {
    let mut store = match load_rules(rules_path) {
        Ok(store) => store,
        Err(reply) => return reply.to_string(),
    };
    let (Some(minutes), Some(end_at)) = (draft.minutes, draft.minutes.and_then(|m| plus_minutes(now, m))) else {
        return UNSAVED.to_string();
    };
    let stamp = now.utc.to_rfc3339();
    let rule = TechnologyManagementRule {
        id: free_id(&store),
        name: format!("Block {}", say_sites(&draft.sites)),
        enabled: true,
        target: Target::SpecificWebsites { sites: draft.sites.clone() },
        schedule: Schedule { time_based: TimeBasedSchedule::OneTimeSchedule { start_at: stamp.clone(), end_at }, usage_based: None },
        penalty: Some(Penalty::ForceClosePenalty),
        pass: Pass::NoPass,
        seal: Seal::NoSeal,
        created_at: stamp.clone(),
        updated_at: stamp,
    };
    if rule.validate().is_err() {
        return "I couldn't make that block, so nothing was saved.".to_string();
    }
    let id = rule.id.clone();
    store.rules.push(rule);
    if leko_core::store::atomic::save(rules_path, &store).is_err() {
        return UNSAVED.to_string();
    }
    draft.applied_rule_id = Some(id);
    format!("Done. Blocking {} for {}.", say_sites(&draft.sites), say_minutes(minutes))
}

/// True when every word is part of a spoken length, such as "for two hours" or "90 minutes".
fn only_a_length(said: &str) -> bool {
    let number = |w: &str| w.chars().all(|c| c.is_ascii_digit()) || small_number(w).is_some();
    said.split(' ').all(|w| LENGTH_FILLER.contains(&w) || unit_minutes(w).is_some() || number(w))
}

/// Before routing: a yes, a no or a plain length while a draft waits. These never need the
/// model. Returns Maeve's reply when it answers the turn.
pub fn answer_pending(block: &mut Option<BlockDraft>, text: &str, rules_path: &Path) -> Option<String> {
    let draft = block.as_mut().filter(|d| !d.is_applied())?;
    let said = plain(text);
    if NO.contains(&said.as_str()) {
        *block = None;
        return Some(REPLY_CANCEL.to_string());
    }
    if YES.contains(&said.as_str()) {
        if !draft.is_complete() {
            return Some(draft.reply(&Said::read("")));
        }
        let now = real_time()?.moment;
        return Some(apply(draft, rules_path, &now));
    }
    let words = Said::read(text);
    if matches!(words.length, Length::Minutes(_)) && only_a_length(&said) {
        draft.edit(&words);
        return Some(draft.reply(&words));
    }
    None
}

/// After routing said "change_state": start, edit or follow up on the block. None means the
/// sentence is not about a block, so the usual change handling runs.
pub fn follow_up(block: &mut Option<BlockDraft>, text: &str, rules_path: &Path) -> Option<String> {
    let said = Said::read(text);
    let Some(draft) = block.as_mut() else {
        let lower = plain(text);
        let vague = VAGUE.iter().any(|phrase| lower.contains(phrase));
        if lower.split(' ').any(|w| w == "block") && vague && said.sites.is_empty() {
            *block = Some(BlockDraft::default());
            return Some(ASK_START.to_string());
        }
        return None;
    };
    if draft.is_applied() {
        if said.says_nothing() {
            return None;
        }
        let mut said = said;
        said.add = !said.remove;
        return Some(run(draft, &said, rules_path, &real_time()?));
    }
    if said.says_nothing() {
        return Some(ASK_ANYTHING.to_string());
    }
    draft.edit(&said);
    Some(draft.reply(&said))
}
