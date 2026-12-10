//! `--controller-probe`: replays input on a virtual clock through the same wake rule
//! the app loop uses, so tests see posts, sizes, timeouts and idle wake counts. It also
//! moves the pill slot with the app's own move rules; the spot is saved only when
//! `LEKO_PILL_SUPPORT_DIR` points at a test folder.

use crate::move_mode;
use crate::native::controller::{Controller, Source};
use crate::native::{inside, next_wake, takes_clicks, Rect};
use serde_json::{json, Value};
use std::io::BufRead;
use std::path::PathBuf;

struct Sim {
    ctrl: Controller, now: f64, mouse: bool, hotkey: bool, wakes: u64, quiet: bool,
    slot: Rect, screens: Vec<Rect>, path: Option<PathBuf>, point: (f64, f64),
    drag: Option<((f64, f64), Rect)>, key_start: Option<Rect>,
}

fn rect_of(v: &Value) -> Option<Rect> {
    let a = v.as_array()?;
    let n = |i: usize| a.get(i).and_then(Value::as_f64);
    Some((n(0)?, n(1)?, n(2)?, n(3)?))
}

impl Sim {
    /// Runs every wake the app would book up to `t`, with the watchdog during holds.
    fn run_to(&mut self, t: f64) {
        while let Some(at) = next_wake(&self.ctrl, self.now) {
            if at > t { break; }
            self.now = at.max(self.now + 1.0);
            self.wakes += 1;
            self.ctrl.advance(self.now);
            if self.ctrl.hold_active() { self.ctrl.watchdog_check(self.mouse, self.hotkey, self.now); }
        }
        self.now = self.now.max(t);
    }

    fn apply(&mut self, v: &Value) {
        let now = self.now;
        let on = v.get("on").and_then(Value::as_bool).unwrap_or(false);
        let c = &mut self.ctrl;
        match v.get("op").and_then(Value::as_str).unwrap_or("") {
            "msg" => c.handle_message(v.get("msg").unwrap_or(&Value::Null), now),
            "line" => {
                let raw = v.get("raw").and_then(Value::as_str).unwrap_or("");
                if let Ok(m) = serde_json::from_str::<Value>(raw) { if m.is_object() { c.handle_message(&m, now); } }
            }
            "down" => { self.mouse = true; c.pointer_down(Source::Mouse, now); }
            "up" => { self.mouse = false; if c.move_mode { c.pointer_up(now) } else { c.global_up(now) } }
            "lost_up" => self.mouse = false,
            "hotkey_down" => { self.hotkey = true; c.pointer_down(Source::Hotkey, now); }
            "hotkey_up" => { self.hotkey = false; if c.hold_source == Some(Source::Hotkey) { c.global_up(now); } }
            "right_click" => c.right_click(),
            "keyboard_move" => c.keyboard_move_shortcut(),
            "key" => c.key(v.get("key").and_then(Value::as_str).unwrap_or(""), now),
            "blur" => c.blur(now),
            "outside" => c.outside_click(now),
            "close" => c.close_click(now),
            "query" => c.card.toggle_query(),
            "menu" => c.menu_toggle(),
            "menu_row" => c.menu_row(v.get("row").and_then(Value::as_u64).unwrap_or(0) as usize, now),
            "mute_setting" => c.thread.menu.muted = on,
            "hover" => c.set_hover(on),
            "card_hover" => c.set_card_hover(on, now),
            "screens" => {
                self.screens = v.get("screens").and_then(Value::as_array).into_iter().flatten().filter_map(rect_of).collect();
            }
            "mouse" => {
                self.point = (v.get("x").and_then(Value::as_f64).unwrap_or(0.0), v.get("y").and_then(Value::as_f64).unwrap_or(0.0));
                if let Some((start, from)) = self.drag { self.slot = move_mode::drag_slot(from, start, self.point, &self.screens); }
                let hovered = inside(self.slot, self.point);
                self.ctrl.set_hover(hovered);
            }
            "restart" => self.restart(v.get("anchor").and_then(Value::as_str).unwrap_or("bottom-center")),
            _ => {}
        }
        self.route_moves();
    }

    fn restart(&mut self, anchor: &str) {
        self.ctrl = Controller::new(self.quiet);
        (self.drag, self.key_start) = (None, None);
        let missing = PathBuf::from("/nonexistent/pill-position.json");
        self.slot = move_mode::restore_slot(anchor, self.path.as_deref().unwrap_or(&missing), &self.screens);
    }

    fn save(&self) {
        if let Some(path) = &self.path { let _ = move_mode::save(path, move_mode::slot_window(self.slot)); }
    }

    /// Applies move posts the way the app routes them; the posts still show in the report.
    fn route_moves(&mut self) {
        for action in self.ctrl.posts.clone() {
            match action.as_str() {
                "move_start" => self.drag = Some((self.point, self.slot)),
                "move_end" => { if self.drag.take().is_some() { self.save(); } }
                "move_toggle" => { self.drag = None; if !self.ctrl.move_mode { self.save(); } }
                "move_keyboard_start" => self.key_start = Some(self.slot),
                a if a.starts_with("move_key_") => {
                    let Some(start) = self.key_start else { continue };
                    let key = &a["move_key_".len()..];
                    self.slot = move_mode::key_step(self.slot, start, key, &self.screens);
                    if matches!(key, "commit" | "cancel" | "interrupt") { self.key_start = None; }
                    if key == "commit" { self.save(); }
                }
                _ => {}
            }
        }
    }

    fn report(&mut self) -> Value {
        let clicks = takes_clicks(inside(self.slot, self.point), self.ctrl.hold_active(), self.drag.is_some(), self.key_start.is_some(), false);
        let c = &mut self.ctrl;
        let (w, h) = c.size();
        let posts = c.take_posts();
        let out = json!({
            "t": self.now, "state": c.state, "visual": c.visual_state(), "size": [w, h],
            "label": c.label(), "bars": c.bar_count(), "bar_heights": c.bars.clone().step(self.now, c.reactive()).heights, "dash": c.dash(), "hold": c.hold_active(),
            "move_mode": c.move_mode, "hovered": c.hovered, "posts": posts, "wakes": self.wakes,
            "next_wake": next_wake(c, self.now), "slot": [self.slot.0, self.slot.1, self.slot.2, self.slot.3],
            "click_through": !clicks,
            "thread": {
                "earlier": c.thread.turns.iter().map(|t| t.query.clone()).collect::<Vec<_>>(), "serial": c.thread.serial,
                "menu_open": c.thread.menu.open, "muted": c.thread.menu.muted, "copied_until": c.thread.menu.copied_until,
                "rows": c.thread.menu.rows(c.last_reply_text().is_some(), self.now).map(|r| json!({ "label": r.0, "dim": r.1 })),
                "last_reply": c.last_reply_text(), "cancelled": c.thread.cancelled,
            },
            "card": {
                "visible": c.card.visible(), "active": c.card.active, "fading": c.card.fading,
                "hovered": c.card.hovered, "thinking": c.card.thinking, "speaking": c.card.speaking, "body": c.card.body(), "query": c.card.query_display(),
                "columns": c.card.columns, "rows": c.card.rows,
            },
        });
        self.wakes = 0;
        out
    }
}

/// One JSON op per line: {"t": ms, "op": "...", ...}. Prints the state after each.
pub fn run() {
    let quiet = std::env::args().any(|a| a == "--quiet-timer");
    let path = std::env::var_os("LEKO_PILL_SUPPORT_DIR").map(|d| PathBuf::from(d).join("pill-position.json"));
    let mut sim = Sim {
        ctrl: Controller::new(quiet), now: 0.0, mouse: false, hotkey: false, wakes: 0, quiet,
        slot: (0.0, 0.0, 0.0, 0.0), screens: vec![(0.0, 0.0, 1440.0, 900.0)], path, point: (-1.0, -1.0),
        drag: None, key_start: None,
    };
    sim.restart(&std::env::var("LEKO_PILL_ANCHOR").unwrap_or_else(|_| "bottom-center".into()));
    for line in std::io::stdin().lock().lines() {
        let Ok(line) = line else { break };
        let Ok(v) = serde_json::from_str::<Value>(&line) else { continue };
        let t = v.get("t").and_then(Value::as_f64).unwrap_or(sim.now);
        sim.run_to(t);
        sim.apply(&v);
        println!("{}", sim.report());
    }
}
