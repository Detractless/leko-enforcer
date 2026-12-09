use std::fs;
use std::path::Path;

use leko_core::enforcement::browser_guard::guard_files::{
    append_guard_event, status_path, write_json_atomic, BrowserProtection, BrowserStatusEntry, GuardEventKind,
    GuardStatus,
};
use leko_voice::browser_guard_voice::{reply, EventPoller};

use crate::assert_plain;

const NOW: i64 = 1_800_000_000_000;
const SAFARI: &str = "com.apple.Safari";

fn entry(bundle_id: &str, name: &str, protection: BrowserProtection) -> BrowserStatusEntry {
    BrowserStatusEntry {
        bundle_id: bundle_id.into(),
        name: name.into(),
        pid: 100,
        protection,
        heartbeat_age_ms: None,
        closing_in_s: None,
    }
}

fn write_status(support: &Path, written_at_ms: i64, browsers: Vec<BrowserStatusEntry>) {
    write_json_atomic(&status_path(support), &GuardStatus { written_at_ms, armed: true, browsers }).unwrap();
}

#[test]
fn maeve_speaks_a_short_grace_warning_and_close_notice() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("guard-events.json");
    append_guard_event(&path, GuardEventKind::Warning, SAFARI, 30, NOW).unwrap();
    append_guard_event(&path, GuardEventKind::Closed, SAFARI, 0, NOW + 30_000).unwrap();

    let mut poller = EventPoller::new(&path, NOW + 31_000);
    let lines = poller.poll();
    assert_eq!(lines.len(), 2, "{lines:?}");
    assert_eq!(lines[0], "Safari is not protected by Leko. It will close in 30 seconds unless the Leko extension is on.");
    for line in &lines {
        assert_plain(line);
        assert!(!line.contains("com.apple") && line.contains("Safari"), "{line}");
    }
    assert!(poller.poll().is_empty(), "each event is spoken once");
    append_guard_event(&path, GuardEventKind::Warning, SAFARI, 30, NOW + 40_000).unwrap();
    assert_eq!(poller.poll().len(), 1);

    // Events already old when voice starts are not replayed.
    let mut fresh = EventPoller::new(&path, NOW + 200_000);
    assert!(fresh.poll().is_empty());

    // A corrupt or missing file speaks nothing and is never rewritten.
    let bad = dir.path().join("bad.json");
    fs::write(&bad, "{ not json").unwrap();
    let mut on_bad = EventPoller::new(&bad, NOW);
    assert!(on_bad.poll().is_empty());
    assert_eq!(fs::read_to_string(&bad).unwrap(), "{ not json");
    let mut on_missing = EventPoller::new(&dir.path().join("none.json"), NOW);
    assert!(on_missing.poll().is_empty());
    assert!(!dir.path().join("none.json").exists());
}

#[test]
fn voice_reports_browser_protection_status_briefly() {
    let support = tempfile::tempdir().unwrap();
    let home = tempfile::tempdir().unwrap();
    let ask = |text: &str| reply(text, support.path(), home.path(), NOW);

    write_status(
        support.path(),
        NOW - 1_000,
        vec![
            entry("com.vivaldi.Vivaldi", "Vivaldi", BrowserProtection::Protected),
            entry(SAFARI, "Safari", BrowserProtection::Closing),
        ],
    );
    for phrase in ["Is my browser protected?", "are my browsers protected", "Browser protection status.", "hey, browser protection status please"] {
        let said = ask(phrase).unwrap_or_else(|| panic!("no reply to {phrase:?}"));
        assert_plain(&said);
        assert!(said.contains("Vivaldi is protected."), "{said}");
        assert!(said.contains("Safari is not protected."), "{said}");
    }

    for phrase in [
        "my browser is unprotected",
        "protectedness of my browser",
        "browsers protection statuses",
        "is my browser protectedly set",
        "what is the weather",
    ] {
        assert!(ask(phrase).is_none(), "{phrase:?} must not trigger");
    }

    write_status(support.path(), NOW - 60_000, vec![entry(SAFARI, "Safari", BrowserProtection::Protected)]);
    let stale = ask("is my browser protected").unwrap();
    assert_plain(&stale);
    assert!(stale.contains("not running"), "{stale}");

    let empty = tempfile::tempdir().unwrap();
    let missing = reply("is my browser protected", empty.path(), home.path(), NOW).unwrap();
    assert!(missing.contains("not running"), "{missing}");
}

#[test]
fn fix_browser_protection_repairs_manifests_and_a_second_run_changes_nothing() {
    let support = tempfile::tempdir().unwrap();
    let home = tempfile::tempdir().unwrap();
    fs::create_dir_all(home.path().join("Library/Application Support/Vivaldi")).unwrap();
    let first = reply("Fix browser protection", support.path(), home.path(), NOW).unwrap();
    assert_plain(&first);
    assert!(first.starts_with("Fixed browser protection for") && first.contains("Vivaldi"), "{first}");
    let second = reply("fix browser protection", support.path(), home.path(), NOW).unwrap();
    assert_plain(&second);
    assert!(second.contains("already set up") && second.contains("Vivaldi"), "{second}");
}

#[test]
fn maeve_names_unlisted_browsers_by_their_app_name() {
    use leko_core::enforcement::browser_guard::append_named_guard_event;
    const CODEX: &str = "com.openai.codex";

    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("guard-events.json");
    append_named_guard_event(&path, GuardEventKind::Warning, CODEX, "ChatGPT", 30, NOW).unwrap();
    append_named_guard_event(&path, GuardEventKind::Closed, CODEX, "ChatGPT", 0, NOW + 30_000).unwrap();
    // A bad stored name is never spoken as an id.
    append_named_guard_event(&path, GuardEventKind::Warning, "com.example.fork", "com.example.fork", 30, NOW + 31_000).unwrap();
    let lines = EventPoller::new(&path, NOW - 1).poll();
    assert_eq!(lines.len(), 3, "{lines:?}");
    assert_eq!(lines[0], "ChatGPT is not protected by Leko. It will close in 30 seconds unless the Leko extension is on.");
    assert!(lines[1].contains("ChatGPT"), "{}", lines[1]);
    assert!(lines[2].starts_with("A browser is not protected"), "{}", lines[2]);
    for line in &lines {
        assert_plain(line);
        assert!(!line.contains("com.") && !line.contains("codex"), "never a bundle id: {line}");
    }

    let support = tempfile::tempdir().unwrap();
    let home = tempfile::tempdir().unwrap();
    write_status(
        support.path(),
        NOW - 1_000,
        vec![
            entry(CODEX, "ChatGPT", BrowserProtection::Unprotected),
            entry("org.example.fox", "Fox", BrowserProtection::Protected),
            entry("com.example.fork", "com.example.fork", BrowserProtection::Closing),
        ],
    );
    let said = reply("is my browser protected", support.path(), home.path(), NOW).unwrap();
    assert!(said.contains("Fox is protected."), "{said}");
    assert!(said.contains("ChatGPT") && said.contains("not protected"), "{said}");
    assert!(said.contains("A browser is not protected") || said.contains("and a browser"), "an id-like name is spoken as a browser: {said}");
    assert!(!said.contains("com.") && !said.contains("codex"), "{said}");
}
