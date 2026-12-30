//! Sees that a page file was saved, for `--dev`: a short look at the file times, no Rust build.

use std::path::PathBuf;
use std::time::Duration;

use super::page_files::{list, PageFile};

/// How often the folder is looked at. A save shows after two looks at most.
pub const LOOK_EVERY: Duration = Duration::from_millis(300);

pub struct Watch {
    root: PathBuf,
    shown: Vec<PageFile>,
    last: Vec<PageFile>,
}

impl Watch {
    pub fn new(root: PathBuf) -> Watch {
        let shown = list(&root);
        Watch { root, last: shown.clone(), shown }
    }

    /// Looks once. True when a page file changed since the page was last shown and the folder has
    /// been still since the last look, so a page is never loaded halfway through a save.
    pub fn look(&mut self) -> bool {
        let now = list(&self.root);
        let still = now == self.last;
        self.last = now;
        // An editor may empty or remove the file for a moment while it saves.
        let whole = !self.last.is_empty() && self.last.iter().all(|file| file.size > 0);
        if !still || !whole || self.last == self.shown {
            return false;
        }
        self.shown = self.last.clone();
        true
    }

    /// Looks again and again on its own thread until `changed` says the window is gone.
    pub fn run(mut self, changed: impl Fn() -> bool + Send + 'static) {
        std::thread::spawn(move || loop {
            std::thread::sleep(LOOK_EVERY);
            if self.look() && !changed() {
                break;
            }
        });
    }
}
