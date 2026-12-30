//! Opens the Leko window. `--dev` shows the page files as they are on disk and reloads on every
//! save, with a practice folder in place of the real rules. `--check` tests the window and ends.

use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Duration;

use leko_canvas::window::page_files::PageSource;
use leko_core::store::atomic::lock_within;
use leko_core::store::{default_pill_config_dir, rules_path_in};

const HELP: &str = "leko-canvas [--dev | --check]

  (no option)  Open the Leko window.
  --dev        Reload the page on every saved HTML, CSS or JS file. Uses a practice folder, so no real rule changes.
  --check      Open the window unseen, use every button, print the result and end.";

fn home() -> PathBuf {
    std::env::var_os("HOME").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("."))
}

/// True when both folders lead to the same rules file, however they are spelled.
fn same_rules(one: &Path, other: &Path) -> bool {
    let place = |folder: &Path| {
        let rules = rules_path_in(folder);
        let parent = rules.parent().and_then(|parent| parent.canonicalize().ok());
        rules.canonicalize().ok().or_else(|| Some(parent?.join(rules.file_name()?))).unwrap_or(rules)
    };
    place(one) == place(other)
}

fn run(option: Option<&str>) -> Result<(), String> {
    let project = Path::new(env!("CARGO_MANIFEST_DIR"));
    let (dev, check) = (option == Some("--dev"), option == Some("--check"));
    let folder = if check {
        std::env::temp_dir().join(format!("leko-canvas-check-{}", std::process::id()))
    } else if dev && std::env::var_os("LEKO_PILL_CONFIG_DIR").is_none() {
        project.with_file_name("target").join("canvas-practice")
    } else {
        default_pill_config_dir()
    };
    std::fs::create_dir_all(&folder).map_err(|error| format!("Leko can’t use its folder {}: {error}", folder.display()))?;
    let practice = !same_rules(&folder, &home().join("Library/Application Support/Leko"));
    if dev && !practice {
        return Err("--dev never works on the real rules. Leave out LEKO_PILL_CONFIG_DIR or point it to another folder.".to_string());
    }
    // Two windows on one canvas would save over each other.
    let _only_window = lock_within(&folder.join("canvas-window"), Duration::from_millis(200))
        .map_err(|_| "The Leko window is already open.".to_string())?;
    let page = if dev { PageSource::Folder(project.join("ui")) } else { PageSource::BuiltIn };
    let downloads = if check { folder.clone() } else { home().join("Downloads") };
    show(folder, practice, downloads, page, check)
}

#[cfg(target_os = "macos")]
fn show(folder: PathBuf, practice: bool, downloads: PathBuf, page: PageSource, check: bool) -> Result<(), String> {
    use leko_canvas::window::open_window::{open, Options};
    open(Options { folder, practice, downloads, page, check })
}

#[cfg(not(target_os = "macos"))]
fn show(_: PathBuf, _: bool, _: PathBuf, _: PageSource, _: bool) -> Result<(), String> {
    Err("The Leko window needs a Mac.".to_string())
}

fn main() -> ExitCode {
    let options: Vec<String> = std::env::args().skip(1).collect();
    let option = match options.as_slice() {
        [] => None,
        [one] if one == "--dev" || one == "--check" => Some(one.as_str()),
        [one] if one == "--help" || one == "-h" => {
            println!("{HELP}");
            return ExitCode::SUCCESS;
        }
        _ => {
            eprintln!("{HELP}");
            return ExitCode::from(2);
        }
    };
    match run(option) {
        Ok(()) => ExitCode::SUCCESS,
        Err(why) => {
            eprintln!("{why}");
            ExitCode::FAILURE
        }
    }
}
