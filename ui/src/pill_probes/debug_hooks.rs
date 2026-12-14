//! Test commands of the debug pill (`LEKO_PILL_DEBUG=1` only): real mouse events posted to
//! the panel, slot moves, scrolling, an outside click through the watcher, a key, and a
//! snapshot of the real hosted layer tree. Each command prints one JSON line.
//! This file is a child module of `native/app.rs`, so it reaches the app's own state.

use super::*;
use crate::native::thread::corner_menu::Hot;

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
                let kind = match v.get("kind").and_then(Value::as_str) { Some("down") => NSEventType::LeftMouseDown, Some("up") => NSEventType::LeftMouseUp, Some("drag") => NSEventType::LeftMouseDragged, _ => NSEventType::MouseMoved };
                if !self.ignoring { self.panel.post_mouse(self.mtm, kind, p, self.primary_h); }
            }
            // A wheel turn at global (x, y): over an inner list only the list moves, else the thread.
            "wheel" => {
                let list = self.card.list_wheel(p.0 - self.win.0, p.1 - self.win.1, num("dy"));
                if let Some(offset) = list { self.ctrl.thread.rules.list_offset = offset; } else { self.card.scroll_by(num("dy")); }
                out["list"] = json!(list);
                self.refresh();
            }
            "slot" => { self.slot = (p.0, p.1, COMPACT_W, SLOT_H); self.refresh(); }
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
            "trace" => { out["trace"] = json!(self.card.take_trace()); }
            "terms" => {
                if let Some(on) = v.get("enabled").and_then(Value::as_bool) { self.card.set_terms(on); self.refresh(); }
                out["terms"] = self.card.terms_report((self.win.0, self.win.1));
                out["tooltip_pixels"] = self.tooltip_pixels();
            }
            "rules" => out["rules"] = self.card.inline_report((self.win.0, self.win.1), &self.ctrl.thread.rules),
            "snapshot" => out = self.snapshot(v),
            _ => {}
        }
        println!("{out}");
    }

    /// Pixel counts of the showing tooltip: drawn pixels, and those whose red, green and blue
    /// differ, which a monochrome tooltip never has.
    fn tooltip_pixels(&self) -> Value {
        let Some((root, w, h)) = self.card.tooltip_root() else { return Value::Null };
        let Some((buf, ..)) = crate::pill_probes::render_check::draw(root, w, h) else { return Value::Null };
        let px = buf.chunks_exact(4).filter(|c| c[3] > 0);
        let (drawn, tinted) = px.fold((0, 0), |(d, t), c| (d + 1, t + usize::from(c[0].abs_diff(c[1]).max(c[1].abs_diff(c[2])) > 2)));
        json!({ "drawn": drawn, "tinted": tinted })
    }

    fn snapshot(&mut self, v: &Value) -> Value {
        let shot = crate::pill_probes::render_check::draw(&self.panel.root, self.win.2, self.win.3);
        let (w, h) = shot.as_ref().map(|s| (s.1, s.2)).unwrap_or((0, 0));
        if let (Some((buf, ..)), Some(path)) = (&shot, v.get("path").and_then(Value::as_str)) { let _ = std::fs::write(path, buf); }
        let side = self.card_win.map(|c| if c.1 < self.slot.1 { "above" } else { "below" });
        let menu = &self.ctrl.thread.menu;
        let rows: Vec<Value> = menu.rows().iter().map(|(label, dim)| json!({ "label": label, "dim": dim })).collect();
        let hot = match menu.hot { Hot::None => "none".to_string(), Hot::Menu => "menu".into(), Hot::Close => "close".into(), Hot::Row(i) => format!("row{i}") };
        json!({ "debug": "snapshot", "win": self.win, "visible": self.visible_for(self.slot), "slot": self.slot,
            "capsule": self.capsule(), "card": self.card_win, "side": side, "ignores_mouse": self.ignoring, "hand": panel::hand_shown(),
            "state": self.ctrl.visual_state(), "width": w, "height": h,
            "root_flipped": self.panel.root.isGeometryFlipped(), "scroll": self.card.scroll, "content_h": self.card.content_h,
            "anchor": crate::pill_probes::render_check::anchor_report(&self.panel.window, &self.panel.root, self.primary_h),
            "menu": { "open": menu.open, "muted": menu.muted, "hot": hot, "rows": rows },
            "layers": self.card.report(), "footer": self.card.footer_report(&self.ctrl.footer),
            "key_window": self.panel.window.isKeyWindow(), "can_be_key": self.panel.window.canBecomeKeyWindow(), "typing_field": self.typer.is_open(), "turns": self.ctrl.thread.turns.len() + usize::from(self.ctrl.card.active),
            "outside_monitor": self.outside.is_some(), "next_wake": next_wake(&self.ctrl, now_ms()) })
    }
}
