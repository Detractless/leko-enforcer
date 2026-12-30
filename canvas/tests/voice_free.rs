//! The blocker, the shared core and the canvas window stand without the voice program, and the old
//! programs are still in the project.

use std::path::{Path, PathBuf};

fn project() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap().to_path_buf()
}

fn rust_files(folder: &Path, found: &mut Vec<PathBuf>) {
    for path in std::fs::read_dir(folder).unwrap().flatten().map(|entry| entry.path()) {
        if path.is_dir() {
            rust_files(&path, found);
        } else if path.extension().is_some_and(|ending| ending == "rs") {
            found.push(path);
        }
    }
}

#[test]
fn core_cli_and_canvas_never_reach_into_the_voice_folder() {
    for name in ["core", "cli", "canvas"] {
        let folder = project().join(name);
        let mut files = vec![folder.join("Cargo.toml")];
        rust_files(&folder.join("src"), &mut files);
        assert!(files.len() > 5, "{name} was not read");
        for file in files {
            let text = std::fs::read_to_string(&file).unwrap();
            for link in ["voice_rs", "leko_voice", "leko-voice = "] {
                assert!(!text.contains(link), "{} still uses {link}", file.display());
            }
        }
    }
}

/// The crates these three pull in, all the way down, hold no voice crate either.
#[test]
fn no_crate_below_them_is_the_voice_crate() {
    let mut waiting = vec![project().join("core"), project().join("cli"), project().join("canvas")];
    let mut seen = Vec::new();
    while let Some(folder) = waiting.pop() {
        let folder = folder.canonicalize().unwrap();
        if seen.contains(&folder) {
            continue;
        }
        let text = std::fs::read_to_string(folder.join("Cargo.toml")).unwrap();
        let links = text.split("path = \"").skip(1).filter_map(|rest| rest.split('"').next());
        waiting.extend(links.map(|link| folder.join(link)).filter(|path| path.join("Cargo.toml").is_file()));
        seen.push(folder);
    }
    assert!(seen.len() >= 5, "the crates were not followed: {seen:?}");
    assert!(!seen.contains(&project().join("voice_rs").canonicalize().unwrap()), "the voice crate is still needed");
}

#[test]
fn the_old_crates_are_still_in_the_workspace() {
    let manifest = std::fs::read_to_string(project().join("Cargo.toml")).unwrap();
    for (folder, name) in [("voice_rs", "leko-voice"), ("ui", "leko-pill"), ("canvas", "leko-canvas")] {
        assert!(manifest.contains(&format!("\"{folder}\"")), "{folder} left the project");
        let own = std::fs::read_to_string(project().join(folder).join("Cargo.toml")).unwrap();
        assert!(own.contains(&format!("name = \"{name}\"")), "{folder} is not {name}");
    }
}
