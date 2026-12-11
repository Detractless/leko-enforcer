//! The file picker behind an `upload` option: only `.txt` and `.csv` files, one file, and a
//! cancel returns nothing. The debug pill (`LEKO_PILL_DEBUG=1`) skips the real picker and reads
//! `LEKO_PILL_TEST_OPEN_PATH` instead: an empty or missing value means cancel.

use objc2::rc::Retained;
use objc2::runtime::{AnyObject, Bool};
use objc2::{class, msg_send};
use objc2_foundation::{NSArray, NSString};
use std::path::{Path, PathBuf};

/// Extensions the picker offers.
pub const ALLOWED: [&str; 2] = ["txt", "csv"];

/// True for a `.txt` or `.csv` file name, in any letter case.
pub fn allowed(path: &Path) -> bool {
    path.extension().and_then(|e| e.to_str()).is_some_and(|e| ALLOWED.iter().any(|a| a.eq_ignore_ascii_case(e)))
}

/// Asks for one list file. None on cancel or when the file is not a `.txt` or `.csv`.
pub fn pick_file() -> Option<PathBuf> {
    if std::env::var("LEKO_PILL_DEBUG").as_deref() == Ok("1") {
        let chosen = std::env::var_os("LEKO_PILL_TEST_OPEN_PATH").map(PathBuf::from).filter(|f| !f.as_os_str().is_empty());
        return chosen.filter(|f| allowed(f));
    }
    let path = unsafe { run_open_panel() }?;
    allowed(&path).then_some(path)
}

unsafe fn run_open_panel() -> Option<PathBuf> {
    let panel: Retained<AnyObject> = msg_send![class!(NSOpenPanel), openPanel];
    let kinds: Vec<Retained<NSString>> = ALLOWED.iter().map(|e| NSString::from_str(e)).collect();
    let _: () = msg_send![&*panel, setAllowedFileTypes: &*NSArray::from_retained_slice(&kinds)];
    let _: () = msg_send![&*panel, setCanChooseDirectories: Bool::NO];
    let _: () = msg_send![&*panel, setAllowsMultipleSelection: Bool::NO];
    let answer: isize = msg_send![&*panel, runModal];
    if answer != 1 { return None; }
    let url: Option<Retained<AnyObject>> = msg_send![&*panel, URL];
    let path: Option<Retained<NSString>> = msg_send![&*url?, path];
    path.map(|s| PathBuf::from(s.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_txt_and_csv_files_are_allowed() {
        for ok in ["/a/sites.txt", "/a/Apps.CSV", "b.csv"] { assert!(allowed(Path::new(ok)), "{ok}"); }
        for no in ["/a/sites.pdf", "/a/sites", "/a/.txt.bak", "/a/txt"] { assert!(!allowed(Path::new(no)), "{no}"); }
    }
}
