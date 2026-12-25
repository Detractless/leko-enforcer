//! Stroke point tables for the card icons, drawn in a 24 unit box and scaled to the icon rect.
//! Each icon is a few polylines stroked in one gray; no fills and no color.

use super::shell_layout::{IconKind, R};

type Run = Vec<(f64, f64)>;

fn circle(cx: f64, cy: f64, r: f64) -> Run {
    (0..=20).map(|i| { let a = i as f64 / 20.0 * std::f64::consts::TAU; (cx + r * a.cos(), cy + r * a.sin()) }).collect()
}

/// The polylines of `kind` in a 24 by 24 box.
pub fn runs(kind: IconKind) -> Vec<Run> {
    match kind {
        IconKind::Check => vec![vec![(5.0, 12.5), (10.0, 17.5), (19.0, 7.0)]],
        IconKind::X => vec![vec![(6.0, 6.0), (18.0, 18.0)], vec![(18.0, 6.0), (6.0, 18.0)]],
        IconKind::Trash => vec![vec![(4.0, 7.0), (20.0, 7.0)], vec![(9.0, 7.0), (9.0, 4.0), (15.0, 4.0), (15.0, 7.0)], vec![(6.0, 7.0), (7.0, 20.0), (17.0, 20.0), (18.0, 7.0)], vec![(10.0, 11.0), (10.0, 16.0)], vec![(14.0, 11.0), (14.0, 16.0)]],
        IconKind::Pencil => vec![vec![(4.0, 20.0), (5.0, 15.0), (16.0, 4.0), (20.0, 8.0), (9.0, 19.0), (4.0, 20.0)], vec![(14.0, 6.0), (18.0, 10.0)]],
        IconKind::Padlock => vec![vec![(5.0, 11.0), (19.0, 11.0), (19.0, 21.0), (5.0, 21.0), (5.0, 11.0)], vec![(8.0, 11.0), (8.0, 7.0), (10.0, 4.0), (14.0, 4.0), (16.0, 7.0), (16.0, 11.0)]],
        IconKind::Search => vec![circle(10.5, 10.5, 6.5), vec![(15.5, 15.5), (21.0, 21.0)]],
        IconKind::Apps => vec![vec![(4.0, 4.0), (10.0, 4.0), (10.0, 10.0), (4.0, 10.0), (4.0, 4.0)], vec![(14.0, 4.0), (20.0, 4.0), (20.0, 10.0), (14.0, 10.0), (14.0, 4.0)], vec![(4.0, 14.0), (10.0, 14.0), (10.0, 20.0), (4.0, 20.0), (4.0, 14.0)], vec![(14.0, 14.0), (20.0, 14.0), (20.0, 20.0), (14.0, 20.0), (14.0, 14.0)]],
        IconKind::Caret => vec![vec![(12.0, 3.0), (12.0, 21.0)]],
        IconKind::List => vec![vec![(4.0, 6.0), (20.0, 6.0)], vec![(4.0, 12.0), (20.0, 12.0)], vec![(4.0, 18.0), (20.0, 18.0)]],
        IconKind::Plus => vec![vec![(12.0, 5.0), (12.0, 19.0)], vec![(5.0, 12.0), (19.0, 12.0)]],
        IconKind::Back => vec![vec![(15.0, 5.0), (8.0, 12.0), (15.0, 19.0)]],
        IconKind::Forward => vec![vec![(9.0, 5.0), (16.0, 12.0), (9.0, 19.0)]],
        IconKind::Chart => vec![vec![(4.0, 4.0), (4.0, 20.0), (20.0, 20.0)], vec![(8.0, 16.0), (8.0, 12.0)], vec![(12.0, 16.0), (12.0, 7.0)], vec![(16.0, 16.0), (16.0, 10.0)]],
    }
}

/// The runs of `kind` scaled and moved into `r`.
pub fn placed(kind: IconKind, r: R) -> Vec<Run> {
    let (sx, sy) = (r.2 / 24.0, r.3 / 24.0);
    runs(kind).into_iter().map(|run| run.into_iter().map(|(x, y)| (r.0 + x * sx, r.1 + y * sy)).collect()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_icon_stays_inside_its_box() {
        for kind in [IconKind::Check, IconKind::Trash, IconKind::Pencil, IconKind::Padlock, IconKind::X, IconKind::Search, IconKind::Apps, IconKind::Caret, IconKind::List, IconKind::Plus, IconKind::Chart, IconKind::Back, IconKind::Forward] {
            for run in placed(kind, (10.0, 20.0, 12.0, 12.0)) {
                assert!(run.iter().all(|&(x, y)| (10.0..=22.0).contains(&x) && (20.0..=32.0).contains(&y)), "{kind:?}");
            }
        }
    }
}
