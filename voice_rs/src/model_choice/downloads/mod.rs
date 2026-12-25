//! Model downloads: the words `get_model_<id>` and `stop_model_<id>`, one worker at a time, the
//! `model_progress` events for the bar and the settings file kept in step. An id that is not in the
//! model list starts nothing. A second tap on a running model does nothing; another model waits.

pub mod add_models;
pub mod event_relay;
pub mod worker_process;

use std::collections::VecDeque;
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStderr, ChildStdin, ChildStdout};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock};

use leko_core::model_catalog::{self, Catalog};
use serde_json::Value;

use super::model_list::refresh_with_extras;
use super::model_tools::find_tool;
use super::removal::{self, folder_move::TrashStep, Ctx};
use crate::settings_exit::app_exit::BarSink;
use add_models::{live_activity, ListExtras, SharedActivity};

/// Everything a `Downloads` reads from outside, so tests can give it stand-ins.
pub struct Config {
    pub worker: PathBuf,
    pub catalog: Catalog,
    pub settings: PathBuf,
    pub models_dir: PathBuf,
    pub device_dir: PathBuf,
    pub look: Box<dyn Fn(&str) -> bool + Send + Sync>,
    pub emit: Box<dyn Fn(Value) + Send + Sync>,
    pub activity: SharedActivity,
}

struct Running {
    id: String,
    pgid: i32,
    stdin: Option<ChildStdin>,
    stopped: bool,
    exited: Arc<AtomicBool>,
}

#[derive(Default)]
struct State {
    running: Option<Running>,
    queue: VecDeque<String>,
}

#[derive(Clone)]
pub struct Downloads {
    cfg: Arc<Config>,
    state: Arc<Mutex<State>>,
}

impl Downloads {
    pub fn new(cfg: Config) -> Downloads { Downloads { cfg: Arc::new(cfg), state: Arc::new(Mutex::new(State::default())) } }

    fn refresh(&self) {
        let activity = self.cfg.activity.lock().map(|a| a.clone()).unwrap_or_default();
        let extras = ListExtras::build(&self.cfg.catalog, &self.cfg.models_dir, &activity);
        refresh_with_extras(&self.cfg.settings, &self.cfg.device_dir, &*self.cfg.look, &extras);
    }

    fn mark(&self, id: &str, loading: bool) {
        if let Ok(mut a) = self.cfg.activity.lock() {
            a.loading.retain(|l| l != id);
            if loading {
                a.loading.push(id.to_string());
                if !a.tried.iter().any(|t| t == id) { a.tried.push(id.to_string()); }
            }
        }
    }

    /// Ends a download that never had a worker (not found, or taken off the queue).
    fn end_without_worker(&self, id: &str, status: &str) {
        self.mark(id, false);
        self.refresh();
        (self.cfg.emit)(event_relay::end_event(id, status));
    }

    /// True for a model the user added from Hugging Face: it has no catalog entry.
    fn is_added_hub(&self, id: &str) -> bool {
        id.starts_with("own-") && super::add_model::entry(&self.cfg.settings, id).is_some_and(|e| e.kind == "hub")
    }

    /// Starts the worker for `id` (nothing may be running). False when the worker did not start.
    fn launch(&self, st: &mut State, id: &str) -> bool {
        // An added model is fetched from its own entry; the worker is told where the list is.
        let extra: Vec<String> = if self.is_added_hub(id) {
            let (dir, models) = (super::add_model::dir_of(&self.cfg.settings), &self.cfg.models_dir);
            vec!["--added-dir".into(), dir.to_string_lossy().into_owned(), "--models-dir".into(), models.to_string_lossy().into_owned()]
        } else {
            Vec::new()
        };
        let w = match worker_process::spawn(&self.cfg.worker, id, &extra) {
            Ok(w) => w,
            Err(why) => { eprintln!("[leko-voice] model download: the worker did not start ({why})"); return false; }
        };
        let exited = Arc::new(AtomicBool::new(false));
        st.running = Some(Running { id: id.to_string(), pgid: w.pgid, stdin: Some(w.stdin), stopped: false, exited: exited.clone() });
        self.watch(id.to_string(), w.child, w.stdout, w.stderr, w.pgid, exited);
        true
    }

    fn watch(&self, id: String, mut child: Child, stdout: ChildStdout, stderr: ChildStderr, pgid: i32, exited: Arc<AtomicBool>) {
        let me = self.clone();
        let relay_id = id.clone();
        let reader = std::thread::spawn({
            let me = self.clone();
            move || event_relay::relay(stdout, &relay_id, &*me.cfg.emit)
        });
        let errors = std::thread::spawn(move || {
            if let Some(line) = BufReader::new(stderr).lines().map_while(Result::ok).filter(|l| !l.trim().is_empty()).last() {
                eprintln!("[leko-voice] model download: {line}");
            }
        });
        std::thread::spawn(move || {
            let code = child.wait().ok().and_then(|s| s.code());
            exited.store(true, Ordering::SeqCst);
            worker_process::end_group(pgid);
            let _ = reader.join();
            let _ = errors.join();
            me.finished(&id, code);
        });
    }

    /// The worker ended: save the list, send the last event, then start the next waiting model.
    fn finished(&self, id: &str, code: Option<i32>) {
        let (stopped, unavailable) = {
            let Ok(mut st) = self.state.lock() else { return };
            let stopped = st.running.take().is_some_and(|r| r.stopped);
            let mut unavailable = Vec::new();
            while let Some(next) = st.queue.pop_front() {
                if self.launch(&mut st, &next) { break; }
                unavailable.push(next);
            }
            (stopped, unavailable)
        };
        self.mark(id, false);
        self.refresh();
        (self.cfg.emit)(event_relay::end_event(id, event_relay::status_of(code, stopped)));
        for id in unavailable { self.end_without_worker(&id, "unavailable"); }
    }

    fn removal_ctx(&self) -> Ctx<'_> {
        let c = &*self.cfg;
        Ctx { settings: &c.settings, catalog: &c.catalog, models_dir: &c.models_dir, instant_dir: &c.device_dir, look: &*c.look, activity: &c.activity }
    }

    /// `remove_model_<id>`: the download is stopped first, then the model leaves the list. `trash` is
    /// the one Trash step; the running service passes the real one, tests a stand-in.
    pub fn remove(&self, id: &str, trash: TrashStep) {
        removal::remove(&self.removal_ctx(), id, trash, &|id| self.stop_and_wait(id));
    }

    /// Ends a waiting or running download of `id` and returns when its worker is gone.
    pub(crate) fn stop_and_wait(&self, id: &str) {
        let queued = self.state.lock().map(|mut st| { let n = st.queue.len(); st.queue.retain(|q| q != id); n != st.queue.len() }).unwrap_or(false);
        if queued { self.end_without_worker(id, "stopped"); }
        let Some((pgid, stdin, exited)) = self.take_running(Some(id)) else { return };
        worker_process::stop_group(pgid, stdin, &exited);
        let start = std::time::Instant::now();
        while start.elapsed() < std::time::Duration::from_secs(5) && self.state.lock().map_or(false, |st| st.running.as_ref().is_some_and(|r| r.id == id)) {
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
    }

    /// `get_model_<id>`.
    pub fn get(&self, id: &str) {
        if removal::bring_back(&self.removal_ctx(), id) { return; }
        if self.cfg.catalog.get(id).is_none() && !self.is_added_hub(id) {
            eprintln!("[leko-voice] model download: \"{}\" is not in the model list", id.chars().take(40).collect::<String>());
            return;
        }
        let started = {
            let Ok(mut st) = self.state.lock() else { return };
            if st.running.as_ref().is_some_and(|r| r.id == id) || st.queue.iter().any(|q| q == id) { return; }
            self.mark(id, true);
            if st.running.is_some() { st.queue.push_back(id.to_string()); true } else { self.launch(&mut st, id) }
        };
        if started { self.refresh(); } else { self.end_without_worker(id, "unavailable"); }
    }

    /// `stop_model_<id>`: a waiting model leaves the queue; the running one is stopped.
    pub fn stop(&self, id: &str) {
        let queued = self.state.lock().map(|mut st| { let n = st.queue.len(); st.queue.retain(|q| q != id); n != st.queue.len() }).unwrap_or(false);
        if queued { self.end_without_worker(id, "stopped"); return; }
        if let Some((pgid, stdin, exited)) = self.take_running(Some(id)) {
            std::thread::spawn(move || worker_process::stop_group(pgid, stdin, &exited));
        }
    }

    /// `app_exit`: nothing waits any more, and the running worker and its children are ended before
    /// this returns.
    pub fn stop_all(&self) {
        let waiting: Vec<String> = self.state.lock().map(|mut st| st.queue.drain(..).collect()).unwrap_or_default();
        for id in waiting { self.mark(&id, false); }
        if let Some((pgid, stdin, exited)) = self.take_running(None) { worker_process::stop_group(pgid, stdin, &exited); }
    }

    /// Marks the running worker (if it is `id`, or any when `id` is None) as stopped.
    fn take_running(&self, id: Option<&str>) -> Option<(i32, Option<ChildStdin>, Arc<AtomicBool>)> {
        let mut st = self.state.lock().ok()?;
        let r = st.running.as_mut().filter(|r| id.map_or(true, |i| r.id == i))?;
        r.stopped = true;
        Some((r.pgid, r.stdin.take(), r.exited.clone()))
    }
}

/// True for `get_model_<id>` and `stop_model_<id>`.
pub fn is_word(word: &str) -> bool { word.starts_with("get_model_") || word.starts_with("stop_model_") }

static LIVE: OnceLock<Downloads> = OnceLock::new();

/// The downloads of the running service, made on first use. `sink` is the bar's input.
pub(crate) fn live(sink: &BarSink, settings: &Path) -> &'static Downloads {
    LIVE.get_or_init(|| {
        let sink = Arc::clone(sink);
        let worker = std::env::current_exe().ok().and_then(|p| p.parent().map(|d| d.join("leko-model-fetch"))).unwrap_or_default();
        Downloads::new(Config {
            worker,
            catalog: model_catalog::built_in().clone(),
            settings: settings.to_path_buf(),
            models_dir: model_catalog::models_dir(),
            device_dir: super::model_list::device_dir(),
            look: Box::new(|tool| find_tool(tool).is_some()),
            emit: Box::new(move |event| {
                let Ok(mut guard) = sink.lock() else { return };
                let Some(stdin) = guard.as_mut() else { return };
                if stdin.write_all(format!("{event}\n").as_bytes()).is_err() || stdin.flush().is_err() { *guard = None; }
            }),
            activity: live_activity(),
        })
    })
}

/// Carries out one download word.
pub fn apply(word: &str, sink: &BarSink, settings: &Path) {
    if let Some(id) = word.strip_prefix("get_model_") { live(sink, settings).get(id); }
    else if let Some(id) = word.strip_prefix("stop_model_") { live(sink, settings).stop(id); }
}

/// Ends every download of the running service and the runner of a local model (used by `app_exit`).
pub fn stop_live() {
    super::local_runner::stop();
    if let Some(d) = LIVE.get() { d.stop_all(); }
}
