//! The facts of a Hugging Face model shown side by side: each is a cell with the value above a small
//! grey label, and up to four cells share one row of the page. A fact with no value is never a cell,
//! so the others spread over the whole row. Pure numbers and words; the drawing is in `option_layers`.

use super::super::model_rows::fit_name;
use crate::native::model_strip::strip_sizes::name_width;
use super::info_lines::Fact;

/// The most cells in one row.
pub const PER_ROW: usize = 4;

/// The labels that are shown as cells, in the order they come.
pub const CELL_LABELS: [&str; 8] = ["State", "Size", "Upload date", "License", "Leko", "Messages go to", "File", "Folder"];

/// The cell that has a row of its own, as wide as the page, and is cut at its start.
pub const FOLDER: &str = "Folder";

/// The label of the one grey line under the title: the maker and where the model runs.
pub const BY_LINE: &str = "Made by";

/// True when a fact with this label is a cell.
pub fn is_cell(label: &str) -> bool { CELL_LABELS.contains(&label) }

/// How many cells, from fact `at`, make one row: the run of cells that follow, at most `PER_ROW`.
/// "Folder" ends a run and, at the start of one, is the whole run.
pub fn run_len(facts: &[Fact], at: usize) -> usize {
    if facts.get(at).is_some_and(|f| f.0 == FOLDER) { return 1; }
    facts.iter().skip(at).take_while(|f| is_cell(&f.0) && f.0 != FOLDER).take(PER_ROW).count()
}

/// The left edge and the width of each of `n` cells that share a row `room` wide, the same for all.
pub fn spread(n: usize, room: f64) -> Vec<(f64, f64)> {
    if n == 0 { return Vec::new(); }
    let w = (room / n as f64).floor();
    (0..n).map(|i| (i as f64 * w, w)).collect()
}

/// A value cut with three dots when it is wider than `room`.
pub fn shown(value: &str, room: f64) -> String { fit_name(value, room) }

/// A value cut at its start, with the three dots first, when it is wider than `room`: the end of a
/// folder says the most.
pub fn shown_start(value: &str, room: f64) -> String {
    if name_width(value) <= room { return value.to_string(); }
    let chars: Vec<char> = value.chars().collect();
    (1..chars.len()).map(|n| format!("...{}", chars[n..].iter().collect::<String>().trim_start()))
        .find(|text| name_width(text) <= room).unwrap_or_else(|| "...".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native::settings_pages::one_model::fixtures::{file_row, one_page};
    use crate::native::settings_pages::page_rows::PageRow;
    use crate::native::settings_pages::one_model::info_lines::line_room;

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

    #[test]
    fn a_file_model_has_state_and_file_in_one_row_and_folder_in_a_row_of_its_own() {
        // The file is not there (made-up place): the saved file and folder still show.
        let c = one_page(file_row("/data/made-up/notes.gguf"));
        let facts = c.thread.menu.lists.fact_list();
        assert_eq!(facts, [fact("State", "Ready"), fact("File", "notes.gguf"), fact("Folder", "/data/made-up")]);
        assert_eq!((run_len(&facts, 0), run_len(&facts, 2)), (2, 1), "State and File share a row; Folder has its own");
        assert_eq!(run_len(&[fact("Folder", "/a"), fact("State", "Ready")], 0), 1, "a run that starts at Folder is one long");
        let rows = c.thread.menu.lists.page_rows();
        let cells: Vec<_> = rows.iter().filter(|r| matches!(r, PageRow::Facts(_) | PageRow::Quiet(_) | PageRow::Text(_))).cloned().collect();
        assert_eq!(cells, [PageRow::Facts(0), PageRow::Facts(2)], "two rows of cells and no old list row");
        assert_eq!(spread(1, line_room()), [(0.0, line_room().floor())], "Folder is as wide as the page");
    }

    #[test]
    fn a_long_file_name_ends_in_dots_and_a_long_folder_starts_with_dots() {
        let room = line_room().floor() - 8.0;
        let file = format!("{}.gguf", "a-very-long-file-name-".repeat(12));
        let cut = shown(&file, room / 2.0);
        assert!(cut.ends_with("...") && cut.starts_with("a-very") && name_width(&cut) <= room / 2.0, "{cut}");
        let folder = format!("/data/{}/last-folder", "made-up-folder/".repeat(30));
        let cut = shown_start(&folder, room);
        assert!(cut.starts_with("...") && cut.ends_with("/last-folder") && name_width(&cut) <= room, "{cut}");
        assert_eq!(shown_start("/short/one", room), "/short/one", "a short folder is shown whole");
        assert_eq!(shown_start("/x/y", 3.0), "...", "nothing runs past the edge even in no room");
    }
}
