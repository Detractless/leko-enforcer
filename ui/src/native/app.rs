//! The native pill app: one panel, the controller and its layers, driven by stdin,
//! event monitors, hotkeys and the settings watcher. All state lives on the main
//! thread. Nothing is scheduled at idle: frames run only while something animates,
//! and the button watchdog runs only while a hold is active.

use super::thread::clipboard;
use super::card_layers::{CardHit, CardLayers, CARD_GAP, CARD_W};
use super::thread::corner_menu::Hot;
use super::controller::{Controller, Source};
use super::palette::{palette, Palette};
use super::panel::{self, Panel};
use super::pill_layers::PillLayers;
use super::{emit, inside, next_wake, now_ms, support_dir, takes_clicks, write_action, Rect};
use crate::card::{COMPACT_W, SLOT_H};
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

const KEY_SPACE: u16 = 49;

#[path = "../pill_probes/debug_hooks.rs"]
mod debug_hooks;
#[path = "footer/footer_window.rs"] mod footer_window;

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
    typer: super::footer::type_field::TypeField,
    ctrl: Controller,
    palette: &'static Palette,
    anchor: String,
    position_path: PathBuf,
    slot: Rect,
    win: Rect,
    screens: Vec<Rect>,
    visible: Vec<Rect>,
    primary_h: f64,
    card_win: Option<Rect>,
    /// Test hook (LEKO_PILL_DEBUG=1 only): debug commands on stdin and a pointer override.
    debug: bool,
    pointer: Option<(f64, f64)>,
    scale: f64,
    ignoring: bool,
    drag: Option<((f64, f64), Rect)>,
    keyboard_start: Option<(Rect, i32)>,
    wake: Option<(f64, u64)>,
    wake_gen: u64,
    _monitors: Vec<Retained<AnyObject>>,
    /// Hears button presses in other apps; installed only while the card or menu is open.
    outside: Option<Retained<AnyObject>>,
    _hotkeys: Option<move_mode::Hotkeys>,
}

impl App {
    fn mouse(&self) -> (f64, f64) { self.pointer.unwrap_or_else(|| panel::mouse_location(self.primary_h)) }

    fn reload_screens(&mut self) {
        (self.screens, self.primary_h) = panel::screens(self.mtm);
        self.visible = panel::visible_screens(self.mtm, self.primary_h);
    }

    /// The visible frame (no menu bar or Dock) of the screen nearest `r`.
    fn visible_for(&self, r: Rect) -> Rect {
        let c = (r.0 + r.2 / 2.0, r.1 + r.3 / 2.0);
        let dist = |s: &Rect| { let k = move_mode::clamp((c.0, c.1, 0.0, 0.0), *s); (k.0 - c.0).powi(2) + (k.1 - c.1).powi(2) };
        self.visible.iter().copied().min_by(|a, b| dist(a).total_cmp(&dist(b))).unwrap_or((0.0, 25.0, 1440.0, 875.0))
    }

    /// The pill capsule in global coordinates, centered in its slot.
    fn capsule(&self) -> Rect {
        let (w, h) = self.ctrl.size();
        (self.slot.0 + (self.slot.2 - w) / 2.0, self.slot.1 + (self.slot.3 - h) / 2.0, w, h)
    }

    fn card_rect(&self) -> Rect { self.card_win.unwrap_or((0.0, 0.0, 0.0, 0.0)) }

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
                "card_copy" => { clipboard::write(&self.ctrl.last_reply_text().unwrap_or_default()); }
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
        let screen = self.visible_for(self.slot);
        let (above, below) = move_mode::card_space(self.slot, screen);
        if self.ctrl.card.active { self.card.footer_h = self.ctrl.footer.height(); self.card.layout(&self.ctrl.card, &self.ctrl.thread, self.palette, (above.max(below) - CARD_GAP - 8.0).max(120.0)); }
        let placed = visible.then(|| move_mode::card_placement(self.slot, (CARD_W, self.card.card_h), screen, CARD_GAP));
        let (win, card) = placed.map_or((move_mode::panel_window(self.slot), None), |(win, card, _)| (win, Some(card)));
        self.card_win = card;
        // One layout step with implicit animations off: the window frame, the pill anchor and
        // the card change together, so the pill's screen center never drifts.
        let moved = win != self.win;
        self.panel.begin_layout();
        if moved { self.panel.set_frame(win, self.primary_h); self.win = win; }
        let scale = self.panel.scale();
        if scale != self.scale { self.scale = scale; self.pill.set_scale(scale); self.card.set_scale(scale); }
        let local_slot = (self.slot.0 - win.0, self.slot.1 - win.1, COMPACT_W, SLOT_H);
        self.pill.render(&mut self.ctrl, self.palette, local_slot, now);
        match card {
            Some(c) => self.card.render(&self.ctrl.card, &self.ctrl.thread, self.palette, c.0 - win.0, c.1 - win.1, local_slot.1, now),
            None => self.card.clear(),
        }
        if self.debug { crate::pill_probes::render_check::note_moving(&self.panel.root, "root"); }
        self.panel.end_layout(moved);
        self.sync_footer(visible);
        let p = self.mouse();
        let interactive = takes_clicks(inside(self.slot, p), self.ctrl.hold_active(), self.drag.is_some(),
            self.keyboard_start.is_some(), visible && inside(self.card_rect(), p));
        if interactive == self.ignoring { self.ignoring = !interactive; self.panel.set_ignores_mouse(self.ignoring); }
        let over = if visible { self.card.hit(p.0 - win.0, p.1 - win.1, self.ctrl.thread.menu.open) } else { CardHit::Outside };
        panel::point_hand(inside(self.capsule(), p) || matches!(over, CardHit::Menu | CardHit::Close | CardHit::Row(_) | CardHit::Footer(_)), p, self.primary_h);
        self.sync_outside_watch();
        self.ctrl.scroll_busy = self.card.gliding(now);
        self.route_posts();
        self.schedule(now);
    }

    /// The press watcher for other apps exists only while the card or menu is open, or while
    /// keyboard move waits for a click elsewhere to end it. At rest there is none.
    fn sync_outside_watch(&mut self) {
        let wanted = self.ctrl.card.active || self.ctrl.thread.menu.open || self.ctrl.keyboard_move;
        if wanted && self.outside.is_none() {
            self.outside = panel::add_outside_click_monitor(|event| with_app(|app| { app.on_event(event, false); }));
        } else if !wanted {
            if let Some(m) = self.outside.take() { panel::remove_monitor(&m); }
        }
    }

    fn schedule(&mut self, now: f64) {
        let Some(at) = next_wake(&self.ctrl, now) else { self.wake = None; return };
        if let Some((w, _)) = self.wake { if w <= at && w > now { return; } }
        self.wake_gen += 1;
        let gen = self.wake_gen; self.wake = Some((at, gen));
        let delay = Duration::from_secs_f64((at - now).max(1.0) / 1000.0);
        if let Ok(when) = DispatchTime::try_from(delay) {
            let _ = DispatchQueue::main().after(when, move || with_app(|app| app.on_wake(gen)));
        }
    }

    fn on_wake(&mut self, gen: u64) {
        if self.wake.map(|w| w.1) != Some(gen) { return; }
        self.wake = None;
        let now = now_ms(); self.ctrl.advance(now);
        // A test pill with a posted pointer ends a hold only by its own posted release.
        if self.ctrl.hold_active() && !(self.debug && self.pointer.is_some()) { self.ctrl.watchdog_check(panel::left_button_down(), panel::key_down(KEY_SPACE), now); }
        self.refresh();
    }

    fn hover(&mut self, p: (f64, f64), now: f64) {
        self.ctrl.set_hover(inside(self.slot, p));
        if self.ctrl.card.visible() {
            let hit = self.card.hit(p.0 - self.win.0, p.1 - self.win.1, self.ctrl.thread.menu.open);
            self.ctrl.set_card_hover(hit != CardHit::Outside, now);
            self.ctrl.thread.menu.hot = match hit { CardHit::Menu => Hot::Menu, CardHit::Close => Hot::Close, CardHit::Row(i) => Hot::Row(i), _ => Hot::None };
            let on_thread = (hit == CardHit::Card && !self.ctrl.thread.menu.open).then_some((p.0 - self.win.0, p.1 - self.win.1));
            self.card.hover_terms(on_thread, (self.win.0, self.win.1), self.palette, self.visible_for(self.slot), self.primary_h);
        }
    }

    /// One mouse, scroll or key event. Returns true to swallow a local event.
    fn on_event(&mut self, event: &NSEvent, local: bool) -> bool {
        // A test pill hears only its own posted events (timestamp 0), never the real mouse.
        if self.debug && self.pointer.is_some() && event.timestamp() > 0.0 { return false; }
        let now = now_ms();
        let kind = event.r#type();
        let pointer = matches!(kind, NSEventType::MouseMoved | NSEventType::LeftMouseDragged | NSEventType::LeftMouseDown
            | NSEventType::LeftMouseUp | NSEventType::RightMouseDown);
        let p = if pointer { panel::event_point(self.mtm, event, self.primary_h) } else { self.mouse() };
        let lp = (p.0 - self.win.0, p.1 - self.win.1);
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
                match self.card.hit(lp.0, lp.1, self.ctrl.thread.menu.open) {
                    CardHit::Close => self.ctrl.close_click(now),
                    CardHit::Menu => self.ctrl.menu_toggle(),
                    CardHit::Row(i) => self.ctrl.menu_row(i, now),
                    CardHit::Query => self.ctrl.card.toggle_query(),
                    CardHit::Footer(x) => self.footer_click(x),
                    CardHit::Card => self.ctrl.close_menu(),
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
            swallow = self.footer_wheel(event, p) || self.card.scroll_by(event.scrollingDeltaY() * step);
        } else if kind == NSEventType::KeyDown && local {
            let key = match event.keyCode() { 123 => "left", 124 => "right", 126 => "up", 125 => "down", 36 | 76 => "commit", 53 => "cancel", _ => "" };
            if self.footer_key(event.keyCode()) { swallow = true; } else if !key.is_empty() { self.ctrl.key(key, now); swallow = true; }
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
        if let (true, Some(cmd)) = (self.debug, value.get("debug").and_then(Value::as_str)) { return self.on_debug(cmd, value); }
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
                if let Some(muted) = update.mute { self.ctrl.thread.menu.muted = muted; }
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
    let win = move_mode::panel_window(slot);
    let panel = Panel::new(mtm, win, primary_h);
    let pill = PillLayers::new(&panel.canvas);
    let card = CardLayers::new(&panel.canvas);
    let visible = panel::visible_screens(mtm, primary_h);
    let monitors = panel::install_monitors(
        |event| with_app(|app| { app.on_event(event, false); }),
        |event| { let mut swallow = false; with_app(|app| swallow = app.on_event(event, true)); swallow },
    );
    let hotkeys = if std::env::var("LEKO_PILL_NO_HOTKEYS").as_deref() == Ok("1") { None } else {
        move_mode::Hotkeys::register(on_hotkey).map_err(|e| eprintln!("[leko-pill] hotkeys unavailable: {e}")).ok()
    };
    let app = App {
        mtm, panel, pill, card, typer: Default::default(), ctrl: Controller::new(config.quiet), palette: palette(&config.theme),
        anchor: config.anchor.clone(), position_path, slot, win, screens, visible, primary_h, card_win: None,
        debug: std::env::var("LEKO_PILL_DEBUG").as_deref() == Ok("1"), pointer: None, scale: 0.0, ignoring: true,
        drag: None, keyboard_start: None, wake: None, wake_gen: 0, _monitors: monitors, outside: None, _hotkeys: hotkeys,
    };
    APP.with(|cell| *cell.borrow_mut() = Some(app));
    with_app(|app| { app.ctrl.thread.menu.muted = config.mute_voice; if app.debug { app.card.trace = Some(Vec::new()); } app.ctrl.posts.push("check".into()); app.panel.show(); app.refresh(); });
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
