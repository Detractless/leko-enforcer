//! The robot mascot drawn from `ui/assets/robot.svg` with Core Graphics, one layer per named
//! part. The svg is parsed once; the parts are redrawn only when the screen scale changes. A
//! code color override recolors the parts that use that color name. A broken svg falls back to
//! a plain rounded shape and never crashes the pill.

pub mod antenna_glow;
pub mod gradient_defs;
pub mod paint;
pub mod part_layers;
pub mod path_data;
pub mod transform_list;
pub mod xml_tree;

use self::antenna_glow::{apply, mode_for, CapMode};
use self::gradient_defs::{Document, Overrides};
use self::part_layers::{build, Built};
use objc2::rc::Retained;
use objc2_core_foundation::{CGPoint, CGRect, CGSize};
use objc2_core_graphics::CGColor;
use objc2_foundation::NSString;
use objc2_quartz_core::{CALayer, CATransaction};
use std::sync::atomic::{AtomicUsize, Ordering};

static PARSES: AtomicUsize = AtomicUsize::new(0);
static DRAWS: AtomicUsize = AtomicUsize::new(0);

/// How many times an svg has been parsed in this process.
pub fn parse_count() -> usize { PARSES.load(Ordering::Relaxed) }

/// How many times the whole robot has been drawn in this process.
pub fn draw_count() -> usize { DRAWS.load(Ordering::Relaxed) }

/// The robot svg that ships inside the program.
pub fn embedded_svg() -> &'static str { include_str!("../../../assets/robot.svg") }

const DEFAULT_GLOW: [f64; 3] = [0.678, 0.984, 0.173];

fn rect(w: f64, h: f64) -> CGRect { CGRect::new(CGPoint::new(0.0, 0.0), CGSize::new(w, h)) }

pub struct RobotArt {
    holder: Retained<CALayer>,
    svg: String,
    overrides: Overrides,
    doc: Option<Document>,
    built: Option<Built>,
    w: f64,
    h: f64,
    scale: f64,
    mode: CapMode,
    warnings: Vec<String>,
}

impl RobotArt {
    /// The shipped robot with the colors from `palette::ROBOT_COLORS`.
    pub fn new(w: f64, h: f64, scale: f64) -> RobotArt {
        let overrides = crate::native::palette::ROBOT_COLORS
            .iter()
            .map(|(name, c)| (name.to_string(), [c[0] as f64 / 255.0, c[1] as f64 / 255.0, c[2] as f64 / 255.0]))
            .collect();
        RobotArt::from_svg(embedded_svg(), overrides, w, h, scale)
    }

    /// Parses `svg` and draws it. On any error the robot shows the fallback shape and the reason is logged.
    pub fn from_svg(svg: &str, overrides: Overrides, w: f64, h: f64, scale: f64) -> RobotArt {
        let holder = CALayer::new();
        holder.setName(Some(&NSString::from_str("capsule")));
        holder.setBounds(rect(w, h));
        let mut art = RobotArt { holder, svg: svg.to_string(), overrides, doc: None, built: None, w, h, scale, mode: CapMode::Idle, warnings: Vec::new() };
        PARSES.fetch_add(1, Ordering::Relaxed);
        match gradient_defs::load(svg) {
            Ok(doc) => {
                art.warnings = doc.warnings.clone();
                for line in &art.warnings { eprintln!("robot svg: {line}"); }
                art.doc = Some(doc);
                art.redraw();
            }
            Err(why) => art.fall_back(&why),
        }
        art
    }

    fn fall_back(&mut self, why: &str) {
        eprintln!("robot svg: showing the fallback shape: {why}");
        self.warnings.push(why.to_string());
        self.built = None;
        self.clear();
        let plain = CALayer::new();
        plain.setName(Some(&NSString::from_str("robot-fallback")));
        plain.setBounds(rect(self.w, self.h));
        plain.setPosition(CGPoint::new(self.w / 2.0, self.h / 2.0));
        plain.setCornerRadius(self.w.min(self.h) / 4.0);
        plain.setBackgroundColor(Some(&CGColor::new_srgb(0.87, 0.87, 0.92, 1.0)));
        self.holder.addSublayer(&plain);
    }

    fn clear(&self) {
        if let Some(subs) = unsafe { self.holder.sublayers() } { for l in subs.iter() { l.removeFromSuperlayer(); } }
    }

    fn redraw(&mut self) {
        let Some(doc) = self.doc.as_ref() else { return };
        DRAWS.fetch_add(1, Ordering::Relaxed);
        match build(doc, &self.overrides, self.w, self.h, self.scale) {
            Ok(built) => {
                CATransaction::begin();
                CATransaction::setDisableActions(true);
                self.clear();
                self.holder.addSublayer(&built.root);
                CATransaction::commit();
                self.built = Some(built);
                self.reapply_mode();
            }
            Err(why) => self.fall_back(&why),
        }
    }

    fn reapply_mode(&self) {
        let Some(cap) = self.part_layer("antenna-cap") else { return };
        let glow = self.doc.as_ref().and_then(|d| d.color_var("antenna-cap", &self.overrides)).unwrap_or(DEFAULT_GLOW);
        apply(cap, self.mode, glow);
    }

    /// The layer that holds the robot. Position it; its size is the slot size.
    pub fn root(&self) -> &CALayer { &self.holder }

    pub fn is_fallback(&self) -> bool { self.built.is_none() }

    pub fn warnings(&self) -> &[String] { &self.warnings }

    pub fn svg(&self) -> &str { &self.svg }

    pub fn part_names(&self) -> Vec<String> { self.built.iter().flat_map(|b| b.parts.iter().map(|p| p.name.clone())).collect() }

    pub fn part_layer(&self, name: &str) -> Option<&CALayer> { self.built.as_ref()?.parts.iter().find(|p| p.name == name).map(|p| &*p.layer) }

    /// The svg color name that sets a part's fill, such as `antenna-cap`.
    pub fn part_color_name(&self, name: &str) -> Option<String> { self.built.as_ref()?.parts.iter().find(|p| p.name == name)?.color_name.clone() }

    pub fn part_parent(&self, name: &str) -> Option<String> { self.built.as_ref()?.parts.iter().find(|p| p.name == name)?.parent.clone() }

    /// Redraws every part, but only when the pixels per point really changed.
    pub fn set_scale(&mut self, scale: f64) {
        if scale <= 0.0 || (scale - self.scale).abs() < 1e-9 { return; }
        self.scale = scale;
        self.holder.setContentsScale(scale);
        if self.doc.is_some() { self.redraw(); }
    }

    pub fn scale(&self) -> f64 { self.scale }

    /// Shows the voice state on the antenna cap. Repeating the same state does nothing new.
    pub fn set_state(&mut self, state: &str) {
        let mode = mode_for(state);
        if mode == self.mode { return; }
        self.mode = mode;
        self.reapply_mode();
    }

    pub fn cap_mode(&self) -> CapMode { self.mode }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_broken_svg_shows_the_fallback_shape() {
        let art = RobotArt::from_svg("<svg><g", Overrides::new(), 74.0, 97.0, 2.0);
        assert!(art.is_fallback() && !art.warnings().is_empty());
        assert!(art.part_layer("antenna-cap").is_none());
    }
}
