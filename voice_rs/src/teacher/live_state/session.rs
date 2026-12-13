//! One session per support folder: the settings read from `teacher.toml` (read again only when
//! its stamp changes), the one CLI lookup, the call health and the flags the grader watches. A
//! restart drops the session and keeps the files.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::SystemTime;

use super::health::Health;
use crate::teacher::settings::{self, Loaded, DISABLED};
use crate::teacher::{cli_finder, policy};

type Stamp = Option<(SystemTime, u64)>;

#[derive(Default)]
struct Inner {
    loaded: Option<(Stamp, Loaded)>,
    cli: Option<Option<PathBuf>>,
    health: Health,
}

#[derive(Default)]
pub struct Session {
    dir: PathBuf,
    inner: Mutex<Inner>,
    lookups: AtomicUsize,
    reports: AtomicUsize,
    /// True while a turn is being answered; the grader waits.
    pub turn_active: AtomicBool,
    /// Raised at every turn start; an idle timer only fires for the turn it was set for.
    pub generation: AtomicU64,
    /// Raised at a turn start to cut a running grader call.
    pub stop_grader: AtomicBool,
}

fn registry() -> &'static Mutex<HashMap<PathBuf, Arc<Session>>> {
    static SESSIONS: OnceLock<Mutex<HashMap<PathBuf, Arc<Session>>>> = OnceLock::new();
    SESSIONS.get_or_init(|| Mutex::new(HashMap::new()))
}

pub fn of(dir: &Path) -> Arc<Session> {
    let mut map = registry().lock().unwrap_or_else(|e| e.into_inner());
    Arc::clone(map.entry(dir.to_path_buf()).or_insert_with(|| Arc::new(Session { dir: dir.to_path_buf(), ..Session::default() })))
}

/// Drops the session of `dir`; the next turn starts a new one and looks for the CLI again.
pub fn restart(dir: &Path) {
    registry().lock().unwrap_or_else(|e| e.into_inner()).remove(dir);
}

fn stamp(path: &Path) -> Stamp {
    let meta = std::fs::metadata(path).ok()?;
    Some((meta.modified().ok()?, meta.len()))
}

impl Session {
    pub fn dir(&self) -> &Path {
        &self.dir
    }

    /// How many times the CLI was looked for in this session.
    pub fn lookups(&self) -> usize {
        self.lookups.load(Ordering::SeqCst)
    }

    /// How many broken settings files were reported in this session.
    pub fn reports(&self) -> usize {
        self.reports.load(Ordering::SeqCst)
    }

    fn settings_in(&self, inner: &mut Inner) -> Loaded {
        let path = self.dir.join(settings::FILE_NAME);
        let now = stamp(&path);
        if let Some((seen, loaded)) = &inner.loaded {
            if *seen == now {
                return loaded.clone();
            }
        }
        let first = inner.loaded.is_none();
        let outcome = settings::read_file(&path).and_then(|file| settings::resolve(policy::compiled(), file.as_ref()));
        let loaded = match outcome {
            Ok(ready) => Loaded::Ready(Arc::new(ready)),
            Err(reason) => {
                if reason != DISABLED {
                    self.reports.fetch_add(1, Ordering::SeqCst);
                    eprintln!("[leko-voice] teacher: {}: {reason}; the file is left as it is and the teacher is off", path.display());
                }
                Loaded::Off(reason)
            }
        };
        if !first {
            inner.cli = None;
            inner.health.settings_changed();
        }
        inner.loaded = Some((now, loaded.clone()));
        loaded
    }

    pub fn settings(&self) -> Loaded {
        let mut inner = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        self.settings_in(&mut inner)
    }

    /// The settings and the CLI, or None when the Teacher is off or no CLI exists. The lookup
    /// happens once per session (and again only when `teacher.toml` changes).
    pub fn ready(&self) -> Option<(Arc<settings::Settings>, PathBuf)> {
        let mut inner = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        let Loaded::Ready(settings) = self.settings_in(&mut inner) else { return None };
        if inner.cli.is_none() {
            self.lookups.fetch_add(1, Ordering::SeqCst);
            inner.cli = Some(cli_finder::find(&settings));
        }
        inner.cli.clone().flatten().map(|cli| (settings, cli))
    }

    pub fn with_health<R>(&self, f: impl FnOnce(&mut Health) -> R) -> R {
        f(&mut self.inner.lock().unwrap_or_else(|e| e.into_inner()).health)
    }
}
