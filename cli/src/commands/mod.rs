pub mod check_status;
pub mod create_rule;
pub mod custom_rules;
pub mod edit_rule;
pub mod list_rules;
pub mod request_pass;
pub mod show_rule;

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
        .get("store")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("leko-rules.json"))
}

pub fn load(args: &CliArgs) -> Result<NativeStore, (String, i32)> {
    leko_core::store::load(&store_path(args)).map_err(|error| refused(error.to_string(), 1))
}

pub fn save(args: &CliArgs, store: &NativeStore) -> CommandResult {
    leko_core::store::save(&store_path(args), store).map_err(|error| refused(error.to_string(), 1))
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

pub fn dispatch(args: &CliArgs, out: &mut dyn Write, err: &mut dyn Write) -> CommandResult {
    match args.command.as_str() {
        "create-rule" => create_rule::run(args, out),
        "list-rules" => list_rules::run(args, out),
        "show-rule" => show_rule::run(args, out),
        "edit-rule" | "delete-rule" | "queue-edit" | "cancel-edit" => edit_rule::run(args, out),
        "request-pass" => request_pass::run(args, out),
        "check-status" => check_status::run(args, out),
        "countdowns" => check_status::countdowns(args, out),
        "evaluate-rule" => check_status::run(args, out),
        "add-custom-rule" => custom_rules::add::run(args, out),
        "list-custom-rules" => custom_rules::list::run(args, out, err),
        "toggle-custom-rule" | "remove-custom-rule" => custom_rules::change::run(args, out),
        "list-packs" => custom_rules::packs::list(args, out),
        "enable-pack" | "disable-pack" => custom_rules::packs::change(args, out),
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
