use std::fs;
use std::io::Write;
use std::path::PathBuf;

use serde_json::json;

use crate::arguments::CliArgs;
use crate::services::output_human;

type CommandResult = Result<(), (String, i32)>;

fn refused(message: String) -> (String, i32) {
    (message, 1)
}

fn emit(value: serde_json::Value, text: &str, args: &CliArgs, out: &mut dyn Write) -> CommandResult {
    if args.flags.contains_key("json") {
        writeln!(out, "{}", value).map_err(|e| refused(e.to_string()))?;
    } else {
        output_human::message(text, out).map_err(refused)?;
    }
    Ok(())
}

fn settings_path(args: &CliArgs) -> PathBuf {
    args.flags
        .get("settings")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("leko-settings.json"))
}

fn settings(args: &CliArgs, out: &mut dyn Write) -> CommandResult {
    let path = settings_path(args);
    let zone = args.flags.get("zone").cloned().unwrap_or_else(|| "UTC".to_string());
    let value = json!({
        "store_path": args.flags.get("rules-file").cloned().unwrap_or_else(|| "leko-rules.json".to_string()),
        "zone": zone,
        "shadow_mode": false,
        "nsfw": false,
        "nsfw_overridable": false,
    });
    if args.flags.contains_key("write") {
        let bytes = serde_json::to_vec_pretty(&value).map_err(|e| refused(e.to_string()))?;
        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() {
                fs::create_dir_all(parent).map_err(|e| refused(e.to_string()))?;
            }
        }
        let temp = path.with_extension("tmp");
        fs::write(&temp, &bytes).map_err(|e| refused(e.to_string()))?;
        fs::rename(&temp, &path).map_err(|e| refused(e.to_string()))?;
    }
    emit(value, &format!("Settings saved at {}.", path.display()), args, out)
}

pub fn run(args: &CliArgs, out: &mut dyn Write, err: &mut dyn Write) -> CommandResult {
    match args.command.as_str() {
        "settings" => settings(args, out),
        "agent" => {
            let paths = crate::daily_driver::Paths::from_env()
                .map_err(|message| refused(message))?;
            crate::daily_driver::commands::agent(args, out, err, &paths)
        }
        "enforce" => crate::services::enforcement_loop::enforce(args, out, err),
        _ => Err(refused("That command is not infrastructure.".to_string())),
    }
}
