//! The canvas file: the drawn spaces, the page settings, and which drawn rule belongs to which
//! rule of the blocker. It is saved whole or not at all, and a broken one is never overwritten.

use std::collections::BTreeMap;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use leko_core::store::atomic;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::rule_translation::Part;

pub const FILE_NAME: &str = "canvas-workspace.json";
const VERSION: u32 = 1;

/// A drawn rule that was handed to the blocker, with its parts as they were handed over.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Link {
    pub rule_id: String,
    pub parts: Vec<Part>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct Contents {
    version: u32,
    #[serde(default)]
    workspace: Option<Value>,
    #[serde(default)]
    preferences: Option<Value>,
    #[serde(default)]
    links: BTreeMap<String, Link>,
}

/// The two things the page may save.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Saved {
    Workspace,
    Preferences,
}

#[derive(Debug)]
pub struct WorkspaceFile {
    path: PathBuf,
    contents: Contents,
    /// Something the user has to know about the file, shown when the page opens.
    notice: Option<String>,
    refused: Option<String>,
}

impl WorkspaceFile {
    /// Opens the canvas file in `folder`. A missing one starts fresh. A broken one is moved aside
    /// under a new name; when even that fails, nothing is saved over it.
    pub fn open(folder: &Path, stamp: &str) -> WorkspaceFile {
        let path = folder.join(FILE_NAME);
        let contents = Contents { version: VERSION, workspace: None, preferences: None, links: BTreeMap::new() };
        let mut file = WorkspaceFile { path, contents, notice: None, refused: None };
        let bytes = match std::fs::read(&file.path) {
            Ok(bytes) => bytes,
            Err(error) if error.kind() == ErrorKind::NotFound => return file,
            Err(error) => {
                file.refuse(format!("Your canvas file can’t be read ({error}), so nothing you change here is saved."));
                return file;
            }
        };
        let version = serde_json::from_slice::<Value>(&bytes).ok().and_then(|value| value.get("version")?.as_u64());
        if version.is_some_and(|version| version > u64::from(VERSION)) {
            file.refuse("Your canvas file is from a newer Leko, so nothing you change here is saved.".to_string());
            return file;
        }
        match serde_json::from_slice(&bytes) {
            Ok(contents) => file.contents = contents,
            Err(_) => file.move_aside(stamp),
        }
        file
    }

    fn move_aside(&mut self, stamp: &str) {
        let digits: String = stamp.chars().filter(char::is_ascii_digit).take(14).collect();
        let kept = (1..100)
            .map(|n| if n == 1 { digits.clone() } else { format!("{digits}-{n}") })
            .map(|tag| self.path.with_file_name(format!("canvas-workspace.broken-{tag}.json")))
            .find(|path| !path.exists());
        let name = kept.as_ref().and_then(|path| path.file_name()).map(|name| name.to_string_lossy().to_string());
        match (kept, name) {
            (Some(kept), Some(name)) if std::fs::rename(&self.path, &kept).is_ok() => {
                self.notice = Some(format!("Your saved canvas could not be read. It is kept as {name}, and this is a fresh one."));
            }
            _ => self.refuse("Your saved canvas could not be read or moved aside, so nothing you change here is saved.".to_string()),
        }
    }

    fn refuse(&mut self, why: String) {
        self.notice = Some(why.clone());
        self.refused = Some(why);
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn notice(&self) -> Option<&str> {
        self.notice.as_deref()
    }

    pub fn saves_refused(&self) -> bool {
        self.refused.is_some()
    }

    pub fn read(&self, what: Saved) -> Option<&Value> {
        match what {
            Saved::Workspace => self.contents.workspace.as_ref(),
            Saved::Preferences => self.contents.preferences.as_ref(),
        }
    }

    pub fn keep(&mut self, what: Saved, value: Value) -> Result<(), String> {
        self.change(|contents| match what {
            Saved::Workspace => contents.workspace = Some(value),
            Saved::Preferences => contents.preferences = Some(value),
        })
    }

    pub fn links(&self) -> &BTreeMap<String, Link> {
        &self.contents.links
    }

    pub fn link(&mut self, uid: &str, link: Link) -> Result<(), String> {
        self.change(|contents| {
            contents.links.insert(uid.to_string(), link);
        })
    }

    pub fn unlink(&mut self, uid: &str) -> Result<(), String> {
        self.change(|contents| {
            contents.links.remove(uid);
        })
    }

    /// Changes the contents and saves them. When the save fails the contents go back.
    fn change(&mut self, edit: impl FnOnce(&mut Contents)) -> Result<(), String> {
        if let Some(why) = &self.refused {
            return Err(why.clone());
        }
        let before = self.contents.clone();
        edit(&mut self.contents);
        if self.contents == before {
            return Ok(());
        }
        let saved = serde_json::to_vec_pretty(&self.contents).map_err(|error| error.to_string());
        let saved = saved.and_then(|bytes| atomic::save_bytes(&self.path, &bytes).map_err(|error| error.to_string()));
        saved.map_err(|error| {
            self.contents = before;
            format!("Your canvas could not be saved: {error}")
        })
    }
}
