//! Answers the web view's file requests from the page folder (`--dev`) or from the copy built into
//! the program. Only files on the page's own list are served, so no path can lead anywhere else.

use std::borrow::Cow;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

include!(concat!(env!("OUT_DIR"), "/page_list.rs"));

/// The address of the page. Nothing else may be opened in the window.
pub const PAGE_ADDRESS: &str = "leko://canvas/";
pub const START_STATE: &str = "start-state.js";

/// Everything comes from the window itself. Inline styles stay on, because the page draws
/// sizes and positions that way; inline scripts and every web address are off.
pub const CONTENT_POLICY: &str = "default-src 'none'; script-src leko:; style-src leko: 'unsafe-inline'; \
    img-src leko: data:; font-src leko:; connect-src 'none'; frame-src 'none'; object-src 'none'; \
    base-uri 'none'; form-action 'none'";

#[derive(Clone, Debug)]
pub enum PageSource {
    BuiltIn,
    Folder(PathBuf),
}

/// One page file on disk, with what is needed to see that it was saved again.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct PageFile {
    pub name: String,
    pub saved: Option<SystemTime>,
    pub size: u64,
}

pub fn content_type(name: &str) -> Option<&'static str> {
    Some(match name.rsplit_once('.')?.1 {
        "html" => "text/html; charset=utf-8",
        "css" => "text/css; charset=utf-8",
        "js" => "text/javascript; charset=utf-8",
        "woff" => "font/woff",
        "woff2" => "font/woff2",
        "webp" => "image/webp",
        "png" => "image/png",
        "svg" => "image/svg+xml",
        _ => return None,
    })
}

/// The page files in `root`. Links, hidden files and other kinds of file are left out.
pub fn list(root: &Path) -> Vec<PageFile> {
    let mut found = Vec::new();
    collect(root, "", &mut found);
    found.sort();
    found
}

fn collect(folder: &Path, prefix: &str, found: &mut Vec<PageFile>) {
    let Ok(entries) = std::fs::read_dir(folder) else { return };
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().to_string();
        // This is the entry's own kind: a link is neither a folder nor a file here.
        let Ok(kind) = entry.file_type() else { continue };
        if name.starts_with('.') {
            continue;
        }
        let path = format!("{prefix}{name}");
        if kind.is_dir() {
            collect(&entry.path(), &format!("{path}/"), found);
        } else if kind.is_file() && content_type(&name).is_some() {
            let facts = entry.metadata().ok();
            let saved = facts.as_ref().and_then(|facts| facts.modified().ok());
            found.push(PageFile { name: path, saved, size: facts.map_or(0, |facts| facts.len()) });
        }
    }
}

impl PageSource {
    /// The bytes of one page file. A name that is not on the list has none.
    pub fn bytes(&self, name: &str) -> Option<Cow<'static, [u8]>> {
        match self {
            PageSource::BuiltIn => PAGE.iter().find(|(known, _)| *known == name).map(|(_, bytes)| Cow::Borrowed(*bytes)),
            PageSource::Folder(root) => {
                let known = list(root).into_iter().any(|file| file.name == name);
                known.then(|| std::fs::read(root.join(name)).ok()).flatten().map(Cow::Owned)
            }
        }
    }
}

/// The file name inside a page address, or None for any other address.
pub fn name_in(address: &str) -> Option<&str> {
    let path = address.strip_prefix(PAGE_ADDRESS)?;
    let path = path.split(['?', '#']).next().unwrap_or("");
    Some(if path.is_empty() { "index.html" } else { path })
}

pub struct Answer {
    pub status: u16,
    pub kind: &'static str,
    pub body: Cow<'static, [u8]>,
}

/// Answers one address. `start_state` is asked only for the state script.
pub fn answer(source: &PageSource, address: &str, start_state: impl FnOnce() -> String) -> Answer {
    let name = name_in(address);
    if name == Some(START_STATE) {
        return Answer { status: 200, kind: "text/javascript; charset=utf-8", body: Cow::Owned(start_state().into_bytes()) };
    }
    let found = name.and_then(|name| Some((content_type(name)?, source.bytes(name)?)));
    match found {
        Some((kind, body)) => Answer { status: 200, kind, body },
        None => Answer { status: 404, kind: "text/plain; charset=utf-8", body: Cow::Borrowed(b"Not found") },
    }
}
