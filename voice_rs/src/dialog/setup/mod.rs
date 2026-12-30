//! The live setup a turn answers from: every rule with its seal, schedule, pass and running
//! unlock, plus the installed apps. The three rule files are cached in memory and reread only
//! when one of their stamps (change time, size, inode) moves, so a snapshot costs microseconds and
//! still sees a change made in the app before the next turn. Apps come from the catalog's last
//! scan; a snapshot read never scans a folder or starts a process.

pub mod installed_apps;
pub mod rule_view;

pub use leko_core::io::{plist_read, running_apps};

use std::collections::HashMap;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::SystemTime;

use leko_core::domain::ProofNow;
use leko_core::services::pass_state::{self, PassStateFile};
use leko_core::store::native_json::NativeStore;
use leko_core::store::proof_state::{load_proof_state, proof_state_path, ProofState};

pub use installed_apps::{AppCatalog, InstalledApp};
pub use rule_view::RuleView;

#[derive(Debug, Clone)]
pub struct LiveSetupSnapshot {
    pub rules: Vec<RuleView>,
    pub apps: Arc<Vec<InstalledApp>>,
    /// True when `rules.json` exists but cannot be read; `rules` is then empty.
    pub unreadable: bool,
    /// The words users saved for rules, read with the rules.
    pub descriptions: leko_core::store::description_file::Descriptions,
}

type Stamp = Option<(SystemTime, u64, u64)>;

struct Cached {
    stamps: [Stamp; 3],
    store: Result<NativeStore, ()>,
    proof: ProofState,
    pass: PassStateFile,
}

fn cache() -> &'static Mutex<HashMap<PathBuf, Arc<Cached>>> {
    static CACHE: OnceLock<Mutex<HashMap<PathBuf, Arc<Cached>>>> = OnceLock::new();
    CACHE.get_or_init(|| Mutex::new(HashMap::new()))
}

fn stamp(path: &Path) -> Stamp {
    let meta = std::fs::metadata(path).ok()?;
    Some((meta.modified().ok()?, meta.len(), meta.ino()))
}

fn files(rules_path: &Path) -> [PathBuf; 3] {
    [rules_path.to_path_buf(), proof_state_path(rules_path), pass_state::state_path(rules_path)]
}

fn load(rules_path: &Path, stamps: [Stamp; 3]) -> Cached {
    let [_, proof_path, pass_path] = files(rules_path);
    Cached {
        stamps,
        store: leko_core::store::atomic::load(rules_path).map_err(|_| ()),
        proof: load_proof_state(&proof_path).unwrap_or_default(),
        pass: pass_state::load(&pass_path).unwrap_or_default(),
    }
}

/// The cached files for `rules_path`, reread only when a stamp moved.
fn cached(rules_path: &Path) -> Arc<Cached> {
    let [rules, proof, pass] = files(rules_path);
    let stamps = [stamp(&rules), stamp(&proof), stamp(&pass)];
    let mut map = cache().lock().unwrap_or_else(|e| e.into_inner());
    if let Some(hit) = map.get(rules_path).filter(|c| c.stamps == stamps) {
        return Arc::clone(hit);
    }
    let fresh = Arc::new(load(rules_path, stamps));
    map.insert(rules_path.to_path_buf(), Arc::clone(&fresh));
    fresh
}

/// The setup at `now`.
pub fn snapshot(rules_path: &Path, apps: &AppCatalog, now: &ProofNow) -> LiveSetupSnapshot {
    let files = cached(rules_path);
    let rules = match &files.store {
        Ok(store) => store
            .rules
            .iter()
            .map(|rule| rule_view::view(rule, &files.proof, &pass_state::domain_state(&files.pass, &rule.id), now))
            .collect(),
        Err(()) => Vec::new(),
    };
    LiveSetupSnapshot { rules, apps: apps.apps(), unreadable: files.store.is_err(), descriptions: leko_core::store::description_file::load(rules_path) }
}

impl LiveSetupSnapshot {
    /// The rules that cover `host` (a whole site such as `youtube.com`): whole-site rules first,
    /// then rules on one of its sections.
    pub fn covering(&self, host: &str) -> Vec<&RuleView> {
        let on_host = |site: &str| {
            let h = site.split('/').next().unwrap_or("");
            h == host || h.ends_with(&format!(".{host}"))
        };
        let mut whole: Vec<&RuleView> = self.rules.iter().filter(|r| r.sites.iter().any(|s| on_host(s))).collect();
        let sections: Vec<&RuleView> =
            self.rules.iter().filter(|r| !whole.iter().any(|w| w.id == r.id) && r.sections.iter().any(|s| on_host(s))).collect();
        whole.extend(sections);
        whole
    }

    pub fn rule(&self, id: &str) -> Option<&RuleView> {
        self.rules.iter().find(|r| r.id == id)
    }
}
