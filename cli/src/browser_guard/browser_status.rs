//! `leko browser-status [--json]`: each running known browser as Protected, Unprotected, Starting up
//! or Closing in N s, with the age of its last heartbeat. It reads the enforcer's status file when
//! that is current, and otherwise judges live from the running apps and heartbeat files.

use std::io::Write;
use std::path::Path;

use leko_core::enforcement::browser_guard::{
    heartbeat_dir, read_json, speakable_name, status_path, BrowserProtection, BrowserStatusEntry, GuardStatus, JsonRead, STARTUP_GRACE_MS,
};

use super::guard_tick::Observed;
use super::browser_discovery::BrowserDiscovery;
use super::running_browsers::{observe_running_browsers, AppSystem, MacosApps};
use leko_platform_macos::browser_host::bundle_facts::read_bundle_facts;
use super::wall_clock_ms;
use crate::arguments::{CliArgs, EXIT_USAGE};

pub const USAGE: &str = "Usage: leko browser-status [--json]";

type CommandResult = Result<(), (String, i32)>;

/// Judge live, with no countdowns: used when the enforcer's status file is missing or old.
fn live_entries(system: &dyn AppSystem, support_dir: &Path, now_ms: i64) -> Result<Vec<BrowserStatusEntry>, String> {
    let apps = system.running_apps()?;
    let running = BrowserDiscovery::default().find(&apps, std::process::id() as i32, &read_bundle_facts);
    let mut problems = Vec::new();
    let observed = observe_running_browsers(&running, &heartbeat_dir(support_dir), now_ms, &mut problems);
    Ok(observed.iter().map(|item| live_entry(item, now_ms)).collect())
}

fn live_entry(item: &Observed, now_ms: i64) -> BrowserStatusEntry {
    let young = item.launched_ms.is_some_and(|launched| now_ms - launched < STARTUP_GRACE_MS);
    let protection = if item.protected {
        BrowserProtection::Protected
    } else if young {
        BrowserProtection::StartingUp
    } else {
        BrowserProtection::Unprotected
    };
    BrowserStatusEntry {
        bundle_id: item.bundle_id.clone(),
        name: item.name.clone(),
        pid: item.pid,
        protection,
        heartbeat_age_ms: item.heartbeat_age_ms,
        closing_in_s: None,
    }
}

fn seconds(age_ms: i64) -> i64 {
    (age_ms.max(0) + 500) / 1000
}

/// One plain line for a browser, for example `Vivaldi  Protected  last heartbeat 3 s ago`.
pub fn entry_line(entry: &BrowserStatusEntry) -> String {
    let name = speakable_name(&entry.name);
    let age = entry.heartbeat_age_ms.map(|ms| format!("last heartbeat {} s ago", seconds(ms)));
    let state = match entry.protection {
        BrowserProtection::Protected => "Protected".to_string(),
        BrowserProtection::Unprotected => "Unprotected".to_string(),
        BrowserProtection::StartingUp => "Starting up".to_string(),
        BrowserProtection::Closing => format!("Closing in {} s", entry.closing_in_s.unwrap_or(0)),
    };
    match (entry.protection, age) {
        (BrowserProtection::Unprotected, None) => format!("{name}  {state}  no heartbeat"),
        (_, Some(age)) => format!("{name}  {state}  {age}"),
        (_, None) => format!("{name}  {state}"),
    }
}

fn write_line(out: &mut dyn Write, text: &str) -> CommandResult {
    writeln!(out, "{text}").map_err(|error| (error.to_string(), 1))
}

pub fn run_with(args: &CliArgs, out: &mut dyn Write, support_dir: &Path, system: &dyn AppSystem, now_ms: i64) -> CommandResult {
    let bad_flag = args.flags.keys().any(|name| name != "json");
    if bad_flag || !args.positional.is_empty() || args.subcommand.is_some() {
        return Err((USAGE.to_string(), EXIT_USAGE));
    }
    let from_file = match read_json::<GuardStatus>(&status_path(support_dir)) {
        JsonRead::Ok(status) if status.is_current(now_ms) => Some(status.browsers),
        _ => None,
    };
    let entries = match from_file {
        Some(entries) => entries,
        None => live_entries(system, support_dir, now_ms).map_err(|message| (message, 1))?,
    };
    if args.flags.contains_key("json") {
        let text = serde_json::to_string(&entries).map_err(|error| (error.to_string(), 1))?;
        return write_line(out, &text);
    }
    if entries.is_empty() {
        return write_line(out, "No known browser is running.");
    }
    for entry in &entries {
        write_line(out, &entry_line(entry))?;
    }
    Ok(())
}

pub fn run(args: &CliArgs, out: &mut dyn Write) -> CommandResult {
    run_with(args, out, &leko_core::store::default_pill_config_dir(), &MacosApps, wall_clock_ms())
}
