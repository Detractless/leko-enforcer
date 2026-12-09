//! AC-011: a voice turn that panics, or a thinking pill that never hears back, returns
//! the pill to idle. The pill side runs the real pill controller on a virtual clock with
//! the same wake rule as the app loop.

use leko_pill::native::controller::Controller;
use leko_pill::native::next_wake;
use leko_voice::replies::{TurnResult, TurnSignal};
use leko_voice::ui_bridge::{event_state, spawn_guarded_turn};
use std::sync::mpsc;
use std::time::Duration;

/// Runs the pill's own wakes from `from` to `until`; returns each state change and its time.
fn run_pill(pill: &mut Controller, from: f64, until: f64) -> Vec<(f64, String)> {
    let mut now = from;
    let mut seen: Vec<(f64, String)> = Vec::new();
    while let Some(at) = next_wake(pill, now) {
        if at > until { break; }
        now = at.max(now + 1.0);
        pill.advance(now);
        if seen.last().map(|s| s.1.as_str()) != Some(pill.state.as_str()) { seen.push((now, pill.state.clone())); }
    }
    seen
}

/// "a panicking or silent turn returns the pill to idle"
#[test]
fn a_panicking_or_silent_turn_returns_the_pill_to_idle() {
    // A turn that panics still reports an error instead of leaving the pill thinking.
    let (tx, rx) = mpsc::channel();
    let handle = spawn_guarded_turn(tx, 7, |_tx| -> TurnResult { panic!("simulated turn crash") });
    let signal = rx.recv_timeout(Duration::from_secs(5)).expect("a crashed turn still reports");
    handle.join().expect("the guard catches the panic");
    let TurnSignal::Done { turn_id: 7, result: TurnResult::Error(msg) } = signal else {
        panic!("expected an error for turn 7, got {signal:?}");
    };
    assert_eq!(msg, "turn crashed");

    // The voice loop sends that as an error state; the pill shows it, then is idle within 2.2 s.
    let mut pill = Controller::new(false);
    pill.handle_message(&event_state("thinking", None), 0.0);
    pill.handle_message(&event_state("error", Some(&msg)), 1000.0);
    assert_eq!(pill.state, "error");
    let seen = run_pill(&mut pill, 1000.0, 1000.0 + 2200.0 + 40.0);
    assert_eq!(pill.state, "idle", "error must clear within 2.2 s, saw {seen:?}");
    let idle_at = seen.iter().find(|s| s.1 == "idle").map(|s| s.0).unwrap();
    assert!(idle_at >= 1000.0 + 2200.0 - 1.0, "error shown for its full 2.2 s, idle at {idle_at}");

    // A thinking pill that hears nothing for 60 s shows error, then goes idle.
    let mut pill = Controller::new(false);
    pill.handle_message(&event_state("thinking", None), 0.0);
    let seen = run_pill(&mut pill, 0.0, 59_900.0);
    assert_eq!(pill.state, "thinking", "still thinking before 60 s, saw {seen:?}");
    let seen = run_pill(&mut pill, 59_900.0, 60_000.0 + 2200.0 + 80.0);
    let error_at = seen.iter().find(|s| s.1 == "error").map(|s| s.0).expect("silent thinking becomes error");
    assert!((60_000.0..=60_040.0).contains(&error_at), "error at {error_at}");
    assert_eq!(pill.state, "idle", "idle within 2.2 s of the error, saw {seen:?}");

    // At idle the pill books no wake at all, so it uses no CPU.
    assert_eq!(next_wake(&pill, 70_000.0), None);
    println!("a panicking or silent turn returns the pill to idle: ok");
}
