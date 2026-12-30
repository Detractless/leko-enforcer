//! How a drawn rule can be paused (its pass) and what guards it against changes (its seal).

use leko_core::models::{Pass, PassCap, PassLength, PassRequirement, Seal, TypingMode};

use super::target_parts::ids_of;
use super::timing_parts::weekly_window;
use super::{listed, Around, Missing, Part};

/// The blocker's typing pass always asks for this many characters.
const TYPING_PASS_CHARACTERS: u64 = 30;

/// The pass this part draws, or None when the part is not a pass.
pub(super) fn pass(part: &Part, around: &Around) -> Option<Result<Pass, Missing>> {
    let requirement = match part.kind.as_str() {
        "leko_physical" | "leko_mental" => Err(part.missing("needs a check of a real activity, which Leko can’t do yet.")),
        "leko_countdown_pass" => wait(part).map(|wait_seconds| PassRequirement::CountdownPass { wait_seconds }),
        "leko_typing_pass" if part.number("CHARACTERS") == Some(TYPING_PASS_CHARACTERS) => Ok(PassRequirement::TypingPass),
        "leko_typing_pass" => Err(part.missing(format!("can only ask for {TYPING_PASS_CHARACTERS} characters so far."))),
        "leko_engagement" => engagement(part, around),
        _ => return None,
    };
    Some(requirement.and_then(|requirement| {
        Ok(Pass::EarnPass { requirement, length: length(part)?, cap: cap(part)? })
    }))
}

fn wait(part: &Part) -> Result<u64, Missing> {
    let seconds = part.seconds("WAIT_AMOUNT", "WAIT_UNIT").filter(|seconds| *seconds > 0);
    seconds.ok_or_else(|| part.missing("has a length Leko can’t read."))
}

fn engagement(part: &Part, around: &Around) -> Result<PassRequirement, Missing> {
    let mut targets = Vec::new();
    for name in listed(part.text("TARGETS")) {
        let ids = ids_of(&name, around.apps);
        if !ids.is_empty() {
            targets.extend(ids);
        } else if name.contains('.') && !name.contains([' ', '/']) {
            targets.push(name.to_ascii_lowercase());
        } else {
            return Err(part.missing(format!("names something that isn’t an app on this Mac or a website: “{name}”.")));
        }
    }
    if targets.is_empty() {
        return Err(part.missing("names no app or website to use."));
    }
    Ok(PassRequirement::EngagementPass { targets, required_seconds: wait(part)? })
}

fn length(part: &Part) -> Result<PassLength, Missing> {
    if part.text("DURATION") == "Rest of day" {
        return Ok(PassLength::RestOfDayPass);
    }
    match part.whole_minutes("ACCESS_AMOUNT", "DURATION")? {
        0 => Err(part.missing("needs to last at least one minute.")),
        minutes => Ok(PassLength::TimedPass { minutes }),
    }
}

fn cap(part: &Part) -> Result<PassCap, Missing> {
    let each_day = part.text("FREQUENCY") == "Per day" && part.number("INTERVAL").unwrap_or(1) == 1;
    match part.number("COUNT").and_then(|count| u32::try_from(count).ok()) {
        _ if part.text("FREQUENCY") == "Unlimited" => Ok(PassCap::UnlimitedPasses),
        Some(max_per_window) if each_day => Ok(PassCap::LimitedPasses { max_per_window }),
        _ => Err(part.missing("can only be limited per single day so far.")),
    }
}

/// The seal this part draws, or None when the part is not a seal.
pub(super) fn seal(part: &Part) -> Option<Result<Seal, Missing>> {
    Some(match part.kind.as_str() {
        "leko_countdown_seal" => wait(part).map(|wait_seconds| Seal::CountdownSeal { wait_seconds, unseal_requested_at: None }),
        "leko_queued" => wait(part).map(|delay_seconds| Seal::QueuedDelaySeal { delay_seconds, pending_edits: Vec::new() }),
        "leko_typing_seal" => typing(part),
        "leko_window_seal" => weekly_window(part).map(|(days, windows)| Seal::EditWindowSeal { days, windows }),
        "leko_active_seal" => part.whole_minutes("BUFFER", "BUFFER_UNIT").map(|buffer_minutes| Seal::ActiveScheduleSeal { buffer_minutes }),
        "leko_restart_seal" if part.number("RESTARTS") == Some(1) => Ok(Seal::RestartSeal),
        "leko_restart_seal" => Err(part.missing("can only ask for one restart so far.")),
        "leko_partner" => Err(part.missing("needs a password screen, which this window doesn’t have yet.")),
        _ => return None,
    })
}

fn typing(part: &Part) -> Result<Seal, Missing> {
    let mode = if part.text("MODE") == "Exact text" { TypingMode::ExactText } else { TypingMode::RandomText };
    let length = part.number("LENGTH").and_then(|length| u32::try_from(length).ok()).filter(|length| *length > 0);
    length.map(|length| Seal::TypingSeal { mode, length }).ok_or_else(|| part.missing("has a number Leko can’t read."))
}
