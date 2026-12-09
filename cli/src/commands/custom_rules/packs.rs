//! `leko list-packs`, `leko enable-pack` and `leko disable-pack`. A pack is an ordinary rule
//! (`pack-ID`) in the daemon's rules file, and every change goes through core's change_pack,
//! the same fail-closed seal check the voice path uses.

use std::io::Write;

use leko_core::domain::{change_pack, PackChange, PackMoment, PackOutcome};
use leko_core::models::{pack_id_of, PackKind, POLICY_PACKS};
use serde_json::{json, Value};

use crate::arguments::{CliArgs, EXIT_REFUSED};
use crate::clock::CliClock;
use crate::commands::custom_rules::{check_flags, id_flag, load, reply, rules_path, save};
use crate::commands::edit_rule::proof_of;
use crate::commands::{emit_json, emit_text, refused, CommandResult};

/// The always on safety filters. They are never packs, so no command can turn them off.
const ALWAYS_ON: [&str; 2] = ["nsfw", "streaming"];

fn kind_word(kind: PackKind) -> &'static str {
    match kind {
        PackKind::Block => "block",
        PackKind::Allow => "allow",
    }
}

pub fn list(args: &CliArgs, out: &mut dyn Write) -> CommandResult {
    check_flags(args, &[], false)?;
    let store = load(&rules_path(args))?;
    let on = |id: &str| store.rules.iter().any(|rule| rule.enabled && pack_id_of(&rule.target) == Some(id));
    if args.flags.contains_key("json") {
        let items: Vec<Value> = POLICY_PACKS
            .iter()
            .map(|pack| {
                json!({
                    "id": pack.id,
                    "name": pack.spoken,
                    "kind": kind_word(pack.kind),
                    "enabled": on(pack.id),
                    "exempts": pack.exempts,
                })
            })
            .collect();
        return emit_json(Value::Array(items), out);
    }
    for pack in POLICY_PACKS.iter() {
        let state = if on(pack.id) { "On" } else { "Off" };
        emit_text(&format!("- {} [{}] {} ({} pack)", pack.id, state, pack.spoken, kind_word(pack.kind)), out)?;
    }
    Ok(())
}

pub fn change(args: &CliArgs, out: &mut dyn Write) -> CommandResult {
    check_flags(args, &["id"], true)?;
    let id = id_flag(args)?;
    let id = id.trim();
    if ALWAYS_ON.contains(&id) {
        return Err(refused("That filter always stays on. Nothing was changed.", EXIT_REFUSED));
    }
    let Some(pack) = POLICY_PACKS.iter().find(|pack| pack.id == id) else {
        return Err(refused(format!("No pack has the id {}. Nothing was changed.", id), EXIT_REFUSED));
    };
    let clock = CliClock::from_args(args).map_err(|error| refused(error, EXIT_REFUSED))?;
    let path = rules_path(args);
    let mut store = load(&path)?;
    let turning_on = args.command == "enable-pack";
    let weakens = !turning_on || pack.kind == PackKind::Allow;
    if weakens && !crate::services::addon::check_pinned(args).map_err(|message| refused(message, EXIT_REFUSED))? {
        return Err(refused("the custom verifier was not satisfied", EXIT_REFUSED));
    }
    let proof = proof_of(args);
    let timestamp = clock.timestamp();
    let at = PackMoment { moment: &clock.moment, proof: &proof, timestamp: &timestamp };
    let request = if turning_on { PackChange::TurnOn } else { PackChange::TurnOff };
    let name = pack.spoken;
    let message = match change_pack(&mut store.rules, id, request, &at) {
        PackOutcome::TurnedOn => format!("Turned on the {} pack.", name),
        PackOutcome::TurnedOff => format!("Turned off the {} pack.", name),
        PackOutcome::Removed => format!("Removed the {} pack.", name),
        PackOutcome::Queued { by } => format!("Edit queued: the {} pack changes when the delay seal on {} ends.", name, spoken(&by)),
        PackOutcome::AlreadyOn => return reply(args, "That pack is already on.", out),
        PackOutcome::AlreadyOff | PackOutcome::NotPresent => return reply(args, "That pack is already off.", out),
        PackOutcome::Blocked { by } => {
            return Err(refused(format!("The seal on the {} pack blocks this change. Nothing was changed.", spoken(&by)), EXIT_REFUSED));
        }
        PackOutcome::Unknown => return Err(refused(format!("No pack has the id {}. Nothing was changed.", id), EXIT_REFUSED)),
    };
    save(&path, &store)?;
    reply(args, &message, out)
}

fn spoken(id: &str) -> &str {
    POLICY_PACKS.iter().find(|pack| pack.id == id).map_or(id, |pack| pack.spoken)
}
