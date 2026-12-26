//! Probe modes that tests run instead of the window: the headless state snapshot,
//! the timer and settings reader, the hover input model, the native controller
//! replay and (macOS) the offscreen render check.

pub mod controller_replay;
#[cfg(target_os = "macos")]
pub mod local_pick;
#[cfg(target_os = "macos")]
pub mod png_writer;
#[cfg(target_os = "macos")]
mod add_form_scenes;
#[cfg(target_os = "macos")]
pub mod render_check;
#[cfg(target_os = "macos")]
pub mod scroll_bar_facts;
#[cfg(all(test, target_os = "macos"))]
mod page_scenes;
#[cfg(all(test, target_os = "macos"))]
mod pill_scenes;

use crate::native_input::{CursorPoint, InputEvent, NativeInput, TestCursor};
use crate::state::Machine;
use crate::timer_poll::{now_epoch_seconds, poll_step, read_config, TimerUpdate};
use serde_json::{json, Value};
use std::io::BufRead;
use std::path::PathBuf;

fn lines() -> impl Iterator<Item = Value> {
    std::io::stdin().lock().lines().map_while(Result::ok).map(|l| serde_json::from_str(&l).unwrap_or_default())
}

fn headless() {
    let quiet = std::env::args().any(|arg| arg == "--quiet-timer");
    let mut machine = Machine::new(quiet);
    for value in lines() {
        if value.get("event").and_then(Value::as_str).is_none() { continue; }
        let now = value.get("now_ms").and_then(Value::as_f64).unwrap_or(0.0) / 1000.0;
        let duration = value.get("duration_ms").and_then(Value::as_f64).unwrap_or(0.0) / 1000.0;
        let snap = machine.apply_value(&value, now, duration);
        println!("{}", json!({
            "state": snap.state, "text": snap.text, "width": snap.width,
            "height": snap.height, "timer": snap.timer, "bars": snap.bars,
            "dash": snap.dash, "card_active": snap.card_active, "card_text": snap.card_text,
            "card_columns": snap.card_columns, "card_rows": snap.card_rows,
            "card_width": snap.card_width, "card_height": snap.card_height,
        }));
    }
}

fn timer_probe() {
    let mut was_active = false;
    for value in lines() {
        let Some(dir) = value.get("dir").and_then(Value::as_str) else { continue };
        let dir_path = PathBuf::from(dir);
        if let Some(events) = value.get("events") {
            let _ = std::fs::write(dir_path.join("pill-events.json"), events.to_string());
        }
        let now = value.get("now_epoch").and_then(Value::as_f64).unwrap_or_else(now_epoch_seconds);
        let config = read_config(&dir_path);
        let (update, timer) = match poll_step(config.quiet, &mut was_active, &dir_path, now) {
            Some(TimerUpdate::Start(text)) => ("timer_start", text),
            Some(TimerUpdate::Stop) => ("timer_stop", String::new()),
            None => ("none", String::new()),
        };
        println!("{}", json!({"theme": config.theme, "anchor": config.anchor, "quiet": config.quiet, "threshold": config.threshold_minutes, "update": update, "timer": timer}));
    }
}

fn input_probe() {
    let mut input = NativeInput::new((100.0, 100.0, 160.0, 56.0), TestCursor::default());
    for value in lines() {
        input.provider.point = value.get("x").and_then(Value::as_f64)
            .zip(value.get("y").and_then(Value::as_f64))
            .map(|(x, y)| CursorPoint { x, y });
        let name = match input.poll() {
            InputEvent::Enter => "enter",
            InputEvent::Leave => "leave",
            InputEvent::None => "none",
        };
        println!("{}", json!({
            "event": name, "inside": input.inside,
            "ignore_mouse": input.ignores_mouse, "cadence_ms": input.cadence_ms(),
        }));
    }
}

/// Runs the probe named on the command line. Returns true when one ran.
pub fn maybe_run() -> bool {
    let has = |flag: &str| std::env::args().any(|a| a == flag);
    if has("--headless") { headless(); return true; }
    if has("--input-probe") { input_probe(); return true; }
    if has("--timer-probe") { timer_probe(); return true; }
    if has("--controller-probe") { controller_replay::run(); return true; }
    #[cfg(target_os = "macos")]
    if has("--render-probe") { render_check::run(); return true; }
    crate::daily_driver::poll::maybe_probe()
}
