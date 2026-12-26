//! The facts of a Hugging Face model shown side by side: each is a cell with the value above a small
//! grey label, and up to four cells share one row of the page. A fact with no value is never a cell,
//! so the others spread over the whole row. Pure numbers and words; the drawing is in `option_layers`.

use super::super::model_rows::fit_name;
use super::info_lines::Fact;

/// The most cells in one row.
pub const PER_ROW: usize = 4;

/// The labels that are shown as cells, in the order they come.
pub const CELL_LABELS: [&str; 6] = ["State", "Size", "Upload date", "License", "Leko", "Messages go to"];

/// The label of the one grey line under the title: the maker and where the model runs.
pub const BY_LINE: &str = "Made by";

/// True when a fact with this label is a cell.
pub fn is_cell(label: &str) -> bool { CELL_LABELS.contains(&label) }

/// How many cells, from fact `at`, make one row: the run of cells that follow, at most `PER_ROW`.
pub fn run_len(facts: &[Fact], at: usize) -> usize {
    facts.iter().skip(at).take_while(|f| is_cell(&f.0)).take(PER_ROW).count()
}

/// The left edge and the width of each of `n` cells that share a row `room` wide, the same for all.
pub fn spread(n: usize, room: f64) -> Vec<(f64, f64)> {
    if n == 0 { return Vec::new(); }
    let w = (room / n as f64).floor();
    (0..n).map(|i| (i as f64 * w, w)).collect()
}

/// A value cut with three dots when it is wider than `room`.
pub fn shown(value: &str, room: f64) -> String { fit_name(value, room) }

#[cfg(test)]
mod tests {
    use super::*;

    fn fact(l: &str, v: &str) -> Fact { (l.to_string(), v.to_string()) }

    #[test]
    fn cells_share_the_row_in_equal_parts_and_a_fifth_starts_the_next_row() {
        let facts = vec![fact("", "words"), fact("State", "Ready"), fact("Size", "2.5 GB"), fact("Upload date", "May 5, 2025"), fact("License", "MIT"), fact("Leko", "Tested with Leko")];
        assert_eq!((run_len(&facts, 0), run_len(&facts, 1), run_len(&facts, 5)), (0, 4, 1));
        assert_eq!(spread(4, 400.0), [(0.0, 100.0), (100.0, 100.0), (200.0, 100.0), (300.0, 100.0)]);
        assert_eq!(spread(3, 400.0).last(), Some(&(266.0, 133.0)), "three share the row, whole points");
        assert!(spread(0, 400.0).is_empty());
        assert!(shown("A very long license name that cannot fit", 60.0).ends_with("..."));
    }
}
