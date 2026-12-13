//! `app-catalog.json` in the support folder: the last finished scan, with the change time of every
//! folder the scan looked at. It is written to a temp file and renamed over the old one, so a
//! reader never sees half a file. A cache from an older version still loads; it only counts as
//! out of date.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::UNIX_EPOCH;

use serde::{Deserialize, Serialize};

use super::InstalledApp;

/// Bumped when the shape of the file changes; a lower number means the next scan rebuilds it.
pub const VERSION: u32 = 2;

/// Gives each save its own temp name (`app-catalog.json.PID.COUNTER.tmp`), so saves never collide.
static SAVES: AtomicUsize = AtomicUsize::new(0);
pub const FILE_NAME: &str = "app-catalog.json";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CachedApp {
    pub name: String,
    #[serde(default)]
    pub file_name: String,
    #[serde(default)]
    pub bundle_id: String,
    pub path: PathBuf,
}

/// A scanned folder and when it last changed (nanoseconds since 1970), None when it is missing.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FolderStamp {
    pub path: PathBuf,
    #[serde(default)]
    pub changed: Option<u128>,
}

/// Every field has a default, so a file written in any older shape still parses.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CacheFile {
    #[serde(default)]
    pub version: u32,
    #[serde(default)]
    pub apps: Vec<CachedApp>,
    #[serde(default)]
    pub folders: Vec<FolderStamp>,
}

/// What reading the cache gave.
#[derive(Debug, PartialEq, Eq)]
pub enum Loaded {
    /// No file: this is the first scan.
    Missing,
    /// An empty or unreadable file, already reported on stderr: a full scan takes its place.
    Broken,
    /// Written by an older version: usable for now, rebuilt by the next scan.
    Old(CacheFile),
    Current(CacheFile),
}

/// Reads the cache at `path`. A broken file is reported once, with its path.
pub fn load(path: &Path) -> Loaded {
    let bytes = match std::fs::read(path) {
        Ok(bytes) => bytes,
        Err(why) if why.kind() == std::io::ErrorKind::NotFound => return Loaded::Missing,
        Err(why) => return broken(path, &why.to_string()),
    };
    if bytes.iter().all(u8::is_ascii_whitespace) {
        return broken(path, "the file is empty");
    }
    match serde_json::from_slice::<CacheFile>(&bytes) {
        Ok(cache) if cache.version >= VERSION => Loaded::Current(cache),
        Ok(cache) => Loaded::Old(cache),
        Err(why) => broken(path, &why.to_string()),
    }
}

fn broken(path: &Path, why: &str) -> Loaded {
    eprintln!("[leko-voice] app cache {} is broken ({why}); scanning every folder instead", path.display());
    Loaded::Broken
}

/// Writes `cache` to a temp file next to `path`, then renames it into place.
pub fn save(path: &Path, cache: &CacheFile) -> std::io::Result<()> {
    if let Some(dir) = path.parent().filter(|d| !d.as_os_str().is_empty()) {
        std::fs::create_dir_all(dir)?;
    }
    let count = SAVES.fetch_add(1, Ordering::SeqCst);
    let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let temp = path.with_file_name(format!("{name}.{}.{count}.tmp", std::process::id()));
    let written = (|| {
        let mut file = std::fs::File::create(&temp)?;
        file.write_all(&serde_json::to_vec(cache).map_err(std::io::Error::other)?)?;
        file.sync_all()?;
        std::fs::rename(&temp, path)
    })();
    if written.is_err() {
        let _ = std::fs::remove_file(&temp);
    }
    written
}

/// When `folder` last changed, or None when it is not there.
pub fn changed_at(folder: &Path) -> Option<u128> {
    let time = std::fs::metadata(folder).ok()?.modified().ok()?;
    time.duration_since(UNIX_EPOCH).ok().map(|d| d.as_nanos())
}

/// The change time of each folder now. This only looks at the folders, it never opens them.
pub fn stamps(folders: &[PathBuf]) -> Vec<FolderStamp> {
    folders.iter().map(|path| FolderStamp { path: path.clone(), changed: changed_at(path) }).collect()
}

/// True when no stamped folder has changed, appeared or gone since it was stamped.
pub fn unchanged(stamped: &[FolderStamp]) -> bool {
    stamped.iter().all(|s| changed_at(&s.path) == s.changed)
}

impl From<&InstalledApp> for CachedApp {
    fn from(app: &InstalledApp) -> CachedApp {
        CachedApp { name: app.name.clone(), file_name: app.file_name.clone(), bundle_id: app.bundle_id.clone(), path: app.path.clone() }
    }
}
