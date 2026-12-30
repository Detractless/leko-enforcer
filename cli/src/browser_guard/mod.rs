//! The browser guard: closes a browser that has no healthy Leko extension while Leko is meant to be
//! filtering web pages. The enforcer runs one guard tick per loop tick. Decisions live in
//! `guard_tick`; this file only gathers facts, carries out the actions and writes the files that
//! `leko browser-status` and voice read.

pub mod browser_closer;
pub mod browser_setup;
pub mod browser_status;
pub mod closing_notice;
pub mod countdown_store;
pub mod guard_arming;
pub mod guard_tick;
pub mod running_browsers;

pub use browser_setup::{browser_discovery, host_install};

use std::collections::{HashMap, HashSet};
use std::io::Write;
use std::path::{Path, PathBuf};

use leko_core::enforcement::browser_guard::{
    append_named_guard_event, countdown_path, status_path, write_json_atomic, GuardEvent, GuardEventKind, GuardStatus,
    COUNTDOWN_MS,
};
use leko_platform_macos::browser_host::bundle_facts::read_bundle_facts;

use crate::arguments::CliArgs;
use browser_closer::{run_close_step, CloseOutcome, CloseStep};
use browser_discovery::{BrowserDiscovery, RescanLimiter};
use closing_notice::NoticeSender;
use countdown_store::{load_countdowns, save_countdowns};
use guard_tick::{GuardAction, GuardState, Observed};
use running_browsers::{observe_running_browsers, AppSystem};

/// Where the guard reads and writes. `--heartbeats DIR` and `--guard-events FILE` turn it on; the
/// status and countdown files live beside the event file.
#[derive(Clone, Debug)]
pub struct GuardConfig {
    pub heartbeat_dir: PathBuf,
    pub events_path: PathBuf,
    pub support_dir: PathBuf,
}

impl GuardConfig {
    /// None when the enforcer was not given a heartbeat folder (or was given the old heartbeat file).
    pub fn from_args(args: &CliArgs) -> Option<Self> {
        let heartbeat_dir = PathBuf::from(args.flags.get("heartbeats")?);
        if heartbeat_dir.is_file() {
            return None;
        }
        let support_dir = args
            .flags
            .get("guard-events")
            .and_then(|value| Path::new(value).parent().map(Path::to_path_buf))
            .filter(|dir| !dir.as_os_str().is_empty())
            .or_else(|| heartbeat_dir.parent().map(Path::to_path_buf))
            .unwrap_or_else(leko_core::store::default_pill_config_dir);
        let events_path = args
            .flags
            .get("guard-events")
            .map(PathBuf::from)
            .unwrap_or_else(|| leko_core::enforcement::browser_guard::events_path(&support_dir));
        Some(GuardConfig { heartbeat_dir, events_path, support_dir })
    }
}

/// Milliseconds since 1970 by the wall clock, the same clock the native host stamps heartbeats with.
pub fn wall_clock_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|elapsed| elapsed.as_millis() as i64)
        .unwrap_or(0)
}

pub struct GuardRuntime {
    config: GuardConfig,
    state: GuardState,
    own_pid: i32,
    last_problems: HashMap<String, String>,
    discovery: BrowserDiscovery,
    limiter: RescanLimiter,
    /// The home folder and host binary used to rescan and rewrite host manifests when an
    /// unprotected browser appears. Set only for the real Leko support folder or by `with_home`.
    reprovision: Option<(PathBuf, PathBuf)>,
    /// Browsers seen this tick whose extension runs with private-window access off.
    private_off: HashSet<String>,
    /// Shows the closing warning on screen. Set only for the real Leko support folder or by
    /// `with_notice`, so a test never puts a notification on the user's screen.
    notice: Option<NoticeSender>,
}

impl GuardRuntime {
    /// Start the guard, resuming any countdown a previous enforcer saved.
    pub fn start(config: GuardConfig, now_ms: i64, err: &mut dyn Write) -> Self {
        let mut state = GuardState::new(now_ms);
        let loaded = load_countdowns(&countdown_path(&config.support_dir), now_ms);
        if let Some(warning) = &loaded.warning {
            let _ = writeln!(err, "{warning}");
        }
        if let Some(saved) = &loaded.file {
            state.resume(saved);
        }
        let reprovision = (config.support_dir == leko_core::store::default_pill_config_dir()).then(|| {
            let home = host_install::home_from_env();
            let host = host_install::host_binary_from_env(&home);
            (home, host)
        });
        let notice = reprovision.is_some().then(closing_notice::mac_notification);
        GuardRuntime {
            config,
            state,
            own_pid: std::process::id() as i32,
            last_problems: HashMap::new(),
            discovery: BrowserDiscovery::default(),
            limiter: RescanLimiter::default(),
            reprovision,
            private_off: HashSet::new(),
            notice,
        }
    }

    /// Send the closing warning through `sender` instead of the Mac's Notification Center.
    pub fn with_notice(mut self, sender: NoticeSender) -> Self {
        self.notice = Some(sender);
        self
    }

    /// Rescan browser data folders under `home` and rewrite host manifests for `host_binary`
    /// whenever an unprotected browser shows up (at most once per new pid and every 30 s).
    pub fn with_home(mut self, home: PathBuf, host_binary: PathBuf) -> Self {
        self.reprovision = Some((home, host_binary));
        self
    }

    fn reprovision_if_due(&mut self, observed: &[Observed], now_ms: i64, err: &mut dyn Write) {
        let Some((home, host)) = self.reprovision.clone() else { return };
        let pids: Vec<i32> = observed.iter().filter(|item| !item.protected).map(|item| item.pid).collect();
        if !self.limiter.due(&pids, now_ms) {
            return;
        }
        if let Err(message) = host_install::repair_manifests(&home, &host, now_ms) {
            let _ = writeln!(err, "{message}");
        }
    }

    /// Run one guard tick. Returns the bundle ids of browsers asked to close this tick. With
    /// `dry_run` it only says what it would do and writes nothing.
    pub fn run(&mut self, system: &mut dyn AppSystem, armed: bool, now_ms: i64, dry_run: bool, err: &mut dyn Write) -> Vec<String> {
        let apps = match system.running_apps() {
            Ok(apps) => apps,
            Err(problem) => {
                let _ = writeln!(err, "Browser guard could not read the running apps: {problem}");
                return Vec::new();
            }
        };
        let running = self.discovery.find(&apps, self.own_pid, &read_bundle_facts);
        let mut problems = Vec::new();
        let observed = observe_running_browsers(&running, &self.config.heartbeat_dir, now_ms, &mut problems);
        self.report_problems(&problems, err);
        if !dry_run {
            self.reprovision_if_due(&observed, now_ms, err);
        }
        let names: HashMap<String, String> = observed.iter().map(|item| (item.bundle_id.clone(), item.name.clone())).collect();
        self.private_off = observed.iter().filter(|item| item.private_off).map(|item| item.bundle_id.clone()).collect();
        let output = self.state.tick(now_ms, armed, &observed);
        if output.reset {
            let _ = writeln!(err, "Browser guard saw a sleep or clock jump; every browser gets a fresh 20 second window.");
        }
        let mut closed = Vec::new();
        for action in &output.actions {
            self.carry_out(action, system, &names, now_ms, dry_run, err, &mut closed);
        }
        for (bundle_id, private) in &output.restored {
            let kind = if *private { GuardEventKind::RestoredPrivate } else { GuardEventKind::Restored };
            let name = names.get(bundle_id).cloned().unwrap_or_default();
            if dry_run {
                let _ = writeln!(err, "Dry run: would thank the user for protecting {bundle_id}.");
            } else if let Err(error) = append_named_guard_event(&self.config.events_path, kind, bundle_id, &name, 0, now_ms) {
                let _ = writeln!(err, "Browser guard could not save its thank-you: {error}");
            }
        }
        if !dry_run {
            let status = GuardStatus { written_at_ms: now_ms, armed, browsers: output.entries };
            if let Err(error) = write_json_atomic(&status_path(&self.config.support_dir), &status) {
                let _ = writeln!(err, "Browser guard could not save its status: {error}");
            }
            if let Err(error) = save_countdowns(&countdown_path(&self.config.support_dir), &self.state.snapshot(now_ms)) {
                let _ = writeln!(err, "Browser guard could not save its countdowns: {error}");
            }
        }
        closed
    }

    fn report_problems(&mut self, problems: &[String], err: &mut dyn Write) {
        for problem in problems {
            let key = problem.split(':').next().unwrap_or("").to_string();
            if self.last_problems.get(&key) != Some(problem) {
                let _ = writeln!(err, "Browser guard counts this browser as unprotected, its heartbeat is unreadable. {problem}");
                self.last_problems.insert(key, problem.clone());
            }
        }
        if problems.is_empty() {
            self.last_problems.clear();
        }
    }

    fn carry_out(
        &self,
        action: &GuardAction,
        system: &mut dyn AppSystem,
        names: &HashMap<String, String>,
        now_ms: i64,
        dry_run: bool,
        err: &mut dyn Write,
        closed: &mut Vec<String>,
    ) {
        let name_of = |bundle_id: &str| names.get(bundle_id).cloned().unwrap_or_default();
        let events = &self.config.events_path;
        let private = |bundle_id: &str| self.private_off.contains(bundle_id);
        match action {
            GuardAction::Warn { bundle_id, seconds_left } => {
                let kind = if private(bundle_id) { GuardEventKind::WarningPrivate } else { GuardEventKind::Warning };
                if dry_run {
                    let _ = writeln!(err, "Dry run: would warn {bundle_id}.");
                } else {
                    let name = name_of(bundle_id);
                    let event = append_named_guard_event(events, kind, bundle_id, &name, *seconds_left, now_ms).unwrap_or_else(|error| {
                        let _ = writeln!(err, "Browser guard could not save its warning: {error}");
                        GuardEvent { id: 0, at_ms: now_ms, kind, bundle_id: bundle_id.clone(), name: name.clone(), seconds_left: *seconds_left }
                    });
                    if let Some(Err(error)) = self.notice.as_ref().map(|sender| closing_notice::show(sender, &event)) {
                        let _ = writeln!(err, "Browser guard could not show its warning: {error}");
                    }
                }
                let _ = writeln!(err, "Browser {bundle_id} has no healthy Leko extension; it closes in {} seconds.", COUNTDOWN_MS / 1000);
            }
            GuardAction::AskQuit { bundle_id, pid } => {
                if dry_run {
                    let _ = writeln!(err, "Dry run: would close {bundle_id}.");
                    return;
                }
                let kind = if private(bundle_id) { GuardEventKind::ClosedPrivate } else { GuardEventKind::Closed };
                if let Err(error) = append_named_guard_event(events, kind, bundle_id, &name_of(bundle_id), 0, now_ms) {
                    let _ = writeln!(err, "Browser guard could not save its close notice: {error}");
                }
                self.step(system, CloseStep::AskToQuit, bundle_id, *pid, err);
                closed.push(bundle_id.clone());
            }
            GuardAction::ForceQuit { bundle_id, pid } => {
                if dry_run {
                    let _ = writeln!(err, "Dry run: would force-quit {bundle_id}.");
                } else {
                    self.step(system, CloseStep::ForceQuit, bundle_id, *pid, err);
                }
            }
        }
    }

    fn step(&self, system: &mut dyn AppSystem, step: CloseStep, bundle_id: &str, pid: i32, err: &mut dyn Write) {
        match run_close_step(system, step, bundle_id, pid, self.own_pid) {
            CloseOutcome::Sent => {}
            CloseOutcome::Skipped => {
                let _ = writeln!(err, "Browser guard left {bundle_id} alone: that process is gone or is another app now.");
            }
            CloseOutcome::Failed(problem) => {
                let _ = writeln!(err, "Browser guard could not close {bundle_id}: {problem}; will retry.");
            }
        }
    }
}
