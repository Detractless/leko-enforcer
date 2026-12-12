//! The voice state on the antenna cap: a steady glow while listening, a slow pulse while she
//! thinks or speaks, and nothing when idle. The glow is the cap layer's own shadow, so it
//! follows the cap's shape; the pulse is one repeating animation under the key `robot-pulse`.

use objc2_core_foundation::CGSize;
use objc2_core_graphics::CGColor;
use objc2_foundation::{NSNumber, NSString};
use objc2_quartz_core::{CABasicAnimation, CALayer, CAMediaTiming, CATransaction};

pub const PULSE_KEY: &str = "robot-pulse";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CapMode {
    Idle,
    Glow,
    Pulse,
}

/// The cap mode for a controller visual state. Anything unknown, and move mode, is idle.
pub fn mode_for(state: &str) -> CapMode {
    match state {
        "listening" | "held" => CapMode::Glow,
        "thinking" | "speaking" => CapMode::Pulse,
        _ => CapMode::Idle,
    }
}

const GLOW_RADIUS: f64 = 4.0;
const GLOW_OPACITY: f32 = 0.95;
const PULSE_LOW: f64 = 0.2;
const PULSE_SECONDS: f64 = 0.9;

/// Puts `layer` into `mode`. Calling it again with the same mode changes nothing visible.
pub fn apply(layer: &CALayer, mode: CapMode, glow: [f64; 3]) {
    CATransaction::begin();
    CATransaction::setDisableActions(true);
    let key = NSString::from_str(PULSE_KEY);
    match mode {
        CapMode::Idle => {
            layer.setShadowOpacity(0.0);
            layer.removeAnimationForKey(&key);
        }
        CapMode::Glow | CapMode::Pulse => {
            layer.setShadowColor(Some(&CGColor::new_srgb(glow[0], glow[1], glow[2], 1.0)));
            layer.setShadowRadius(GLOW_RADIUS);
            layer.setShadowOffset(CGSize::new(0.0, 0.0));
            layer.setShadowOpacity(GLOW_OPACITY);
            if mode == CapMode::Glow {
                layer.removeAnimationForKey(&key);
            } else if unsafe { layer.animationForKey(&key) }.is_none() {
                let anim = CABasicAnimation::animationWithKeyPath(Some(&NSString::from_str("shadowOpacity")));
                unsafe {
                    anim.setFromValue(Some(&NSNumber::new_f64(PULSE_LOW)));
                    anim.setToValue(Some(&NSNumber::new_f64(GLOW_OPACITY as f64)));
                }
                anim.setDuration(PULSE_SECONDS);
                anim.setAutoreverses(true);
                anim.setRepeatCount(f32::INFINITY);
                layer.addAnimation_forKey(&anim, Some(&key));
            }
        }
    }
    CATransaction::commit();
}

/// True when the pulse animation is running on `layer`.
pub fn is_pulsing(layer: &CALayer) -> bool { unsafe { layer.animationForKey(&NSString::from_str(PULSE_KEY)) }.is_some() }

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn states_map_to_cap_modes() {
        assert_eq!(mode_for("listening"), CapMode::Glow);
        assert_eq!(mode_for("held"), CapMode::Glow);
        assert_eq!(mode_for("thinking"), CapMode::Pulse);
        assert_eq!(mode_for("speaking"), CapMode::Pulse);
        assert_eq!(mode_for("idle"), CapMode::Idle);
        assert_eq!(mode_for(""), CapMode::Idle);
    }
}
