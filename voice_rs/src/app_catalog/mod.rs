//! Every app on this Mac, for the app question and for naming an app in a sentence.
//!
//! The list is built by a folder walk (`scan`) that happens only at launch and when a scanned
//! folder changes, always off the turn. A turn reads the last good list and, at most, stats the
//! scanned folders to see whether a background rescan is due; it never reads a folder. The
//! finished list is saved as `app-catalog.json` so the next launch can start from it.

pub mod aliases;
pub mod app_list;
pub mod bundle_names;
pub mod edit_distance;
pub mod name_match;
pub mod scan;
pub mod scan_cache;

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, RwLock};
use std::thread::JoinHandle;

use crate::dialog::setup::running_apps::{FixedRunning, PsRunning, RunningApps};
use scan::ScanRoot;
use scan_cache::{CacheFile, CachedApp, FolderStamp, Loaded};

/// How many levels of plain subfolders the scan follows inside `/Applications`.
const DEPTH: usize = 3;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InstalledApp {
    /// The display name, such as "Discord"; "TextEdit in Utilities" when another app shares it.
    pub name: String,
    /// The file name without `.app`.
    pub file_name: String,
    /// Empty when the bundle has no readable id.
    pub bundle_id: String,
    pub path: PathBuf,
    pub running: bool,
}

struct State {
    apps: Arc<Vec<InstalledApp>>,
    /// True once a finished scan (or a current cache) filled the list.
    good: bool,
    /// The folders the list came from, with their change times. Empty before any scan.
    stamps: Vec<FolderStamp>,
}

struct Inner {
    roots: Vec<ScanRoot>,
    running: Arc<dyn RunningApps>,
    cache_path: Option<PathBuf>,
    state: RwLock<State>,
    reads: AtomicUsize,
    scanning: AtomicBool,
}

#[derive(Clone)]
pub struct AppCatalog {
    inner: Arc<Inner>,
}

impl std::fmt::Debug for AppCatalog {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "AppCatalog({} folders, {} apps)", self.inner.roots.len(), self.apps().len())
    }
}

impl Default for AppCatalog {
    /// An empty catalog that never scans, for contexts made without a catalog.
    fn default() -> Self {
        AppCatalog::new(Vec::new(), Arc::new(FixedRunning::default()))
    }
}

impl AppCatalog {
    /// A catalog over `folders`, each followed `DEPTH` levels down, empty until the first scan.
    pub fn new(folders: Vec<PathBuf>, running: Arc<dyn RunningApps>) -> AppCatalog {
        let roots = folders.into_iter().map(|path| ScanRoot { path, depth: DEPTH }).collect();
        AppCatalog::with_roots(roots, running, None)
    }

    /// A catalog over exact `roots`, saving its finished scans to `cache_path`.
    pub fn with_roots(roots: Vec<ScanRoot>, running: Arc<dyn RunningApps>, cache_path: Option<PathBuf>) -> AppCatalog {
        let state = State { apps: Arc::new(Vec::new()), good: false, stamps: Vec::new() };
        let inner = Inner { roots, running, cache_path, state: RwLock::new(state), reads: AtomicUsize::new(0), scanning: AtomicBool::new(false) };
        AppCatalog { inner: Arc::new(inner) }
    }

    /// The real Mac: `/Applications` (3 levels), `~/Applications`, `/System/Applications` and its
    /// `Utilities`, running apps from `ps`, and the cache in `support_dir`.
    pub fn system(support_dir: &Path) -> AppCatalog {
        let mut roots = vec![ScanRoot { path: PathBuf::from("/Applications"), depth: DEPTH }];
        if let Some(home) = std::env::var_os("HOME") {
            roots.push(ScanRoot { path: PathBuf::from(home).join("Applications"), depth: DEPTH });
        }
        roots.push(ScanRoot { path: PathBuf::from("/System/Applications"), depth: 0 });
        roots.push(ScanRoot { path: PathBuf::from("/System/Applications/Utilities"), depth: 0 });
        AppCatalog::with_roots(roots, Arc::new(PsRunning), Some(support_dir.join(scan_cache::FILE_NAME)))
    }

    /// The last good list. Cheap: one lock and one reference count.
    pub fn apps(&self) -> Arc<Vec<InstalledApp>> {
        self.inner.state.read().map(|state| Arc::clone(&state.apps)).unwrap_or_default()
    }

    /// How many folders the walk has read so far. A turn never raises it.
    pub fn folder_reads(&self) -> usize {
        self.inner.reads.load(Ordering::SeqCst)
    }

    /// Scans the folders and the running list now and adopts the result.
    pub fn refresh(&self) {
        let running = self.inner.running.running_paths();
        self.scan_with(&running);
    }

    /// Rescans on a background thread, so opening a thread never waits on the disk.
    /// None when a background scan is already running: it is never started twice.
    pub fn refresh_in_background(&self) -> Option<JoinHandle<()>> {
        if self.inner.scanning.swap(true, Ordering::SeqCst) {
            return None;
        }
        let catalog = self.clone();
        let spawned = std::thread::Builder::new().name("leko-app-scan".into()).spawn(move || {
            catalog.refresh();
            catalog.inner.scanning.store(false, Ordering::SeqCst);
        });
        if spawned.is_err() {
            self.inner.scanning.store(false, Ordering::SeqCst);
        }
        spawned.ok()
    }

    /// Launch: starts from the saved cache when it is current, else from the running apps, and
    /// scans on a background thread when the cache is missing, old, broken or out of date.
    pub fn start(&self) {
        let catalog = self.clone();
        let _ = std::thread::Builder::new().name("leko-app-scan".into()).spawn(move || catalog.start_now());
    }

    /// What `start` does, on the calling thread.
    pub fn start_now(&self) {
        let running = self.inner.running.running_paths();
        let loaded = self.inner.cache_path.as_deref().map_or(Loaded::Missing, scan_cache::load);
        let cache = match loaded {
            Loaded::Current(cache) => cache,
            Loaded::Old(cache) => {
                self.adopt_cached(&cache, &running, false);
                return self.scan_with(&running);
            }
            Loaded::Missing | Loaded::Broken => {
                self.seed_with(&running);
                return self.scan_with(&running);
            }
        };
        self.adopt_cached(&cache, &running, true);
        if !scan_cache::unchanged(&cache.folders) {
            self.scan_with(&running);
        }
    }

    /// Fills an empty list with the running apps, so a question before the first scan ends has
    /// something to offer. Reads no folder.
    pub fn seed_from_running(&self) {
        let running = self.inner.running.running_paths();
        self.seed_with(&running);
    }

    /// Starts a background rescan when a scanned folder changed since the list was made. It only
    /// stats the folders, so a turn may call it. None when nothing changed or a scan is running.
    pub fn rescan_if_changed(&self) -> Option<JoinHandle<()>> {
        let due = self.inner.state.read().map(|s| !s.stamps.is_empty() && !scan_cache::unchanged(&s.stamps)).unwrap_or(false);
        if !due || self.inner.scanning.swap(true, Ordering::SeqCst) {
            return None;
        }
        let catalog = self.clone();
        std::thread::Builder::new()
            .name("leko-app-rescan".into())
            .spawn(move || {
                catalog.refresh();
                catalog.inner.scanning.store(false, Ordering::SeqCst);
            })
            .ok()
    }

    fn seed_with(&self, running: &[PathBuf]) {
        if let Ok(mut state) = self.inner.state.write() {
            if state.apps.is_empty() {
                state.apps = Arc::new(app_list::finish(scan::running_only(running)));
            }
        }
    }

    fn adopt_cached(&self, cache: &CacheFile, running: &[PathBuf], good: bool) {
        let mut apps: Vec<InstalledApp> = cache
            .apps
            .iter()
            .map(|a| InstalledApp {
                name: a.name.clone(),
                file_name: a.file_name.clone(),
                bundle_id: a.bundle_id.clone(),
                path: a.path.clone(),
                running: running.contains(&a.path),
            })
            .collect();
        let outside: Vec<PathBuf> = running.iter().filter(|p| !apps.iter().any(|a| &a.path == *p)).cloned().collect();
        apps.extend(scan::running_only(&outside));
        if let Ok(mut state) = self.inner.state.write() {
            *state = State { apps: Arc::new(app_list::finish(apps)), good, stamps: if good { cache.folders.clone() } else { Vec::new() } };
        }
    }

    /// Walks the folders and adopts the result. A walk that missed a folder never replaces a good
    /// list or the saved cache.
    fn scan_with(&self, running: &[PathBuf]) {
        let walked = scan::walk(&self.inner.roots, running, &self.inner.reads);
        let (complete, stamps) = (walked.complete, scan_cache::stamps(&walked.folders));
        let apps = app_list::finish(walked.apps);
        if let Ok(mut state) = self.inner.state.write() {
            if complete || !state.good {
                *state = State { apps: Arc::new(apps.clone()), good: complete, stamps: stamps.clone() };
            }
        }
        if let (true, Some(path)) = (complete, &self.inner.cache_path) {
            let file = CacheFile { version: scan_cache::VERSION, apps: apps.iter().map(CachedApp::from).collect(), folders: stamps };
            if let Err(why) = scan_cache::save(path, &file) {
                eprintln!("[leko-voice] app cache {} was not saved: {why}", path.display());
            }
        }
    }
}
