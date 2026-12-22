use std::io::Write;
use std::path::PathBuf;

use serde_json::{json, Value};

use crate::arguments::{CliArgs, EXIT_USAGE};
use crate::browser_guard::{host_install, wall_clock_ms};
use crate::daily_driver::pill_config;
use crate::daily_driver::{binaries, launch_agents, Paths};

pub const AGENT_USAGE: &str = "Usage: leko agent install [--write] [--bin-dir DIR] [--json] | uninstall [--write] [--json] | status [--json]";
pub const SETTINGS_USAGE: &str = "Usage: leko settings theme <light|dark> | anchor <bottom-center|bottom-left|bottom-right|top-center|top-left|top-right> | thread-corner <bottom-right|bottom-left> | quiet-timer <on|off> | timer-threshold <MINUTES> | show [--json]";

type CommandResult = Result<(), (String, i32)>;

fn emit(args: &CliArgs, out: &mut dyn Write, value: Value, text: &str) -> CommandResult {
    let line = if args.flags.contains_key("json") {
        value.to_string()
    } else {
        text.to_string()
    };
    writeln!(out, "{}", line).map_err(|e| (e.to_string(), 1))
}

fn with_bin_dir(paths: &Paths, args: &CliArgs) -> Result<Paths, String> {
    let mut result = paths.clone();
    if let Some(dir) = args.flags.get("bin-dir") {
        result.bin_dir = PathBuf::from(dir);
    }
    Ok(result)
}

pub fn agent(args: &CliArgs, out: &mut dyn Write, err: &mut dyn Write, paths: &Paths) -> CommandResult {
    let action = args.subcommand.as_deref().unwrap_or("");
    if !args.positional.is_empty() || !["install", "uninstall", "status"].contains(&action) {
        return Err((AGENT_USAGE.to_string(), EXIT_USAGE));
    }
    let paths = match with_bin_dir(paths, args) {
        Ok(value) => value,
        Err(message) => return Err((message, EXIT_USAGE)),
    };
    let write = args.flags.contains_key("write");
    match action {
        "install" => {
            let plans = launch_agents::plan(&paths);
            let labels: Vec<&str> = plans.iter().map(|p| p.label).collect();
            if !write {
                return emit(
                    args, out,
                    json!({"command":"agent","action":"install","applied":false,"planned":labels}),
                    "Preview: no plists or binaries were changed.",
                );
            }
            if let Err(message) = launch_agents::check(&paths, &plans) {
                return Err((message, 1));
            }
            let (files, same) = launch_agents::write_all(&paths, &plans)
                .map_err(|message| (message, 1))?;
            let links = binaries::install(&paths).map_err(|message| (message, 1))?;
            let host = host_install::repair_manifests(&paths.home, &paths.bin_dir.join("leko-nmh"), wall_clock_ms())
                .map_err(|message| (message, 1))?;
            let loaded = launch_agents::load(&paths, &plans);
            for note in &loaded {
                if note.starts_with("load deferred") {
                    let _ = writeln!(err, "{}", note);
                }
            }
            emit(
                args, out,
                json!({"command":"agent","action":"install","applied":true,"written":files,"unchanged":same,"binaries":{"changed":links.0,"unchanged":links.1},"loaded":loaded,"hostManifests":host}),
                &format!("Installed {} service(s); unchanged {}; binaries {:?}/{:?}. {}", files.len(), same.len(), links.0, links.1, host),
            )
        }
        "uninstall" => {
            if !write {
                return emit(
                    args, out,
                    json!({"command":"agent","action":"uninstall","applied":false,"planned":crate::daily_driver::LABELS}),
                    "Preview: no plists or symlinks were removed.",
                );
            }
            let removed = launch_agents::uninstall(&paths);
            let links = binaries::uninstall(&paths);
            emit(
                args, out,
                json!({"command":"agent","action":"uninstall","applied":true,"removed":removed,"binaries":links}),
                &format!("Removed service plists {:?} and symlinks {:?}.", removed, links),
            )
        }
        "status" => {
            let services: Vec<Value> = launch_agents::status(&paths)
                .into_iter()
                .map(|item| json!({
                    "label": item.label,
                    "present": item.present,
                    "plist": item.plist.display().to_string(),
                }))
                .collect();
            let summary = services
                .iter()
                .map(|item| format!("{}: {}", item["label"], if item["present"] == true { "present" } else { "absent" }))
                .collect::<Vec<_>>()
                .join("; ");
            emit(
                args, out,
                json!({"command":"agent","action":"status","services":services}),
                &summary,
            )
        }
        _ => Err((AGENT_USAGE.to_string(), EXIT_USAGE)),
    }
}

pub fn settings(args: &CliArgs, out: &mut dyn Write, paths: &Paths) -> CommandResult {
    let setting = args.subcommand.as_deref().unwrap_or("");
    let keys = ["theme", "anchor", "thread-corner", "quiet-timer", "timer-threshold", "show"];
    if !keys.contains(&setting) {
        return Err((SETTINGS_USAGE.to_string(), EXIT_USAGE));
    }
    let path = paths.pill_config_path();
    if setting == "show" {
        if !args.positional.is_empty() {
            return Err((SETTINGS_USAGE.to_string(), EXIT_USAGE));
        }
        let (value, corrupt) = pill_config::read(&path);
        return emit(
            args, out,
            json!({"command":"settings","setting":"show","config":value,"corrupt":corrupt,"path":path.display().to_string()}),
            &format!("Theme: {}; anchor: {}; thread corner: {}; quiet timer: {}; threshold: {} minute(s).",
                value["theme"], value["anchor"], value["threadCorner"], value["quietTimer"], value["timerThresholdMinutes"]),
        );
    }
    if args.positional.len() != 1 {
        return Err((SETTINGS_USAGE.to_string(), EXIT_USAGE));
    }
    let key = match setting {
        "thread-corner" => "threadCorner",
        "quiet-timer" => "quietTimer",
        "timer-threshold" => "timerThresholdMinutes",
        other => other,
    };
    let raw = &args.positional[0];
    let result = pill_config::update(&path, key, raw).map_err(|message| (message, 1))?;
    emit(
        args, out,
        json!({"command":"settings","setting":setting,"value":result.value[key],"changed":result.changed,"positionCleared":result.position_cleared,"path":path.display().to_string()}),
        &format!("{} set to {}{}.", setting, raw, if result.changed { "" } else { " (unchanged)" }),
    )
}
