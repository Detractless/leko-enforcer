//! One test target for the website rule commands: custom website rules and policy packs.

mod browser_discovery;
mod browser_guard_decisions;
mod browser_status_cli;
mod custom_rules_cli;
mod guard_fakes;
mod policy_packs_cli;
mod zero_rules_packs;

use std::path::Path;

#[path = "../cli_call/mod.rs"]
mod cli_call;
use cli_call::call;

/// The fixed time every command of these tests runs at.
const AT: &str = "2026-01-01T00:00:00Z";

/// The arguments with the store named, so the live rules file is never touched, and `--at`
/// added unless the command is an unlock command (the flag in front says which).
fn on_store<'a>(store: &'a Path, args: &[&'a str]) -> (bool, Vec<&'a str>) {
    let unlock = leko_cli::commands::proofs::UNLOCK_COMMANDS.contains(&leko_cli::arguments::current_command(args[0]).as_str());
    let mut all = vec![args[0], "--store", store.to_str().unwrap()];
    if !unlock {
        all.extend(["--at", AT]);
    }
    all.extend_from_slice(&args[1..]);
    (unlock, all)
}
