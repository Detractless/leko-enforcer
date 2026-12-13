use crate::clock::Moment;
use crate::domain::seal_eval::{schedule_buffer, schedule_clear, seal_satisfied};
use crate::domain::SealProof;
use crate::models::vocabulary::{pack_exempts, pack_id_of, pack_rule_id, policy_pack, PackKind, ALLOW_PACK_KEY};
use crate::models::{Pass, PassCap, Penalty, QueuedEdit, Schedule, Seal, Target, TechnologyManagementRule};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChangeDirection {
    Tighten,
    Weaken,
    Pause,
    Delete,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProposedEdit {
    pub field: String,
    pub direction: ChangeDirection,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EditDecision {
    Allowed,
    Blocked,
    Queued,
}

pub fn allow_edit(
    rule: &TechnologyManagementRule,
    edit: &ProposedEdit,
    moment: &Moment,
    proof: &SealProof,
) -> EditDecision {
    if edit.direction == ChangeDirection::Tighten {
        return EditDecision::Allowed;
    }
    let mut proof = proof.clone();
    proof.schedule_clear = schedule_buffer(&rule.seal)
        .map(|buffer| schedule_clear(&rule.schedule.time_based, buffer, moment))
        .unwrap_or(false);
    if seal_satisfied(&rule.seal, moment, &proof) {
        return EditDecision::Allowed;
    }
    if matches!(rule.seal, Seal::QueuedDelaySeal { .. }) {
        return EditDecision::Queued;
    }
    EditDecision::Blocked
}

/// Works out how a change moves a rule by comparing it before and after. Fail-closed: the
/// change is Tighten only when every changed part is on the allow-list below. Turning the rule
/// off is Pause. Anything else is Weaken, and Weaken wins over Pause when both happen.
/// Allow-list: turning the rule on, renaming it, adding a penalty where there was none, a
/// stricter pass cap with the rest of the pass unchanged, and sealing an unsealed rule.
/// updated_at is ignored.
pub fn direction_of(old: &TechnologyManagementRule, new: &TechnologyManagementRule) -> ChangeDirection {
    let weakened = old.id != new.id
        || old.target != new.target
        || old.schedule != new.schedule
        || old.created_at != new.created_at
        || penalty_weakened(old.penalty, new.penalty)
        || (old.pass != new.pass && !pass_tightened(&old.pass, &new.pass))
        || (old.seal != new.seal && old.seal != Seal::NoSeal);
    if weakened {
        ChangeDirection::Weaken
    } else if old.enabled && !new.enabled {
        ChangeDirection::Pause
    } else {
        ChangeDirection::Tighten
    }
}

/// The v1.0 strictness ladder: Force Close is stricter than Force Minimize. A change is a
/// weakening only when it moves down that ladder; moving up is a tightening. Adding a penalty
/// where there was none stays a tightening, and removing one stays a weakening.
fn penalty_strictness(penalty: Penalty) -> u8 {
    match penalty {
        Penalty::ForceClosePenalty => 2,
        Penalty::ForceMinimize => 1,
    }
}

fn penalty_weakened(old: Option<Penalty>, new: Option<Penalty>) -> bool {
    match (old, new) {
        (Some(from), Some(to)) => penalty_strictness(from) > penalty_strictness(to),
        (Some(_), None) => true,
        (None, Some(_)) | (None, None) => false,
    }
}

/// True only for a stricter cap on the same earn pass: a lower limit, or unlimited to limited.
fn pass_tightened(old: &Pass, new: &Pass) -> bool {
    let (
        Pass::EarnPass { requirement: old_need, length: old_length, cap: old_cap },
        Pass::EarnPass { requirement: new_need, length: new_length, cap: new_cap },
    ) = (old, new)
    else {
        return false;
    };
    if old_need != new_need || old_length != new_length {
        return false;
    }
    match (old_cap, new_cap) {
        (PassCap::LimitedPasses { max_per_window: was }, PassCap::LimitedPasses { max_per_window: now }) => now < was,
        (PassCap::UnlimitedPasses, PassCap::LimitedPasses { .. }) => true,
        _ => false,
    }
}

/// A policy pack rule as saved in rules.json: id `pack-ID`, always on schedule, force close
/// penalty and no seal. The caller adds a seal later through the normal seal commands.
pub fn pack_rule(id: &str, spoken: &str, timestamp: &str) -> TechnologyManagementRule {
    TechnologyManagementRule {
        id: pack_rule_id(id),
        name: format!("{spoken} pack"),
        enabled: true,
        target: Target::TopicDetectedWebsites { topics: Vec::new(), policy_packs: vec![id.to_string()] },
        schedule: Schedule::default(),
        penalty: Some(Penalty::ForceClosePenalty),
        pass: Pass::default(),
        seal: Seal::NoSeal,
        created_at: timestamp.to_string(),
        updated_at: timestamp.to_string(),
    }
}

/// What a person asked to do with one pack.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PackChange {
    TurnOn,
    TurnOff,
    Remove,
}

/// What `change_pack` did. Only the first four change the rules list, plus Queued, which adds a
/// queued edit to the delay seal named in `by`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PackOutcome {
    TurnedOn,
    TurnedOff,
    Removed,
    Queued { by: String },
    AlreadyOn,
    AlreadyOff,
    NotPresent,
    Blocked { by: String },
    Unknown,
}

/// The seal context a pack change is checked against.
pub struct PackMoment<'a> {
    pub moment: &'a Moment,
    pub proof: &'a SealProof,
    pub timestamp: &'a str,
    /// Proofs gathered for one rule each; a rule not listed uses `proof`.
    pub rule_proofs: Option<&'a std::collections::BTreeMap<String, SealProof>>,
}

impl PackMoment<'_> {
    fn proof_for(&self, rule_id: &str) -> &SealProof {
        self.rule_proofs.and_then(|proofs| proofs.get(rule_id)).unwrap_or(self.proof)
    }
}

fn pack_index(rules: &[TechnologyManagementRule], id: &str) -> Option<usize> {
    let rule_id = pack_rule_id(id);
    rules.iter().position(|rule| rule.id == rule_id && pack_id_of(&rule.target) == Some(id))
}

fn queue_edit(rule: &mut TechnologyManagementRule, key: &str, value: &str, at: &str) {
    if let Seal::QueuedDelaySeal { pending_edits, .. } = &mut rule.seal {
        let edit = QueuedEdit { key: key.to_string(), value: value.to_string(), requested_at: at.to_string(), cancelled: false };
        pending_edits.push(edit);
    }
}

/// Turn a pack on, off or remove it, fail closed. Turning a block pack on is instant. Turning a
/// block pack off or removing it goes through `allow_edit` as Pause or Delete. Turning an allow
/// pack off or removing it is instant. Turning an allow pack on is checked as a Pause against
/// every enabled block pack it exempts: one Blocked seal blocks it, and delay seals queue it.
/// Ids outside the catalog, the always on safety filters included, never change anything.
pub fn change_pack(rules: &mut Vec<TechnologyManagementRule>, id: &str, change: PackChange, at: &PackMoment) -> PackOutcome {
    let Some(pack) = policy_pack(id) else { return PackOutcome::Unknown };
    let found = pack_index(rules, id);
    match (change, found) {
        (PackChange::TurnOn, Some(at_index)) if rules[at_index].enabled => PackOutcome::AlreadyOn,
        (PackChange::TurnOff, None) | (PackChange::Remove, None) => {
            if change == PackChange::Remove { PackOutcome::NotPresent } else { PackOutcome::AlreadyOff }
        }
        (PackChange::TurnOff, Some(at_index)) if !rules[at_index].enabled => PackOutcome::AlreadyOff,
        (PackChange::TurnOn, _) if pack.kind == PackKind::Allow => turn_allow_on(rules, id, found, at),
        (PackChange::TurnOn, _) => switch_on(rules, id, found, at.timestamp),
        (_, Some(at_index)) if pack.kind == PackKind::Allow => apply_weakening(rules, at_index, change, at.timestamp),
        (_, Some(at_index)) => {
            let direction = if change == PackChange::Remove { ChangeDirection::Delete } else { ChangeDirection::Pause };
            let proposal = ProposedEdit { field: if change == PackChange::Remove { "rule" } else { "enabled" }.to_string(), direction };
            match allow_edit(&rules[at_index], &proposal, at.moment, at.proof_for(&rules[at_index].id)) {
                EditDecision::Allowed => apply_weakening(rules, at_index, change, at.timestamp),
                EditDecision::Blocked => PackOutcome::Blocked { by: id.to_string() },
                EditDecision::Queued => {
                    let value = if change == PackChange::Remove { "delete" } else { "false" };
                    queue_edit(&mut rules[at_index], &proposal.field, value, at.timestamp);
                    PackOutcome::Queued { by: id.to_string() }
                }
            }
        }
    }
}

pub(crate) fn switch_on(rules: &mut Vec<TechnologyManagementRule>, id: &str, found: Option<usize>, timestamp: &str) -> PackOutcome {
    match found {
        Some(index) => {
            rules[index].enabled = true;
            rules[index].updated_at = timestamp.to_string();
        }
        None => {
            let spoken = policy_pack(id).map_or(id, |pack| pack.spoken);
            rules.push(pack_rule(id, spoken, timestamp));
        }
    }
    PackOutcome::TurnedOn
}

fn apply_weakening(rules: &mut Vec<TechnologyManagementRule>, index: usize, change: PackChange, timestamp: &str) -> PackOutcome {
    if change == PackChange::Remove {
        rules.remove(index);
        return PackOutcome::Removed;
    }
    rules[index].enabled = false;
    rules[index].updated_at = timestamp.to_string();
    PackOutcome::TurnedOff
}

fn turn_allow_on(rules: &mut Vec<TechnologyManagementRule>, id: &str, found: Option<usize>, at: &PackMoment) -> PackOutcome {
    let proposal = ProposedEdit { field: ALLOW_PACK_KEY.to_string(), direction: ChangeDirection::Pause };
    let mut queued = Vec::new();
    for (index, rule) in rules.iter().enumerate() {
        let Some(block_id) = pack_id_of(&rule.target) else { continue };
        if !rule.enabled || !pack_exempts(id, block_id) {
            continue;
        }
        match allow_edit(rule, &proposal, at.moment, at.proof_for(&rule.id)) {
            EditDecision::Allowed => {}
            EditDecision::Blocked => return PackOutcome::Blocked { by: block_id.to_string() },
            EditDecision::Queued => queued.push((index, block_id.to_string())),
        }
    }
    if let Some((_, first)) = queued.first().cloned() {
        for (index, _) in &queued {
            queue_edit(&mut rules[*index], ALLOW_PACK_KEY, id, at.timestamp);
        }
        return PackOutcome::Queued { by: first };
    }
    switch_on(rules, id, found, at.timestamp)
}
