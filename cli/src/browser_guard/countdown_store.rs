//! The countdown file: each countdown start and the last tick time, saved atomically so an
//! enforcer restart in the middle of a countdown resumes the time left. A missing or corrupt file
//! means no countdowns are resumed, so a browser gets a fresh 30 s countdown and is never closed
//! at once. A corrupt file is set aside, never overwritten.

use std::path::Path;

use leko_core::enforcement::browser_guard::guard_files::set_aside_corrupt;
use leko_core::enforcement::browser_guard::{read_json, write_json_atomic, JsonRead};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SavedCountdown {
    pub bundle_id: String,
    pub pid: i32,
    pub started_ms: i64,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CountdownFile {
    pub last_tick_ms: i64,
    pub countdowns: Vec<SavedCountdown>,
}

/// What loading found: the saved state if any, and a warning line when the file was unusable.
pub struct Loaded {
    pub file: Option<CountdownFile>,
    pub warning: Option<String>,
}

pub fn load_countdowns(path: &Path, now_ms: i64) -> Loaded {
    match read_json::<CountdownFile>(path) {
        JsonRead::Ok(file) => Loaded { file: Some(file), warning: None },
        JsonRead::Missing => Loaded { file: None, warning: None },
        JsonRead::Bad(reason) => {
            let moved = match set_aside_corrupt(path, now_ms) {
                Ok(aside) => format!("moved it to {}", aside.display()),
                Err(error) => format!("could not move it aside: {error}"),
            };
            Loaded {
                file: None,
                warning: Some(format!("Browser guard countdown file was unreadable ({reason}); {moved}. Starting fresh 30 second countdowns.")),
            }
        }
    }
}

pub fn save_countdowns(path: &Path, file: &CountdownFile) -> std::io::Result<()> {
    write_json_atomic(path, file)
}
