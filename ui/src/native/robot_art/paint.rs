//! Draws svg elements into a Core Graphics bitmap: flat colors, linear and radial gradients (both
//! unit systems, with gradientTransform), opacity, luminance masks, clip paths, `use` copies and
//! nested transforms. Pixels are premultiplied RGBA, row 0 at the top, so a drawn canvas becomes a layer image as is.

use super::gradient_defs::{url_ref, Document, Fill, Geometry, Overrides};
use super::path_data::{bounds, shape_path};
use super::transform_list::{self, invert, multiply, to_cg, Matrix, IDENTITY};
use super::xml_tree::Node;
use objc2_core_foundation::{CFRetained, CGPoint, CGRect, CGSize};
use objc2_core_graphics::{
    kCGColorSpaceSRGB, CGBitmapContextCreateImage, CGBitmapContextGetBytesPerRow, CGBitmapContextGetData, CGColor, CGColorSpace,
    CGContext, CGGradient, CGGradientDrawingOptions, CGImage, CGImageAlphaInfo, CGMutablePath,
};
use std::ffi::c_void;
use std::ptr::NonNull;

extern "C-unwind" {
    fn CGBitmapContextCreate(data: *mut c_void, w: usize, h: usize, bpc: usize, bpr: usize, space: Option<&CGColorSpace>, info: u32) -> Option<NonNull<CGContext>>;
}

/// What an element passes down to its children.
#[derive(Clone)]
pub struct State {
    pub m: Matrix,
    pub fill: Fill,
    pub even_odd: bool,
    pub opacity: f64,
    /// Clip paths in force, each with the matrix of the element that named it.
    pub clips: Vec<(String, Matrix)>,
}

impl State {
    pub fn root() -> State { State { m: IDENTITY, fill: Fill::Rgb([0.0; 3]), even_odd: false, opacity: 1.0, clips: Vec::new() } }
}

/// One bitmap the size of the robot slot in pixels.
pub struct Canvas {
    pub ctx: CFRetained<CGContext>,
    pub w: usize,
    pub h: usize,
}

impl Canvas {
    pub fn pixels(&self) -> &mut [u8] {
        let data = CGBitmapContextGetData(Some(&self.ctx)) as *mut u8;
        // SAFETY: the context owns w * h * 4 bytes (checked at creation) that live as long as it does.
        unsafe { std::slice::from_raw_parts_mut(data, self.w * self.h * 4) }
    }

    pub fn image(&self) -> Result<CFRetained<CGImage>, String> {
        CGBitmapContextCreateImage(Some(&self.ctx)).ok_or_else(|| "the bitmap could not become an image".to_string())
    }
}

pub struct Painter<'a> {
    pub doc: &'a Document,
    pub overrides: &'a Overrides,
    pub w: usize,
    pub h: usize,
    base: Matrix,
    space: CFRetained<CGColorSpace>,
}

fn lum(r: u8, g: u8, b: u8) -> f64 { (0.2125 * r as f64 + 0.7154 * g as f64 + 0.0721 * b as f64) / 255.0 }

fn path_ref(p: &CGMutablePath) -> &objc2_core_graphics::CGPath { p }

impl<'a> Painter<'a> {
    /// A painter for a `w` x `h` pixel canvas. The viewBox is fitted and centered, like a browser does for an image.
    pub fn new(doc: &'a Document, overrides: &'a Overrides, w: usize, h: usize) -> Result<Painter<'a>, String> {
        if w == 0 || h == 0 { return Err("the robot canvas has no size".to_string()); }
        let space = CGColorSpace::with_name(Some(unsafe { kCGColorSpaceSRGB })).ok_or("no sRGB color space")?;
        let [vx, vy, vw, vh] = doc.view_box;
        let s = (w as f64 / vw).min(h as f64 / vh);
        let (ox, oy) = ((w as f64 - s * vw) / 2.0 - s * vx, (h as f64 - s * vh) / 2.0 - s * vy);
        Ok(Painter { doc, overrides, w, h, base: [s, 0.0, 0.0, -s, ox, h as f64 - oy], space })
    }

    pub fn canvas(&self) -> Result<Canvas, String> {
        let info = CGImageAlphaInfo::PremultipliedLast.0;
        let ctx = unsafe { CGBitmapContextCreate(std::ptr::null_mut(), self.w, self.h, 8, self.w * 4, Some(&self.space), info) }.ok_or("no bitmap context")?;
        let ctx = unsafe { CFRetained::from_raw(ctx) };
        if CGBitmapContextGetBytesPerRow(Some(&ctx)) != self.w * 4 || CGBitmapContextGetData(Some(&ctx)).is_null() { return Err("unexpected bitmap layout".to_string()); }
        CGContext::concat_ctm(Some(&ctx), to_cg(self.base));
        Ok(Canvas { ctx, w: self.w, h: self.h })
    }

    /// The state inside `node`: its transform, fill, fill rule, opacity and clip path added to the parent's.
    pub fn enter(&self, node: &Node, st: &State) -> Result<State, String> {
        let mut next = st.clone();
        if let Some(t) = node.attr("transform") { next.m = multiply(st.m, transform_list::parse(t)?); }
        if let Some(fill) = self.doc.own_fill(node, self.overrides)? { next.fill = fill; }
        if let Some(rule) = node.attr("fill-rule") { next.even_odd = rule == "evenodd"; }
        if let Some(o) = node.attr("opacity") { next.opacity *= o.trim().parse::<f64>().map_err(|_| format!("bad opacity `{o}`"))?.clamp(0.0, 1.0); }
        if let Some(id) = url_ref(node, "clip-path") { next.clips.push((id, next.m)); }
        Ok(next)
    }

    /// Draws `node` and everything below it. Elements that are definitions only, or unknown, draw nothing.
    pub fn draw(&self, c: &Canvas, node: &Node, st: &State) -> Result<(), String> {
        if !matches!(node.tag.as_str(), "g" | "path" | "rect" | "ellipse" | "circle" | "use") { return Ok(()); }
        if node.attr("mask").is_some() { return self.draw_masked(c, node, st); }
        self.draw_plain(c, node, st)
    }

    fn draw_plain(&self, c: &Canvas, node: &Node, st: &State) -> Result<(), String> {
        let st = self.enter(node, st)?;
        match node.tag.as_str() {
            "g" => { for child in &node.children { self.draw(c, child, &st)?; } Ok(()) }
            "use" => {
                let target = node.href().and_then(|id| self.doc.ids.get(id)).ok_or("a <use> has no target")?;
                let num = |n: &str| node.attr(n).and_then(|v| v.trim().parse::<f64>().ok()).unwrap_or(0.0);
                let st = State { m: multiply(st.m, [1.0, 0.0, 0.0, 1.0, num("x"), num("y")]), ..st };
                self.draw(c, target, &st)
            }
            _ => self.fill_shape(c, node, &st),
        }
    }

    /// Adds the union of a clip path's shapes, seen through matrix `m`, to `out`.
    fn clip_shapes(&self, node: &Node, m: Matrix, out: &CGMutablePath, depth: usize) -> Result<(), String> {
        if depth > 8 { return Err("clip path nesting is too deep".to_string()); }
        for child in &node.children {
            let m = match child.attr("transform") { Some(t) => multiply(m, transform_list::parse(t)?), None => m };
            if let Some(path) = shape_path(child)? {
                let t = to_cg(m);
                unsafe { CGMutablePath::add_path(Some(out), &t, Some(path_ref(&path))) };
            } else if child.tag == "use" {
                let target = child.href().and_then(|id| self.doc.ids.get(id)).ok_or("a clip <use> has no target")?;
                let holder = Node { tag: "g".into(), children: vec![target.clone()], ..Default::default() };
                self.clip_shapes(&holder, m, out, depth + 1)?;
            }
        }
        Ok(())
    }

    fn apply_clips(&self, c: &Canvas, st: &State) -> Result<(), String> {
        for (id, m) in &st.clips {
            let node = self.doc.ids.get(id).ok_or("a clip path is missing")?;
            let combined = CGMutablePath::new();
            self.clip_shapes(node, *m, &combined, 0)?;
            CGContext::add_path(Some(&c.ctx), Some(path_ref(&combined)));
            CGContext::clip(Some(&c.ctx));
        }
        Ok(())
    }

    fn fill_shape(&self, c: &Canvas, node: &Node, st: &State) -> Result<(), String> {
        let Some(path) = shape_path(node)? else { return Ok(()) };
        let ctx = Some(&*c.ctx);
        CGContext::save_g_state(ctx);
        let result = self.fill_in_state(c, &path, st);
        CGContext::restore_g_state(ctx);
        result
    }

    fn fill_in_state(&self, c: &Canvas, path: &CGMutablePath, st: &State) -> Result<(), String> {
        let ctx = Some(&*c.ctx);
        self.apply_clips(c, st)?;
        CGContext::concat_ctm(ctx, to_cg(st.m));
        CGContext::set_alpha(ctx, st.opacity);
        match &st.fill {
            Fill::None => Ok(()),
            Fill::Rgb([r, g, b]) => {
                CGContext::set_fill_color_with_color(ctx, Some(&CGColor::new_srgb(*r, *g, *b, 1.0)));
                CGContext::add_path(ctx, Some(path_ref(path)));
                if st.even_odd { CGContext::eo_fill_path(ctx) } else { CGContext::fill_path(ctx) }
                Ok(())
            }
            Fill::Url(id) => {
                CGContext::add_path(ctx, Some(path_ref(path)));
                if st.even_odd { CGContext::eo_clip(ctx) } else { CGContext::clip(ctx) }
                self.paint_gradient(c, id, bounds(path_ref(path)))
            }
        }
    }

    fn paint_gradient(&self, c: &Canvas, id: &str, (bx, by, bw, bh): (f64, f64, f64, f64)) -> Result<(), String> {
        let grad = self.doc.gradients.get(id).ok_or("a gradient is missing")?;
        let ctx = Some(&*c.ctx);
        let matrix = if grad.user_space { grad.transform } else {
            if bw <= 0.0 || bh <= 0.0 { return Ok(()); }
            multiply([bw, 0.0, 0.0, bh, bx, by], grad.transform)
        };
        CGContext::concat_ctm(ctx, to_cg(matrix));
        let mut stops = grad.stops.clone();
        if stops.len() == 1 { stops.push((1.0, stops[0].1)); }
        let comps: Vec<f64> = stops.iter().flat_map(|s| s.1).collect();
        let locs: Vec<f64> = stops.iter().map(|s| s.0).collect();
        let gradient = unsafe { CGGradient::with_color_components(Some(&self.space), comps.as_ptr(), locs.as_ptr(), stops.len()) }.ok_or("no gradient")?;
        let pad = CGGradientDrawingOptions::DrawsBeforeStartLocation | CGGradientDrawingOptions::DrawsAfterEndLocation;
        match grad.geometry {
            Geometry::Linear { p1, p2 } => {
                CGContext::draw_linear_gradient(ctx, Some(&gradient), CGPoint::new(p1.0, p1.1), CGPoint::new(p2.0, p2.1), pad);
            }
            Geometry::Radial { c: center, r, f } => {
                if r > 0.0 {
                    CGContext::draw_radial_gradient(ctx, Some(&gradient), CGPoint::new(f.0, f.1), 0.0, CGPoint::new(center.0, center.1), r, CGGradientDrawingOptions::DrawsAfterEndLocation);
                }
            }
        }
        Ok(())
    }

    fn bbox_of(&self, node: &Node, depth: usize) -> Result<(f64, f64, f64, f64), String> {
        if let Some(path) = shape_path(node)? { return Ok(bounds(path_ref(&path))); }
        match (node.tag.as_str(), depth) {
            ("use", 0..=8) => { let t = node.href().and_then(|id| self.doc.ids.get(id)).ok_or("a <use> has no target")?; self.bbox_of(t, depth + 1) }
            _ => Err(format!("a mask on <{}> is not supported", node.tag)),
        }
    }

    /// Draws `node` alone, then multiplies it by the luminance of the mask content.
    fn draw_masked(&self, c: &Canvas, node: &Node, st: &State) -> Result<(), String> {
        let id = url_ref(node, "mask").ok_or("bad mask reference")?;
        let mask = self.doc.ids.get(&id).ok_or("a mask is missing")?;
        let (bx, by, bw, bh) = self.bbox_of(node, 0)?;
        let elem = self.canvas()?;
        self.draw_plain(&elem, node, st)?;
        let m_el = match node.attr("transform") { Some(t) => multiply(st.m, transform_list::parse(t)?), None => st.m };
        let mask_canvas = self.canvas()?;
        let num = |n: &str, d: f64| mask.attr(n).and_then(|v| v.trim().trim_end_matches('%').parse::<f64>().ok()).unwrap_or(d);
        let region = if mask.attr("maskUnits") == Some("userSpaceOnUse") {
            (num("x", 0.0), num("y", 0.0), num("width", 0.0), num("height", 0.0))
        } else {
            (bx + bw * (-0.1), by + bh * (-0.1), bw * 1.2, bh * 1.2)
        };
        let ctx = Some(&*mask_canvas.ctx);
        CGContext::save_g_state(ctx);
        CGContext::concat_ctm(ctx, to_cg(m_el));
        CGContext::clip_to_rect(ctx, CGRect::new(CGPoint::new(region.0, region.1), CGSize::new(region.2, region.3)));
        CGContext::concat_ctm(ctx, to_cg(IDENTITY));
        let content_m = if mask.attr("maskContentUnits") == Some("objectBoundingBox") { multiply(m_el, [bw, 0.0, 0.0, bh, bx, by]) } else { m_el };
        // The clip was set in device space above, so the content can be drawn with its own matrix from the base.
        let inner = State { m: content_m, ..State::root() };
        let result = mask.children.iter().try_for_each(|child| self.draw(&mask_canvas, child, &inner));
        CGContext::restore_g_state(ctx);
        result?;
        let (mp, ep) = (mask_canvas.pixels(), elem.pixels());
        for (e, m) in ep.chunks_exact_mut(4).zip(mp.chunks_exact(4)) {
            let k = lum(m[0], m[1], m[2]);
            for v in e.iter_mut() { *v = (*v as f64 * k).round() as u8; }
        }
        self.blit(c, &elem)
    }

    /// Draws a whole canvas over `dst` pixel for pixel, whatever matrix `dst` currently has.
    fn blit(&self, dst: &Canvas, src: &Canvas) -> Result<(), String> {
        let image = src.image()?;
        let ctx = Some(&*dst.ctx);
        let now = CGContext::ctm(ctx);
        let inverse = invert([now.a, now.b, now.c, now.d, now.tx, now.ty]).ok_or("the canvas matrix cannot be inverted")?;
        CGContext::save_g_state(ctx);
        CGContext::concat_ctm(ctx, to_cg(inverse));
        CGContext::draw_image(ctx, CGRect::new(CGPoint::new(0.0, 0.0), CGSize::new(self.w as f64, self.h as f64)), Some(&image));
        CGContext::restore_g_state(ctx);
        Ok(())
    }
}
