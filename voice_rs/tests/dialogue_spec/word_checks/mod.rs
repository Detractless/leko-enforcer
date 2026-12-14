//! Checks on the default words: old sentences by key, sentence length, known slots, and the
//! layout rules of the changed files. Each part lives in its own file.

use std::path::PathBuf;

mod approved_sentences;
mod layout_rules;
mod reply_text;

pub use approved_sentences::old_sentence_problems;
pub use layout_rules::layout_problems;
pub use reply_text::{reply_problems, reworded_source};

pub fn crate_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

pub fn workspace() -> PathBuf {
    crate_root().parent().unwrap().to_path_buf()
}
