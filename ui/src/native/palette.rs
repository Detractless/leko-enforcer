//! Monochrome colors and the bar and dot motion for the native pill.
//! Every color is a gray level plus alpha, so red, green and blue are always equal.

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Gray {
    pub level: f64,
    pub alpha: f64,
}

const fn hex(v: u8) -> Gray {
    Gray { level: v as f64 / 255.0, alpha: 1.0 }
}

const fn tint(level: f64, alpha: f64) -> Gray {
    Gray { level, alpha }
}

/// A see-through gray laid over a solid one, as the one solid gray the eye sees.
pub const fn laid_over(top: Gray, under: Gray) -> Gray {
    Gray { level: top.level * top.alpha + under.level * (1.0 - top.alpha), alpha: 1.0 }
}

/// The see-through bubble grays the card used over its fill: (user, reply), dark then light.
/// With no box behind the bubbles, the palettes hold them laid over the fill as flat colors.
pub const OLD_BUBBLE_TINTS: [(Gray, Gray); 2] = [(tint(1.0, 0.08), tint(1.0, 0.04)), (tint(0.0, 0.06), tint(0.0, 0.035))];

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Palette {
    pub fill: Gray,
    pub hover: Gray,
    pub border: Gray,
    pub ink: Gray,
    pub muted: Gray,
    pub listen: Gray,
    pub listen_border: Gray,
    pub think: Gray,
    pub think_border: Gray,
    pub speak: Gray,
    pub speak_border: Gray,
    pub stop: Gray,
    pub stop_border: Gray,
    pub close_border: Gray,
    pub close_hover_bg: Gray,
    pub close_hover_border: Gray,
    pub close_hover_ink: Gray,
    pub user_bubble: Gray,
    pub user_border: Gray,
    pub bot_bubble: Gray,
    pub bot_border: Gray,
}

pub const DARK: Palette = Palette {
    fill: hex(0x11),
    hover: hex(0x1C),
    border: hex(0x44),
    ink: hex(0xF2),
    muted: hex(0x8E),
    listen: hex(0xFF),
    listen_border: tint(1.0, 0.30),
    think: hex(0xD6),
    think_border: tint(1.0, 0.24),
    speak: hex(0xB4),
    speak_border: tint(1.0, 0.18),
    stop: hex(0x74),
    stop_border: tint(1.0, 0.13),
    close_border: tint(1.0, 0.16),
    close_hover_bg: tint(1.0, 0.14),
    close_hover_border: tint(1.0, 0.34),
    close_hover_ink: hex(0xFF),
    user_bubble: laid_over(OLD_BUBBLE_TINTS[0].0, hex(0x11)),
    user_border: tint(1.0, 0.10),
    bot_bubble: laid_over(OLD_BUBBLE_TINTS[0].1, hex(0x11)),
    bot_border: tint(1.0, 0.09),
};

pub const LIGHT: Palette = Palette {
    fill: hex(0xF0),
    hover: hex(0xFF),
    border: hex(0xB0),
    ink: hex(0x14),
    muted: hex(0x6E),
    listen: hex(0x11),
    listen_border: tint(0.0, 0.38),
    think: hex(0x3D),
    think_border: tint(0.0, 0.30),
    speak: hex(0x55),
    speak_border: tint(0.0, 0.23),
    stop: hex(0x70),
    stop_border: tint(0.0, 0.16),
    close_border: tint(0.0, 0.15),
    close_hover_bg: tint(0.0, 0.10),
    close_hover_border: tint(0.0, 0.32),
    close_hover_ink: hex(0x0A),
    user_bubble: laid_over(OLD_BUBBLE_TINTS[1].0, hex(0xF0)),
    user_border: tint(0.0, 0.09),
    bot_bubble: laid_over(OLD_BUBBLE_TINTS[1].1, hex(0xF0)),
    bot_border: tint(0.0, 0.08),
};

/// Robot color overrides set in code: an svg color name (such as `antenna-cap`) and its red, green, blue.
/// Empty means the robot uses the colors written in `ui/assets/robot.svg`.
pub const ROBOT_COLORS: &[(&str, [u8; 3])] = &[];

pub fn palette(theme: &str) -> &'static Palette {
    if theme == "light" { &LIGHT } else { &DARK }
}

/// Colors of the pill body for one visual state: (fill, border, mark color).
pub fn pill_colors(p: &Palette, state: &str, hovered: bool) -> (Gray, Gray, Gray) {
    let fill = if hovered { p.hover } else { p.fill };
    match state {
        "listening" | "held" => (fill, p.listen_border, p.listen),
        "thinking" => (fill, p.think_border, p.think),
        "speaking" => (fill, p.speak_border, p.speak),
        "stopped" => (fill, p.stop_border, p.stop),
        _ => (fill, p.border, p.ink),
    }
}

const WEIGHTS_7: [f64; 7] = [0.56, 0.81, 0.92, 1.0, 0.92, 0.81, 0.56];

/// Smoothed audio level and bar heights, ported from the web pill's animateBars.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct BarAnimator {
    pub target: f64,
    pub smooth: f64,
    pub last_level_at: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BarFrame {
    pub heights: [f64; 7],
    pub opacity: f64,
}

impl BarAnimator {
    pub fn set_level(&mut self, level: f64, now: f64) {
        self.target = level.clamp(0.0, 1.0);
        self.last_level_at = now;
    }

    /// One animation frame. `reactive` is true for listening, held and speaking.
    pub fn step(&mut self, now: f64, reactive: bool) -> BarFrame {
        if !reactive {
            self.target = 0.0;
            self.smooth = 0.0;
            return BarFrame { heights: [2.5; 7], opacity: 0.9 };
        }
        if now - self.last_level_at > 240.0 {
            self.target = 0.0;
        }
        let rate = if self.target > self.smooth { 0.42 } else { 0.34 };
        self.smooth += (self.target - self.smooth) * rate;
        let t = now / 1000.0;
        let amp = (0.05 + 0.03 * (t * 2.2).sin()).max(self.smooth);
        let mut heights = [2.5; 7];
        for (i, h) in heights.iter_mut().enumerate() {
            let jitter = if self.smooth > 0.03 {
                0.66 + 0.34 * (0.5 + 0.5 * (t * 13.0 + i as f64 * 1.9).sin())
            } else {
                1.0
            };
            let raw = 2.5 + amp * 9.0 * WEIGHTS_7[i] * jitter;
            *h = (raw.clamp(2.5, 11.5) * 10.0).round() / 10.0;
        }
        BarFrame { heights, opacity: 0.48 + 0.52 * (amp * 1.1).min(1.0) }
    }
}

fn ease(x: f64) -> f64 {
    0.5 - 0.5 * (std::f64::consts::PI * x).cos()
}

/// Thinking dot pulse: 1.2 s loop, dot i starts 0.18 s later. Returns (scale, opacity).
pub fn dot_pulse(index: usize, now: f64) -> (f64, f64) {
    let cycle = 1200.0;
    let p = ((now - index as f64 * 180.0).rem_euclid(cycle)) / cycle;
    let k = if p < 0.4 { ease(p / 0.4) } else if p < 0.8 { 1.0 - ease((p - 0.4) / 0.4) } else { 0.0 };
    (0.8 + 0.45 * k, 0.35 + 0.65 * k)
}

/// Card thinking text pulse: 1.4 s loop between 0.48 and 0.95 opacity.
pub fn think_pulse(now: f64) -> f64 {
    let p = (now.rem_euclid(1400.0)) / 1400.0;
    let k = ease(if p < 0.5 { p * 2.0 } else { 2.0 - p * 2.0 });
    0.48 + 0.47 * k
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dark_marks_match_calibrated_hex_values() {
        let to = |g: Gray| (g.level * 255.0).round() as u8;
        assert_eq!(to(DARK.fill), 0x11);
        assert_eq!(to(DARK.listen), 0xFF);
        assert_eq!(to(DARK.think), 0xD6);
        assert_eq!(to(DARK.speak), 0xB4);
        assert_eq!(to(DARK.stop), 0x74);
        assert_eq!(to(DARK.border), 0x44);
    }

    #[test]
    fn flat_part_colors_equal_the_old_see_through_grays_laid_over_the_card_fill() {
        // What the old card showed: the see-through bubble gray over the card fill, as 0 to 255.
        let seen = |top: Gray, fill: Gray| 255.0 * (top.alpha * top.level + (1.0 - top.alpha) * fill.level);
        let steps = |g: Gray| g.level * 255.0;
        for (p, (user, reply), pins) in [(&DARK, OLD_BUBBLE_TINTS[0], (36.0, 27.0)), (&LIGHT, OLD_BUBBLE_TINTS[1], (226.0, 232.0))] {
            for (flat, old, pin) in [(p.user_bubble, user, pins.0), (p.bot_bubble, reply, pins.1)] {
                assert_eq!(flat.alpha, 1.0, "the backing is fully solid");
                assert!((steps(flat) - seen(old, p.fill)).abs() <= 1.0, "{flat:?} against {old:?} over the fill");
                assert!((steps(flat) - pin).abs() <= 1.0, "{flat:?} is not the gray the old card showed ({pin})");
                assert!(old.alpha < 0.1, "the old gray was see-through");
            }
            // Dark bubbles stay dark and light ones light, and the user bubble stands out more.
            let dark = p.fill.level < 0.5;
            assert_eq!(p.user_bubble.level < 0.5, dark);
            assert_eq!(p.bot_bubble.level < 0.5, dark);
            assert!((p.user_bubble.level - p.fill.level).abs() > (p.bot_bubble.level - p.fill.level).abs());
        }
        // A Gray has one level for red, green and blue, so every one of these is a neutral gray.
        let Gray { level, alpha } = laid_over(Gray { level: 1.0, alpha: 0.5 }, Gray { level: 0.0, alpha: 1.0 });
        assert_eq!((level, alpha), (0.5, 1.0));
    }

    #[test]
    fn bars_rest_when_not_reactive_and_follow_level_when_reactive() {
        let mut bars = BarAnimator::default();
        assert_eq!(bars.step(0.0, false).heights, [2.5; 7]);
        bars.set_level(1.0, 100.0);
        let mut frame = bars.step(110.0, true);
        for i in 0..10 { frame = bars.step(110.0 + i as f64 * 16.0, true); }
        assert!(frame.heights[3] > 8.0, "{:?}", frame.heights);
        let quiet = bars.step(1000.0, true);
        assert!(quiet.heights[3] < frame.heights[3]);
    }
}
