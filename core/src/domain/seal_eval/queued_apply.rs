//! Lands queued edits once their delay has passed. Each due edit changes only what it names;
//! a due edit never opens any other weakening. The enforcer tick calls this by itself.

use crate::clock::Moment;
use crate::domain::edit_gate::{allow_edit, switch_on, ChangeDirection, EditDecision, ProposedEdit};
use crate::domain::seal_eval::{queued_edits_due, SealProof};
use crate::models::vocabulary::{is_allow_pack_key, pack_exempts, pack_id_of, ALLOW_PACK_KEY};
use crate::models::{QueuedEdit, Seal, TechnologyManagementRule};

/// One queued edit that landed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AppliedEdit {
    pub rule_id: String,
    pub key: String,
    pub value: String,
}

fn same_edit(left: &QueuedEdit, right: &QueuedEdit) -> bool {
    left.key == right.key && left.value == right.value && left.requested_at == right.requested_at && !left.cancelled
}

fn is_pending(rule: &TechnologyManagementRule, edit: &QueuedEdit) -> bool {
    matches!(&rule.seal, Seal::QueuedDelaySeal { pending_edits, .. } if pending_edits.iter().any(|item| same_edit(item, edit)))
}

fn remove_pending(rule: &mut TechnologyManagementRule, edit: &QueuedEdit) {
    if let Seal::QueuedDelaySeal { pending_edits, .. } = &mut rule.seal {
        if let Some(position) = pending_edits.iter().position(|item| same_edit(item, edit)) {
            pending_edits.remove(position);
        }
    }
}

fn has_due_allow(rule: &TechnologyManagementRule, pack: &str, moment: &Moment) -> bool {
    queued_edits_due(&rule.seal, moment).iter().any(|edit| is_allow_pack_key(&edit.key) && edit.value == pack)
}

/// The allow pack may turn on when every enabled block pack it exempts allows it now, or also
/// has a due edit asking for it.
fn allow_pack_ready(rules: &[TechnologyManagementRule], pack: &str, moment: &Moment) -> bool {
    let proposal = ProposedEdit { field: ALLOW_PACK_KEY.to_string(), direction: ChangeDirection::Pause };
    rules.iter().all(|rule| {
        let Some(block_id) = pack_id_of(&rule.target) else { return true };
        if !rule.enabled || !pack_exempts(pack, block_id) {
            return true;
        }
        allow_edit(rule, &proposal, moment, &SealProof::default()) == EditDecision::Allowed
            || has_due_allow(rule, pack, moment)
    })
}

/// The rule with one field set from a queued value, or None when it would not validate.
fn edited_rule(rule: &TechnologyManagementRule, key: &str, value: &str, timestamp: &str) -> Option<TechnologyManagementRule> {
    let mut object = serde_json::to_value(rule).ok()?;
    let parsed = serde_json::from_str::<serde_json::Value>(value)
        .unwrap_or_else(|_| serde_json::Value::String(value.to_string()));
    object.get(key)?;
    object[key] = parsed;
    let mut updated: TechnologyManagementRule = serde_json::from_value(object).ok()?;
    updated.validate().ok()?;
    updated.updated_at = timestamp.to_string();
    Some(updated)
}

/// Applies every due queued edit. An edit that would not validate is dropped; an allow pack
/// still held by another seal waits for a later tick.
pub fn apply_due_queued_edits(rules: &mut Vec<TechnologyManagementRule>, moment: &Moment, timestamp: &str) -> Vec<AppliedEdit> {
    let due: Vec<(String, QueuedEdit)> = rules
        .iter()
        .flat_map(|rule| queued_edits_due(&rule.seal, moment).into_iter().map(|edit| (rule.id.clone(), edit)))
        .collect();
    let mut applied = Vec::new();
    for (rule_id, edit) in due {
        let Some(index) = rules.iter().position(|rule| rule.id == rule_id) else { continue };
        if !is_pending(&rules[index], &edit) {
            continue;
        }
        let landed = match edit.key.as_str() {
            key if is_allow_pack_key(key) => {
                if !allow_pack_ready(rules, &edit.value, moment) {
                    continue;
                }
                for rule in rules.iter_mut() {
                    let matching: Vec<QueuedEdit> = queued_edits_due(&rule.seal, moment)
                        .into_iter()
                        .filter(|item| is_allow_pack_key(&item.key) && item.value == edit.value)
                        .collect();
                    matching.iter().for_each(|item| remove_pending(rule, item));
                }
                let found = rules.iter().position(|rule| pack_id_of(&rule.target) == Some(edit.value.as_str()));
                switch_on(rules, &edit.value, found, timestamp);
                true
            }
            "rule" => {
                rules.remove(index);
                true
            }
            _ => {
                remove_pending(&mut rules[index], &edit);
                match edited_rule(&rules[index], &edit.key, &edit.value, timestamp) {
                    Some(updated) => {
                        rules[index] = updated;
                        true
                    }
                    None => false,
                }
            }
        };
        if landed {
            applied.push(AppliedEdit { rule_id, key: edit.key.clone(), value: edit.value.clone() });
        }
    }
    applied
}
