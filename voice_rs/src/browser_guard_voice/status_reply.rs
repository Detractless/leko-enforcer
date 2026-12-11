//! The spoken browser protection phrases: status and repair. Whole-word matching, so partial
//! words such as "unprotected" never trigger a reply.

use std::path::Path;

use leko_core::enforcement::browser_guard::guard_files::{read_json, status_path, GuardStatus};
use leko_core::enforcement::browser_guard::guard_speech::status_line;
use leko_core::enforcement::browser_guard::host_manifests::{host_binary_path, repair_host_manifests, repair_summary};

use crate::seal_gate::rule_match::{has_any, words};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ask {
    Status,
    Fix,
}

const STATUS_PHRASES: &[&str] = &["is my browser protected", "are my browsers protected", "browser protection status"];
const FIX_PHRASES: &[&str] = &["fix browser protection"];
const REPAIR_FAILED: &str = "I could not fix browser protection. Please try again.";

/// Which browser protection phrase a sentence holds, if any.
pub fn ask_kind(text: &str) -> Option<Ask> {
    let said = words(text);
    if has_any(&said, FIX_PHRASES) {
        Some(Ask::Fix)
    } else if has_any(&said, STATUS_PHRASES) {
        Some(Ask::Status)
    } else {
        None
    }
}

/// The reply for a sentence, from the enforcer's status file under `support` or a repair under
/// `home`. None when the sentence is not about browser protection.
pub fn reply(text: &str, support: &Path, home: &Path, now_ms: i64) -> Option<String> {
    Some(match ask_kind(text)? {
        Ask::Status => {
            let status = read_json::<GuardStatus>(&status_path(support)).ok();
            status_line(status.as_ref(), now_ms)
        }
        Ask::Fix => match repair_host_manifests(home, &host_binary_path(home), now_ms) {
            Ok(results) => repair_summary(&results),
            Err(_) => REPAIR_FAILED.to_string(),
        },
    })
}

fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_millis() as i64)
}

/// `reply` for the turn's support folder (the one holding its rules file, else the pill config
/// folder), the home folder and the real clock.
pub fn answer(text: &str, rules_path: &Path) -> Option<String> {
    ask_kind(text)?;
    let support = match rules_path.parent().filter(|p| !p.as_os_str().is_empty()) {
        Some(folder) => folder.to_path_buf(),
        None => leko_core::store::default_pill_config_dir(),
    };
    let home = std::env::var_os("HOME").map(std::path::PathBuf::from)?;
    reply(text, &support, &home, now_ms())
}
