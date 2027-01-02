//! Runs `leko-canvas --check` once for a test file and hands out its results by name.

use std::process::Command;
use std::sync::OnceLock;

use serde_json::Value;

fn said() -> &'static str {
    static SAID: OnceLock<String> = OnceLock::new();
    SAID.get_or_init(|| {
        let run = Command::new(env!("CARGO_BIN_EXE_leko-canvas")).arg("--check").output().unwrap();
        format!("{}{}", String::from_utf8_lossy(&run.stdout), String::from_utf8_lossy(&run.stderr))
    })
}

/// Every result with this name must be there, as often as the check looks at it, and be fine.
pub fn passed(name: &str, times: usize) {
    let start = format!("{name}: ");
    let results: Vec<_> = said().lines().filter_map(|line| line.strip_prefix(&start)).collect();
    assert_eq!(results, vec!["ok"; times], "{name}, in:\n{}", said());
}

/// Nothing went wrong in the page or in the check itself.
#[allow(dead_code)]
pub fn no_trouble() {
    for name in ["page errors: ", "Page error: ", "script: ", "time: "] {
        assert!(!said().lines().any(|line| line.starts_with(name)), "{}", said());
    }
}

/// What the window was made of: "glass", "glass reduced" or "glass again".
#[allow(dead_code)]
pub fn glass(name: &str) -> Value {
    let start = format!("{name}: ");
    let line = said().lines().find_map(|line| line.strip_prefix(&start));
    serde_json::from_str(line.unwrap_or_else(|| panic!("no {name}, in:\n{}", said()))).unwrap()
}
