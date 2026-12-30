//! The border between the page and Rust: the fixed list of requests the page may send, read
//! strictly, and the answer to each. No request can name a file or a folder.

use std::fs::OpenOptions;
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use leko_core::app_catalog::{AppCatalog, InstalledApp};
use leko_core::io::clock_mark::system_proof_now;
use leko_core::store::rules_path_in;
use serde::Deserialize;
use serde_json::{json, Value};

use crate::rule_publishing::{Desk, Reply};
use crate::rule_status::{enforced, report, Drawn};
use crate::rule_translation::Part;
use crate::workspace_file::{Saved, WorkspaceFile};

/// A canvas with thousands of rules is far below this.
const LARGEST_MESSAGE: usize = 32 * 1024 * 1024;

/// Everything the page may ask. An unknown name or an extra field is refused.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
pub enum Request {
    SaveCanvas { key: Saved, value: Value },
    ListApps {},
    RuleStatus { rules: Vec<Drawn> },
    Publish { uid: String, parts: Vec<Part> },
    SwitchRule { uid: String, on: bool },
    RemoveRule { uid: String },
    StartUnlock { uid: String },
    StartSession { uid: String },
    Export { text: String },
    PageError { text: String },
    FlushDone { reason: String },
}

/// Reads one message. The number comes back even for a bad request, so the page gets its answer.
pub fn read(message: &str) -> Result<(u64, Request), (Option<u64>, String)> {
    if message.len() > LARGEST_MESSAGE {
        return Err((None, "The request is too large.".to_string()));
    }
    let Ok(Value::Object(mut fields)) = serde_json::from_str(message) else {
        return Err((None, "The request can’t be read.".to_string()));
    };
    let Some(id) = fields.remove("id").and_then(|id| id.as_u64()) else {
        return Err((None, "The request has no number.".to_string()));
    };
    let Some(Value::String(ask)) = fields.remove("ask") else {
        return Err((Some(id), "The request has no name.".to_string()));
    };
    let mut named = serde_json::Map::new();
    named.insert(ask, Value::Object(fields));
    match serde_json::from_value(Value::Object(named)) {
        Ok(request) => Ok((id, request)),
        Err(error) => Err((Some(id), format!("Leko doesn’t take this request: {error}"))),
    }
}

/// The files behind the page: the canvas file, the rules file and the list of installed apps.
pub struct Answers {
    canvas: WorkspaceFile,
    rules_path: PathBuf,
    catalog: AppCatalog,
    scanned: bool,
    practice: bool,
    downloads: PathBuf,
}

impl Answers {
    /// `folder` is Leko's own folder, or a practice folder when `practice` is set.
    pub fn new(folder: &Path, practice: bool, downloads: PathBuf) -> Answers {
        Answers::with_catalog(folder, practice, downloads, AppCatalog::system(folder))
    }

    pub fn with_catalog(folder: &Path, practice: bool, downloads: PathBuf, catalog: AppCatalog) -> Answers {
        let stamp = system_proof_now().moment.utc.to_rfc3339();
        Answers {
            canvas: WorkspaceFile::open(folder, &stamp),
            rules_path: rules_path_in(folder),
            catalog,
            scanned: false,
            practice,
            downloads,
        }
    }

    /// The script that gives the page its saved state before anything else runs.
    pub fn start_state(&self) -> String {
        let (enforced, problem) = match enforced(&self.canvas, &self.rules_path) {
            Ok(enforced) => (enforced, None),
            Err(why) => (Vec::new(), Some(why)),
        };
        let state = json!({
            "workspace": self.canvas.read(Saved::Workspace),
            "preferences": self.canvas.read(Saved::Preferences),
            "notice": self.canvas.notice().map(str::to_string).or(problem),
            "savesRefused": self.canvas.saves_refused(),
            "practice": self.practice,
            "enforced": enforced,
        });
        format!("window.lekoStart={state};")
    }

    /// The installed apps. The first call scans; later ones only look for changed folders.
    fn apps(&mut self) -> Arc<Vec<InstalledApp>> {
        if self.scanned {
            self.catalog.rescan_if_changed();
        } else {
            self.catalog.start_now();
            self.scanned = true;
        }
        self.catalog.apps()
    }

    fn desk(&mut self, change: impl FnOnce(&mut Desk) -> Reply) -> Result<Value, String> {
        let at = system_proof_now();
        let mut desk = Desk { canvas: &mut self.canvas, rules_path: &self.rules_path, at: &at };
        to_json(&change(&mut desk))
    }

    /// Answers one request. An error is a sentence the page can show.
    pub fn answer(&mut self, request: Request) -> Result<Value, String> {
        match request {
            Request::SaveCanvas { key, value } => self.canvas.keep(key, value).map(|()| Value::Null),
            Request::ListApps {} => {
                let apps = self.apps();
                Ok(apps.iter().filter(|app| !app.bundle_id.is_empty()).map(|app| json!({ "name": app.name, "id": app.bundle_id })).collect())
            }
            Request::RuleStatus { rules } => {
                let apps = self.apps();
                to_json(&report(&rules, &self.canvas, &self.rules_path, &apps, &system_proof_now().moment)?)
            }
            Request::Publish { uid, parts } => {
                known(&uid)?;
                let apps = self.apps();
                self.desk(|desk| desk.publish(&uid, &parts, &apps))
            }
            Request::SwitchRule { uid, on } => self.desk(|desk| desk.switch(&uid, on)),
            Request::RemoveRule { uid } => self.desk(|desk| desk.remove(&uid)),
            Request::StartUnlock { uid } => self.desk(|desk| desk.start_unlock(&uid)),
            Request::StartSession { uid } => self.desk(|desk| desk.start_session(&uid)),
            Request::Export { text } => export(&self.downloads, &text).map(Value::String),
            // The window itself listens to these two.
            Request::PageError { .. } | Request::FlushDone { .. } => Ok(Value::Null),
        }
    }
}

fn to_json(value: &impl serde::Serialize) -> Result<Value, String> {
    serde_json::to_value(value).map_err(|error| error.to_string())
}

/// The page makes the ids of drawn rules; a new link only takes one of that shape.
fn known(uid: &str) -> Result<(), String> {
    let plain = (1..=100).contains(&uid.len()) && uid.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_'));
    if plain { Ok(()) } else { Err("This rule has an id Leko can’t use.".to_string()) }
}

/// Writes the exported canvas under a free name and gives the name back. It never writes over a file.
fn export(folder: &Path, text: &str) -> Result<String, String> {
    if serde_json::from_str::<Value>(text).is_err() {
        return Err("The export isn’t a readable canvas.".to_string());
    }
    for n in 1..1000 {
        let name = if n == 1 { "Leko-rules.json".to_string() } else { format!("Leko-rules-{n}.json") };
        match OpenOptions::new().write(true).create_new(true).open(folder.join(&name)) {
            Ok(mut file) => return file.write_all(text.as_bytes()).map(|()| name).map_err(|error| error.to_string()),
            Err(error) if error.kind() == ErrorKind::AlreadyExists => {}
            Err(error) => return Err(error.to_string()),
        }
    }
    Err("There are already too many exports in the Downloads folder.".to_string())
}
