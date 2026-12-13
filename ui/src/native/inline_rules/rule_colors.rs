//! Colors of the inline Rule Form and Rules Table. Every one is a gray level plus alpha, so
//! red, green and blue are always equal in both palettes.

use crate::native::palette::{Gray, Palette};

/// Pending values show at this share of the muted ink.
pub const PENDING_OPACITY: f64 = 0.62;

fn is_dark(p: &Palette) -> bool { p.fill.level < 0.5 }

/// The recessed read-only box: #151515 on dark, #FAFAFA on light.
pub fn box_fill(p: &Palette) -> Gray {
    let level = if is_dark(p) { 0x15 } else { 0xFA };
    Gray { level: level as f64 / 255.0, alpha: 1.0 }
}

/// A field's label: full ink on the active step, muted otherwise.
pub fn label_ink(p: &Palette, active: bool) -> Gray { if active { p.ink } else { p.muted } }

/// The words of a box: ink for a chosen value, muted ink for Pending.
pub fn value_ink(p: &Palette, pending: bool) -> Gray { if pending { p.muted } else { p.ink } }

/// The layer opacity of a box's words: Pending shows at 0.62.
pub fn value_opacity(pending: bool) -> f32 { if pending { PENDING_OPACITY as f32 } else { 1.0 } }

/// The box outline: `listen_border` on the active step or under the pointer, else the plain border.
pub fn box_stroke(p: &Palette, lit: bool) -> Gray { if lit { p.listen_border } else { p.border } }

/// The selected table row.
pub fn row_fill(p: &Palette) -> Gray { p.hover }

/// Every color this module can hand out for `p`, for the monochrome check.
pub fn all(p: &Palette) -> Vec<Gray> {
    vec![box_fill(p), label_ink(p, true), label_ink(p, false), value_ink(p, true), value_ink(p, false), box_stroke(p, true), box_stroke(p, false), row_fill(p), p.bot_bubble, p.bot_border]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native::palette::{DARK, LIGHT};

    #[test]
    fn box_fill_is_151515_dark_and_fafafa_light() {
        assert_eq!((box_fill(&DARK).level * 255.0).round() as u8, 0x15);
        assert_eq!((box_fill(&LIGHT).level * 255.0).round() as u8, 0xFA);
        println!("box_fill_is_151515_dark_and_fafafa_light: ok");
    }

    #[test]
    fn pending_is_muted_at_062_in_both_palettes() {
        for p in [&DARK, &LIGHT] {
            assert_eq!(value_ink(p, true), p.muted);
            assert_eq!((value_opacity(true), value_opacity(false)), (0.62, 1.0));
            assert_eq!(value_ink(p, false), p.ink);
            assert_eq!(label_ink(p, true), p.ink);
            assert_eq!(label_ink(p, false), p.muted);
            assert_eq!(box_stroke(p, true), p.listen_border);
        }
        println!("pending_is_muted_at_062_in_both_palettes: ok");
    }

    #[test]
    fn every_color_is_a_single_gray() {
        // A Gray has one level, so red, green and blue match; its alpha stays in range.
        for p in [&DARK, &LIGHT] {
            for g in all(p) { assert!((0.0..=1.0).contains(&g.level) && (0.0..=1.0).contains(&g.alpha)); }
        }
        println!("every_color_is_a_single_gray: ok");
    }
}
