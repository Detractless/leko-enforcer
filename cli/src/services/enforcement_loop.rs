use std::io::Write;
use std::path::{Path, PathBuf};

use chrono_tz::Tz;
use leko_core::clock::Moment;
use leko_core::domain::{decide_tracked, PassState, UsageState};
use leko_core::models::Target;
use leko_core::services::{domain_usage, load_pass_state};
use leko_core::store::load;

use crate::arguments::CliArgs;
use crate::browser_guard::guard_arming::{armed_for_targets, target_arms_guard};
use crate::browser_guard::running_browsers::is_never_touched;
use crate::browser_guard::{host_install, wall_clock_ms, GuardConfig, GuardRuntime};
use crate::clock::CliClock;
use crate::commands::{refused, CommandResult};
use crate::services::os_executor::{ObservedApp, OsExecutor, SystemExecutor};
use crate::services::penalty_minimize::{action_for, enforce_app, AppAction, QuitWatch, QUIT_GRACE_MS};
use crate::services::usage_clock::UsageClock;
use crate::services::usage_tracker::{pass_state_path_for, update_tick, usage_state_path_for, write_pill_state};

const USAGE: &str = "Usage: leko enforce STORE.json [--once] [--dry-run] [--interval-ms N] [--heartbeats DIR] [--guard-events FILE] [--pill-events PATH]";

/// The longest one tick waits for another program's save; the next tick tries again.
const QUEUED_LOCK_WAIT: std::time::Duration = std::time::Duration::from_millis(200);

struct Options {
    once: bool,
    dry_run: bool,
    interval_ms: u64,
    debounce_seconds: u64,
}

fn parse_u64_flag(args: &CliArgs, name: &str, default: u64, label: &str) -> Result<u64, (String, i32)> {
    match args.flags.get(name) {
        None => Ok(default),
        Some(value) => value
            .parse::<u64>()
            .map_err(|_| refused(format!("The {} must be a whole number.", label), 2)),
    }
}

fn options(args: &CliArgs) -> Result<Options, (String, i32)> {
    Ok(Options {
        once: args.flags.contains_key("once"),
        dry_run: args.flags.contains_key("dry-run"),
        interval_ms: parse_u64_flag(args, "interval-ms", 1000, "interval")?,
        debounce_seconds: parse_u64_flag(args, "session-debounce-seconds", 5, "debounce seconds")?,
    })
}

fn store_path(args: &CliArgs) -> Result<PathBuf, (String, i32)> {
    args.positional
        .first()
        .map(PathBuf::from)
        .ok_or_else(|| refused(USAGE.to_string(), 2))
}

fn usage_override(args: &CliArgs) -> Option<UsageState> {
    if !args.flags.contains_key("used-minutes")
        && !args.flags.contains_key("sessions")
        && !args.flags.contains_key("usage-period-key")
    {
        return None;
    }
    let number = |name: &str| -> u32 {
        args.flags.get(name).and_then(|value| value.parse().ok()).unwrap_or(0)
    };
    Some(UsageState {
        period_key: args.flags.get("usage-period-key").cloned().unwrap_or_default(),
        used_minutes: number("used-minutes"),
        sessions: number("sessions"),
    })
}

pub fn pass_state_for(args: &CliArgs, store: &Path, rule_id: &str) -> PassState {
    let number = |name: &str| -> u32 {
        args.flags.get(name).and_then(|value| value.parse().ok()).unwrap_or(0)
    };
    if let Some(earned) = args.flags.get("earned-at") {
        return PassState {
            earned_at: Some(earned.clone()),
            used_in_window: number("pass-used"),
            window_key: args.flags.get("pass-window-key").cloned().unwrap_or_default(),
        };
    }
    let path = pass_state_path_for(args, store);
    let saved = load_pass_state(&path).unwrap_or_default();
    leko_core::services::domain_state(&saved, rule_id)
}

fn is_protected(app: &ObservedApp) -> bool {
    is_never_touched(app.pid, app.bundle.as_deref(), None, std::process::id() as i32)
}

fn terminate_apps<E: OsExecutor>(
    executor: &mut E,
    action: AppAction,
    apps: &[String],
    allow_only: bool,
    dry_run: bool,
    err: &mut dyn Write,
    blocked: &mut Option<(String, String)>,
    watch: &mut QuitWatch,
) -> Result<(), String> {
    for app in executor.running_apps()? {
        if is_protected(&app) {
            continue;
        }
        let bundle = app.bundle.clone().unwrap_or_default();
        let selected = if allow_only { !apps.contains(&bundle) } else { apps.contains(&bundle) };
        if !selected {
            continue;
        }
        if dry_run {
            let _ = writeln!(err, "Dry run: would {} {}.", action.dry_run_verb(), bundle);
            continue;
        }
        // Only an app the rule names is ever force quit: an allow-only rule keeps asking, so a
        // system helper that ignores the quit is never killed.
        let force = action == AppAction::Close && !allow_only && watch.overdue(&app);
        let done = if force { executor.force_quit_app(&app) } else { enforce_app(executor, action, &app) };
        if force {
            let _ = writeln!(err, "{} ignored the quit for {} seconds; force quitting it.", bundle, QUIT_GRACE_MS / 1000);
        }
        if let Err(problem) = done {
            let _ = writeln!(err, "Could not {} {}: {}; will retry.", action.dry_run_verb(), bundle, problem);
        } else {
            *blocked = Some(("app".to_string(), bundle));
        }
    }
    Ok(())
}

/// The moment of this tick and whether it is a stated `--at` time. Moments a test executor hands
/// out count as the real clock, so the same 2 s tick cap holds for them.
fn tick_moment<E: OsExecutor>(args: &CliArgs, executor: &mut E) -> Result<(Moment, bool), (String, i32)> {
    if let Some(raw) = executor.tick_moment_override() {
        let zone_name = args.flags.get("zone").map(String::as_str).unwrap_or("UTC");
        let zone: Tz = zone_name
            .parse()
            .map_err(|_| refused(format!("The timezone {} is not known.", zone_name), 1))?;
        let moment = Moment::parse(&raw, zone)
            .map_err(|error| refused(format!("The timestamp {} is not valid: {}", raw, error), 1))?;
        return Ok((moment, false));
    }
    let clock = CliClock::from_args(args).map_err(|error| refused(error, 1))?;
    Ok((clock.moment, args.flags.contains_key("at")))
}

/// Lands each queued edit whose delay seal is due and saves the rules at once, so a due edit
/// never waits for a command and never unlocks any other change. The rules are read again under
/// the lock before they are saved, so a rule another program saved since this tick's read stays.
/// When the lock is taken the edits still count for this tick and are saved on the next one.
fn apply_queued(path: &Path, store: &mut leko_core::store::NativeStore, moment: &Moment, dry_run: bool, err: &mut dyn Write) {
    let stamp = moment.utc.to_rfc3339();
    let applied = leko_core::domain::apply_due_queued_edits(&mut store.rules, moment, &stamp);
    if applied.is_empty() || dry_run {
        return;
    }
    let saved = leko_core::store::lock_within(path, QUEUED_LOCK_WAIT).and_then(|_lock| {
        let mut latest = load(path)?;
        leko_core::domain::apply_due_queued_edits(&mut latest.rules, moment, &stamp);
        leko_core::store::save(path, &latest)?;
        Ok(latest)
    });
    match saved {
        Ok(latest) => *store = latest,
        Err(problem) => {
            let _ = writeln!(err, "Could not save the due queued edits: {}", problem);
        }
    }
}

pub fn enforce_with<E: OsExecutor>(
    args: &CliArgs,
    out: &mut dyn Write,
    err: &mut dyn Write,
    executor: &mut E,
) -> CommandResult {
    let options = options(args)?;
    let path = store_path(args)?;
    let mut store = load(&path).map_err(|error| refused(error.to_string(), 1))?;
    let usage_path = usage_state_path_for(args, &path);
    let pass_path = pass_state_path_for(args, &path);
    let mut guard = GuardConfig::from_args(args).map(|config| GuardRuntime::start(config, wall_clock_ms(), err));
    let mut last_problem: Option<String> = None;
    let mut clock = UsageClock::new(&usage_path, options.interval_ms);
    let mut ticks = 0usize;
    let mut quit_watch = QuitWatch::new(options.interval_ms);

    loop {
        if executor.shutdown_requested() {
            break;
        }
        match load(&path) {
            Ok(next) => {
                store = next;
                last_problem = None;
            }
            Err(problem) => {
                let message = problem.to_string();
                if last_problem.as_deref() != Some(message.as_str()) {
                    let _ = writeln!(err, "Store reload failed; keeping last valid state: {}", message);
                    last_problem = Some(message);
                }
            }
        }

        clock.reload(err);
        let (moment, stated_time) = tick_moment(args, executor)?;
        apply_queued(&path, &mut store, &moment, options.dry_run, err);
        let mut activity = match executor.observe_foreground() {
            Ok(found) => found,
            Err(problem) => {
                let _ = writeln!(err, "Foreground observation failed: {}", problem);
                None
            }
        };
        let mut pass_file = load_pass_state(&pass_path).unwrap_or_default();
        let locked = executor.screen_locked();
        clock.record(&moment, &mut activity, locked, stated_time, err);

        if !store.rules.is_empty() && !locked {
            clock.update(|usage, cap| {
                update_tick(
                    usage, &mut pass_file, &pass_path, &store.rules, &moment,
                    activity.as_ref(), options.debounce_seconds, cap,
                );
            });
        }
        let usage_file = clock.state().clone();

        let manual_usage = usage_override(args);
        let mut enforced_targets: Vec<&Target> = Vec::new();
        let mut blocked: Option<(String, String)> = None;

        for rule in &store.rules {
            let pass = pass_state_for(args, &path, &rule.id);
            let (usage, session_open) = match &manual_usage {
                Some(override_state) => (override_state.clone(), false),
                None => {
                    let (u, _, open) = domain_usage(&usage_file, &rule.id);
                    (u, open)
                }
            };
            let answer = decide_tracked(rule, &moment, &usage, session_open, &pass);
            if rule.schedule.usage_based.is_some() {
                clock.mark_enforced(&rule.id, answer.enforced);
            }
            if !answer.enforced {
                continue;
            }
            if target_arms_guard(&rule.target) {
                enforced_targets.push(&rule.target);
            }
            match &rule.target {
                Target::SpecificApps { apps } => {
                    terminate_apps(executor, action_for(rule.penalty), apps, false, options.dry_run, err, &mut blocked, &mut quit_watch)
                        .map_err(|message| refused(message, 1))?;
                }
                Target::AllowOnlyApps { allowed_apps } => {
                    terminate_apps(executor, action_for(rule.penalty), allowed_apps, true, options.dry_run, err, &mut blocked, &mut quit_watch)
                        .map_err(|message| refused(message, 1))?;
                }
                // Pages are judged in the browser and the daemon; the browser guard only checks the
                // browser itself is protected, and these rules arm it.
                Target::SpecificWebsites { .. }
                | Target::TopicDetectedWebsites { .. }
                | Target::AllowOnlyWebsites { .. }
                | Target::CustomWebsiteRule { .. } => {}
                Target::WholeDevice { action } => {
                    if options.dry_run {
                        let _ = writeln!(err, "Dry run: would perform {:?}.", action);
                    } else if let Err(problem) = executor.device_action(*action) {
                        let _ = writeln!(err, "Could not perform {:?}: {}; will retry.", action, problem);
                    } else {
                        blocked = Some(("device".to_string(), format!("{:?}", action)));
                    }
                }
            }
        }

        if let Some(runtime) = guard.as_mut() {
            if let Some(system) = executor.app_system() {
                let armed = armed_for_targets(&enforced_targets);
                let closed = runtime.run(system, armed, wall_clock_ms(), options.dry_run, err);
                if let Some(bundle) = closed.into_iter().last() {
                    blocked = Some(("website".to_string(), bundle));
                }
            }
        }

        if !options.dry_run {
            let report = leko_core::countdowns::compute_countdowns(
                &store.rules, &usage_file, &pass_file, &moment,
            );
            let timer = report.countdowns.into_iter().find(|item| {
                if item.kind != "Time Limit" {
                    return true;
                }
                store.rules.iter().find(|r| r.id == item.rule_id).is_some_and(|r| {
                    crate::services::usage_tracker::target_or_visible_matches(
                        &r.target, activity.as_ref(),
                    )
                })
            }).map(|item| item.remaining_seconds);
            let blocked_ref = blocked.as_ref().map(|(k, t)| (k.as_str(), t.as_str()));
            write_pill_state(args, blocked_ref, timer, &moment.utc.to_rfc3339());
        }

        clock.end_tick(&moment, err);
        quit_watch.end_tick();
        ticks += 1;
        if options.once {
            break;
        }
        executor.sleep(options.interval_ms);
    }

    clock.finish(err);
    writeln!(out, "Enforcement ticks: {}", ticks).map_err(|error| refused(error.to_string(), 1))
}

pub fn enforce(args: &CliArgs, out: &mut dyn Write, err: &mut dyn Write) -> CommandResult {
    let heartbeats = args.flags.get("heartbeats").map(PathBuf::from);
    if GuardConfig::from_args(args).is_some() {
        host_install::repair_on_enforcer_start(err);
    }
    // First start after the v1.0 update: back up and normalize rules.json before anything reads it.
    if let Ok(path) = store_path(args) {
        match leko_core::store::rules_migration::migrate_rules_file(&path) {
            Ok(outcome) => {
                if let Some(line) = outcome.report() {
                    let _ = writeln!(err, "{line}");
                }
            }
            Err(problem) => {
                let _ = writeln!(err, "The rules file could not be migrated and was left as it is: {problem}");
            }
        }
    }
    let mut executor = SystemExecutor::new(heartbeats).map_err(|message| refused(message, 1))?;
    enforce_with(args, out, err, &mut executor)
}
