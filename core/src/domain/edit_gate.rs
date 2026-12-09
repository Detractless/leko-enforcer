use crate::clock::Moment;
use crate::domain::seal_eval::seal_satisfied;
use crate::domain::SealProof;
use crate::models::{Pass, PassCap, Seal, TechnologyManagementRule};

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
    if seal_satisfied(&rule.seal, moment, proof) {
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
        || (old.penalty != new.penalty && old.penalty.is_some())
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
