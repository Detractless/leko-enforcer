//! Thumbs up and down under each finished reply. `reply_ratings` holds the toggle rule,
//! the reply ids and the saved line; `thumb_row` draws the row and finds the thumb a click hits;
//! `reply_notes` holds the note a thumb click asks for.

pub mod reply_notes;
pub mod reply_ratings;
pub mod thumb_row;

/// The end of the layout test of each piece here: at most 8 code files in each of `dirs` (folders
/// under the pill's `src/native`), and Cargo.lock as it was last saved, so no new crate.
#[cfg(test)]
fn folders_and_lock_keep_the_rules(dirs: &[&str]) {
    let ui = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    for dir in dirs {
        let code = std::fs::read_dir(ui.join("src/native").join(dir)).unwrap().filter_map(Result::ok)
            .filter(|e| e.path().extension().is_some_and(|x| x == "rs") && e.file_name() != "mod.rs").count();
        assert!(code <= 8, "{dir} holds {code} code files");
    }
    let repo = ui.parent().unwrap();
    let git = |args: &[&str]| {
        let out = std::process::Command::new("git").args(args).current_dir(repo).output().expect("git runs");
        assert!(out.status.success(), "git {args:?} failed");
        out.stdout
    };
    assert_eq!(std::fs::read(repo.join("Cargo.lock")).unwrap(), git(&["show", "HEAD:Cargo.lock"]), "no new crate");
}
