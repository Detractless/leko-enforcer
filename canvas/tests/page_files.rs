//! The page: small files, no chat, voice or model code, nothing from the web, and no path that
//! leads out of the page folder.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use leko_canvas::window::page_files::{answer, content_type, list, PageSource, CONTENT_POLICY, PAGE_ADDRESS, START_STATE};

fn page_folder() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("ui")
}

fn texts() -> Vec<(String, String)> {
    let texts: Vec<_> = list(&page_folder())
        .into_iter()
        .filter(|file| [".html", ".css", ".js"].iter().any(|ending| file.name.ends_with(ending)))
        .map(|file| (file.name.clone(), std::fs::read_to_string(page_folder().join(&file.name)).unwrap()))
        .collect();
    assert!(texts.len() > 30, "the page was not read");
    texts
}

#[test]
fn the_page_has_no_chat_voice_or_model_parts() {
    let gone = [
        "composer", "microphone", "mediarecorder", "getusermedia", "speechrecognition", "modelpicker", "openrouter", "openai",
        "anthropic", "gemini", "api_key", "apikey", "fetch(", "xmlhttprequest", "websocket", "eventsource", "sendbeacon", "http://", "https://",
    ];
    for (name, text) in texts() {
        // The names of drawing standards look like addresses but load nothing.
        let text = text.to_lowercase().replace("http://www.w3.org/", "");
        for word in gone {
            assert!(!text.contains(word), "{name} still holds {word}");
        }
    }
}

/// The preview had a pretend blocker, so its rules looked active while nothing was blocked.
#[test]
fn the_page_holds_no_preview_stand_in_and_sends_nothing() {
    let texts = texts();
    for (name, text) in &texts {
        assert!(!name.ends_with("start-state.js"), "{name} is the preview's pretend blocker");
        for left in ["canvas-preview", "window.ipc=", "window.ipc =", "window.lekoStart=", "sample-social", "<form action"] {
            assert!(!text.contains(left), "{name} still holds {left}");
        }
    }
    // The start state comes from the program, never from a file.
    assert!(!page_folder().join(START_STATE).exists());
    let served = answer(&PageSource::Folder(page_folder()), &format!("{PAGE_ADDRESS}{START_STATE}"), || "from Rust".to_string());
    assert_eq!(served.body.as_ref(), b"from Rust");
    // Both forms, feedback and questions, end in this one sentence.
    let notes = &texts.iter().find(|(name, _)| name.ends_with("feedback-note.js")).expect("the forms are gone").1;
    assert!(notes.contains("nothing was sent"), "the forms do not say that nothing is sent");
}

#[test]
fn page_files_are_small_and_hold_no_embedded_data() {
    let mut folders: BTreeMap<String, usize> = BTreeMap::new();
    for file in list(&page_folder()) {
        *folders.entry(file.name.rsplit_once('/').map_or(String::new(), |(folder, _)| folder.to_string())).or_default() += 1;
    }
    for (folder, count) in folders {
        assert!(count <= 8, "{folder} holds {count} files");
    }
    for (name, text) in texts() {
        assert!(text.lines().count() <= 349, "{name} is too long");
        for data in [";base64,", "data:image/", "data:font/", "data:application/"] {
            assert!(!text.contains(data), "{name} holds embedded data");
        }
    }
}

#[test]
fn every_file_the_page_names_is_served_and_built_in() {
    let html = std::fs::read_to_string(page_folder().join("index.html")).unwrap();
    let named = html.split(['"', '\'']).filter(|word| word.ends_with(".js") || word.ends_with(".css"));
    let mut count = 0;
    for name in named {
        for source in [PageSource::BuiltIn, PageSource::Folder(page_folder())] {
            let found = answer(&source, &format!("{PAGE_ADDRESS}{name}"), || "state".to_string());
            assert_eq!((found.status, Some(found.kind)), (200, content_type(name)), "{name}");
        }
        count += 1;
    }
    assert!(count > 30, "the page names only {count} files");
    let state = answer(&PageSource::BuiltIn, &format!("{PAGE_ADDRESS}{START_STATE}"), || "state".to_string());
    assert_eq!(state.body.as_ref(), b"state");
}

#[test]
fn no_address_leads_out_of_the_page_folder() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("page");
    std::fs::create_dir(&root).unwrap();
    std::fs::write(root.join("index.html"), "page").unwrap();
    std::fs::write(root.join(".hidden.js"), "hidden").unwrap();
    std::fs::write(root.join("notes.txt"), "notes").unwrap();
    std::fs::write(dir.path().join("rules.json"), "secret").unwrap();
    std::fs::write(dir.path().join("secret.js"), "secret").unwrap();
    std::os::unix::fs::symlink(dir.path().join("secret.js"), root.join("linked.js")).unwrap();
    let source = PageSource::Folder(root);
    let ask = |address: &str| answer(&source, address, || "state".to_string());
    assert_eq!(ask("leko://canvas/").body.as_ref(), b"page");
    for address in [
        "leko://canvas/../secret.js", "leko://canvas/%2e%2e/secret.js", "leko://canvas//secret.js", "leko://canvas/linked.js",
        "leko://canvas/.hidden.js", "leko://canvas/notes.txt", "leko://canvas/rules.json", "leko://other/index.html",
        "https://example.com/index.html", "file:///etc/hosts",
    ] {
        assert_eq!(ask(address).status, 404, "{address} was answered");
    }
}

#[test]
fn the_content_policy_allows_nothing_from_the_web() {
    assert!(CONTENT_POLICY.contains("default-src 'none'") && CONTENT_POLICY.contains("connect-src 'none'"));
    assert!(!CONTENT_POLICY.contains("http") && !CONTENT_POLICY.contains('*') && !CONTENT_POLICY.contains("unsafe-eval"));
    let scripts = CONTENT_POLICY.split(';').find(|part| part.trim().starts_with("script-src")).unwrap();
    assert!(!scripts.contains("unsafe"), "{scripts}");
}
