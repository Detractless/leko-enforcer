//! Which apps are running. The real provider asks `ps` once per catalog refresh (process start
//! and thread open), never inside a turn; tests inject a fixed list.

use std::path::PathBuf;
use std::process::Command;

pub trait RunningApps: Send + Sync {
    /// The `.app` bundle paths of the running apps.
    fn running_paths(&self) -> Vec<PathBuf>;
}

/// Reads `ps -axo comm=` and keeps each path up to and including its `.app` folder, leaving out
/// helpers nested in another app and system service paths.
#[derive(Debug, Default)]
pub struct PsRunning;

impl RunningApps for PsRunning {
    fn running_paths(&self) -> Vec<PathBuf> {
        let Ok(out) = Command::new("ps").args(["-axo", "comm="]).output() else {
            return Vec::new();
        };
        let mut paths: Vec<PathBuf> = String::from_utf8_lossy(&out.stdout)
            .lines()
            .filter_map(|line| {
                let at = line.find(".app/")?;
                // A path with a second `.app/` is a helper inside another app.
                (!line[at + 5..].contains(".app/")).then(|| PathBuf::from(&line[..at + 4]))
            })
            .filter(|path| crate::app_catalog::bundle_names::path_allowed(path))
            .collect();
        paths.sort();
        paths.dedup();
        paths
    }
}

/// A fixed running list, for tests.
#[derive(Debug, Default, Clone)]
pub struct FixedRunning(pub Vec<PathBuf>);

impl RunningApps for FixedRunning {
    fn running_paths(&self) -> Vec<PathBuf> {
        self.0.clone()
    }
}
