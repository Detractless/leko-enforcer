//! SVG path data (M L H V C S Q T A Z, absolute and relative) and the basic shapes as Core
//! Graphics paths. Bad data returns an error string; nothing here panics.

use super::xml_tree::Node;
use objc2_core_foundation::CFRetained;
use objc2_core_graphics::{CGMutablePath, CGPath};
use std::ptr::null;

/// Reads numbers and flags the way SVG writes them: separators are optional, `-` and a second `.` start a new number.
pub struct Scan<'a> {
    s: &'a [u8],
    i: usize,
}

impl<'a> Scan<'a> {
    pub fn new(text: &'a str) -> Scan<'a> { Scan { s: text.as_bytes(), i: 0 } }

    fn skip_space(&mut self) {
        while self.i < self.s.len() && matches!(self.s[self.i], b' ' | b'\n' | b'\t' | b'\r') { self.i += 1; }
    }

    fn skip_sep(&mut self) {
        self.skip_space();
        if self.s.get(self.i) == Some(&b',') { self.i += 1; self.skip_space(); }
    }

    pub fn peek(&mut self) -> Option<u8> { self.skip_space(); self.s.get(self.i).copied() }

    pub fn at_end(&mut self) -> bool { self.peek().is_none() }

    pub fn number(&mut self) -> Result<f64, String> {
        self.skip_sep();
        let start = self.i;
        let digits = |me: &mut Self| { let from = me.i; while me.s.get(me.i).is_some_and(u8::is_ascii_digit) { me.i += 1; } me.i > from };
        if matches!(self.s.get(self.i), Some(b'+' | b'-')) { self.i += 1; }
        let whole = digits(self);
        let mut frac = false;
        if self.s.get(self.i) == Some(&b'.') { self.i += 1; frac = digits(self); }
        if !whole && !frac { return Err(format!("expected a number at byte {start}")); }
        if matches!(self.s.get(self.i), Some(b'e' | b'E')) {
            let save = self.i;
            self.i += 1;
            if matches!(self.s.get(self.i), Some(b'+' | b'-')) { self.i += 1; }
            if !digits(self) { self.i = save; }
        }
        let text = std::str::from_utf8(&self.s[start..self.i]).map_err(|_| "bad text in a number")?;
        text.parse::<f64>().ok().filter(|v| v.is_finite()).ok_or_else(|| format!("bad number `{text}`"))
    }

    fn flag(&mut self) -> Result<bool, String> {
        self.skip_sep();
        match self.s.get(self.i) {
            Some(b'0') => { self.i += 1; Ok(false) }
            Some(b'1') => { self.i += 1; Ok(true) }
            _ => Err("an arc flag must be 0 or 1".to_string()),
        }
    }
}

/// Every number in a list such as `0 0 123 161` or `1, 2`.
pub fn numbers(text: &str) -> Result<Vec<f64>, String> {
    let mut scan = Scan::new(text);
    let mut out = Vec::new();
    while !scan.at_end() { out.push(scan.number()?); }
    Ok(out)
}

fn line(p: &CGMutablePath, x: f64, y: f64) { unsafe { CGMutablePath::add_line_to_point(Some(p), null(), x, y) } }
fn cubic(p: &CGMutablePath, c: [f64; 6]) { unsafe { CGMutablePath::add_curve_to_point(Some(p), null(), c[0], c[1], c[2], c[3], c[4], c[5]) } }

fn angle(ux: f64, uy: f64, vx: f64, vy: f64) -> f64 {
    let dot = ux * vx + uy * vy;
    let len = (ux * ux + uy * uy).sqrt() * (vx * vx + vy * vy).sqrt();
    let a = (dot / len.max(1e-12)).clamp(-1.0, 1.0).acos();
    if ux * vy - uy * vx < 0.0 { -a } else { a }
}

/// An SVG elliptical arc from (x1, y1) to (x2, y2), added as cubic curves of at most 90 degrees each.
#[allow(clippy::too_many_arguments)]
fn arc(p: &CGMutablePath, (x1, y1): (f64, f64), (mut rx, mut ry): (f64, f64), rot: f64, large: bool, sweep: bool, (x2, y2): (f64, f64)) {
    if x1 == x2 && y1 == y2 { return; }
    rx = rx.abs();
    ry = ry.abs();
    if rx == 0.0 || ry == 0.0 { return line(p, x2, y2); }
    let (sin, cos) = rot.to_radians().sin_cos();
    let (dx, dy) = ((x1 - x2) / 2.0, (y1 - y2) / 2.0);
    let (x1p, y1p) = (cos * dx + sin * dy, -sin * dx + cos * dy);
    let lambda = (x1p * x1p) / (rx * rx) + (y1p * y1p) / (ry * ry);
    if lambda > 1.0 { rx *= lambda.sqrt(); ry *= lambda.sqrt(); }
    let num = rx * rx * ry * ry - rx * rx * y1p * y1p - ry * ry * x1p * x1p;
    let den = rx * rx * y1p * y1p + ry * ry * x1p * x1p;
    let coef = if large == sweep { -1.0 } else { 1.0 } * (num / den).max(0.0).sqrt();
    let (cxp, cyp) = (coef * rx * y1p / ry, -coef * ry * x1p / rx);
    let (cx, cy) = (cos * cxp - sin * cyp + (x1 + x2) / 2.0, sin * cxp + cos * cyp + (y1 + y2) / 2.0);
    let (ux, uy) = ((x1p - cxp) / rx, (y1p - cyp) / ry);
    let (vx, vy) = ((-x1p - cxp) / rx, (-y1p - cyp) / ry);
    let theta = angle(1.0, 0.0, ux, uy);
    let mut delta = angle(ux, uy, vx, vy);
    if !sweep && delta > 0.0 { delta -= std::f64::consts::TAU; }
    if sweep && delta < 0.0 { delta += std::f64::consts::TAU; }
    let n = (delta.abs() / std::f64::consts::FRAC_PI_2).ceil().max(1.0) as usize;
    let step = delta / n as f64;
    let t = 4.0 / 3.0 * (step / 4.0).tan();
    let map = |x: f64, y: f64| (cx + rx * x * cos - ry * y * sin, cy + rx * x * sin + ry * y * cos);
    for k in 0..n {
        let (a1, a2) = (theta + k as f64 * step, theta + (k + 1) as f64 * step);
        let (s1, c1, s2, c2) = (a1.sin(), a1.cos(), a2.sin(), a2.cos());
        let (p1x, p1y) = map(c1 - t * s1, s1 + t * c1);
        let (p2x, p2y) = map(c2 + t * s2, s2 - t * c2);
        let (ex, ey) = map(c2, s2);
        cubic(p, [p1x, p1y, p2x, p2y, ex, ey]);
    }
}

pub fn parse_path(d: &str) -> Result<CFRetained<CGMutablePath>, String> {
    let path = CGMutablePath::new();
    let mut scan = Scan::new(d);
    let (mut cur, mut start) = ((0.0, 0.0), (0.0, 0.0));
    // The last control point and the command that made it, for the smooth S and T commands.
    let mut last: Option<(char, (f64, f64))> = None;
    let mut cmd = ' ';
    let mut any = false;
    while !scan.at_end() {
        if let Some(c) = scan.peek().filter(u8::is_ascii_alphabetic) {
            cmd = c as char;
            scan.i += 1;
        } else if cmd == ' ' || cmd == 'Z' || cmd == 'z' {
            return Err("numbers with no path command".to_string());
        }
        if !any && !matches!(cmd, 'M' | 'm') { return Err("path data must start with M".to_string()); }
        let rel = cmd.is_ascii_lowercase();
        let (ox, oy) = if rel { cur } else { (0.0, 0.0) };
        let mut ctl: Option<(char, (f64, f64))> = None;
        match cmd.to_ascii_uppercase() {
            'M' => {
                let (x, y) = (scan.number()? + ox, scan.number()? + oy);
                unsafe { CGMutablePath::move_to_point(Some(&path), null(), x, y) };
                cur = (x, y);
                start = cur;
                cmd = if rel { 'l' } else { 'L' };
            }
            'L' => { let (x, y) = (scan.number()? + ox, scan.number()? + oy); line(&path, x, y); cur = (x, y); }
            'H' => { let x = scan.number()? + ox; line(&path, x, cur.1); cur.0 = x; }
            'V' => { let y = scan.number()? + oy; line(&path, cur.0, y); cur.1 = y; }
            'C' | 'S' => {
                let c1 = if cmd.eq_ignore_ascii_case(&'S') {
                    match last { Some(('C', (x, y))) => (2.0 * cur.0 - x, 2.0 * cur.1 - y), _ => cur }
                } else {
                    (scan.number()? + ox, scan.number()? + oy)
                };
                let c2 = (scan.number()? + ox, scan.number()? + oy);
                let e = (scan.number()? + ox, scan.number()? + oy);
                cubic(&path, [c1.0, c1.1, c2.0, c2.1, e.0, e.1]);
                ctl = Some(('C', c2));
                cur = e;
            }
            'Q' | 'T' => {
                let c = if cmd.eq_ignore_ascii_case(&'T') {
                    match last { Some(('Q', (x, y))) => (2.0 * cur.0 - x, 2.0 * cur.1 - y), _ => cur }
                } else {
                    (scan.number()? + ox, scan.number()? + oy)
                };
                let e = (scan.number()? + ox, scan.number()? + oy);
                unsafe { CGMutablePath::add_quad_curve_to_point(Some(&path), null(), c.0, c.1, e.0, e.1) };
                ctl = Some(('Q', c));
                cur = e;
            }
            'A' => {
                let (rx, ry, rot) = (scan.number()?, scan.number()?, scan.number()?);
                let (large, sweep) = (scan.flag()?, scan.flag()?);
                let e = (scan.number()? + ox, scan.number()? + oy);
                arc(&path, cur, (rx, ry), rot, large, sweep, e);
                cur = e;
            }
            'Z' => { CGMutablePath::close_subpath(Some(&path)); cur = start; }
            other => return Err(format!("unknown path command `{other}`")),
        }
        any = true;
        last = ctl;
    }
    if !any { return Err("empty path data".to_string()); }
    Ok(path)
}

pub fn rect_path(x: f64, y: f64, w: f64, h: f64, rx: f64, ry: f64) -> Result<CFRetained<CGMutablePath>, String> {
    if w < 0.0 || h < 0.0 || rx < 0.0 || ry < 0.0 { return Err("a rect has a negative size".to_string()); }
    let (rx, ry) = (rx.min(w / 2.0), ry.min(h / 2.0));
    let p = CGMutablePath::new();
    if rx == 0.0 || ry == 0.0 {
        unsafe { CGMutablePath::move_to_point(Some(&p), null(), x, y) };
        for (px, py) in [(x + w, y), (x + w, y + h), (x, y + h)] { line(&p, px, py); }
    } else {
        let k = 0.552_284_749_8;
        unsafe { CGMutablePath::move_to_point(Some(&p), null(), x + rx, y) };
        line(&p, x + w - rx, y);
        cubic(&p, [x + w - rx + k * rx, y, x + w, y + ry - k * ry, x + w, y + ry]);
        line(&p, x + w, y + h - ry);
        cubic(&p, [x + w, y + h - ry + k * ry, x + w - rx + k * rx, y + h, x + w - rx, y + h]);
        line(&p, x + rx, y + h);
        cubic(&p, [x + rx - k * rx, y + h, x, y + h - ry + k * ry, x, y + h - ry]);
        line(&p, x, y + ry);
        cubic(&p, [x, y + ry - k * ry, x + rx - k * rx, y, x + rx, y]);
    }
    CGMutablePath::close_subpath(Some(&p));
    Ok(p)
}

pub fn ellipse_path(cx: f64, cy: f64, rx: f64, ry: f64) -> Result<CFRetained<CGMutablePath>, String> {
    if rx < 0.0 || ry < 0.0 { return Err("an ellipse has a negative radius".to_string()); }
    let k = 0.552_284_749_8;
    let p = CGMutablePath::new();
    unsafe { CGMutablePath::move_to_point(Some(&p), null(), cx + rx, cy) };
    cubic(&p, [cx + rx, cy + k * ry, cx + k * rx, cy + ry, cx, cy + ry]);
    cubic(&p, [cx - k * rx, cy + ry, cx - rx, cy + k * ry, cx - rx, cy]);
    cubic(&p, [cx - rx, cy - k * ry, cx - k * rx, cy - ry, cx, cy - ry]);
    cubic(&p, [cx + k * rx, cy - ry, cx + rx, cy - k * ry, cx + rx, cy]);
    CGMutablePath::close_subpath(Some(&p));
    Ok(p)
}

fn attr_number(node: &Node, name: &str, default: f64) -> Result<f64, String> {
    match node.attr(name) {
        None => Ok(default),
        Some(text) => { let mut scan = Scan::new(text); let v = scan.number()?; if scan.at_end() { Ok(v) } else { Err(format!("bad `{name}` on <{}>", node.tag)) } }
    }
}

/// The outline of a path, rect, ellipse or circle element; `None` for any other element.
pub fn shape_path(node: &Node) -> Result<Option<CFRetained<CGMutablePath>>, String> {
    let n = |name: &str| attr_number(node, name, 0.0);
    Ok(Some(match node.tag.as_str() {
        "path" => parse_path(node.attr("d").ok_or("a path has no `d`")?)?,
        "rect" => {
            let (rx, ry) = (attr_number(node, "rx", -1.0)?, attr_number(node, "ry", -1.0)?);
            let (rx, ry) = (if rx < 0.0 { ry.max(0.0) } else { rx }, if ry < 0.0 { rx.max(0.0) } else { ry });
            rect_path(n("x")?, n("y")?, n("width")?, n("height")?, rx, ry)?
        }
        "ellipse" => ellipse_path(n("cx")?, n("cy")?, n("rx")?, n("ry")?)?,
        "circle" => ellipse_path(n("cx")?, n("cy")?, n("r")?, n("r")?)?,
        _ => return Ok(None),
    }))
}

/// (x, y, width, height) of the exact outline.
pub fn bounds(path: &CGPath) -> (f64, f64, f64, f64) {
    let r = CGPath::path_bounding_box(Some(path));
    (r.origin.x, r.origin.y, r.size.width, r.size.height)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compact_numbers_and_relative_commands_parse() {
        assert_eq!(numbers("1.5.5-2e1,3").unwrap(), vec![1.5, 0.5, -20.0, 3.0]);
        let p = parse_path("M10 10 h5 v5 l-5 0z m2 2 a3 3 0 1 0 6 0").unwrap();
        let (x, y, w, h) = bounds(&p);
        assert!((x - 10.0).abs() < 1e-6 && y <= 10.0 && w >= 6.0 && h >= 5.0);
    }

    #[test]
    fn arcs_reach_their_extremes() {
        let p = parse_path("M0 0 a5 5 0 1 0 10 0 a5 5 0 1 0 -10 0Z").unwrap();
        let (x, y, w, h) = bounds(&p);
        assert!(x.abs() < 1e-3 && w > 9.99 && h > 9.99 && y.abs() > 4.9, "{x} {y} {w} {h}");
    }

    #[test]
    fn bad_data_is_an_error() {
        for bad in ["", "L1 1", "M1", "M1 1 X", "M1 1 a1 1 0 2 0 1 1", "1 2", "M1 1 z 3 4"] {
            assert!(parse_path(bad).is_err(), "{bad:?}");
        }
    }
}
