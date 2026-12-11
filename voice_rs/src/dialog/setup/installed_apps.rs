//! The installed apps catalog: the `.app` folders in the given Applications folders (and one
//! level of plain subfolders), with their bundle ids and whether they run. The scan happens
//! only in `refresh`, called at process start and thread open; a turn reads the last scan.

use std::path::{Path, PathBuf};
use std::sync::{Arc, RwLock};

use super::plist_read::plist_string;
use super::running_apps::{PsRunning, RunningApps};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InstalledApp {
    /// The `.app` folder name without `.app`, such as "Discord".
    pub name: String,
    pub bundle_id: String,
    pub path: PathBuf,
    pub running: bool,
}

#[derive(Clone)]
pub struct AppCatalog {
    folders: Vec<PathBuf>,
    running: Arc<dyn RunningApps>,
    apps: Arc<RwLock<Arc<Vec<InstalledApp>>>>,
}

impl std::fmt::Debug for AppCatalog {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "AppCatalog({} folders, {} apps)", self.folders.len(), self.apps().len())
    }
}

impl Default for AppCatalog {
    /// An empty catalog that never scans, for contexts made without a catalog.
    fn default() -> Self {
        AppCatalog::new(Vec::new(), Arc::new(super::running_apps::FixedRunning::default()))
    }
}

impl AppCatalog {
    /// A catalog over `folders`, empty until the first `refresh`.
    pub fn new(folders: Vec<PathBuf>, running: Arc<dyn RunningApps>) -> AppCatalog {
        AppCatalog { folders, running, apps: Arc::new(RwLock::new(Arc::new(Vec::new()))) }
    }

    /// `/Applications` and `~/Applications`, with running apps from `ps`.
    pub fn system() -> AppCatalog {
        let mut folders = vec![PathBuf::from("/Applications")];
        if let Some(home) = std::env::var_os("HOME") {
            folders.push(PathBuf::from(home).join("Applications"));
        }
        AppCatalog::new(folders, Arc::new(PsRunning))
    }

    /// The last scan. Cheap: one lock and one reference count.
    pub fn apps(&self) -> Arc<Vec<InstalledApp>> {
        self.apps.read().map(|apps| Arc::clone(&apps)).unwrap_or_default()
    }

    /// Rescans the folders and the running list now.
    pub fn refresh(&self) {
        let running = self.running.running_paths();
        let mut found = Vec::new();
        for folder in &self.folders {
            scan(folder, true, &running, &mut found);
        }
        found.sort_by(|a: &InstalledApp, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
        found.dedup_by(|a, b| a.bundle_id == b.bundle_id);
        if let Ok(mut apps) = self.apps.write() {
            *apps = Arc::new(found);
        }
    }

    /// Rescans on a background thread, so opening a thread never waits on the disk.
    pub fn refresh_in_background(&self) {
        let catalog = self.clone();
        let _ = std::thread::Builder::new().name("leko-app-scan".into()).spawn(move || catalog.refresh());
    }
}

fn scan(folder: &Path, go_deeper: bool, running: &[PathBuf], found: &mut Vec<InstalledApp>) {
    let Ok(entries) = std::fs::read_dir(folder) else { return };
    for entry in entries.flatten() {
        let path = entry.path();
        let Some(name) = path.file_name().and_then(|n| n.to_str()) else { continue };
        if let Some(stem) = name.strip_suffix(".app") {
            let plist = path.join("Contents/Info.plist");
            if let Some(bundle_id) = plist_string(&plist, "CFBundleIdentifier") {
                let running = running.iter().any(|p| p == &path);
                found.push(InstalledApp { name: stem.to_string(), bundle_id, path, running });
            }
        } else if go_deeper && path.is_dir() && !name.starts_with('.') {
            scan(&path, false, running, found);
        }
    }
}
