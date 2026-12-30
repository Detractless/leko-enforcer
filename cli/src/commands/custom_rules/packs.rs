//! `leko list-packs`, `leko enable-pack` and `leko disable-pack`. A pack is an ordinary rule
//! (`pack-ID`) in the daemon's rules file, and every change goes through core's change_pack,
//! the same fail-closed seal check the voice path uses.

use std::io::Write;

use std::collections::BTreeMap;
use std::path::Path;

use leko_core::domain::seal_eval::with_hashed_password;
use leko_core::domain::{change_pack, PackChange, PackMoment, PackOutcome, SealProof};
use leko_core::models::{pack_id_of, pack_rule_id, PackKind, POLICY_PACKS};
use leko_core::store::NativeStore;
use serde_json::{json, Value};

use crate::arguments::{CliArgs, EXIT_REFUSED};
use crate::commands::custom_rules::{check_flags, id_flag, load, reply, rules_path, save};
use crate::commands::proofs::{gather, with_real_env, ProofEnv};
use crate::commands::{emit_json, emit_text, refused, CommandResult};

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

pub fn change(args: &CliArgs, out: &mut dyn Write, err: &mut dyn Write) -> CommandResult {
    with_real_env(err, |env| change_with(args, out, env))
}

/// Runs the command with proofs gathered through `env`: the real clock, stdin and stderr.
pub fn change_with(args: &CliArgs, out: &mut dyn Write, env: &mut ProofEnv) -> CommandResult {
    let named = named_args(args);
    let args = &named;
    check_flags(args, &["id"], true)?;
    let id = id_flag(args)?;
    let id = id.trim();
    let Some(pack) = POLICY_PACKS.iter().find(|pack| pack.id == id || pack.spoken.eq_ignore_ascii_case(id)) else {
        return Err(refused(format!("No pack has the id {}. Nothing was changed.", id), EXIT_REFUSED));
    };
    let path = rules_path(args);
    let mut before = load(&path)?;
    let mut store = before.clone();
    let turning_on = args.command == "enable-policy-pack";
    let weakens = !turning_on || pack.kind == PackKind::Allow;
    if weakens && !crate::services::addon::check_pinned(args).map_err(|message| refused(message, EXIT_REFUSED))? {
        return Err(refused("the custom verifier was not satisfied", EXIT_REFUSED));
    }
    let id = pack.id;
    let request = if turning_on { PackChange::TurnOn } else { PackChange::TurnOff };
    let name = pack.spoken;
    let message = match proved_change(&mut store, &mut before, &path, id, request, env)? {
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
    save(&path, &before, &store)?;
    reply(args, &message, out)
}

/// The pack may be named as the one word after the command; it counts as `--id`.
fn named_args(args: &CliArgs) -> CliArgs {
    let mut named = args.clone();
    if named.positional.len() == 1 && !named.flags.contains_key("id") {
        let word = named.positional.remove(0);
        named.flags.insert("id".to_string(), word);
    }
    named
}

/// Tries the change with each rule's passive proof. When one rule's seal blocks it, that seal
/// is asked once and the change is tried again; a seal asked twice refuses. Each proof counts
/// only for its own rule, and the store changes only when the change goes through. `before` is
/// the rules as the file holds them, also after a password is stored hashed on the way.
fn proved_change(store: &mut NativeStore, before: &mut NativeStore, path: &Path, id: &str, request: PackChange, env: &mut ProofEnv) -> Result<PackOutcome, (String, i32)> {
    let now = env.now();
    let timestamp = now.moment.utc.to_rfc3339();
    let mut proofs: BTreeMap<String, SealProof> =
        store.rules.iter().map(|rule| (rule.id.clone(), gather::passive_proof(rule, path, &now))).collect();
    let mut asked: Vec<String> = Vec::new();
    loop {
        let none = SealProof::default();
        let at = PackMoment { moment: &now.moment, proof: &none, timestamp: &timestamp, rule_proofs: Some(&proofs) };
        let mut rules = store.rules.clone();
        let outcome = change_pack(&mut rules, id, request, &at);
        let PackOutcome::Blocked { by } = &outcome else {
            store.rules = rules;
            return Ok(outcome);
        };
        let rule_id = pack_rule_id(by);
        let Some(index) = store.rules.iter().position(|rule| rule.id == rule_id) else { return Ok(outcome) };
        if asked.contains(&rule_id) || !gather::needs_answer(&store.rules[index].seal) {
            return Ok(outcome);
        }
        let (proof, rehash) = gather::answered_proof(&store.rules[index], path, env)?;
        if rehash {
            let rehashed = with_hashed_password(&store.rules[index].seal);
            store.rules[index].seal = rehashed;
            save(path, before, store)?;
            *before = store.clone();
        }
        proofs.insert(rule_id.clone(), proof);
        asked.push(rule_id);
    }
}

fn spoken(id: &str) -> &str {
    POLICY_PACKS.iter().find(|pack| pack.id == id).map_or(id, |pack| pack.spoken)
}
