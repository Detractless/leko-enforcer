//! Drawn check of the pill at rest: through the probe's scene, the picture is a gray pill of
//! 75 by 30 points, upright, with no color in it, in the dark and the light theme.

use super::render_check::{draw, Scene};
use serde_json::json;

const PX: f64 = 2.0;

/// The picture's measures: the painted box (left, top, right, bottom in pixels), how many painted
/// pixels are not neutral gray, and whether the word's L stands the right way up.
struct Picture { bbox: (usize, usize, usize, usize), tinted: usize, upright: bool }

fn alpha(buf: &[u8], w: usize, x: usize, y: usize) -> u8 { buf[(y * w + x) * 4 + 3] }

fn measure_picture(buf: &[u8], w: usize, h: usize) -> Picture {
    let on = |x: usize, y: usize| alpha(buf, w, x, y) > 8;
    let xs: Vec<usize> = (0..w).filter(|&x| (0..h).any(|y| on(x, y))).collect();
    let ys: Vec<usize> = (0..h).filter(|&y| (0..w).any(|x| on(x, y))).collect();
    let bbox = (xs[0], ys[0], xs[xs.len() - 1] + 1, ys[ys.len() - 1] + 1);
    let tinted = buf.chunks_exact(4).filter(|p| p[3] != 0 && (p[0] != p[1] || p[1] != p[2])).count();
    // The fill is the level in the pill's middle-left; the word is whatever differs from it inside.
    let fill = buf[((h / 2) * w + 28) * 4] as i32;
    let ink: Vec<(usize, usize)> = (8..h - 8).flat_map(|y| (30..w - 30).map(move |x| (x, y)))
        .filter(|&(x, y)| (buf[(y * w + x) * 4] as i32 - fill).abs() > 12).collect();
    let upright = match (ink.iter().map(|p| p.0).min(), ink.iter().map(|p| p.1).min(), ink.iter().map(|p| p.1).max()) {
        (Some(x0), Some(top), Some(bottom)) => {
            // The L is the first letter: a stem with a foot at the bottom, so the bottom row of its
            // columns holds more ink than the top row.
            // The L's lowest rows are compared with its highest, a few rows each, so a letter's
            // overshoot below the baseline cannot stand in for the foot.
            let third = (bottom - top) / 3;
            let across = |from: usize, to: usize| ink.iter().filter(|p| p.1 >= from && p.1 <= to && p.0 < x0 + 10).count();
            across(bottom - third, bottom) > across(top, top + third)
        }
        _ => false,
    };
    Picture { bbox, tinted, upright }
}

fn sized(p: &Picture) -> bool {
    let (l, t, r, b) = p.bbox;
    ((r - l) as f64 - 75.0 * PX).abs() <= PX && ((b - t) as f64 - 30.0 * PX).abs() <= PX
}

fn good(p: &Picture) -> bool { sized(p) && p.tinted == 0 && p.upright }

/// The resting picture for `theme`: its bitmap, as the pill's own window paints it.
fn rest(theme: &str) -> (Vec<u8>, usize, usize) {
    let mut scene = Scene::new();
    let out = scene.play(&json!({ "t": 0.0, "theme": theme }));
    let win = &out["layout"]["window"];
    let n = |i: usize| win[i].as_f64().unwrap_or_else(|| panic!("{out}"));
    assert_eq!((n(2), n(3)), (75.0, 30.0), "the resting window covers the pill only");
    draw(&scene.root, n(2), n(3)).expect("a bitmap")
}

#[test]
fn the_resting_picture_is_a_gray_pill_of_seventy_five_by_thirty_in_dark_and_light() {
    let mut seen: Vec<Vec<u8>> = Vec::new();
    for theme in ["dark", "light"] {
        let (buf, w, h) = rest(theme);
        let shot = measure_picture(&buf, w, h);
        assert!(sized(&shot), "{theme}: the painted shape is 75 by 30 within 1 pt: {:?}", shot.bbox);
        assert_eq!(shot.tinted, 0, "{theme}: every pixel is neutral gray");
        assert!(shot.upright, "{theme}: the pill stands upright");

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
    println!("the resting picture is a gray pill of seventy five by thirty in dark and light: ok");
}
