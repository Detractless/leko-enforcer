//! Test commands of the debug pill (`LEKO_PILL_DEBUG=1` only): real mouse events posted to
//! the panel, slot moves, scrolling, an outside click through the watcher, a key, and a
//! snapshot of the real hosted layer tree. Each command prints one JSON line.
//! This file is a child module of `native/app.rs`, so it reaches the app's own state.

use super::*;
use crate::native::thread::corner_menu::Hot;
use crate::pill_probes::scroll_bar_facts::box_facts;
use objc2::sel;

impl App {
    pub(super) fn on_debug(&mut self, cmd: &str, v: &Value) {
        let num = |k: &str| v.get(k).and_then(Value::as_f64).unwrap_or(0.0);
        let p = (num("x"), num("y"));
        let mut out = json!({ "debug": cmd });
        self.pointer.get_or_insert((-1.0e4, -1.0e4));
        match cmd {
            "mouse" => {
                self.pointer = Some(p);
                self.refresh();
                out["through"] = json!(self.ignoring);
                let kind = match v.get("kind").and_then(Value::as_str) { Some("down") => NSEventType::LeftMouseDown, Some("up") => NSEventType::LeftMouseUp, Some("drag") => NSEventType::LeftMouseDragged, Some("right") => NSEventType::RightMouseDown, _ => NSEventType::MouseMoved };
                if !self.ignoring { self.panel.post_mouse(self.mtm, kind, p, self.primary_h); }
            }
            // A wheel turn at global (x, y): over an inner list only the list moves, else the thread.
            "wheel" => {
                let list = self.card.list_wheel(p.0 - self.win.0, p.1 - self.win.1, num("dy"));
                if let Some(offset) = list { self.ctrl.thread.rules.list_offset = offset; } else { self.card.scroll_by(num("dy")); }
                out["list"] = json!(list);
                self.refresh();
            }
            // A wheel turn on the open Browse or Models page (the page scrolls, not the thread); and a list of made-up models for it.
            "page_wheel" => { out["took"] = json!(self.page_wheel(num("dy"))); self.refresh(); }
            "browse_fill" => { self.ctrl.thread.menu.lists.browse.fill_made_up(num("n") as usize); self.refresh(); }
            "slot" => { self.slot = (p.0, p.1, PILL_W, PILL_H); self.refresh(); }
            "scroll" => { self.card.scroll_by(num("dy")); self.refresh(); }
            // A button press in another app: it is heard only while the watcher is installed.
            "outside" => {
                out["heard"] = json!(self.outside.is_some());
                if self.outside.is_some() { self.ctrl.outside_click(now_ms()); }
                self.refresh();
            }
            "key" => {
                self.ctrl.key(v.get("name").and_then(Value::as_str).unwrap_or("cancel"), now_ms());
                self.refresh();
            }
            // The footer's keys (arrows, Enter, Escape by key code) and a typed answer, without a real keyboard.
            "footer_key" => { out["used"] = json!(self.footer_code(num("code") as u16, v.get("shift").and_then(Value::as_bool).unwrap_or(false), v.get("letter").and_then(Value::as_str).and_then(|s| s.chars().next())).unwrap_or(false)); self.refresh(); }
            "footer_text" => { self.typer.set_text(v.get("text").and_then(Value::as_str).unwrap_or("")); }
            // The Browse search box: put words in it as a paste would, or run one Edit-menu command on it.
            "browse_text" => { self.browse_box.set_text(v.get("text").and_then(Value::as_str).unwrap_or("")); self.browse_mirror(); self.refresh(); }
            "browse_edit" => {
                let action = match v.get("what").and_then(Value::as_str) { Some("select_all") => Some(sel!(selectAll:)), Some("copy") => Some(sel!(copy:)), Some("cut") => Some(sel!(cut:)), Some("paste") => Some(sel!(paste:)), _ => None };
                if let Some(action) = action { self.browse_box.edit(action); }
                self.browse_mirror();
                self.refresh();
            }
            // The add form's boxes: words into the text box, words into the key box (never echoed), or one Edit-menu command on the open box.
            "form_text" => { self.form_boxes.text.set_text(v.get("text").and_then(Value::as_str).unwrap_or("")); self.form_mirror(); self.refresh(); }
            "form_key_text" => { self.form_boxes.key.set_text(v.get("text").and_then(Value::as_str).unwrap_or("")); self.form_mirror(); self.refresh(); }
            "form_edit" => {
                let action = match v.get("what").and_then(Value::as_str) { Some("select_all") => Some(sel!(selectAll:)), Some("copy") => Some(sel!(copy:)), Some("cut") => Some(sel!(cut:)), Some("paste") => Some(sel!(paste:)), _ => None };
                if let Some(action) = action { if self.form_boxes.key.is_open() { self.form_boxes.key.edit(action) } else { self.form_boxes.text.edit(action) } }
                self.form_mirror();
                self.refresh();
            }
            "trace" => { out["trace"] = json!(self.card.take_trace()); }
            // The redraws of the list moves since the last ask, and whether the screen tick runs now.
            "frames" => { out["frames"] = json!(self.ticks.log.as_mut().map(std::mem::take)); out["tick_on"] = json!(self.ticks.on); }
            "terms" => {
                if let Some(on) = v.get("enabled").and_then(Value::as_bool) { self.card.set_terms(on); self.refresh(); }
                out["terms"] = self.card.terms_report((self.win.0, self.win.1));
            }
            "bubbles" => out["bubbles"] = self.card.drawn(),
            "rules" => out["rules"] = self.card.inline_report((self.win.0, self.win.1), &self.ctrl.thread.rules),
            "snapshot" => out = self.snapshot(v),
            _ => {}
        }
        println!("{out}");
    }

    fn snapshot(&mut self, v: &Value) -> Value {
        let shot = crate::pill_probes::render_check::draw(&self.panel.root, self.win.2, self.win.3);
        let (w, h) = shot.as_ref().map(|s| (s.1, s.2)).unwrap_or((0, 0));
        if let (Some((buf, ..)), Some(path)) = (&shot, v.get("path").and_then(Value::as_str)) { let _ = std::fs::write(path, buf); }
        let side = self.card_win.map(|c| if c.1 < self.slot.1 { "above" } else { "below" });
        let menu = &self.ctrl.thread.menu;
        let rows: Vec<Value> = menu.rows().iter().map(|(label, dim)| json!({ "label": label, "dim": dim })).collect();
        let hot = match menu.hot { Hot::None => "none".to_string(), Hot::Row(i) => format!("row{i}") };
        // The Browse search box: open, holding the cursor, the cursor blinking (focus in the key window with nothing selected), its words and what the page holds.
        let win = &self.panel.window;
        let browse = json!({ "open": self.browse_box.is_open(), "focused": self.browse_box.is_focused(win), "blinks": self.browse_box.caret_blinks(win), "text": self.browse_box.text(),
            "page_text": menu.lists.browse.text, "lit": menu.lists.browse.lit, "boxed": menu.lists.browse.boxed });
        // The add form's boxes. The key box reports only that it is open, focused, secure and how long: never its words.
        let fb = &self.form_boxes;
        let form_box = json!({ "row": fb.field.map(|f| f.title()), "lines": menu.lists.form_lines(),
            "text": { "open": fb.text.is_open(), "focused": fb.text.is_focused(win), "blinks": fb.text.caret_blinks(win), "text": fb.text.text(), "look": box_facts::box_json(fb.text.view().map(box_facts::hint_of), fb.text.view().and_then(box_facts::cursor_rgba)) },
            "key": { "open": fb.key.is_open(), "focused": fb.key.is_focused(win), "secure": fb.key.is_secure(), "len": fb.key.len(), "look": box_facts::box_json(fb.key.view().map(box_facts::hint_of), fb.key.editor().and_then(|e| box_facts::cursor_rgba(&e))) } });
        let browse_scroll = box_facts::scroll_json(&menu.lists, &self.panel.root, crate::native::settings_pages::browse_models::browse_layers::THUMB_NAME);
        json!({ "debug": "snapshot", "browse_box": browse, "form_box": form_box, "browse_scroll": browse_scroll, "typer_focused": self.typer.is_focused(win), "win": self.win, "visible": self.visible_for(self.slot), "slot": self.slot,
            "capsule": self.slot, "card": self.card_win, "side": side, "ignores_mouse": self.ignoring, "hand": panel::hand_shown(),
            "state": self.ctrl.visual_state(), "width": w, "height": h,
            "root_flipped": self.panel.root.isGeometryFlipped(), "scroll": self.card.scroll, "content_h": self.card.content_h,
            "anchor": crate::pill_probes::render_check::anchor_report(&self.panel.window, &self.panel.root, self.primary_h),
            "menu": { "open": menu.is_open(), "list": format!("{:?}", menu.lists.open), "title": menu.lists.title(), "model": menu.lists.shown().name(), "muted": menu.muted, "shade": menu.hold.shade(now_ms()), "hot": hot, "rows": rows, "moving": menu.moving(), "steps": menu.motion.steps, "top_h": menu.top_h(), "width": menu.drawn_w() },
            "layers": self.card.report(), "footer": self.card.footer_report(&self.ctrl.footer),
            "key_window": self.panel.window.isKeyWindow(), "can_be_key": self.panel.window.canBecomeKeyWindow(), "typing_field": self.typer.is_open(), "turns": self.ctrl.thread.turns.len() + usize::from(self.ctrl.card.active),
            "outside_monitor": self.outside.is_some(), "next_wake": next_wake(&self.ctrl, now_ms()) })
    }
}
