//! Drawn check of the pill at rest: through the probe's scene, the picture is a gray box of
//! 55 by 55 points with the closed eye upright on it and no color in it, in the dark and the
//! light theme.

use super::render_check::{draw, Scene};
use serde_json::json;

const PX: f64 = 2.0;

/// The picture's measures: the painted box (left, top, right, bottom in pixels), how many painted
/// pixels are not neutral gray, and whether the eye is the right way up.
struct Picture { bbox: (usize, usize, usize, usize), tinted: usize, upright: bool }

fn alpha(buf: &[u8], w: usize, x: usize, y: usize) -> u8 { buf[(y * w + x) * 4 + 3] }

fn measure_picture(buf: &[u8], w: usize, h: usize) -> Picture {
    let on = |x: usize, y: usize| alpha(buf, w, x, y) > 8;
    let xs: Vec<usize> = (0..w).filter(|&x| (0..h).any(|y| on(x, y))).collect();
    let ys: Vec<usize> = (0..h).filter(|&y| (0..w).any(|x| on(x, y))).collect();
    let bbox = (xs[0], ys[0], xs[xs.len() - 1] + 1, ys[ys.len() - 1] + 1);
    let tinted = buf.chunks_exact(4).filter(|p| p[3] != 0 && (p[0] != p[1] || p[1] != p[2])).count();
    // The fill is the level just inside the left edge; the eye is whatever differs from it inside.
    let fill = buf[((h / 2) * w + 5) * 4] as i32;
    // The four corner squares of 16 pt are left out, where the soft corner cuts the fill away
    // and the four slashes are: they look the same upside down.
    let corner = |x: usize, y: usize| (x < 32 || x >= w - 32) && (y < 32 || y >= h - 32);
    let ink: Vec<(usize, usize)> = (4..h - 4).flat_map(|y| (4..w - 4).map(move |x| (x, y)))
        .filter(|&(x, y)| !corner(x, y) && (buf[(y * w + x) * 4] as i32 - fill).abs() > 12).collect();
    // The lid's fold arches over the eye as one long line and only the tips of three lashes
    // reach its foot, so the top quarter of the eye's rows holds a good deal more ink than the
    // bottom quarter (measured: 126 pixels against 80).
    let upright = match (ink.iter().map(|p| p.1).min(), ink.iter().map(|p| p.1).max()) {
        (Some(top), Some(bottom)) => {
            let quarter = (bottom - top) / 4;
            let rows = |from: usize, to: usize| ink.iter().filter(|p| p.1 >= from && p.1 <= to).count();
            rows(top, top + quarter) * 4 > rows(bottom - quarter, bottom) * 5
        }
        _ => false,
    };
    Picture { bbox, tinted, upright }
}

fn sized(p: &Picture) -> bool {
    let (l, t, r, b) = p.bbox;
    ((r - l) as f64 - 55.0 * PX).abs() <= PX && ((b - t) as f64 - 55.0 * PX).abs() <= PX
}

fn good(p: &Picture) -> bool { sized(p) && p.tinted == 0 && p.upright }

/// The resting picture for `theme`: its bitmap, as the pill's own window paints it.
fn rest(theme: &str) -> (Vec<u8>, usize, usize) {
    let mut scene = Scene::new();
    let out = scene.play(&json!({ "t": 0.0, "theme": theme }));
    let win = &out["layout"]["window"];
    let n = |i: usize| win[i].as_f64().unwrap_or_else(|| panic!("{out}"));
    assert_eq!((n(2), n(3)), (55.0, 55.0), "the resting window covers the pill only");
    draw(&scene.root, n(2), n(3)).expect("a bitmap")
}

#[test]
fn the_resting_picture_is_a_gray_box_of_fifty_five_with_the_eye_upright_in_dark_and_light() {
    let mut seen: Vec<Vec<u8>> = Vec::new();
    for theme in ["dark", "light"] {
        let (buf, w, h) = rest(theme);
        let shot = measure_picture(&buf, w, h);
        assert!(sized(&shot), "{theme}: the painted shape is 55 by 55 within 1 pt: {:?}", shot.bbox);
        assert_eq!(shot.tinted, 0, "{theme}: every pixel is neutral gray");
        assert!(shot.upright, "{theme}: the eye is upright, lashes down");

        // The check has teeth: it fails on a colored pixel, a wrong size and an upside-down shape.
        let mut colored = buf.clone();
        let mid = ((h / 2) * w + 20) * 4;
        colored[mid] = colored[mid].saturating_add(40);
        assert!(!good(&measure_picture(&colored, w, h)), "{theme}: a colored pixel is refused");
        let mut flipped = Vec::with_capacity(buf.len());
        for row in buf.chunks_exact(w * 4).rev() { flipped.extend_from_slice(row); }
        assert!(!good(&measure_picture(&flipped, w, h)), "{theme}: an upside-down shape is refused");
        let (mut bigger, bw) = (Vec::new(), w + 8);
        for row in buf.chunks_exact(w * 4) { bigger.extend_from_slice(row); bigger.extend_from_slice(&[0x80, 0x80, 0x80, 0xFF].repeat(8)); }
        assert!(!good(&measure_picture(&bigger, bw, h)), "{theme}: a wrong size is refused");
        seen.push(buf);
    }
    assert_ne!(seen[0], seen[1], "light differs from dark");
    println!("the resting picture is a gray box of fifty five with the eye upright in dark and light: ok");
}
