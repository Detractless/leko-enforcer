//! The usage clock of `leko enforce`: tick credit, the browser site from the daemon, and when the
//! usage files reach the disk. Every run uses a temp folder and a stand-in OS.

use std::cell::RefCell;
use std::io::{Read, Write};
use std::net::TcpListener;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use chrono::{SecondsFormat, TimeZone, Utc};
use leko_cli::arguments::parse;
use leko_cli::services::enforcement_loop::enforce_with;
use leko_cli::services::os_executor::{ForegroundActivity, MockExecutor, ObservedApp, OnSleep};
use leko_core::models::{Pass, Penalty, Period, Schedule, Seal, Target, UsageLimit};
use leko_core::store::NativeStore;
use leko_core::TechnologyManagementRule;
use serde_json::Value;

const BAD: &str = "com.example.Bad";
static ENV: Mutex<()> = Mutex::new(());

fn temp(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("leko-usage-clock-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn rule(minutes: Option<u32>) -> TechnologyManagementRule {
    let usage_based = minutes.map(|minutes| UsageLimit::TimeLimit { minutes, period: Period::Daily, sharing: Default::default() });
    TechnologyManagementRule {
        id: "r1".to_string(),
        name: "Study".to_string(),
        enabled: true,
        target: Target::SpecificApps { apps: vec![BAD.to_string()] },
        schedule: Schedule { usage_based, ..Schedule::default() },
        penalty: Some(Penalty::ForceClosePenalty),
        pass: Pass::NoPass,
        seal: Seal::default(),
        created_at: "2026-01-01T00:00:00Z".to_string(),
        updated_at: "2026-01-01T00:00:00Z".to_string(),
    }
}

fn front(bundle: &str) -> Option<ForegroundActivity> {
    Some(ForegroundActivity { bundle_id: Some(bundle.into()), ..Default::default() })
}

/// RFC 3339 moments at `start + each offset` seconds.
fn moments(start: i64, offsets: &[i64]) -> Vec<String> {
    offsets
        .iter()
        .map(|step| Utc.timestamp_opt(start + step, 0).unwrap().to_rfc3339_opts(SecondsFormat::Secs, true))
        .collect()
}

fn noon() -> i64 {
    Utc.with_ymd_and_hms(2026, 1, 1, 12, 0, 0).unwrap().timestamp()
}

struct Run {
    store: PathBuf,
    usage: PathBuf,
}

impl Run {
    fn new(name: &str, rules: Vec<TechnologyManagementRule>) -> Run {
        let dir = temp(name);
        let store = dir.join("store.json");
        leko_core::store::save(&store, &NativeStore { version: 1, rules }).unwrap();
        Run { store, usage: dir.join("usage.json") }
    }

    fn days(&self) -> PathBuf {
        self.usage.with_file_name("usage-days")
    }

    fn day(&self, date: &str) -> Value {
        let text = std::fs::read_to_string(self.days().join(format!("{date}.json"))).unwrap();
        serde_json::from_str(&text).unwrap()
    }

    fn state_seconds(&self) -> u64 {
        leko_core::services::load_usage_state(&self.usage).unwrap().rules["r1"].active_seconds
    }

    /// Run the loop on these moments, one tick each, then stop as a shutdown would.
    fn go(&self, mock: &mut MockExecutor, ticks: Vec<String>) -> String {
        mock.stop_after = Some(ticks.len());
        mock.clock_ticks = ticks;
        let argv: Vec<String> = ["enforce", self.store.to_str().unwrap(), "--interval-ms", "1000", "--usage-state", self.usage.to_str().unwrap()]
            .iter()
            .map(|v| v.to_string())
            .collect();
        let mut err = Vec::new();
        enforce_with(&parse(&argv).unwrap(), &mut Vec::new(), &mut err, mock).unwrap();
        String::from_utf8(err).unwrap()
    }
}

fn bad_app_running() -> MockExecutor {
    let mut mock = MockExecutor::default();
    mock.apps.push(ObservedApp { pid: 4242, bundle: Some(BAD.into()) });
    mock.foreground = front(BAD);
    mock
}

#[test]
fn a_sleep_gap_or_locked_screen_adds_at_most_two_seconds() {
    let run = Run::new("credit", vec![rule(Some(600))]);
    let mut mock = bad_app_running();
    mock.locked_sequence = vec![false, false, false, false, false, true, true, false];
    // 1 s steps, a 10 minute sleep gap, a locked stretch with a long gap, then an unlock.
    let offsets = [0, 1, 2, 602, 603, 604, 1204, 1205];
    let err = run.go(&mut mock, moments(noon(), &offsets));
    let bad = &run.day("2026-01-01")["apps"][BAD];
    // credits: 0, 1, 1, 2 (gap cut), 1, locked 0, locked 0, 1
    assert_eq!(bad["seconds"], 6, "day file seconds; err: {err}");
    // rule counters: 0, 1, 1, 2 (gap cut), 1, skipped, skipped, 2 (the gap since the last unlocked tick is cut)
    assert_eq!(run.state_seconds(), 7);
    assert!(mock.terminated.is_empty());
}

fn serve(body: &'static str, delay_ms: u64) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap().to_string();
    std::thread::spawn(move || {
        for mut stream in listener.incoming().flatten() {
            std::thread::spawn(move || {
                let mut buf = [0u8; 1024];
                let _ = stream.read(&mut buf);
                std::thread::sleep(Duration::from_millis(delay_ms));
                let reply = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    body.len(),
                    body
                );
                let _ = stream.write_all(reply.as_bytes());
            });
        }
    });
    addr
}

fn browser_run(name: &str, daemon_body: &'static str, delay_ms: u64) -> (Run, Duration) {
    std::env::set_var("LEKO_DAEMON_ADDR", serve(daemon_body, delay_ms));
    let run = Run::new(name, Vec::new());
    let mut mock = MockExecutor::default();
    mock.foreground = front("com.google.Chrome");
    let started = Instant::now();
    run.go(&mut mock, moments(noon(), &[0, 1, 2, 3, 4]));
    (run, started.elapsed())
}

fn before_tests(path: &str) -> String {
    let text = std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join(path)).unwrap();
    text.split("#[cfg(test)]").next().unwrap().to_string()
}

#[test]
fn browser_time_goes_to_the_active_site_and_the_page_log_is_not_read() {
    let _env = ENV.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    let runtime = temp("runtime");
    std::fs::write(runtime.join("evaluations.jsonl"), "{\"url\":\"https://page-log.example/x\"}\n").unwrap();
    std::env::set_var("WAE_RUNTIME_DIR", &runtime);

    let (run, _) = browser_run("site", r#"{"domain":"YouTube.com","seen_at":1}"#, 0);
    let day = run.day("2026-01-01");
    assert_eq!(day["apps"]["com.google.Chrome"]["seconds"], 4);
    assert_eq!(day["apps"]["com.google.Chrome"]["opens"], 1);
    assert_eq!(day["sites"]["youtube.com"]["seconds"], 4);
    assert_eq!(day["sites"]["youtube.com"]["opens"], 1);
    assert_eq!(day["sites"].as_object().unwrap().len(), 1, "the page log site is not read: {day}");
    let mac_total: u64 = day["apps"].as_object().unwrap().values().map(|app| app["seconds"].as_u64().unwrap()).sum();
    assert_eq!(mac_total, 4, "the Mac total is the apps only, sites are not added");

    let (run, _) = browser_run("no-domain", r#"{"domain":null}"#, 0);
    let day = run.day("2026-01-01");
    assert_eq!(day["apps"]["com.google.Chrome"]["seconds"], 4, "the browser still counts as an app");
    assert!(day["sites"].as_object().unwrap().is_empty(), "no domain, no site: {day}");

    let (run, took) = browser_run("slow", r#"{"domain":"never.example","seen_at":1}"#, 3000);
    let day = run.day("2026-01-01");
    assert_eq!(day["apps"]["com.google.Chrome"]["seconds"], 4);
    assert!(day["sites"].as_object().unwrap().is_empty(), "a daemon that is too slow adds no site: {day}");
    assert!(took < Duration::from_millis(2500), "5 ticks with a stuck daemon took {took:?}");

    for file in ["src/services/enforcement_loop.rs", "src/services/os_executor.rs", "src/services/usage_clock/tick_recorder.rs"] {
        let source = before_tests(file);
        assert!(!source.contains("evaluations"), "{file} still names the page log");
        assert!(!source.contains("eval_log"), "{file} still reads an eval log");
    }
}

type Stamp = Option<(u64, i64, i64)>;

fn stamp(path: &Path) -> Stamp {
    std::fs::metadata(path).ok().map(|meta| (meta.ino(), meta.mtime(), meta.mtime_nsec()))
}

/// A hook that records, after every tick, who the two usage files are (an atomic write makes a new one).
fn watch(run: &Run) -> (OnSleep, Rc<RefCell<Vec<(Stamp, Stamp)>>>) {
    let (usage, day) = (run.usage.clone(), run.days().join("2026-01-01.json"));
    let log = Rc::new(RefCell::new(vec![(stamp(&usage), stamp(&day))]));
    let sink = log.clone();
    let hook: Box<dyn Fn(usize)> = Box::new(move |_| sink.borrow_mut().push((stamp(&usage), stamp(&day))));
    (OnSleep(Some(hook)), log)
}

/// The tick numbers (1 = after the first tick) after which a file was written.
fn writes(log: &Rc<RefCell<Vec<(Stamp, Stamp)>>>, day: bool) -> Vec<usize> {
    let log = log.borrow();
    let pick = |at: usize| if day { log[at].1 } else { log[at].0 };
    (1..log.len()).filter(|&at| pick(at) != pick(at - 1)).collect()
}

fn gaps_at_least(ticks: &[usize], gap: usize) -> bool {
    ticks.windows(2).all(|pair| pair[1] - pair[0] >= gap)
}

#[test]
fn usage_state_writes_only_when_dirty_and_flushes_on_trip_rollover_and_shutdown() {
    let cargo = std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("Cargo.toml")).unwrap();
    assert!(cargo.contains("termination"), "SIGTERM must be handled so the clean stop flushes");

    // Nothing changes for 60 s: neither file is written.
    let run = Run::new("idle", vec![rule(Some(600))]);
    run.go(&mut MockExecutor::default(), moments(noon(), &[0]));
    let (before, day_before) = (stamp(&run.usage), stamp(&run.days().join("2026-01-01.json")));
    assert!(before.is_some() && day_before.is_none());
    let mut idle = MockExecutor::default();
    let (hook, log) = watch(&run);
    idle.on_sleep = hook;
    run.go(&mut idle, moments(noon() + 100, &(0..60).collect::<Vec<i64>>()));
    assert_eq!(stamp(&run.usage), before, "an idle minute rewrote usage-state.json");
    assert!(writes(&log, false).is_empty() && writes(&log, true).is_empty());
    assert!(!run.days().join("2026-01-01.json").exists(), "an idle minute wrote a day file");

    // 90 s of use: the state every 5 s while time counts up (the page's countdown reads it every
    // 10 s), the day at most every 60 s.
    let run = Run::new("throttle", vec![rule(Some(600))]);
    let mut busy = bad_app_running();
    let (hook, log) = watch(&run);
    busy.on_sleep = hook;
    run.go(&mut busy, moments(noon(), &(0..90).collect::<Vec<i64>>()));
    let (state_writes, day_writes) = (writes(&log, false), writes(&log, true));
    assert!(state_writes.len() >= 15 && gaps_at_least(&state_writes[..state_writes.len() - 1], 5), "state writes at ticks {state_writes:?}");
    assert!(day_writes.len() >= 2 && gaps_at_least(&day_writes[..day_writes.len() - 1], 60), "day writes at ticks {day_writes:?}");
    assert_eq!(run.state_seconds(), 89, "the clean stop wrote the last seconds");
    assert_eq!(run.day("2026-01-01")["apps"][BAD]["seconds"], 89);

    // A limit trip writes at once. Moments: 5 s, then 2 s steps, so a trip at 60 s lands off the 30 s beat.
    let run = Run::new("trip", vec![rule(Some(1))]);
    let mut trip = bad_app_running();
    let (hook, log) = watch(&run);
    trip.on_sleep = hook;
    let offsets: Vec<i64> = std::iter::once(0).chain((0..40).map(|k| 5 + 2 * k)).collect();
    run.go(&mut trip, moments(noon(), &offsets));
    assert!(!trip.terminated.is_empty(), "the limit never tripped");
    // active seconds reach 60 on the 31st tick; its write must not wait for the 30 s beat.
    assert!(writes(&log, false).contains(&31), "state writes at ticks {:?}", writes(&log, false));

    // A new period writes at once: ticks cross midnight at the 41st tick.
    let run = Run::new("rollover", vec![rule(Some(600))]);
    let mut over = bad_app_running();
    let (hook, log) = watch(&run);
    over.on_sleep = hook;
    let midnight = Utc.with_ymd_and_hms(2026, 1, 2, 0, 0, 0).unwrap().timestamp();
    run.go(&mut over, moments(midnight - 40, &(0..80).collect::<Vec<i64>>()));
    assert!(writes(&log, false).contains(&41), "state writes at ticks {:?}", writes(&log, false));
    assert_eq!(run.day("2026-01-01")["apps"][BAD]["seconds"], 39);
    assert_eq!(run.day("2026-01-02")["apps"][BAD]["seconds"], 40);

    // A clean stop writes what is waiting: mid-run the file is at most 5 s behind, afterwards current.
    let run = Run::new("stop", vec![rule(Some(600))]);
    let mut stopping = bad_app_running();
    let (hook, log) = watch(&run);
    stopping.on_sleep = hook;
    run.go(&mut stopping, moments(noon(), &(0..10).collect::<Vec<i64>>()));
    assert_eq!(writes(&log, false), vec![1, 6], "the first tick, then every 5 s of use");
    assert_eq!(run.state_seconds(), 9);
}

/// The page's countdown asks every 10 s for the time left, which the daemon reads from the saved
/// state. The saved time used must keep up, or the countdown jumps from 0:50 back to 1:00.
#[test]
fn the_saved_time_used_stays_within_five_seconds_while_a_limit_counts() {
    let run = Run::new("live", vec![rule(Some(1))]);
    let mut mock = bad_app_running();
    let (usage, seen) = (run.usage.clone(), Rc::new(RefCell::new(Vec::new())));
    let sink = seen.clone();
    let read = move |_| sink.borrow_mut().push(leko_core::services::load_usage_state(&usage).map_or(0, |s| s.rules["r1"].active_seconds));
    mock.on_sleep = OnSleep(Some(Box::new(read)));
    run.go(&mut mock, moments(noon(), &(0..25).collect::<Vec<i64>>()));
    for (tick, &saved) in seen.borrow().iter().enumerate() {
        assert!(tick as u64 - saved <= 5, "after tick {} the saved time used was {saved}: {:?}", tick + 1, seen.borrow());
    }
}
