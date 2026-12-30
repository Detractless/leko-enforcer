//! The custom website rule and policy pack commands. They read and write the rules file the daemon reads,
//! so a change is used on the daemon's next page with no restart.

pub mod add;
pub mod change;
pub mod list;
pub mod packs;

use std::io::Write;
use std::path::{Path, PathBuf};

use leko_core::models::Target;
use leko_core::store::NativeStore;
use leko_core::TechnologyManagementRule;

use crate::arguments::{CliArgs, EXIT_REFUSED, EXIT_USAGE};
use crate::commands::{emit_json, emit_text, refused, CommandResult};
use crate::services::output_json;

/// Flags every custom rule command takes: the store override, JSON output and the test clock.
const BASE_FLAGS: &[&str] = &["rules-file", "json", "at", "zone"];

/// Flags that pin a custom verifier, the same ones edit-rule reads. Seal proofs are never flags.
pub const SEAL_FLAGS: &[&str] = &[
    "addon-id", "sha256", "config", "executable", "addon-source", "snapshot-root", "recipe",
];

pub fn usage_line(command: &str) -> &'static str {
    match command {
        "add-custom-website-rule" => "Usage: leko add-custom-website-rule --text TEXT [--yes-description TEXT] [--no-description TEXT] [--name NAME] [--id ID] [--rules-file PATH] [--json]",
        "list-custom-website-rules" => "Usage: leko list-custom-website-rules [--rules-file PATH] [--json]",
        "toggle-custom-website-rule" => "Usage: leko toggle-custom-website-rule --id ID [--rules-file PATH] [--json]",
        "list-policy-packs" => "Usage: leko list-policy-packs [--rules-file PATH] [--json]",
        "enable-policy-pack" => "Usage: leko enable-policy-pack --id ID [--rules-file PATH] [--json]",
        "disable-policy-pack" => "Usage: leko disable-policy-pack --id ID [--rules-file PATH] [--json]",
        _ => "Usage: leko remove-custom-website-rule --id ID [--rules-file PATH] [--json]",
    }
}

/// A usage error: one line on stderr and exit 2.
pub fn usage_error(args: &CliArgs, problem: &str) -> (String, i32) {
    refused(format!("{} {}", problem, usage_line(&args.command)), EXIT_USAGE)
}

/// Refuses positional words and any flag the command does not take.
pub fn check_flags(args: &CliArgs, own: &[&str], seal: bool) -> CommandResult {
    if let Some(word) = args.positional.first() {
        return Err(usage_error(args, &format!("Unexpected word {}.", word)));
    }
    let mut names: Vec<&String> = args.flags.keys().collect();
    names.sort();
    for name in names {
        let known = own.contains(&name.as_str())
            || BASE_FLAGS.contains(&name.as_str())
            || (seal && SEAL_FLAGS.contains(&name.as_str()));
        if !known {
            return Err(usage_error(args, &format!("Unknown flag --{}.", name)));
        }
    }
    Ok(())
}

/// The rules file: `--rules-file`, else LEKO_RULES_PATH, else core's resolver, the daemon's order.
pub fn rules_path(args: &CliArgs) -> PathBuf {
    if let Some(store) = args.flags.get("rules-file") {
        return PathBuf::from(store);
    }
    if let Some(path) = std::env::var_os("LEKO_RULES_PATH") {
        return PathBuf::from(path);
    }
    leko_core::store::rules_path_in(&leko_core::store::default_pill_config_dir())
}

fn unreadable(path: &Path, error: impl std::fmt::Display) -> (String, i32) {
    let reason = error.to_string().replace(['\n', '\r'], " ");
    refused(
        format!("The rules file {} could not be read: {}. Nothing was changed.", path.display(), reason),
        EXIT_REFUSED,
    )
}

/// Loads the store. A missing file is an empty store; an empty or corrupt file is refused.
pub fn load(path: &Path) -> Result<NativeStore, (String, i32)> {
    leko_core::store::load(path).map_err(|error| unreadable(path, error))
}

/// Saves `after` over `before`, the rules this command read, through core's locked atomic save.
/// A failure, or a change another program saved in between, leaves the file as it is.
pub fn save(path: &Path, before: &NativeStore, after: &NativeStore) -> CommandResult {
    leko_core::store::save_over(path, before, after).map_err(|error| {
        let reason = error.to_string().replace(['\n', '\r'], " ");
        refused(
            format!("The rules file {} could not be saved: {}. The old file was kept.", path.display(), reason),
            EXIT_REFUSED,
        )
    })
}

pub fn is_custom(rule: &TechnologyManagementRule) -> bool {
    matches!(rule.target, Target::CustomWebsiteRule { .. })
}

/// The `--id` value, or a usage error when it is missing or blank.
pub fn id_flag(args: &CliArgs) -> Result<String, (String, i32)> {
    match args.flags.get("id") {
        Some(id) if !id.trim().is_empty() => Ok(id.clone()),
        _ => Err(usage_error(args, "The flag --id needs a value.")),
    }
}

/// The index of the custom rule with this id. Unknown ids and other rule kinds exit 1.
pub fn find_custom(store: &NativeStore, id: &str) -> Result<usize, (String, i32)> {
    let index = store
        .rules
        .iter()
        .position(|rule| rule.id == id)
        .ok_or_else(|| refused(format!("No rule has the id {}.", id), EXIT_REFUSED))?;
    if !is_custom(&store.rules[index]) {
        return Err(refused(
            format!("The rule {} is not a custom website rule. Nothing was changed.", id),
            EXIT_REFUSED,
        ));
    }
    Ok(index)
}

/// Prints one result line on stdout, as text or as a JSON message.
pub fn reply(args: &CliArgs, message: &str, out: &mut dyn Write) -> CommandResult {
    if args.flags.contains_key("json") {
        emit_json(output_json::message(message), out)
    } else {
        emit_text(message, out)
    }
}
