//! Pure geometry of the Rule Form: a 540 wide view with 14 px side and 12 px top padding, two
//! columns by three rows (14 px between columns, 10 px between rows), and in each cell an 11 pt
//! label over a 30 px read-only box. Rects are relative to the view's top-left corner.

use crate::native::Rect;

pub const VIEW_W: f64 = 540.0;
pub const PAD_X: f64 = 14.0;
pub const PAD_Y: f64 = 12.0;
pub const COL_GAP: f64 = 14.0;
pub const ROW_GAP: f64 = 10.0;
pub const LABEL_H: f64 = 14.0;
pub const LABEL_GAP: f64 = 4.0;
pub const BOX_H: f64 = 30.0;
pub const CORNER: f64 = 12.0;
pub const BOX_CORNER: f64 = 8.0;
pub const COLS: usize = 2;
pub const ROWS: usize = 3;
/// Space above the view, under the reply bubble.
pub const TOP_MARGIN: f64 = 10.0;

/// The grid order of the field keys: row 1 Rule Name and Target, row 2 Schedule and Penalty,
/// row 3 Seal and Pass.
pub const GRID: [&str; 6] = ["name", "target", "schedule", "penalty", "seal", "pass"];

/// Which grid slot a field key sits in.
pub fn slot_of(key: &str) -> Option<usize> { GRID.iter().position(|k| *k == key) }

fn col_w() -> f64 { (VIEW_W - 2.0 * PAD_X - COL_GAP) / COLS as f64 }

fn cell_h() -> f64 { LABEL_H + LABEL_GAP + BOX_H }

/// The whole view's height.
pub fn view_h() -> f64 { 2.0 * PAD_Y + ROWS as f64 * cell_h() + (ROWS as f64 - 1.0) * ROW_GAP }

/// The cell of grid `slot` (label plus box).
pub fn cell(slot: usize) -> Rect {
    let (col, row) = ((slot % COLS) as f64, (slot / COLS) as f64);
    (PAD_X + col * (col_w() + COL_GAP), PAD_Y + row * (cell_h() + ROW_GAP), col_w(), cell_h())
}

/// The label line of `slot`.
pub fn label_rect(slot: usize) -> Rect {
    let (x, y, w, _) = cell(slot);
    (x, y, w, LABEL_H)
}

/// The read-only box of `slot`.
pub fn box_rect(slot: usize) -> Rect {
    let (x, y, w, _) = cell(slot);
    (x, y + LABEL_H + LABEL_GAP, w, BOX_H)
}

/// The box of `slot` placed at the view's top-left `(vx, vy)`.
pub fn box_at(slot: usize, (vx, vy): (f64, f64)) -> Rect {
    let (x, y, w, h) = box_rect(slot);
    (x + vx, y + vy, w, h)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_grid_is_two_columns_by_three_rows_with_the_stated_gaps() {
        let (a, b, c) = (cell(0), cell(1), cell(2));
        assert_eq!(a.0, 14.0);
        assert_eq!(b.0 - (a.0 + a.2), 14.0, "column gap");
        assert_eq!(c.1 - (a.1 + a.3), 10.0, "row gap");
        assert_eq!(c.0, a.0);
        assert_eq!(cell(5).1, cell(4).1);
        assert_eq!(cell(4).1 - (cell(2).1 + cell(2).3), 10.0);
        assert_eq!(b.0 + b.2 + 14.0, VIEW_W, "right padding");
        assert_eq!(a.1, 12.0, "top padding");
        assert_eq!(view_h(), cell(5).1 + cell(5).3 + 12.0, "bottom padding");
        println!("the_grid_is_two_columns_by_three_rows_with_the_stated_gaps: ok");
    }

    #[test]
    fn boxes_are_30_tall_under_an_11_pt_label() {
        for slot in 0..6 {
            let (l, b) = (label_rect(slot), box_rect(slot));
            assert_eq!(b.3, 30.0);
            assert!(b.1 >= l.1 + l.3, "the label sits above the box");
            assert_eq!(l.0, b.0);
        }
        println!("boxes_are_30_tall_under_an_11_pt_label: ok");
    }

    #[test]
    fn fields_fill_the_grid_in_the_stated_order() {
        let names: Vec<usize> = ["name", "target", "schedule", "penalty", "seal", "pass"].iter().map(|k| slot_of(k).unwrap()).collect();
        assert_eq!(names, [0, 1, 2, 3, 4, 5]);
        assert_eq!(slot_of("bogus"), None);
        println!("fields_fill_the_grid_in_the_stated_order: ok");
    }
}
