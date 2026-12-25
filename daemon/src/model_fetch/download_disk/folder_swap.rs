//! The model folder: what is already there, the engine check, and the final rename. A folder
//! that is in the way and broken is moved aside with a date and time, never removed.

use std::path::{Path, PathBuf};

use leko_glide::ExecutionProvider;

use super::progress_lines::Fail;

#[derive(Debug, PartialEq, Eq)]
pub enum Existing {
    Missing,
    Empty,
    Good,
    Broken,
}

/// The same check the engine makes before it opens a model folder.
pub fn engine_accepts(dir: &Path) -> bool {
    // A folder of an added model file has its own check.
    if crate::added_model::gguf_folder::holds_model(dir) { return crate::added_model::gguf_folder::accepts(dir); }
    leko_glide::validate_model_dir_for(dir, None, true, ExecutionProvider::Cpu).is_ok()
}

pub fn classify(dir: &Path) -> Existing {
    if !dir.exists() { return Existing::Missing; }
    if dir.is_dir() && std::fs::read_dir(dir).map(|mut r| r.next().is_none()).unwrap_or(false) { return Existing::Empty; }
    if engine_accepts(dir) { Existing::Good } else { Existing::Broken }
}

/// The side folder next to the final one.
pub fn partial_of(models: &Path, folder: &str) -> PathBuf { models.join(format!("{folder}.partial")) }

fn move_aside(dir: &Path) -> Result<(), Fail> {
    let stamp = chrono::Local::now().format("%Y%m%d-%H%M%S");
    let name = dir.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
    let mut target = dir.with_file_name(format!("{name}.broken-{stamp}"));
    let mut n = 1;
    while target.exists() { target = dir.with_file_name(format!("{name}.broken-{stamp}-{n}")); n += 1; }
    std::fs::rename(dir, &target).map_err(|e| Fail::Check(format!("cannot move the broken folder aside: {e}")))
}

/// Checks the finished side folder with the engine check and puts it in place.
pub fn publish(partial: &Path, final_dir: &Path) -> Result<(), Fail> {
    if !engine_accepts(partial) { return Err(Fail::Check("the model folder did not pass the engine check".to_string())); }
    match classify(final_dir) {
        Existing::Missing => {}
        Existing::Empty => { let _ = std::fs::remove_dir(final_dir); }
        Existing::Good | Existing::Broken => move_aside(final_dir)?,
    }
    std::fs::rename(partial, final_dir).map_err(|e| Fail::Check(format!("cannot put the model folder in place: {e}")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_missing_or_empty_folder_is_told_from_a_broken_one() {
        let tmp = tempfile::tempdir().unwrap();
        assert_eq!(classify(&tmp.path().join("none")), Existing::Missing);
        assert_eq!(classify(tmp.path()), Existing::Empty);
        std::fs::write(tmp.path().join("x"), "x").unwrap();
        assert_eq!(classify(tmp.path()), Existing::Broken);
    }
}
