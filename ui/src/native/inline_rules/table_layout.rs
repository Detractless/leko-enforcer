//! Pure geometry and cell words of the Rules Table: a 540 wide table of five columns, a header
//! line and one fixed-height line per rule. Rects are relative to the table's top-left corner.

use crate::native::Rect;

pub const TABLE_W: f64 = 540.0;
pub const HEAD_H: f64 = 22.0;
pub const ROW_H: f64 = 26.0;
pub const CELL_PAD: f64 = 6.0;
pub const HEAD_PT: f64 = 10.5;
pub const HEAD_WEIGHT: f64 = 0.4;
pub const CELL_PT: f64 = 11.5;
/// Space above the table, under the reply bubble.
pub const TOP_MARGIN: f64 = 10.0;

pub const COLUMNS: [&str; 5] = ["Rule", "Target", "Schedule", "Modifier", "State"];
const WIDTHS: [f64; 5] = [138.0, 140.0, 140.0, 70.0, 52.0];

/// The header words, upper case as drawn.
pub fn headers() -> Vec<String> { COLUMNS.iter().map(|c| c.to_uppercase()).collect() }

/// The left edge of column `c`.
pub fn col_x(c: usize) -> f64 { WIDTHS[..c.min(5)].iter().sum() }

pub fn col_w(c: usize) -> f64 { WIDTHS.get(c).copied().unwrap_or(0.0) }

/// The text area of one cell of column `c` on a line starting at `y`.
pub fn cell_rect(c: usize, y: f64, h: f64) -> Rect { (col_x(c) + CELL_PAD, y, col_w(c) - 2.0 * CELL_PAD, h) }

/// The top of row `i` (the header sits above row 0).
pub fn row_y(i: usize) -> f64 { HEAD_H + i as f64 * ROW_H }

/// The whole row `i`, for hover and click.
pub fn row_rect(i: usize) -> Rect { (0.0, row_y(i), TABLE_W, ROW_H) }

/// The table's height for `n` rows.
pub fn table_h(n: usize) -> f64 { HEAD_H + n as f64 * ROW_H }

/// `rule-001` as `#001`; an id without the `rule-` start keeps its own text.
pub fn tag(id: &str) -> String { format!("#{}", id.strip_prefix("rule-").unwrap_or(id)) }

/// The first cell: `#001 YouTube`.
pub fn rule_cell(id: &str, name: &str) -> String { format!("{} {}", tag(id), name) }

/// The state word: Sealed beats On and Off.
pub fn state_word(enabled: bool, sealed: bool) -> &'static str {
    if sealed { "Sealed" } else if enabled { "On" } else { "Off" }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn columns_fill_540_and_state_is_last() {
        assert_eq!((0..5).map(col_w).sum::<f64>(), TABLE_W);
        assert_eq!(col_x(5), TABLE_W);
        assert_eq!(headers(), ["RULE", "TARGET", "SCHEDULE", "MODIFIER", "STATE"]);
        println!("columns_fill_540_and_state_is_last: ok");
    }

    #[test]
    fn rule_cell_reads_hash_number_then_name() {
        assert_eq!(rule_cell("rule-001", "YouTube"), "#001 YouTube");
        assert_eq!(tag("odd"), "#odd");
        println!("rule_cell_reads_hash_number_then_name: ok");
    }

    #[test]
    fn state_words_are_on_off_sealed() {
        assert_eq!((state_word(true, false), state_word(false, false), state_word(true, true)), ("On", "Off", "Sealed"));
        println!("state_words_are_on_off_sealed: ok");
    }

    #[test]
    fn rows_stack_under_the_header() {
        assert_eq!(row_rect(0).1, HEAD_H);
        assert_eq!(row_rect(2).1, HEAD_H + 2.0 * ROW_H);
        assert_eq!(table_h(0), HEAD_H);
        assert_eq!(table_h(3), row_y(3));
        println!("rows_stack_under_the_header: ok");
    }
}
