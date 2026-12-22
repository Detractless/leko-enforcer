//! The words in use. A `LiveSpec` checks its file with one file-time read per call and parses
//! again only when the time or the size moved. The process keeps one global store for the
//! running app; until the app attaches the live file, every reply uses the compiled default.

use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock, RwLock};
use std::time::SystemTime;

use super::live_file::{base_path, ensure_created, live_path, renew_unedited};
use super::merge::build_over;
use super::model::{parse, Parsed, Spec};
use super::DEFAULT_SOURCE;

type Stamp = (SystemTime, u64);

fn stamp_of(path: &Path) -> Option<Stamp> {
    let meta = std::fs::metadata(path).ok()?;
    Some((meta.modified().ok()?, meta.len()))
}

/// The compiled default, parsed once. A broken default is a build mistake the tests catch, so
/// it falls back to an empty spec rather than stopping the app.
pub fn default_spec() -> Arc<Spec> {
    static DEFAULT: OnceLock<Arc<Spec>> = OnceLock::new();
    Arc::clone(DEFAULT.get_or_init(|| Arc::new(read_default())))
}

fn read_default() -> Spec {
    match parse(DEFAULT_SOURCE) {
        Ok(parsed) => Spec {
            texts: parsed.texts,
            lists: parsed.lists,
            nodes: parsed.nodes.into_iter().filter_map(|(id, node)| node.ok().map(|node| (id, node))).collect(),
        },
        Err((_, why)) => {
            eprintln!("[leko-voice] dialogue default does not read: {why}");
            Spec::default()
        }
    }
}

/// One live dialogue file and the words built from it.
#[derive(Debug)]
pub struct LiveSpec {
    path: PathBuf,
    stamp: Option<Stamp>,
    spec: Arc<Spec>,
    /// The built-in words the file was copied from, read again only when that file moves.
    base: Option<(Stamp, Parsed)>,
    /// Every log line the checks produced, oldest first.
    pub log: Vec<String>,
}

impl LiveSpec {
    /// Starts on the default words, then reads the file once if it is there.
    pub fn open(path: &Path) -> LiveSpec {
        let mut live = LiveSpec { path: path.to_path_buf(), stamp: None, spec: default_spec(), base: None, log: Vec::new() };
        live.refresh();
        live
    }

    pub fn spec(&self) -> Arc<Spec> {
        Arc::clone(&self.spec)
    }

    /// Reads the base file when it is new or moved. No base file, or one that does not read,
    /// means every line of the live file counts as an edit, as before base files.
    fn load_base(&mut self) {
        let path = base_path(&self.path);
        let now = stamp_of(&path);
        if now.is_some() && self.base.as_ref().map(|(stamp, _)| *stamp) == now {
            return;
        }
        let parsed = now.and_then(|_| std::fs::read_to_string(&path).ok()).and_then(|text| parse(&text).ok());
        self.base = now.zip(parsed);
    }

    /// The per turn check: one file-time read. Returns true when the file changed and was read
    /// again. A missing or unreadable file keeps the words in use.
    pub fn refresh(&mut self) -> bool {
        let now = stamp_of(&self.path);
        if now.is_none() || now == self.stamp {
            return false;
        }
        let Ok(text) = std::fs::read_to_string(&self.path) else { return false };
        self.load_base();
        let name = self.path.display().to_string();
        let base = self.base.as_ref().map(|(_, parsed)| parsed);
        let built = build_over(&default_spec(), &self.spec, Some(&text), base, &name);
        for line in &built.log {
            eprintln!("[leko-voice] dialogue {line}");
        }
        self.log.extend(built.log);
        self.spec = Arc::new(built.spec);
        self.stamp = now;
        true
    }
}

fn global() -> &'static RwLock<Option<LiveSpec>> {
    static LIVE: OnceLock<RwLock<Option<LiveSpec>>> = OnceLock::new();
    LIVE.get_or_init(|| RwLock::new(None))
}

/// The words in use now: the attached live file's, else the default.
pub fn current() -> Arc<Spec> {
    global().read().ok().and_then(|live| live.as_ref().map(LiveSpec::spec)).unwrap_or_else(default_spec)
}

/// Makes `path` the live file for this process.
pub fn attach(path: &Path) {
    if let Ok(mut live) = global().write() {
        *live = Some(LiveSpec::open(path));
    }
    // The Pomodoro and browser lines core builds come from this same live file.
    leko_core::domain::dialogue_lookup::set_resolver(super::say);
}

/// Goes back to the default words with no live file.
pub fn detach() {
    if let Ok(mut live) = global().write() {
        *live = None;
    }
}

/// App start: writes the default to the live path when it is missing, brings a file nobody
/// edited up to this build, then attaches it.
pub fn start_live() {
    let path = live_path();
    if let Err(why) = ensure_created(&path, DEFAULT_SOURCE) {
        eprintln!("[leko-voice] dialogue file {}: {why}", path.display());
    }
    let day = chrono::Local::now().format("%Y-%m-%d").to_string();
    match renew_unedited(&path, DEFAULT_SOURCE, &day) {
        Ok(Some(copy)) => eprintln!("[leko-voice] dialogue file renewed for this build, the words before it are in {}", copy.display()),
        Ok(None) => {}
        Err(why) => eprintln!("[leko-voice] dialogue file {}: {why}", path.display()),
    }
    attach(&path);
}

/// The per turn check on the attached file. Does nothing when none is attached.
pub fn refresh_live() -> bool {
    global().write().ok().and_then(|mut live| live.as_mut().map(LiveSpec::refresh)).unwrap_or(false)
}

/// The log lines of the attached file so far.
pub fn live_log() -> Vec<String> {
    global().read().ok().and_then(|live| live.as_ref().map(|l| l.log.clone())).unwrap_or_default()
}
