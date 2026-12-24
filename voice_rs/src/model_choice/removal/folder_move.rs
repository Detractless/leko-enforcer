//! Which folder a remove may move, and the move itself. Only the folder with the catalog's own name
//! for the model, directly inside the models folder, is ever handed to the Trash step. The Trash
//! step is a value passed in: the real one lives in `platform/macos/`, tests pass a stand-in.

use std::path::{Component, Path, PathBuf};

use leko_core::model_catalog::Catalog;

/// The one Trash step: moves a folder to the Trash and says why when it cannot.
pub type TrashStep<'a> = &'a dyn Fn(&Path) -> Result<(), String>;

/// True for an id that could be a model id at all: not empty, no slash, no two dots.
pub fn plain_id(id: &str) -> bool {
    !id.is_empty() && !id.contains(['/', '\\', '\0']) && !id.contains("..")
}

/// The folder of a listed model: the catalog's folder name must be one plain name, so the result is
/// always directly inside `models_dir`. None for an odd id, an unknown id or an odd folder name.
pub fn folder_of(catalog: &Catalog, models_dir: &Path, id: &str) -> Option<PathBuf> {
    if !plain_id(id) {
        return None;
    }
    let folder = &catalog.get(id)?.folder;
    let mut parts = Path::new(folder).components();
    match (parts.next(), parts.next()) {
        (Some(Component::Normal(name)), None) if name == folder.as_str() => Some(models_dir.join(name)),
        _ => None,
    }
}

/// Moves `folder` through the Trash step. A folder that is not there needs no move. The error is
/// one plain line.
pub fn move_folder(folder: &Path, trash: TrashStep) -> Result<(), String> {
    if !folder.exists() {
        return Ok(());
    }
    trash(folder).map_err(|why| format!("[leko-voice] model: {} was not moved to the Trash ({why}), it stays on the list", folder.display()))
}
