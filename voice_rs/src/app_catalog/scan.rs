//! The folder walk: the one place that reads app folders. It lists `.app` bundles in each root
//! down to the root's depth, never looks inside a bundle, skips a folder it cannot read with one
//! stderr line, and adds running apps that live outside every root.

use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use super::bundle_names;
use super::InstalledApp;

/// One folder to scan and how many levels of plain subfolders to follow inside it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScanRoot {
    pub path: PathBuf,
    pub depth: usize,
}

/// What one walk found.
#[derive(Debug, Default)]
pub struct Scan {
    pub apps: Vec<InstalledApp>,
    /// Every folder the walk looked at, whether it exists or not: the change check stats these.
    pub folders: Vec<PathBuf>,
    /// False when a folder could not be read, so the list may be missing apps.
    pub complete: bool,
}

/// Walks `roots`, then adds the running apps outside them. `reads` counts folder reads.
pub fn walk(roots: &[ScanRoot], running: &[PathBuf], reads: &AtomicUsize) -> Scan {
    let mut scan = Scan { complete: true, ..Scan::default() };
    for root in roots {
        visit(&root.path, root.depth, running, reads, &mut scan);
    }
    for path in running {
        if scan.apps.iter().all(|app| &app.path != path) && path.exists() && bundle_names::is_real_app(path) {
            scan.apps.push(app_at(path, running));
        }
    }
    scan
}

/// Only the running apps, with no folder read: what a question can use before the first scan ends.
pub fn running_only(running: &[PathBuf]) -> Vec<InstalledApp> {
    running.iter().filter(|path| path.exists() && bundle_names::is_real_app(path)).map(|path| app_at(path, running)).collect()
}

fn app_at(path: &Path, running: &[PathBuf]) -> InstalledApp {
    let names = bundle_names::read(path);
    let running = running.iter().any(|p| p == path);
    InstalledApp { name: names.name, file_name: names.file_name, bundle_id: names.bundle_id, path: path.to_path_buf(), running }
}

fn visit(folder: &Path, depth: usize, running: &[PathBuf], reads: &AtomicUsize, scan: &mut Scan) {
    scan.folders.push(folder.to_path_buf());
    reads.fetch_add(1, Ordering::SeqCst);
    let entries = match std::fs::read_dir(folder) {
        Ok(entries) => entries,
        Err(why) if why.kind() == ErrorKind::NotFound => return,
        Err(why) => {
            eprintln!("[leko-voice] app scan skipped {}: {why}", folder.display());
            scan.complete = false;
            return;
        }
    };
    let mut paths: Vec<PathBuf> = entries.flatten().map(|entry| entry.path()).collect();
    paths.sort();
    for path in paths {
        let Some(name) = path.file_name().and_then(|n| n.to_str()) else { continue };
        if name.starts_with('.') {
            continue;
        }
        if name.ends_with(".app") {
            // A bundle is listed, never opened; a broken link is not an app.
            if path.exists() && !bundle_names::is_background(&path) {
                scan.apps.push(app_at(&path, running));
            }
        } else if depth > 0 && path.is_dir() {
            visit(&path, depth - 1, running, reads, scan);
        }
    }
}
