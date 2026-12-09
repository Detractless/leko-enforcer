#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CursorPoint { pub x: f64, pub y: f64 }

pub trait CursorProvider { fn position(&self) -> Option<CursorPoint>; }

#[derive(Debug, Default)]
pub struct TestCursor { pub point: Option<CursorPoint> }

impl CursorProvider for TestCursor {
    fn position(&self) -> Option<CursorPoint> { self.point }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InputEvent { Enter, Leave, None }

pub struct NativeInput<P: CursorProvider> {
    pub rect: (f64, f64, f64, f64),
    pub pill_rect: (f64, f64, f64, f64),
    pub card_active: bool,
    pub drag_active: bool,
    pub prev_pressed: bool,
    pub provider: P,
    pub inside: bool,
    pub near: bool,
    pub ignores_mouse: bool,
}

impl<P: CursorProvider> NativeInput<P> {
    pub fn new(rect: (f64, f64, f64, f64), provider: P) -> Self {
        NativeInput {
            rect,
            pill_rect: rect,
            card_active: false,
            drag_active: false,
            prev_pressed: false,
            provider,
            inside: false,
            near: false,
            ignores_mouse: true,
        }
    }

    pub fn contains_rect(r: (f64, f64, f64, f64), point: CursorPoint) -> bool {
        let (x, y, w, h) = r;
        point.x >= x && point.x < x + w && point.y >= y && point.y < y + h
    }

    pub fn contains(&self, point: CursorPoint) -> bool {
        Self::contains_rect(self.pill_rect, point)
    }

    pub fn is_near(&self, point: CursorPoint) -> bool {
        let (x, y, w, h) = if self.card_active { self.rect } else { self.pill_rect };
        let pad = 64.0;
        point.x >= x - pad && point.x < x + w + pad && point.y >= y - pad && point.y < y + h + pad
    }

    pub fn interactive_at(&self, point: CursorPoint) -> bool {
        if self.drag_active || self.contains(point) { return true; }
        if !self.card_active || !Self::contains_rect(self.rect, point) { return false; }
        !(point.y >= self.pill_rect.1 && point.y < self.pill_rect.1 + self.pill_rect.3)
    }

    pub fn local_cursor(&self) -> Option<(f64, f64)> {
        if !self.card_active { return None; }
        let point = self.provider.position()?;
        if !Self::contains_rect(self.rect, point) { return None; }
        Some((point.x - self.rect.0, point.y - self.rect.1))
    }

    pub fn poll(&mut self) -> InputEvent {
        let Some(point) = self.provider.position() else { return InputEvent::None; };
        self.near = self.is_near(point);
        let now_inside = self.contains(point);
        self.ignores_mouse = !self.interactive_at(point);
        if now_inside == self.inside { return InputEvent::None; }
        self.inside = now_inside;
        if now_inside { InputEvent::Enter } else { InputEvent::Leave }
    }

    pub fn update_drag(&mut self, pressed: bool) -> bool {
        if pressed && self.inside {
            self.drag_active = true;
            self.ignores_mouse = false;
            return false;
        }
        if self.drag_active && !pressed {
            self.drag_active = false;
            let interactive = self.provider.position().is_some_and(|p| self.interactive_at(p));
            self.ignores_mouse = !interactive;
            return true;
        }
        false
    }

    pub fn poll_outside_click(&mut self, pressed: bool) -> bool {
        let fresh = pressed && !self.prev_pressed;
        self.prev_pressed = pressed;
        if !fresh || !self.card_active || self.drag_active { return false; }
        self.provider.position().is_some_and(|p| !self.interactive_at(p))
    }

    pub fn cadence_ms(&self) -> u64 {
        if self.card_active { 16 } else { cadence(self.near) }
    }
}

pub fn cadence(near: bool) -> u64 { if near { 16 } else { 90 } }

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn injectable_provider_drives_hover() {
        let mut input = NativeInput::new((0.0, 0.0, 160.0, 56.0), TestCursor::default());
        assert_eq!(input.poll(), InputEvent::None);
        input.provider.point = Some(CursorPoint { x: 80.0, y: 28.0 });
        assert_eq!(input.poll(), InputEvent::Enter);
        assert!(input.inside && !input.ignores_mouse && input.cadence_ms() == 16);
    }

    #[test]
    fn leaving_restores_click_through() {
        let mut input = NativeInput::new((0.0, 0.0, 160.0, 56.0), TestCursor { point: Some(CursorPoint { x: 20.0, y: 20.0 }) });
        assert_eq!(input.poll(), InputEvent::Enter);
        input.provider.point = Some(CursorPoint { x: 500.0, y: 500.0 });
        assert_eq!(input.poll(), InputEvent::Leave);
        assert!(input.ignores_mouse && input.cadence_ms() == 90);
    }

    #[test]
    fn drag_keeps_mouse_active_until_release_and_uses_pill_rect() {
        let mut input = NativeInput::new((100.0, 100.0, 380.0, 260.0), TestCursor::default());
        input.pill_rect = (210.0, 316.0, 160.0, 32.0);
        input.card_active = true;
        input.provider.point = Some(CursorPoint { x: 290.0, y: 330.0 });
        assert_eq!(input.poll(), InputEvent::Enter);
        assert!(!input.update_drag(true));
        input.provider.point = Some(CursorPoint { x: 800.0, y: 800.0 });
        assert_eq!(input.poll(), InputEvent::Leave);
        assert!(!input.ignores_mouse && input.update_drag(false) && input.ignores_mouse);
    }

    #[test]
    fn outside_click_and_local_cursor_track_card_bounds() {
        let mut input = NativeInput::new((100.0, 100.0, 380.0, 260.0), TestCursor { point: Some(CursorPoint { x: 200.0, y: 150.0 }) });
        input.pill_rect = (210.0, 316.0, 160.0, 32.0);
        assert_eq!(input.local_cursor(), None);
        input.card_active = true;
        assert_eq!(input.local_cursor(), Some((100.0, 50.0)));
        assert!(!input.poll_outside_click(true) && !input.poll_outside_click(false));
        input.provider.point = Some(CursorPoint { x: 900.0, y: 500.0 });
        assert_eq!(input.local_cursor(), None);
        assert!(input.poll_outside_click(true) && !input.poll_outside_click(true));
    }
}
