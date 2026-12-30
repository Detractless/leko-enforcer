//! Rule descriptions, kept in their own file beside the rules file. The rules file refuses
//! fields it does not know, so a description can never live in it. A description belongs to a
//! rule by its id and creation time together: a new rule that reuses an id never inherits it,
//! and a deleted rule that comes back keeps it.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::error::{CoreError, CoreResult};
use crate::store::atomic;

/// The most characters a description may have.
pub const MAX_CHARS: usize = 200;
/// The most descriptions kept; the oldest go first.
const MAX_KEPT: usize = 1000;
const FILE_NAME: &str = "rule-descriptions.json";

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Entry {
    pub id: String,
    pub created_at: String,
    pub text: String,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
struct Form {
    version: u32,
    descriptions: Vec<Entry>,
}

/// What was read: the descriptions, and one plain line when the file was damaged.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Descriptions {
    pub entries: Vec<Entry>,
    pub damaged: Option<String>,
}

/// The descriptions file that goes with a rules file.
pub fn path_for(rules_path: &Path) -> PathBuf {
    rules_path.with_file_name(FILE_NAME)
}

/// One paragraph: line breaks and runs of spaces become one space, the ends are trimmed.
/// Everything else (capitals, emoji, punctuation) stays as typed.
pub fn clean(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// True when `text` fits the limit once cleaned.
pub fn fits(text: &str) -> bool {
    clean(text).chars().count() <= MAX_CHARS
}

const DAMAGED_LINE: &str = "The descriptions file could not be read, so it was kept as it is and the plain descriptions show.";

/// Reads the descriptions. This never fails: only a missing file is empty. A file that is there
/// but cannot be read or understood is left as it is, empty here, with a plain line saying so.
pub fn load(rules_path: &Path) -> Descriptions {
    let path = path_for(rules_path);
    let damaged = || Descriptions { entries: Vec::new(), damaged: Some(DAMAGED_LINE.to_string()) };
    let bytes = match std::fs::read(&path) {
        Ok(bytes) => bytes,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Descriptions::default(),
        Err(_) => return damaged(),
    };
    match serde_json::from_slice::<Form>(&bytes) {
        Ok(form) => Descriptions { entries: form.descriptions, damaged: None },
        Err(_) => damaged(),
    }
}

impl Descriptions {
    /// The words saved for the rule with this id and creation time.
    pub fn text_for(&self, id: &str, created_at: &str) -> Option<&str> {
        self.entries.iter().find(|e| e.id == id && e.created_at == created_at).map(|e| e.text.as_str())
    }
}

fn aside_path(path: &Path) -> PathBuf {
    (1..)
        .map(|n| path.with_file_name(format!("rule-descriptions.damaged-{n}.json")))
        .find(|p| !p.exists())
        .expect("an unused name")
}

/// Saves `text` for the rule (an empty text clears it). Over the limit saves nothing. A damaged
/// file is moved aside, never overwritten, before the new one is written whole.
pub fn save(rules_path: &Path, id: &str, created_at: &str, text: &str) -> CoreResult<()> {
    let text = clean(text);
    if text.chars().count() > MAX_CHARS {
        return Err(CoreError::InvalidInput(format!("a description has at most {MAX_CHARS} characters")));
    }
    let path = path_for(rules_path);
    let _lock = atomic::lock(&path)?;
    let mut now = load(rules_path);
    if now.damaged.is_some() {
        std::fs::rename(&path, aside_path(&path))
            .map_err(|_| CoreError::Io("The old descriptions file could not be moved aside, so nothing was saved.".to_string()))?;
    }
    now.entries.retain(|e| e.id != id);
    if !text.is_empty() {
        now.entries.push(Entry { id: id.to_string(), created_at: created_at.to_string(), text });
    }
    let skip = now.entries.len().saturating_sub(MAX_KEPT);
    now.entries.drain(..skip);
    let bytes = serde_json::to_vec_pretty(&Form { version: 1, descriptions: now.entries })
        .map_err(|e| CoreError::Parse(e.to_string()))?;
    atomic::save_bytes(&path, &bytes)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::NativeStore;

    fn folder(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("leko-desc-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn descriptions_live_in_their_own_file_and_the_rules_file_stays_the_same() {
        let dir = folder("own");
        let rules = dir.join("rules.json");
        atomic::save(&rules, &NativeStore::empty()).unwrap();
        let before = std::fs::read(&rules).unwrap();

        save(&rules, "rule-001", "t1", "Keeps me off video at work").unwrap();
        assert_eq!(std::fs::read(&rules).unwrap(), before, "the rules file is not touched");
        assert!(NativeStore::from_bytes(&before).is_ok(), "an older reader still opens it");
        assert!(path_for(&rules).exists() && path_for(&rules) != rules);
        assert_eq!(load(&rules).text_for("rule-001", "t1"), Some("Keeps me off video at work"));
        assert_eq!(load(&rules).text_for("rule-001", "t2"), None, "a reused id inherits nothing");
        assert!(!dir.join(".rule-descriptions.json.tmp").exists(), "no temp file is left");

        save(&rules, "rule-001", "t1", "").unwrap();
        assert_eq!(load(&rules).text_for("rule-001", "t1"), None);
        assert!(save(&rules, "rule-001", "t1", &"x".repeat(MAX_CHARS + 1)).is_err());
        assert_eq!(clean("a\n\nb  c"), "a b c");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_file_that_cannot_be_read_is_damaged_and_never_written_over() {
        let dir = folder("unreadable");
        let rules = dir.join("rules.json");
        // A folder where the file belongs: reading it fails with something other than NotFound.
        std::fs::create_dir_all(path_for(&rules)).unwrap();
        std::fs::write(path_for(&rules).join("keep.txt"), b"mine").unwrap();
        assert!(load(&rules).damaged.is_some(), "only a missing file counts as no file");
        save(&rules, "rule-001", "t1", "Fresh").unwrap();
        assert_eq!(std::fs::read(dir.join("rule-descriptions.damaged-1.json").join("keep.txt")).unwrap(), b"mine", "the old one is kept");
        assert_eq!(load(&rules).text_for("rule-001", "t1"), Some("Fresh"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_damaged_description_file_is_kept_and_reported() {
        let dir = folder("bad");
        let rules = dir.join("rules.json");
        assert_eq!(load(&rules), Descriptions::default(), "a missing file is normal");

        std::fs::write(path_for(&rules), b"{ not json").unwrap();
        let read = load(&rules);
        assert!(read.entries.is_empty() && read.damaged.as_deref().is_some_and(|l| !l.contains('\n')));
        assert_eq!(std::fs::read(path_for(&rules)).unwrap(), b"{ not json", "kept as it is");

        save(&rules, "rule-002", "t1", "Fresh words").unwrap();
        assert_eq!(std::fs::read(dir.join("rule-descriptions.damaged-1.json")).unwrap(), b"{ not json");
        let read = load(&rules);
        assert_eq!((read.damaged.clone(), read.text_for("rule-002", "t1")), (None, Some("Fresh words")));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
