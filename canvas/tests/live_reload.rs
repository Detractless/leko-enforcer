//! `--dev` notices a saved page file by itself, with no Rust build.

use std::path::Path;
use std::sync::mpsc::channel;
use std::time::{Duration, Instant};

use leko_canvas::window::live_reload::Watch;
use leko_canvas::window::page_files::{PageSource, PAGE_ADDRESS};

fn page(root: &Path) {
    std::fs::create_dir(root.join("styles")).unwrap();
    std::fs::write(root.join("index.html"), "one").unwrap();
    std::fs::write(root.join("styles/look.css"), "one").unwrap();
    std::fs::write(root.join("notes.txt"), "one").unwrap();
}

#[test]
fn a_saved_page_file_is_noticed_and_other_files_are_not() {
    let dir = tempfile::tempdir().unwrap();
    page(dir.path());
    let (tell, told) = channel();
    Watch::new(dir.path().to_path_buf()).run(move || tell.send(()).is_ok());

    std::fs::write(dir.path().join("notes.txt"), "two and more").unwrap();
    std::fs::write(dir.path().join(".index.html.swp"), "editor").unwrap();
    assert!(told.recv_timeout(Duration::from_millis(1200)).is_err(), "a file that is not part of the page reloaded it");

    for (name, text) in [("styles/look.css", "two two"), ("index.html", "two two"), ("added.js", "two two")] {
        let saved = Instant::now();
        std::fs::write(dir.path().join(name), text).unwrap();
        told.recv_timeout(Duration::from_secs(2)).unwrap_or_else(|_| panic!("{name} was not noticed in 2 seconds"));
        assert!(saved.elapsed() < Duration::from_secs(2));
        // The next load reads the file as it is now.
        let bytes = PageSource::Folder(dir.path().to_path_buf()).bytes(name).unwrap();
        assert_eq!(bytes.as_ref(), text.as_bytes(), "{PAGE_ADDRESS}{name}");
    }
    assert!(told.recv_timeout(Duration::from_millis(900)).is_err(), "one save reloaded the page twice");
}

#[test]
fn a_half_saved_file_waits_until_it_is_whole() {
    let dir = tempfile::tempdir().unwrap();
    page(dir.path());
    let mut watch = Watch::new(dir.path().to_path_buf());
    std::fs::write(dir.path().join("index.html"), "").unwrap();
    assert!(!watch.look() && !watch.look() && !watch.look(), "an emptied file was loaded");
    std::fs::write(dir.path().join("index.html"), "whole again").unwrap();
    assert!(!watch.look(), "the page was loaded before the file was still");
    assert!(watch.look() && !watch.look());
}
