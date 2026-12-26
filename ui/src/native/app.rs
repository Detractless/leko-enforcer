//! The native pill app: one panel, the controller and its layers, driven by stdin,
//! event monitors, hotkeys and the settings watcher. All state lives on the main
//! thread. Nothing is scheduled at idle: frames run only while something animates,
//! and the button watchdog runs only while a hold is active.

use super::card_layers::{CardHit, CardLayers};
use crate::corner_column::{open_in_place, placement};
use super::thread::corner_menu::Hot;
use super::controller::{key_word, Controller, Source};
use super::palette::{palette, Palette};
use super::panel::{self, Panel};
use super::pill_layers::PillLayers;
use super::{emit, inside, next_wake, now_ms, support_dir, takes_clicks, write_action, Rect};
use super::rest_pill::grow_layers::{Grower, Placed};
use super::rest_pill::pill_sizes::{PILL_H, PILL_W};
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
#[path = "inline_rules/app_hooks.rs"] mod inline_app;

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
    grow: Grower,
    typer: super::footer::type_field::TypeField,
    browse_box: super::footer::type_field::TypeField, form_boxes: footer_window::form_app::FormBoxes,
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
    press: move_mode::PressDrag,
    wake: Option<(f64, u64)>,
    wake_gen: u64,
    ticks: super::thread::corner_menu::Ticks,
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
    fn visible_for(&self, r: Rect) -> Rect { open_in_place::screen_of(r, &self.visible) }

    /// The screen is about to show a picture `lead` ms from now: the one step of a moving list for it.
    fn on_frame(&mut self, lead: f64) { self.ticks.begin(now_ms(), lead); self.refresh(); self.ticks.end(); }

    fn save(&self) { let _ = move_mode::save(&self.position_path, self.slot); }

    fn route_posts(&mut self) {
        for action in self.ctrl.take_posts() {
            match action.as_str() {
                "check" => emit(&action),
                a if a.starts_with("card_") => {}
                a => write_action(a),
            }
        }
    }

    /// Applies posts, sizes the window, draws, sets click-through and books the next wake.
    fn refresh(&mut self) {
        let now = now_ms();
        self.route_posts();
        let screen = self.visible_for(self.slot);
        let at = self.ticks.step_time(now);
        self.ctrl.hold_tick(now, self.mouse(), self.debug && self.pointer.is_some() || panel::left_button_down());
        if let Some(t) = at { self.ctrl.thread.menu.step(t); self.ctrl.thread.rules.step_slide(t); }
        if self.ctrl.card.active { self.ctrl.fit_bar(); self.card.footer_h =self.ctrl.footer.height(); self.card.layout(&self.ctrl.card, &self.ctrl.thread, self.palette, open_in_place::tallest(screen)); }
        // The bar grows out of the pill's spot and shrinks back into it; the window is the bar's
        // alone until the shrink ends, and the pill is drawn only when it has.
        self.card.fit_page(&mut self.ctrl.thread.menu, self.slot, screen); let bar = open_in_place::bar_rect(self.slot, screen, self.card.card_h);
        let room = self.card.wide_room(self.slot, screen, self.ctrl.thread.menu.room_above());
        let step = self.grow.step(self.ctrl.card.active, now, Placed { pill: self.slot, bar, room, seen: self.card.bar_box(bar, &self.ctrl.footer) });
        let (card, entering, visible) = (step.card, step.entering(), step.card.is_some());
        self.card_win = step.take;
        self.ctrl.thread.menu.pointer_in = card.is_some_and(|c| inside(c, self.mouse()) || inside(self.card.bar_box(bar, &self.ctrl.footer), self.mouse()));
        // One layout step with implicit animations off: the window frame, the pill anchor and
        // the card change together, so the pill's screen center never drifts. While a list moves
        // the window already has the room of its tallest point, so it is not resized per step.
        let win = placement::window(move_mode::panel_window(self.slot), step.room);
        let moved = win != self.win;
        self.panel.begin_layout();
        if moved { self.panel.set_frame(win, self.primary_h); self.win = win; }
        let scale = self.panel.scale();
        if scale != self.scale { self.scale = scale; self.pill.set_scale(scale); self.card.set_scale(scale); }
        let local_slot = (self.slot.0 - win.0, self.slot.1 - win.1, PILL_W, PILL_H);
        self.pill.held_back = !step.pill;
        self.pill.render(&mut self.ctrl, self.palette, local_slot, now);
        match card {
            Some(c) => self.card.render(&self.ctrl.card, &self.ctrl.thread, self.palette, c.0 - win.0, c.1 - win.1, now),
            None => self.card.clear(),
        }
        self.grow.paint(&step, (win.0, win.1), self.palette, self.card.contents_layer());
        if self.debug { crate::pill_probes::render_check::note_moving(&self.panel.root, "root"); }
        self.panel.end_layout(moved);
        let on = self.panel.sync_frames(self.ctrl.thread.menu.moving() || self.ctrl.thread.rules.slide_moving(),|lead| with_app(|app| app.on_frame(lead)));
        self.ticks.note(&self.ctrl.thread.menu, on, at, win.3, now);
        self.sync_footer(visible, entering, now);
        let p = self.mouse();
        // Clicks land only on the pill and inside the column; the rest of the window lets them through.
        let interactive = takes_clicks(!visible && inside(self.slot, p), self.ctrl.hold_active(), self.press.pressed(), placement::takes_point(self.slot, self.card_win, p) || visible && inside(self.card.bar_box(bar, &self.ctrl.footer), p));
        if interactive == self.ignoring { self.ignoring = !interactive; self.panel.set_ignores_mouse(self.ignoring); }
        let over = if visible { self.card.hit(p.0 - win.0, p.1 - win.1, &self.ctrl.thread.menu) } else { CardHit::Outside };
        let hand = match over { CardHit::Footer(x, y) => self.footer_hand(x, y), h => h.points() };
        self.card.hot_thumb(over);
        self.card.hot_term(over, &self.palette);
        panel::point_hand(hand, p, self.primary_h);
        self.sync_outside_watch();
        self.ctrl.scroll_busy = self.card.gliding(now) || self.ctrl.footer.dictating;
        self.route_posts();
        self.schedule(now);
    }

    /// The press watcher for other apps exists only while the small model list is open, to fold it.
    /// At rest, with Settings open, and with the card open and no list, there is none.
    fn sync_outside_watch(&mut self) {
        let wanted = self.ctrl.watches_outside();
        if wanted && self.outside.is_none() {
            self.outside = panel::add_outside_click_monitor(|event| with_app(|app| { app.on_event(event, false); }));
        } else if !wanted {
            if let Some(m) = self.outside.take() { panel::remove_monitor(&m); }
        }
    }

    fn schedule(&mut self, now: f64) {
        let Some(at) = next_wake(&self.ctrl, now).into_iter().chain(self.grow.wake()).min_by(f64::total_cmp) else { self.wake = None; return };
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
        if self.ctrl.card.visible() {
            let hit = self.card.hit(p.0 - self.win.0, p.1 - self.win.1, &self.ctrl.thread.menu);
            self.ctrl.set_card_hover(hit != CardHit::Outside, now);
            self.ctrl.thread.menu.hot = if let CardHit::Row(i) = hit { Hot::Row(i) } else { Hot::None };
            self.card.hover_inline(p.0 - self.win.0, p.1 - self.win.1, self.ctrl.thread.menu.is_open());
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
            if kind == NSEventType::LeftMouseDragged && self.press.pressed() {
                self.reload_screens();
                if let Some(slot) = self.press.moved(p, &self.screens) {
                    self.slot = slot;
                    self.ctrl.close_menu();
                }
            }
            self.hover(p, now); if kind == NSEventType::LeftMouseDragged { self.ctrl.thread.menu.lists.bar_drag(lp.1 - self.card.bar_origin().1); }
        } else if kind == NSEventType::LeftMouseDown && local {
            swallow = true;
            let hit = if self.ctrl.card.visible() { self.card.hit(lp.0, lp.1, &self.ctrl.thread.menu) } else { CardHit::Outside };
            if !matches!(hit, CardHit::Footer(..) | CardHit::Inline(_)) { self.blur_box(); }
            self.press_away(if let CardHit::Inline(h) = hit { Some(h) } else { None });
            if !self.ctrl.card.visible() && inside(self.slot, p) {
                self.press.press(p, self.slot);
            } else if self.grow.on_shape(p, now) || !self.ctrl.card.active && inside(self.slot, p) {
                self.press.press(p, self.slot); // a click on the shrinking shape opens the bar again
            } else if self.ctrl.card.visible() {
                self.bar_press(hit, lp, p, now);
                match hit {
                    CardHit::Model => self.ctrl.model_toggle(),
                    CardHit::Row(i) => swallow = self.row_click(i, lp.0 - self.card.bar_origin().0, now),
                    CardHit::Query => self.ctrl.card.toggle_query(),
                    CardHit::Footer(x, y) => swallow = self.footer_click(x, y, now),
                    CardHit::Card => self.ctrl.close_menu(),
                    CardHit::Bar => self.ctrl.bar_click(),
                    CardHit::Page => { let o = self.card.bar_origin(); self.ctrl.thread.menu.lists.bar_grab(lp.0 - o.0, lp.1 - o.1); }
                    CardHit::Thumb(i, up) => self.thumb_click(i, up),
                    CardHit::Term(i) => { if let Some(line) = self.card.term_question(i, now) { super::emit_line(&line); } }
                    CardHit::Inline(h) => self.inline_click(h),
                    CardHit::Outside => self.ctrl.outside_click(now),
                }
            }
        } else if kind == NSEventType::LeftMouseDown {
            self.ctrl.outside_click(now);
        } else if kind == NSEventType::RightMouseDown && local && self.ctrl.card.visible() && self.card.on_bar(lp.0, lp.1) {
            swallow = true; self.ctrl.right_click(if let CardHit::Row(i) = self.card.hit(lp.0, lp.1, &self.ctrl.thread.menu) { Some(i) } else { None });
        } else if kind == NSEventType::LeftMouseUp {
            self.ctrl.thread.menu.hold.release(now); self.ctrl.thread.menu.lists.bar_release();
            match self.press.release() {
                move_mode::Release::Click => self.ctrl.click_down(now),
                move_mode::Release::Dragged => self.save(),
                move_mode::Release::Idle => self.ctrl.global_up(now),
            }
        } else if kind == NSEventType::ScrollWheel && local && self.ctrl.card.visible() {
            let step = if event.hasPreciseScrollingDeltas() { 1.0 } else { 10.0 };
            swallow = self.footer_wheel(event, p, step);
        } else if kind == NSEventType::KeyDown && local {
            let key = key_word(event.keyCode());
            if let Some(s) = self.footer_key(event) { swallow = s; } else if !key.is_empty() { self.ctrl.key(key, now); swallow = true; }
        }
        self.refresh();
        swallow
    }

    fn hotkey(&mut self, id: u32, pressed: bool) {
        let now = now_ms();
        if id == move_mode::HOTKEY_PTT && pressed {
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
                if let Some(muted) = update.mute { self.ctrl.thread.menu.muted = muted; } if let Some(style) = update.time_style { self.ctrl.thread.menu.time_style = style; }
                if let Some(m) = update.models { self.ctrl.thread.menu.lists.follow(m); }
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
    panel::install_edit_menu(&ns_app);
    let support = support_dir();
    let config = read_config(&support);
    let (screens, primary_h) = panel::screens(mtm);
    let position_path = support.join("pill-position.json");
    let slot = move_mode::restore_slot(&config.anchor, &position_path, &screens);
    let win = move_mode::panel_window(slot);
    let panel = Panel::new(mtm, win, primary_h);
    let pill = PillLayers::new(&panel.canvas);
    let (card, grow) = (CardLayers::new(&panel.canvas), Grower::new(&panel.canvas));
    let visible = panel::visible_screens(mtm, primary_h);
    let monitors = panel::install_monitors(
        |event| with_app(|app| { app.on_event(event, false); }),
        |event| { let mut swallow = false; with_app(|app| swallow = app.on_event(event, true)); swallow },
    );
    let hotkeys = if std::env::var("LEKO_PILL_NO_HOTKEYS").as_deref() == Ok("1") { None } else {
        move_mode::Hotkeys::register(on_hotkey).map_err(|e| eprintln!("[leko-pill] hotkeys unavailable: {e}")).ok()
    };
    let app = App {
        mtm, panel, pill, card, grow, typer: Default::default(), browse_box: Default::default(), form_boxes: Default::default(), ctrl: Controller::new(config.quiet), palette: palette(&config.theme),
        anchor: config.anchor.clone(), position_path, slot, win, screens, visible, primary_h, card_win: None,
        debug: std::env::var("LEKO_PILL_DEBUG").as_deref() == Ok("1"), pointer: None, scale: 0.0, ignoring: true,
        press: Default::default(), wake: None, wake_gen: 0, ticks: Default::default(), _monitors: monitors, outside: None, _hotkeys: hotkeys,
    };
    APP.with(|cell| *cell.borrow_mut() = Some(app));
    with_app(|app| { app.ctrl.thread.menu.muted = config.mute_voice; app.ctrl.thread.menu.time_style = config.time_style; app.ctrl.thread.menu.lists.follow(config.models.clone()); if app.debug { app.card.trace = Some(Vec::new()); app.ticks.log = Some(Vec::new()); } app.ctrl.posts.push("check".into()); app.panel.show(); app.refresh(); });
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
