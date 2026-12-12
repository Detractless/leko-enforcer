//! SVG transform lists (`translate(..) scale(..)`, matrix, rotate, skew) as one 2x3 matrix.
//! The six numbers follow the SVG `matrix(a b c d e f)` order, which is also the field order of
//! a Core Graphics affine transform, so a matrix converts without any reshuffling.

use super::path_data::numbers;
use objc2_core_foundation::CGAffineTransform;

pub type Matrix = [f64; 6];

pub const IDENTITY: Matrix = [1.0, 0.0, 0.0, 1.0, 0.0, 0.0];

/// `m1` applied after `m2`: the SVG product `m1 * m2`.
pub fn multiply(m1: Matrix, m2: Matrix) -> Matrix {
    let [a1, b1, c1, d1, e1, f1] = m1;
    let [a2, b2, c2, d2, e2, f2] = m2;
    [
        a1 * a2 + c1 * b2,
        b1 * a2 + d1 * b2,
        a1 * c2 + c1 * d2,
        b1 * c2 + d1 * d2,
        a1 * e2 + c1 * f2 + e1,
        b1 * e2 + d1 * f2 + f1,
    ]
}

pub fn to_cg(m: Matrix) -> CGAffineTransform { CGAffineTransform { a: m[0], b: m[1], c: m[2], d: m[3], tx: m[4], ty: m[5] } }

pub fn invert(m: Matrix) -> Option<Matrix> {
    let det = m[0] * m[3] - m[1] * m[2];
    if det.abs() < 1e-12 || !det.is_finite() { return None; }
    let [a, b, c, d, e, f] = m;
    Some([d / det, -b / det, -c / det, a / det, (c * f - d * e) / det, (b * e - a * f) / det])
}

pub fn parse(text: &str) -> Result<Matrix, String> {
    let mut total = IDENTITY;
    let mut rest = text.trim();
    while !rest.is_empty() {
        let open = rest.find('(').ok_or_else(|| format!("bad transform `{text}`"))?;
        let close = rest[open..].find(')').ok_or_else(|| format!("bad transform `{text}`"))? + open;
        let name = rest[..open].trim();
        let n = numbers(&rest[open + 1..close])?;
        let step = match (name, n.as_slice()) {
            ("translate", [x]) => [1.0, 0.0, 0.0, 1.0, *x, 0.0],
            ("translate", [x, y]) => [1.0, 0.0, 0.0, 1.0, *x, *y],
            ("scale", [s]) => [*s, 0.0, 0.0, *s, 0.0, 0.0],
            ("scale", [x, y]) => [*x, 0.0, 0.0, *y, 0.0, 0.0],
            ("matrix", [a, b, c, d, e, f]) => [*a, *b, *c, *d, *e, *f],
            ("rotate", [deg]) => rotation(*deg, 0.0, 0.0),
            ("rotate", [deg, x, y]) => rotation(*deg, *x, *y),
            ("skewX", [deg]) => [1.0, 0.0, deg.to_radians().tan(), 1.0, 0.0, 0.0],
            ("skewY", [deg]) => [1.0, deg.to_radians().tan(), 0.0, 1.0, 0.0, 0.0],
            _ => return Err(format!("unsupported transform `{name}` with {} numbers", n.len())),
        };
        total = multiply(total, step);
        rest = rest[close + 1..].trim_start_matches([' ', ',', '\n', '\t']);
    }
    Ok(total)
}

fn rotation(deg: f64, cx: f64, cy: f64) -> Matrix {
    let (s, c) = deg.to_radians().sin_cos();
    [c, s, -s, c, cx - c * cx + s * cy, cy - s * cx - c * cy]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn apply(m: Matrix, x: f64, y: f64) -> (f64, f64) { (m[0] * x + m[2] * y + m[4], m[1] * x + m[3] * y + m[5]) }

    #[test]
    fn the_emblem_transform_maps_its_center_to_the_chest() {
        let m = parse("translate(61.57 115.46) scale(.13725 .11732) translate(-127 -119.5)").unwrap();
        let (x, y) = apply(m, 127.0, 119.5);
        assert!((x - 61.57).abs() < 1e-9 && (y - 115.46).abs() < 1e-9);
        let flip = parse("translate(254 0) scale(-1 1)").unwrap();
        assert_eq!(apply(flip, 100.0, 5.0), (154.0, 5.0));
    }

    #[test]
    fn inverse_undoes_the_matrix_and_bad_text_fails() {
        let m = parse("translate(3 4) scale(2)").unwrap();
        let (x, y) = apply(multiply(invert(m).unwrap(), m), 7.0, 9.0);
        assert!((x - 7.0).abs() < 1e-9 && (y - 9.0).abs() < 1e-9);
        assert!(parse("wobble(1)").is_err() && parse("translate(1").is_err() && parse("scale(a)").is_err());
    }
}
