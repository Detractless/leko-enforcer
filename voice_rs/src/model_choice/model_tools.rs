//! Which of the three tools are set up on this Mac. The Teacher's finder looks for each one; the
//! ones found are saved as `modelTools` in `pill-config.json`. A pick of a tool that is not found
//! is refused, and a saved choice whose tool is gone goes back to Instant at start.

use std::path::{Path, PathBuf};

use serde_json::json;
use toml::{Table, Value};

use super::chosen_model::{load, save, write_key, INSTANT};
use crate::teacher::settings::{resolve, Settings};
use crate::teacher::{cli_finder, policy};

pub const KEY: &str = "modelTools";
/// The tools that can be picked, in the order the list is saved.
pub const TOOLS: [&str; 3] = ["claude", "gemini", "codex"];

/// The policy's settings for one tool. The Teacher's own file and switch are not read.
pub fn settings_for(tool: &str) -> Option<Settings> {
    let mut file = Table::new();
    file.insert("cli_backend".to_string(), Value::String(tool.to_string()));
    resolve(policy::compiled(), Some(&file)).ok()
}

/// The settings and the path of one tool, or None when it is not found.
pub fn find_tool(tool: &str) -> Option<(Settings, PathBuf)> {
    let settings = settings_for(tool)?;
    let cli = cli_finder::find(&settings)?;
    Some((settings, cli))
}

/// The tools `look` says are there, in list order.
pub fn found_with(look: &dyn Fn(&str) -> bool) -> Vec<String> {
    TOOLS.iter().filter(|tool| look(tool)).map(|tool| tool.to_string()).collect()
}

/// The tools found now.
pub fn found() -> Vec<String> {
    found_with(&|tool| find_tool(tool).is_some())
}

/// Looks for the tools and saves the list next to the other keys. Returns what was found.
pub fn refresh_with(path: &Path, look: &dyn Fn(&str) -> bool) -> Vec<String> {
    let tools = found_with(look);
    if let Err(why) = write_key(path, KEY, json!(tools)) {
        eprintln!("[leko-voice] pill-config: the tool list was not saved: {why}");
    }
    tools
}

/// What a pick came to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Picked {
    Saved,
    Refused,
}

/// A pick of `name`: the tools are looked for again, a missing tool is refused and the choice
/// stays as it was.
pub fn pick_with(path: &Path, name: &str, look: &dyn Fn(&str) -> bool) -> Picked {
    let tools = refresh_with(path, look);
    if name != INSTANT && !tools.iter().any(|t| t == name) {
        eprintln!("[leko-voice] model: {name} is not set up, the choice stays");
        return Picked::Refused;
    }
    if save(path, name).is_ok() { Picked::Saved } else { Picked::Refused }
}

pub fn pick(path: &Path, name: &str) -> Picked {
    pick_with(path, name, &|tool| find_tool(tool).is_some())
}

/// At start: the tools are looked for, and a saved choice whose tool is gone becomes Instant.
pub fn start_with(path: &Path, look: &dyn Fn(&str) -> bool) {
    let tools = refresh_with(path, look);
    let chosen = load(path);
    if chosen != INSTANT && !tools.iter().any(|t| t == chosen) {
        eprintln!("[leko-voice] model: {chosen} is gone, back to {INSTANT}");
        let _ = save(path, INSTANT);
    }
}

pub fn start(path: &Path) {
    start_with(path, &|tool| find_tool(tool).is_some());
    super::model_list::refresh(path);
    super::picked_model::settle(path);
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value as Json;

    fn disk(path: &Path) -> Json {
        serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
    }

    #[test]
    fn the_found_tools_are_saved_as_a_list_and_a_missing_tool_is_left_out() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("pill-config.json");
        std::fs::write(&path, r#"{"theme":"light","chosenModel":"claude","custom":7}"#).unwrap();
        let only = |names: &'static [&str]| move |tool: &str| names.contains(&tool);
        assert_eq!(refresh_with(&path, &only(&["codex", "claude"])), vec!["claude", "codex"]);
        let cfg = disk(&path);
        assert_eq!(cfg["modelTools"], json!(["claude", "codex"]));
        assert_eq!((cfg["theme"].as_str(), cfg["chosenModel"].as_str(), cfg["custom"].as_i64()), (Some("light"), Some("claude"), Some(7)));
        // A tool installed later shows up on the next look.
        refresh_with(&path, &only(&["claude", "gemini", "codex"]));
        assert_eq!(disk(&path)["modelTools"], json!(["claude", "gemini", "codex"]));
        refresh_with(&path, &only(&[]));
        assert_eq!(disk(&path)["modelTools"], json!([]));
        // The real finder names the three tools of the policy.
        assert!(TOOLS.iter().all(|t| settings_for(t).is_some()), "every tool has policy settings");
    }

    #[test]
    fn a_pick_of_a_missing_tool_is_refused_and_a_saved_one_goes_back_to_instant() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("pill-config.json");
        std::fs::write(&path, r#"{"theme":"dark"}"#).unwrap();
        let claude_only = |tool: &str| tool == "claude";
        assert_eq!(pick_with(&path, "gemini", &claude_only), Picked::Refused);
        assert_eq!(load(&path), "instant", "the choice stays as it was");
        assert_eq!(pick_with(&path, "claude", &claude_only), Picked::Saved);
        assert_eq!(load(&path), "claude");
        assert_eq!(pick_with(&path, "codex", &claude_only), Picked::Refused);
        assert_eq!(load(&path), "claude", "a refused pick leaves the old choice");
        assert_eq!(pick_with(&path, "instant", &|_| false), Picked::Saved, "Instant needs no tool");
        assert_eq!(load(&path), "instant");
        // A saved choice whose tool is gone at start goes back to Instant; one that is there stays.
        pick_with(&path, "claude", &claude_only);
        start_with(&path, &claude_only);
        assert_eq!(load(&path), "claude");
        start_with(&path, &|_| false);
        assert_eq!(load(&path), "instant");
        assert_eq!(disk(&path)["modelTools"], json!([]));
        assert_eq!(disk(&path)["theme"], "dark");
    }
}
