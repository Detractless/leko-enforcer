//! Opens a web page or shows a file in Finder with the Mac's own `open` program, and copies one
//! checked Hugging Face link to the clipboard. Nothing else.
//! The address is built here from a checked repo name, never taken from the network, and it is
//! checked against a fixed list of hosts at the moment of opening: https only, the host exactly one
//! of the list. The address or path goes as one argument, never through a shell.

#[cfg(not(test))]
use std::process::{Command, Stdio};

#[cfg(not(test))]
const OPEN: &str = "/usr/bin/open";
/// The only hosts a page may open: Hugging Face and the companies' own pages.
const HOSTS: [&str; 5] = ["huggingface.co", "www.anthropic.com", "ai.google.dev", "openai.com", "platform.openai.com"];

#[cfg(test)]
static OPENED: std::sync::Mutex<Vec<Vec<String>>> = std::sync::Mutex::new(Vec::new());

/// What the tests find the program was asked, once each; none outside tests.
#[cfg(test)]
pub fn take_opened() -> Vec<Vec<String>> { std::mem::take(&mut *OPENED.lock().unwrap_or_else(|p| p.into_inner())) }

#[cfg(test)]
static COPIED: std::sync::Mutex<Vec<String>> = std::sync::Mutex::new(Vec::new());
/// Held by the tests that tap a button here, so one test never drains what another one wrote.
#[cfg(test)]
static ONE_TAP_AT_A_TIME: std::sync::Mutex<()> = std::sync::Mutex::new(());

#[cfg(test)]
pub fn one_tap_at_a_time() -> std::sync::MutexGuard<'static, ()> { ONE_TAP_AT_A_TIME.lock().unwrap_or_else(|p| p.into_inner()) }

/// What the tests find was put on the clipboard, once each; the real clipboard is never touched in tests.
#[cfg(test)]
pub fn take_copied() -> Vec<String> { std::mem::take(&mut *COPIED.lock().unwrap_or_else(|p| p.into_inner())) }

/// True for an https address whose host is exactly one of the allowed ones.
pub fn allowed(url: &str) -> bool {
    let Some(rest) = url.strip_prefix("https://") else { return false };
    let host = rest.split(['/', '?', '#']).next().unwrap_or("");
    !url.chars().any(|c| c.is_control() || c.is_whitespace()) && HOSTS.contains(&host)
}

/// The Hugging Face page of `repo`, only for a plain `owner/name`.
pub fn hub_page(repo: &str) -> Option<String> {
    let plain = crate::native::settings_pages::add_model::form::local_forms::parse_repo(repo).filter(|r| r == repo)?;
    Some(format!("https://huggingface.co/{plain}"))
}

fn run(args: &[&str]) -> bool {
    #[cfg(test)]
    { OPENED.lock().unwrap_or_else(|p| p.into_inner()).push(args.iter().map(|a| a.to_string()).collect()); return true; }
    #[cfg(not(test))]
    Command::new(OPEN).args(args).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn().is_ok()
}

/// Opens `url` when it is on the list; false when it is not.
pub fn open_url(url: &str) -> bool { allowed(url) && run(&[url]) }

/// Puts `text` on the Mac's clipboard as plain text.
#[cfg(all(not(test), target_os = "macos"))]
fn put_on_clipboard(text: &str) -> bool {
    use objc2::{msg_send, rc::Retained, runtime::{AnyClass, AnyObject}};
    use objc2_foundation::NSString;
    let Some(class) = AnyClass::get(c"NSPasteboard") else { return false };
    // SAFETY: `generalPasteboard`, `clearContents` and `setString:forType:` are NSPasteboard's own calls with these types.
    unsafe {
        let board: Option<Retained<AnyObject>> = msg_send![class, generalPasteboard];
        let Some(board) = board else { return false };
        let _: isize = msg_send![&*board, clearContents];
        msg_send![&*board, setString: &*NSString::from_str(text), forType: &*NSString::from_str("public.utf8-plain-text")]
    }
}

#[cfg(all(not(test), not(target_os = "macos")))]
fn put_on_clipboard(_text: &str) -> bool { false }

/// Copies the Hugging Face link of `repo` to the clipboard: only the link built here from a plain
/// `owner/name` and checked against the list of hosts, never text that came from the network.
pub fn copy_link(repo: &str) -> bool {
    let Some(url) = hub_page(repo).filter(|u| allowed(u)) else { return false };
    #[cfg(test)]
    { COPIED.lock().unwrap_or_else(|p| p.into_inner()).push(url); return true; }
    #[cfg(not(test))]
    put_on_clipboard(&url)
}

/// Shows the file at `path` in Finder; false when there is nothing there to show.
pub fn reveal(path: &str) -> bool { path.starts_with('/') && !path.chars().any(char::is_control) && std::path::Path::new(path).exists() && run(&["-R", path]) }

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_https_pages_of_the_listed_hosts_open_and_a_missing_file_shows_nothing() {
        for ok in ["https://huggingface.co/a/b", "https://www.anthropic.com/", "https://openai.com/x?y=1"] { assert!(allowed(ok), "{ok}"); }
        for bad in ["http://huggingface.co/a", "https://huggingface.co.evil.com/a", "https://evil.com/huggingface.co", "https://huggingface.co@evil.com/", "https://huggingface.co:444/a",
            "file:///etc/passwd", "javascript:alert(1)", "https://huggingface.co/a b", "https://huggingface.co/a\n", "-R", ""] { assert!(!allowed(bad), "{bad}"); }
        assert_eq!(hub_page("Qwen/Qwen3-4B-GGUF").as_deref(), Some("https://huggingface.co/Qwen/Qwen3-4B-GGUF"));
        for bad in ["https://huggingface.co/a/b", "a/b/c", "../x", "a b/c", "datasets/x", ""] { assert_eq!(hub_page(bad), None, "{bad}"); }
        assert!(!open_url("https://evil.com/") && !reveal("/no/such/file.gguf") && !reveal("relative") && !reveal("-R"));
    }

    #[test]
    fn one_tap_shows_the_file_and_copies_the_hugging_face_link() {
        use super::super::fixtures::{buttons, hub_row, one_page};
        use crate::native::settings_pages::page_rows::Action;
        let _one = one_tap_at_a_time();
        let file = std::env::temp_dir().join(format!("leko-one-tap-{}.gguf", std::process::id()));
        std::fs::write(&file, b"x").unwrap();
        let path = file.to_string_lossy().to_string();
        let mut c = one_page(hub_row("Qwen/Qwen3-4B-GGUF", &path));
        assert_eq!(buttons(&c), [Action::Reveal, Action::Remove], "one button where there were two, then Remove");
        let _ = (take_opened(), take_copied());
        c.menu_row(0, 10.0);
        assert_eq!(take_opened(), [vec!["-R".to_string(), path]], "the file is shown in Finder, and no page is opened");
        assert_eq!(take_copied(), ["https://huggingface.co/Qwen/Qwen3-4B-GGUF"], "the link is copied in the same tap");
        assert_eq!(c.thread.menu.lists.one.copied_until, 1510.0, "the sign shows for 1.5 seconds");
        assert!(c.take_posts().is_empty(), "no word is sent");
        let _ = std::fs::remove_file(&file);
    }

    #[test]
    fn only_a_checked_hugging_face_link_is_copied() {
        let _one = one_tap_at_a_time();
        let _ = take_copied();
        for bad in ["a/b/c", "../x", "a b/c", "datasets/x", "", "https://huggingface.co/a/b", "a/b\nhttps://evil.com", "-R"] {
            assert!(!copy_link(bad), "{bad:?}");
        }
        assert!(take_copied().is_empty(), "nothing odd reaches the clipboard");
        assert!(copy_link("Qwen/Qwen3-4B-GGUF"));
        let copied = take_copied();
        assert_eq!(copied, ["https://huggingface.co/Qwen/Qwen3-4B-GGUF"]);
        assert!(copied.iter().all(|u| allowed(u) && u.starts_with("https://huggingface.co/")));
    }
}
