//! Turns the svg into Core Animation layers: one layer for every named part, stacked in svg
//! paint order. A part's own shapes are its layer's picture; parts nested inside it are sublayers,
//! and shapes drawn after a nested part sit in a small unnamed layer above it.

use super::gradient_defs::{Document, Overrides};
use super::paint::{Canvas, Painter, State};
use super::xml_tree::Node;
use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2_core_foundation::{CGPoint, CGRect, CGSize};
use objc2_core_graphics::CGImage;
use objc2_quartz_core::{CALayer, CATransaction};

/// Every named part the robot must have, in svg paint order.
pub const PART_NAMES: [&str; 20] = [
    "panel-left", "panel-right", "arm-left", "arm-right", "body", "foot-left", "foot-right", "emblem", "emblem-mark", "emblem-left",
    "emblem-right", "head-shell", "face-bezel", "face-display", "eye-left", "eye-right", "mouth", "antenna-base", "antenna-stem", "antenna-cap",
];

pub struct PartInfo {
    pub name: String,
    pub layer: Retained<CALayer>,
    /// The svg color name that sets this part's fill, such as `antenna-cap`.
    pub color_name: Option<String>,
    pub parent: Option<String>,
}

pub struct Built {
    pub root: Retained<CALayer>,
    pub parts: Vec<PartInfo>,
}

fn is_part(node: &Node) -> bool { node.tag == "g" && node.id().is_some_and(|id| PART_NAMES.contains(&id)) }

fn holds_part(node: &Node) -> bool { node.children.iter().any(|c| is_part(c) || (c.tag == "g" && holds_part(c))) }

fn frame(w: f64, h: f64) -> CGRect { CGRect::new(CGPoint::new(0.0, 0.0), CGSize::new(w, h)) }

struct Builder<'a> {
    painter: &'a Painter<'a>,
    doc: &'a Document,
    w: f64,
    h: f64,
    scale: f64,
    parts: Vec<PartInfo>,
    anon: usize,
}

impl Builder<'_> {
    fn layer(&self, name: &str) -> Retained<CALayer> {
        let layer = CALayer::new();
        layer.setName(Some(&objc2_foundation::NSString::from_str(name)));
        layer.setBounds(frame(self.w, self.h));
        layer.setPosition(CGPoint::new(self.w / 2.0, self.h / 2.0));
        layer.setContentsScale(self.scale);
        layer
    }

    fn show(layer: &CALayer, canvas: &Canvas) -> Result<(), String> {
        let image = canvas.image()?;
        // SAFETY: a CGImage is a valid value for a layer's contents.
        unsafe { layer.setContents(Some(&*(&*image as *const CGImage as *const AnyObject))) };
        Ok(())
    }

    /// Puts the shapes drawn so far into `layer`, or into a new unnamed layer once a nested part is already in.
    fn flush(&mut self, layer: &CALayer, name: &str, run: &mut Option<Canvas>, has_sub: bool) -> Result<(), String> {
        let Some(canvas) = run.take() else { return Ok(()) };
        if has_sub {
            self.anon += 1;
            let extra = self.layer(&format!("{name}-art-{}", self.anon));
            Self::show(&extra, &canvas)?;
            layer.addSublayer(&extra);
            Ok(())
        } else {
            Self::show(layer, &canvas)
        }
    }

    fn children(&mut self, kids: &[std::rc::Rc<Node>], st: &State, layer: &CALayer, name: &str, run: &mut Option<Canvas>, has_sub: &mut bool) -> Result<(), String> {
        for child in kids {
            if is_part(child) {
                self.flush(layer, name, run, *has_sub)?;
                let sub = self.part(child, st, Some(name))?;
                layer.addSublayer(&sub);
                *has_sub = true;
            } else if child.tag == "g" && child.attr("mask").is_none() && holds_part(child) {
                let inner = self.painter.enter(child, st)?;
                self.children(&child.children, &inner, layer, name, run, has_sub)?;
            } else if matches!(child.tag.as_str(), "g" | "path" | "rect" | "ellipse" | "circle" | "use") {
                if run.is_none() { *run = Some(self.painter.canvas()?); }
                if let Some(canvas) = run.as_ref() { self.painter.draw(canvas, child, st)?; }
            }
        }
        Ok(())
    }

    fn part(&mut self, node: &Node, st: &State, parent: Option<&str>) -> Result<Retained<CALayer>, String> {
        let name = node.id().unwrap_or("part").to_string();
        let layer = self.layer(&name);
        self.parts.push(PartInfo { name: name.clone(), layer: layer.clone(), color_name: self.doc.fill_var(&name), parent: parent.map(str::to_string) });
        let inner = self.painter.enter(node, st)?;
        let (mut run, mut has_sub) = (None, false);
        self.children(&node.children, &inner, &layer, &name, &mut run, &mut has_sub)?;
        self.flush(&layer, &name, &mut run, has_sub)?;
        Ok(layer)
    }
}

/// Draws the whole document once into layers of `w` x `h` points at `scale` pixels per point.
pub fn build(doc: &Document, overrides: &Overrides, w: f64, h: f64, scale: f64) -> Result<Built, String> {
    let painter = Painter::new(doc, overrides, (w * scale).round() as usize, (h * scale).round() as usize)?;
    let mut b = Builder { painter: &painter, doc, w, h, scale, parts: Vec::new(), anon: 0 };
    let root = b.layer("robot");
    CATransaction::begin();
    CATransaction::setDisableActions(true);
    let (mut run, mut has_sub) = (None, false);
    let result = b.children(&doc.root.children, &State::root(), &root, "robot", &mut run, &mut has_sub).and_then(|_| b.flush(&root, "robot", &mut run, has_sub));
    CATransaction::commit();
    result?;
    let names: Vec<&str> = b.parts.iter().map(|p| p.name.as_str()).collect();
    if names != PART_NAMES { return Err(format!("the svg parts are {names:?}, expected {PART_NAMES:?}")); }
    Ok(Built { root, parts: b.parts })
}
