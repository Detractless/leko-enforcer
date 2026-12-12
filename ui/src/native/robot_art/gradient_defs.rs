//! The loaded svg: element tree, CSS, gradients and the checks that run once at load. Unknown
//! elements and attributes are skipped with one warning each; bad numbers, bad path data and
//! dangling references make `load` fail, so the pill can fall back to a plain shape.

use super::path_data::{numbers, shape_path};
use super::transform_list::{self, Matrix, IDENTITY};
use super::xml_tree::{self, Node, Styles};
use std::collections::HashMap;
use std::rc::Rc;

/// Colors set in code, keyed by SVG color name (such as `antenna-cap`), as 0 to 1 red, green, blue.
pub type Overrides = HashMap<String, [f64; 3]>;

#[derive(Clone, Debug, PartialEq)]
pub enum Fill {
    None,
    Rgb([f64; 3]),
    Url(String),
}

#[derive(Debug)]
pub enum Geometry {
    Linear { p1: (f64, f64), p2: (f64, f64) },
    Radial { c: (f64, f64), r: f64, f: (f64, f64) },
}

#[derive(Debug)]
pub struct Gradient {
    pub geometry: Geometry,
    /// Offset and non-premultiplied red, green, blue, alpha, by offset.
    pub stops: Vec<(f64, [f64; 4])>,
    pub user_space: bool,
    pub transform: Matrix,
}

pub struct Document {
    pub root: Rc<Node>,
    pub ids: HashMap<String, Rc<Node>>,
    pub styles: Styles,
    pub gradients: HashMap<String, Gradient>,
    pub view_box: [f64; 4],
    pub warnings: Vec<String>,
}

const TAGS: &[&str] = &["svg", "title", "style", "defs", "g", "path", "rect", "ellipse", "circle", "use", "linearGradient", "radialGradient", "stop", "mask", "clipPath"];
const ATTRS: &[&str] = &[
    "id", "d", "fill", "fill-rule", "opacity", "transform", "mask", "clip-path", "xlink:href", "href", "x", "y", "width", "height", "rx", "ry",
    "cx", "cy", "r", "fx", "fy", "x1", "y1", "x2", "y2", "offset", "stop-color", "stop-opacity", "gradientUnits", "gradientTransform",
    "maskUnits", "maskContentUnits", "clipPathUnits", "xmlns", "xmlns:xlink", "viewBox", "role", "aria-labelledby", "style",
];

pub fn parse_color(text: &str) -> Option<[f64; 3]> {
    let t = text.trim();
    match t {
        "white" => return Some([1.0; 3]),
        "black" => return Some([0.0; 3]),
        _ => {}
    }
    let hex = t.strip_prefix('#')?;
    let digit = |i: usize, n: usize| u8::from_str_radix(hex.get(i..i + n)?, 16).ok();
    let (r, g, b) = match hex.len() {
        3 => (digit(0, 1)? * 17, digit(1, 1)? * 17, digit(2, 1)? * 17),
        6 => (digit(0, 2)?, digit(2, 2)?, digit(4, 2)?),
        _ => return None,
    };
    Some([r as f64 / 255.0, g as f64 / 255.0, b as f64 / 255.0])
}

fn url_id(value: &str) -> Option<&str> {
    value.trim().strip_prefix("url(")?.strip_suffix(')')?.trim().strip_prefix('#')
}

pub fn url_ref(node: &Node, attr: &str) -> Option<String> { node.attr(attr).and_then(url_id).map(str::to_string) }

fn number(text: &str) -> Result<f64, String> {
    let n = numbers(text)?;
    match n.as_slice() { [v] => Ok(*v), _ => Err(format!("expected one number in `{text}`")) }
}

fn opt_number(node: &Node, name: &str, default: f64) -> Result<f64, String> {
    node.attr(name).map_or(Ok(default), number)
}

impl Document {
    /// The color for a name: the code override first, then the value in the svg's own color list.
    pub fn color_var(&self, name: &str, overrides: &Overrides) -> Option<[f64; 3]> {
        overrides.get(name).copied().or_else(|| self.styles.vars.get(name).and_then(|v| parse_color(v)))
    }

    /// The color name an element's fill comes from, such as `antenna-cap` for `fill: var(--antenna-cap)`.
    pub fn fill_var(&self, id: &str) -> Option<String> {
        let value = self.styles.rules.get(id)?.get("fill")?;
        value.trim().strip_prefix("var(--")?.strip_suffix(')').map(|s| s.trim().to_string())
    }

    pub fn parse_fill(&self, value: &str, overrides: &Overrides) -> Result<Fill, String> {
        let v = value.trim();
        if v == "none" { return Ok(Fill::None); }
        if let Some(name) = v.strip_prefix("var(--").and_then(|s| s.strip_suffix(')')) {
            return self.color_var(name.trim(), overrides).map(Fill::Rgb).ok_or_else(|| format!("the svg has no color named `{}`", name.trim()));
        }
        if let Some(id) = url_id(v) { return Ok(Fill::Url(id.to_string())); }
        parse_color(v).map(Fill::Rgb).ok_or_else(|| format!("bad fill `{v}`"))
    }

    /// The fill an element declares for itself: a CSS rule on its id first, then its `fill` attribute.
    pub fn own_fill(&self, node: &Node, overrides: &Overrides) -> Result<Option<Fill>, String> {
        let rule = node.id().and_then(|id| self.styles.rules.get(id)).and_then(|r| r.get("fill"));
        match rule.map(String::as_str).or_else(|| node.attr("fill")) {
            Some(v) => self.parse_fill(v, overrides).map(Some),
            None => Ok(None),
        }
    }
}

fn read_gradient(node: &Node) -> Result<Gradient, String> {
    let linear = node.tag == "linearGradient";
    let user_space = match node.attr("gradientUnits") {
        None | Some("objectBoundingBox") => false,
        Some("userSpaceOnUse") => true,
        Some(other) => return Err(format!("unknown gradientUnits `{other}`")),
    };
    let default = if user_space { 0.0 } else { 0.5 };
    let n = |name: &str, d: f64| opt_number(node, name, d);
    let geometry = if linear {
        Geometry::Linear { p1: (n("x1", 0.0)?, n("y1", 0.0)?), p2: (n("x2", if user_space { 0.0 } else { 1.0 })?, n("y2", 0.0)?) }
    } else {
        let c = (n("cx", default)?, n("cy", default)?);
        Geometry::Radial { c, r: n("r", default)?, f: (n("fx", c.0)?, n("fy", c.1)?) }
    };
    let mut stops: Vec<(f64, [f64; 4])> = Vec::new();
    for stop in node.children.iter().filter(|c| c.tag == "stop") {
        let offset = opt_number(stop, "offset", 0.0)?.clamp(0.0, 1.0).max(stops.last().map_or(0.0, |s| s.0));
        let rgb = match stop.attr("stop-color") { Some(c) => parse_color(c).ok_or_else(|| format!("bad stop-color `{c}`"))?, None => [0.0; 3] };
        let alpha = opt_number(stop, "stop-opacity", 1.0)?.clamp(0.0, 1.0);
        stops.push((offset, [rgb[0], rgb[1], rgb[2], alpha]));
    }
    if stops.is_empty() { return Err(format!("gradient `{}` has no stops", node.id().unwrap_or("?"))); }
    let transform = match node.attr("gradientTransform") { Some(t) => transform_list::parse(t)?, None => IDENTITY };
    Ok(Gradient { geometry, stops, user_space, transform })
}

fn collect_ids(node: &Rc<Node>, ids: &mut HashMap<String, Rc<Node>>, warnings: &mut Vec<String>) {
    if let Some(id) = node.id() {
        if ids.insert(id.to_string(), node.clone()).is_some() { warnings.push(format!("duplicate id `{id}`, the last one wins")); }
    }
    for child in &node.children { collect_ids(child, ids, warnings); }
}

impl Document {
    /// Checks one element and everything below it. Unknown things are skipped with a warning.
    fn audit(&mut self, node: &Rc<Node>) -> Result<(), String> {
        if !TAGS.contains(&node.tag.as_str()) {
            self.warnings.push(format!("unknown element <{}> skipped", node.tag));
            return Ok(());
        }
        for (key, _) in &node.attrs {
            if !ATTRS.contains(&key.as_str()) { self.warnings.push(format!("unknown attribute `{key}` on <{}> skipped", node.tag)); }
        }
        shape_path(node).map_err(|e| format!("<{}>: {e}", node.tag))?;
        if let Some(t) = node.attr("transform") { transform_list::parse(t)?; }
        opt_number(node, "opacity", 1.0)?;
        if let Some(fill) = self.own_fill(node, &Overrides::new())? {
            if let Fill::Url(id) = fill { if !self.gradients.contains_key(&id) { return Err(format!("fill refers to a missing gradient `{id}`")); } }
        }
        for (attr, tag) in [("mask", "mask"), ("clip-path", "clipPath")] {
            if let Some(id) = url_ref(node, attr) {
                if self.ids.get(&id).map(|n| n.tag.as_str()) != Some(tag) { return Err(format!("{attr} refers to a missing <{tag}> `{id}`")); }
            } else if let Some(bad) = node.attr(attr) { return Err(format!("bad {attr} `{bad}`")); }
        }
        if node.tag == "use" {
            let target = node.href().ok_or("a <use> has no href")?;
            if !self.ids.contains_key(target) { return Err(format!("<use> refers to a missing element `{target}`")); }
        }
        for child in &node.children { self.audit(child)?; }
        Ok(())
    }
}

/// Parses the svg text. Returns the document, or the reason it cannot be drawn.
pub fn load(src: &str) -> Result<Document, String> {
    let root = xml_tree::parse(src)?;
    if root.tag != "svg" { return Err(format!("the root element is <{}>, not <svg>", root.tag)); }
    let styles = xml_tree::read_styles(&root);
    let mut warnings = Vec::new();
    let mut ids = HashMap::new();
    collect_ids(&root, &mut ids, &mut warnings);
    let vb = numbers(root.attr("viewBox").ok_or("the svg has no viewBox")?)?;
    let view_box = match vb.as_slice() { [x, y, w, h] if *w > 0.0 && *h > 0.0 => [*x, *y, *w, *h], _ => return Err("bad viewBox".to_string()) };
    let mut gradients = HashMap::new();
    for (id, node) in &ids {
        if node.tag == "linearGradient" || node.tag == "radialGradient" {
            if node.href().is_some() { warnings.push(format!("gradient `{id}`: href inheritance is not drawn")); }
            gradients.insert(id.clone(), read_gradient(node).map_err(|e| format!("gradient `{id}`: {e}"))?);
        }
    }
    let mut doc = Document { root: root.clone(), ids, styles, gradients, view_box, warnings };
    doc.audit(&root)?;
    doc.warnings.sort();
    Ok(doc)
}

#[cfg(test)]
mod tests {
    use super::*;

    const TINY: &str = "<svg viewBox=\"0 0 10 10\" style=\"--c: #102030\"><style>#a { fill: var(--c); }</style>\
        <defs><linearGradient id=\"g\" x2=\"1\"><stop offset=\"0\" stop-color=\"#fff\"/><stop offset=\"1\" stop-opacity=\".5\"/></linearGradient></defs>\
        <g id=\"a\"><path d=\"M0 0 L5 5\" wobble=\"1\" fill=\"url(#g)\"/><blink/></g></svg>";

    #[test]
    fn loads_colors_gradients_and_warns_once_per_unknown_thing() {
        let doc = load(TINY).unwrap();
        assert_eq!(doc.fill_var("a").as_deref(), Some("c"));
        assert_eq!(doc.warnings.len(), 2, "{:?}", doc.warnings);
        let rgb = doc.color_var("c", &Overrides::new()).unwrap();
        assert!((rgb[0] - 16.0 / 255.0).abs() < 1e-9);
        let mut over = Overrides::new();
        over.insert("c".into(), [1.0, 0.0, 0.0]);
        assert_eq!(doc.color_var("c", &over), Some([1.0, 0.0, 0.0]));
        assert_eq!(doc.gradients["g"].stops.len(), 2);
    }

    #[test]
    fn dangling_references_and_bad_numbers_fail_the_load() {
        for bad in [
            "<svg viewBox=\"0 0 10 10\"><path d=\"M0 0 L1\"/></svg>",
            "<svg viewBox=\"0 0 10 10\"><use xlink:href=\"#nope\"/></svg>",
            "<svg viewBox=\"0 0 10 10\"><rect width=\"x\"/></svg>",
            "<svg viewBox=\"0 0 10 10\"><rect width=\"1\" height=\"1\" fill=\"url(#missing)\"/></svg>",
            "<svg><g/></svg>",
        ] {
            assert!(load(bad).is_err(), "{bad}");
        }
    }
}
