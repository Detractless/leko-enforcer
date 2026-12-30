//! The warning before an unprotected browser closes: one Mac notification for each countdown, in the
//! shared words. A fake sender and a fake app list are used; nothing reaches the real screen.

use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;

use leko_cli::browser_guard::running_browsers::{AppSystem, RunningApp};
use leko_cli::browser_guard::{GuardConfig, GuardRuntime};
use leko_core::enforcement::browser_guard::guard_speech::event_line;
use leko_core::enforcement::browser_guard::{GuardEvent, GuardEventKind, COUNTDOWN_MS};

const NOW: i64 = 1_800_000_000_000;
const VIVALDI: &str = "com.vivaldi.Vivaldi";

#[derive(Debug)]
struct OneBrowser;

impl AppSystem for OneBrowser {
    fn running(&self) -> Result<Vec<RunningApp>, String> {
        Ok(vec![RunningApp { pid: 50, bundle: Some(VIVALDI.into()), executable: None, launched_ms: Some(NOW - 10_000_000) }])
    }
    fn ask_to_quit(&mut self, _: i32, _: &str) -> Result<(), String> {
        Ok(())
    }
    fn force_quit(&mut self, _: i32, _: &str) -> Result<(), String> {
        Ok(())
    }
}

fn config(name: &str) -> GuardConfig {
    let dir: PathBuf = std::env::temp_dir().join(format!("leko-closing-notice-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    GuardConfig { heartbeat_dir: dir.join("beats"), events_path: dir.join("events.json"), support_dir: dir }
}

/// Run the guard once a second for `seconds` and return every notification it sent.
fn notifications(name: &str, dry_run: bool, fails: bool, seconds: i64) -> (Vec<String>, String) {
    let sent = Rc::new(RefCell::new(Vec::new()));
    let kept = sent.clone();
    let mut err = Vec::new();
    let mut guard = GuardRuntime::start(config(name), NOW, &mut err).with_notice(Box::new(move |text| {
        kept.borrow_mut().push(text.to_string());
        if fails { Err(std::io::Error::other("no screen")) } else { Ok(()) }
    }));
    for second in 0..seconds {
        guard.run(&mut OneBrowser, true, NOW + second * 1000, dry_run, &mut err);
    }
    let lines = sent.borrow().clone();
    (lines, String::from_utf8(err).unwrap())
}

/// AC-004
#[test]
fn a_countdown_sends_one_notification_with_the_shared_wording() {
    // Long enough for the start-up wait and most of the countdown, but not for the close.
    let (sent, _) = notifications("once", false, false, 20 + COUNTDOWN_MS / 1000 - 5);
    let warning = GuardEvent { id: 1, at_ms: NOW, kind: GuardEventKind::Warning, bundle_id: VIVALDI.into(), name: "Vivaldi".into(), seconds_left: COUNTDOWN_MS / 1000 };
    assert_eq!(sent, vec![event_line(&warning)]);
    assert!(sent[0].contains("30 seconds"), "{}", sent[0]);
    println!("a countdown sends one notification with the shared wording: ok");
}

#[test]
fn a_dry_run_shows_nothing_and_a_failed_notification_never_stops_the_guard() {
    assert!(notifications("dry", true, false, 45).0.is_empty());
    let (sent, err) = notifications("fails", false, true, 20 + COUNTDOWN_MS / 1000 + 5);
    assert!(!sent.is_empty());
    assert!(err.contains("could not show its warning: no screen"), "{err}");
}
