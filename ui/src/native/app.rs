//! The native pill app: one panel, the controller and its layers, driven by stdin,
//! event monitors, hotkeys and the settings watcher. All state lives on the main
//! thread. Nothing is scheduled at idle: frames run only while something animates,
//! and the button watchdog runs only while a hold is active.

use super::card_layers::{CardHit, CardLayers, WIN_EXTRA, WIN_W};
use super::controller::{Controller, Source};
use super::palette::{palette, Palette};
use super::panel::{self, Panel};
use super::pill_layers::PillLayers;
use super::{emit, inside, next_wake, now_ms, support_dir, takes_clicks, write_action, Rect};
use crate::card::{CAPSULE_INSET, COMPACT_W, SLOT_H};
use crate::daily_driver::poll::{spawn_poll_thread, PollSignal};
use crate::move_mode;
use crate::timer_poll::read_config;
use dispatch2::{DispatchQueue, DispatchTime};
use objc2::rc::{autoreleasepool, Retained};
use objc2::runtime::AnyObject;
use objc2::MainThreadMarker;
use objc2_app_kit::{NSApplication, NSApplicationActivationPolicy, NSEvent, NSEventType};
use serde_json::{json, Value};
use std::cell::RefCell;
use std::io::BufRead;
use std::path::PathBuf;
use std::time::Duration;

thread_local! { static APP: RefCell<Option<App>> = const { RefCell::new(None) }; }

const CARD_GAP: f64 = 8.0;
const KEY_SPACE: u16 = 49;

fn with_app(f: impl FnOnce(&mut App)) {
    APP.with(|cell| {
        let Ok(mut guard) = cell.try_borrow_mut() else { return };
        if let Some(app) = guard.as_mut() { autoreleasepool(|_| f(app)); }
    });
}

fn on_hotkey(id: u32, pressed: bool) { with_app(|app| app.hotkey(id, pressed)); }

pub struct App {
    mtm: MainThreadMarker,
    panel: Panel,
    pill: PillLayers,
    card: CardLayers,
    ctrl: Controller,
    palette: &'static Palette,
    anchor: String,
    position_path: PathBuf,
    slot: Rect,
    win: Rect,
    screens: Vec<Rect>,
    primary_h: f64,
    scale: f64,
    ignoring: bool,
    drag: Option<((f64, f64), Rect)>,
    keyboard_start: Option<(Rect, i32)>,
    wake: Option<(f64, u64)>,
    wake_gen: u64,
    _monitors: Vec<Retained<AnyObject>>,
    _hotkeys: Option<move_mode::Hotkeys>,
}

impl App {
    fn mouse(&self) -> (f64, f64) { panel::mouse_location(self.primary_h) }

    fn reload_screens(&mut self) { (self.screens, self.primary_h) = panel::screens(self.mtm); }

    fn screen_for(&self, r: Rect) -> Rect {
        let c = (r.0 + r.2 / 2.0, r.1 + r.3 / 2.0);
        let dist = |s: &Rect| { let k = move_mode::clamp((c.0, c.1, 0.0, 0.0), *s); (k.0 - c.0).powi(2) + (k.1 - c.1).powi(2) };
        self.screens.iter().copied().min_by(|a, b| dist(a).total_cmp(&dist(b))).unwrap_or((0.0, 0.0, 1440.0, 900.0))
    }

    /// The pill capsule in global coordinates, centered in its slot.
    fn capsule(&self) -> Rect {
        let (w, h) = self.ctrl.size();
        (self.slot.0 + (self.slot.2 - w) / 2.0, self.slot.1 + (self.slot.3 - h) / 2.0, w, h)
    }

    fn card_rect(&self) -> Rect { (self.win.0, self.win.1 + self.card.card_y, self.win.2, self.card.card_h) }

    fn save(&self) { let _ = move_mode::save(&self.position_path, move_mode::slot_window(self.slot)); }

    fn route_posts(&mut self) {
        for action in self.ctrl.take_posts() {
            match action.as_str() {
                "hover_on" | "hover_off" | "check" => emit(&action),
                "move_start" => { self.reload_screens(); self.drag = Some((self.mouse(), self.slot)); }
                "move_end" => { if self.drag.take().is_some() { self.save(); } }
                "move_toggle" => { self.drag = None; if !self.ctrl.move_mode { self.save(); } }
                "move_keyboard_start" => {
                    self.reload_screens();
                    self.keyboard_start = Some((self.slot, panel::frontmost_pid()));
                    panel::allow_key_focus(true);
                    self.panel.focus(self.mtm);
                }
                a if a.starts_with("move_key_") => self.move_key(&a["move_key_".len()..]),
                a if a.starts_with("card_") || a.starts_with("move_") => {}
                a => write_action(a),
            }
        }
    }

    fn move_key(&mut self, key: &str) {
        let Some((start, pid)) = self.keyboard_start else { return };
        self.slot = move_mode::key_step(self.slot, start, key, &self.screens);
        if matches!(key, "commit" | "cancel" | "interrupt") {
            if key == "commit" { self.save(); }
            self.keyboard_start = None;
            panel::allow_key_focus(false);
            self.panel.resign();
            if key != "interrupt" { panel::restore_previous_app(pid); }
        }
    }

    /// Applies posts, sizes the window, draws, sets click-through and books the next wake.
    fn refresh(&mut self) {
        let now = now_ms();
        self.route_posts();
        let visible = self.ctrl.card.visible();
        let screen = self.screen_for(self.slot);
        if self.ctrl.card.active { self.card.layout(&self.ctrl.card, self.palette, (screen.3 - 104.0).max(120.0)); }
        let win = if visible {
            move_mode::card_frame(self.slot, (0.0, 0.0, WIN_W, self.card.card_h + WIN_EXTRA), screen).0
        } else {
            move_mode::slot_window(self.slot)
        };
        if win != self.win { self.panel.set_frame(win, self.primary_h); self.win = win; }
        let scale = self.panel.scale();
        if scale != self.scale { self.scale = scale; self.pill.set_scale(scale); self.card.set_scale(scale); }
        let local_slot = (self.slot.0 - win.0, self.slot.1 - win.1, COMPACT_W, SLOT_H);
        self.pill.render(&mut self.ctrl, self.palette, local_slot, now);
        if visible {
            let card_y = if local_slot.1 <= CAPSULE_INSET + 0.5 { CAPSULE_INSET + SLOT_H + CARD_GAP } else { 0.0 };
            self.card.render(&self.ctrl.card, self.palette, card_y, now);
        } else {
            self.card.clear();
        }
        panel::allow_key_focus(self.keyboard_start.is_some() || visible);
        let p = self.mouse();
        let interactive = takes_clicks(inside(self.slot, p), self.ctrl.hold_active(), self.drag.is_some(),
            self.keyboard_start.is_some(), visible && inside(self.card_rect(), p));
        if interactive == self.ignoring { self.ignoring = !interactive; self.panel.set_ignores_mouse(self.ignoring); }
        self.route_posts();
        self.schedule(now);
    }

    fn schedule(&mut self, now: f64) {
        let Some(at) = next_wake(&self.ctrl, now) else { self.wake = None; return };
        if let Some((w, _)) = self.wake { if w <= at && w > now { return; } }
        self.wake_gen += 1;
        let gen = self.wake_gen;
        self.wake = Some((at, gen));
        let delay = Duration::from_secs_f64((at - now).max(1.0) / 1000.0);
        if let Ok(when) = DispatchTime::try_from(delay) {
            let _ = DispatchQueue::main().after(when, move || with_app(|app| app.on_wake(gen)));
        }
    }

    fn on_wake(&mut self, gen: u64) {
        if self.wake.map(|w| w.1) != Some(gen) { return; }
        self.wake = None;
        let now = now_ms();
        self.ctrl.advance(now);
        if self.ctrl.hold_active() { self.ctrl.watchdog_check(panel::left_button_down(), panel::key_down(KEY_SPACE), now); }
        self.refresh();
    }

    fn hover(&mut self, p: (f64, f64), now: f64) {
        self.ctrl.set_hover(inside(self.slot, p));
        if self.ctrl.card.visible() {
            let hit = self.card.hit(p.0 - self.win.0, p.1 - self.win.1);
            self.ctrl.set_card_hover(hit != CardHit::Outside, now);
            self.ctrl.card.close_hovered = hit == CardHit::Close;
        }
    }

    /// One mouse, scroll or key event. Returns true to swallow a local event.
    fn on_event(&mut self, event: &NSEvent, local: bool) -> bool {
        let now = now_ms();
        let p = self.mouse();
        let lp = (p.0 - self.win.0, p.1 - self.win.1);
        let kind = event.r#type();
        let mut swallow = false;
        if kind == NSEventType::MouseMoved || kind == NSEventType::LeftMouseDragged {
            if let (Some((start, from)), true) = (self.drag, kind == NSEventType::LeftMouseDragged) {
                self.slot = move_mode::drag_slot(from, start, p, &self.screens);
            }
            self.hover(p, now);
        } else if kind == NSEventType::LeftMouseDown && local {
            swallow = true;
            if inside(self.capsule(), p) {
                self.ctrl.pointer_down(Source::Mouse, now);
            } else if self.ctrl.card.visible() {
                match self.card.hit(lp.0, lp.1) {
                    CardHit::Close => self.ctrl.close_click(now),
                    CardHit::Query => self.ctrl.card.toggle_query(),
                    CardHit::Card => {}
                    CardHit::Outside => self.ctrl.outside_click(now),
                }
            }
        } else if kind == NSEventType::LeftMouseDown {
            self.ctrl.outside_click(now);
        } else if kind == NSEventType::LeftMouseUp {
            if local && self.ctrl.move_mode { self.ctrl.pointer_up(now) } else { self.ctrl.global_up(now) }
        } else if kind == NSEventType::RightMouseDown && local && inside(self.slot, p) {
            swallow = true;
            self.ctrl.right_click();
        } else if kind == NSEventType::ScrollWheel && local && self.ctrl.card.visible() {
            let step = if event.hasPreciseScrollingDeltas() { 1.0 } else { 10.0 };
            swallow = self.card.scroll_by(event.scrollingDeltaY() * step);
        } else if kind == NSEventType::KeyDown && local {
            let key = match event.keyCode() { 123 => "left", 124 => "right", 126 => "up", 125 => "down", 36 | 76 => "commit", 53 => "cancel", _ => "" };
            if !key.is_empty() { self.ctrl.key(key, now); swallow = true; }
        }
        self.refresh();
        swallow
    }

    fn hotkey(&mut self, id: u32, pressed: bool) {
        let now = now_ms();
        if id == move_mode::HOTKEY_MOVE && !pressed {
            self.ctrl.keyboard_move_shortcut();
        } else if id == move_mode::HOTKEY_PTT && pressed {
            self.ctrl.pointer_down(Source::Hotkey, now);
        } else if id == move_mode::HOTKEY_PTT && self.ctrl.hold_source == Some(Source::Hotkey) {
            self.ctrl.global_up(now);
        }
        self.refresh();
    }

    fn on_message(&mut self, value: &Value) {
        self.ctrl.handle_message(value, now_ms());
        self.refresh();
    }

    fn on_signal(&mut self, signal: PollSignal) {
        match signal {
            PollSignal::Event(raw) => { if let Ok(v) = serde_json::from_str::<Value>(&raw) { self.ctrl.handle_message(&v, now_ms()); } }
            PollSignal::Timer(text) => self.ctrl.handle_message(&json!({"state": "timer_start", "timer": text}), now_ms()),
            PollSignal::TimerStop => self.ctrl.handle_message(&json!({"state": "timer_stop"}), now_ms()),
            PollSignal::Settings(update) => {
                let config = read_config(&support_dir());
                self.palette = palette(&config.theme);
                eprintln!("[leko-pill] theme {}", config.theme);
                self.ctrl.quiet = config.quiet;
                if let Some(anchor) = update.anchor {
                    self.anchor = anchor;
                    self.reload_screens();
                    self.slot = move_mode::restore_slot(&self.anchor, &self.position_path, &self.screens);
                }
            }
        }
        self.refresh();
    }
}

/// Starts the pill and runs the AppKit loop until stdin closes.
pub fn run() {
    let mtm = MainThreadMarker::new().expect("the pill must start on the main thread");
    let ns_app = NSApplication::sharedApplication(mtm);
    ns_app.setActivationPolicy(NSApplicationActivationPolicy::Accessory);
    let support = support_dir();
    let config = read_config(&support);
    let (screens, primary_h) = panel::screens(mtm);
    let position_path = support.join("pill-position.json");
    let slot = move_mode::restore_slot(&config.anchor, &position_path, &screens);
    let win = move_mode::slot_window(slot);
    let panel = Panel::new(mtm, win, primary_h);
    let pill = PillLayers::new(&panel.root);
    let card = CardLayers::new(&panel.root);
    let monitors = panel::install_monitors(
        |event| with_app(|app| { app.on_event(event, false); }),
        |event| { let mut swallow = false; with_app(|app| swallow = app.on_event(event, true)); swallow },
    );
    let hotkeys = if std::env::var("LEKO_PILL_NO_HOTKEYS").as_deref() == Ok("1") { None } else {
        move_mode::Hotkeys::register(on_hotkey).map_err(|e| eprintln!("[leko-pill] hotkeys unavailable: {e}")).ok()
    };
    let app = App {
        mtm, panel, pill, card, ctrl: Controller::new(config.quiet), palette: palette(&config.theme),
        anchor: config.anchor.clone(), position_path, slot, win, screens, primary_h, scale: 0.0, ignoring: true,
        drag: None, keyboard_start: None, wake: None, wake_gen: 0, _monitors: monitors, _hotkeys: hotkeys,
    };
    APP.with(|cell| *cell.borrow_mut() = Some(app));
    with_app(|app| { app.ctrl.posts.push("check".into()); app.panel.show(); app.refresh(); });
    std::thread::spawn(|| {
        for line in std::io::stdin().lock().lines() {
            let Ok(line) = line else { break };
            let Ok(value) = serde_json::from_str::<Value>(&line) else { continue };
            if !value.is_object() { continue; }
            DispatchQueue::main().exec_async(move || with_app(|app| app.on_message(&value)));
        }
        DispatchQueue::main().exec_async(|| std::process::exit(0));
    });
    spawn_poll_thread(support, |signal| DispatchQueue::main().exec_async(move || with_app(|app| app.on_signal(signal))));
    ns_app.run();
}
