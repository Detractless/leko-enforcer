pub mod check_status;
pub mod create_rule;
pub mod custom_rules;
pub mod edit_rule;
pub mod list_rules;
pub mod proofs;
pub mod show_rule;

pub use proofs::{request_pass, request_unseal};

use std::io::Write;
use std::path::PathBuf;

use leko_core::store::NativeStore;
use leko_core::TechnologyManagementRule;
use serde_json::Value;

use crate::arguments::CliArgs;
use crate::services::infrastructure;

pub type CommandResult = Result<(), (String, i32)>;

pub fn refused(message: impl Into<String>, code: i32) -> (String, i32) {
    (message.into(), code)
}

pub fn store_path(args: &CliArgs) -> PathBuf {
    args.flags
        .get("rules-file")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("leko-rules.json"))
}

pub fn load(args: &CliArgs) -> Result<NativeStore, (String, i32)> {
    let path = store_path(args);
    leko_core::store::load(&path).map_err(|error| {
        refused(format!("The rules file {} could not be read: {}", path.display(), error).replace(['\n', '\r'], " "), 1)
    })
}

/// Saves `after` over `before`, the rules this command read. A change another program saved in
/// between is kept, and this command is refused.
pub fn save(args: &CliArgs, before: &NativeStore, after: &NativeStore) -> CommandResult {
    leko_core::store::save_over(&store_path(args), before, after).map_err(|error| refused(error.to_string(), 1))
}

/// The `--id` value, or the usage refusal when the flag is missing.
pub fn required_id(args: &CliArgs) -> Result<&String, (String, i32)> {
    args.flags.get("id").ok_or_else(|| refused("The flag --id needs a value.", 2))
}

pub fn find_rule<'a>(
    store: &'a NativeStore,
    id: &str,
) -> Result<&'a TechnologyManagementRule, (String, i32)> {
    store
        .rules
        .iter()
        .find(|rule| rule.id == id)
        .ok_or_else(|| refused(format!("No rule has the id {}.", id), 1))
}

pub fn emit_json(value: Value, out: &mut dyn Write) -> CommandResult {
    writeln!(out, "{}", value).map_err(|error| refused(error.to_string(), 1))
}

pub fn emit_text(text: &str, out: &mut dyn Write) -> CommandResult {
    writeln!(out, "{}", text).map_err(|error| refused(error.to_string(), 1))
}

/// Runs a command that can lift a seal or grant a pass, with proofs gathered through `env`.
/// Returns None for any other command.
pub fn dispatch_unlock(args: &CliArgs, out: &mut dyn Write, env: &mut proofs::ProofEnv) -> Option<CommandResult> {
    Some(match args.command.as_str() {
        "edit-rule" | "delete-rule" | "queue-edit" | "cancel-edit" => edit_rule::run_with(args, out, env),
        "request-pass" => request_pass::run_with(args, out, env),
        "request-unseal" => request_unseal::run_with(args, out, env),
        "start-pomodoro-schedule" => edit_rule::start_pomodoro(args, out, env),
        "toggle-custom-website-rule" | "remove-custom-website-rule" => custom_rules::change::run_with(args, out, env),
        "enable-policy-pack" | "disable-policy-pack" => custom_rules::packs::change_with(args, out, env),
        _ => return None,
    })
}

pub fn dispatch(args: &CliArgs, out: &mut dyn Write, err: &mut dyn Write) -> CommandResult {
    match args.command.as_str() {
        "create-rule" => create_rule::run(args, out),
        "list-rules" => list_rules::run(args, out),
        "show-rule" => show_rule::run(args, out),
        "edit-rule" | "delete-rule" | "queue-edit" | "cancel-edit" => edit_rule::run(args, out, err),
        "request-pass" => request_pass::run(args, out, err),
        "request-unseal" => request_unseal::run(args, out, err),
        "start-pomodoro-schedule" => proofs::with_real_env(err, |env| edit_rule::start_pomodoro(args, out, env)),
        "check-status" => check_status::run(args, out),
        "countdowns" => check_status::countdowns(args, out),
        "evaluate-rule" => check_status::run(args, out),
        "add-custom-website-rule" => custom_rules::add::run(args, out),
        "list-custom-website-rules" => custom_rules::list::run(args, out, err),
        "toggle-custom-website-rule" | "remove-custom-website-rule" => custom_rules::change::run(args, out, err),
        "list-policy-packs" => custom_rules::packs::list(args, out),
        "enable-policy-pack" | "disable-policy-pack" => custom_rules::packs::change(args, out, err),
        "settings" if matches!(args.subcommand.as_deref(), None | Some("path" | "validate" | "init" | "import")) => infrastructure::run(args, out, err),
        "settings" => {
            let paths = crate::daily_driver::Paths::from_env()
                .map_err(|message| refused(message, 1))?;
            crate::daily_driver::commands::settings(args, out, &paths)
        }
        "agent" => {
            let paths = crate::daily_driver::Paths::from_env()
                .map_err(|message| refused(message, 1))?;
            crate::daily_driver::commands::agent(args, out, err, &paths)
        }
        "enforce" => infrastructure::run(args, out, err),
        "browser-status" => crate::browser_guard::browser_status::run(args, out),
        "pin-addon" | "list-addons" | "verify-addon" => crate::services::addon::run(args, out),
        _ => Err(refused("That command is not available.", 2)),
    }
}
