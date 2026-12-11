//! The list parser, bad lines, file limits and topic lists, with uploads run through the real turn.

use std::path::Path;

use leko_voice::dialog::candidates::{site_list, topic_list, upload_turn};

use crate::test_rig::{at_site_question, list_in, serial, Recorder, Thread};

/// An upload to the open question `node`; the reply Maeve gave, or None when it was not taken.
fn upload(thread: &mut Thread, node: &str, path: &Path) -> Option<String> {
    upload_turn::run(&Recorder::default(), &mut thread.ctx, node, path, &thread.rules).and_then(|result| result.speech)
}

/// AC-006: "a site list is split cleaned and deduplicated with sections kept"
#[test]
fn a_site_list_is_split_cleaned_and_deduplicated_with_sections_kept() {
    let _lock = serial();
    let text = "\u{feff}# my list\r\nhttps://www.YouTube.com/Shorts/\r\nreddit.com/r/videos, example.com ; Example.com # again\r\n\r\n   \r\nhttp://news.site.org\r\nyoutube.com/shorts\r\n";
    let parsed = site_list::parse(text);
    assert_eq!(parsed.sites, ["youtube.com/shorts", "reddit.com/r/videos", "example.com", "news.site.org"], "{parsed:?}");
    assert!(parsed.rejected.is_empty(), "a comment or blank line is not a bad entry: {:?}", parsed.rejected);
    assert!(!parsed.truncated);
    // A section keeps its path, so it never widens to the whole site.
    assert!(!parsed.sites.contains(&"youtube.com".to_string()));
    // A trailing comment on a site line, and a comment that looks like a site.
    let parsed = site_list::parse("a.com # not-a-site.com\n# b.com\n");
    assert_eq!(parsed.sites, ["a.com"]);
    println!("a site list is split cleaned and deduplicated with sections kept: ok");
}

/// AC-007: "bad lines are skipped and counted and an empty list stays on the question"
#[test]
fn bad_lines_are_skipped_and_counted_and_an_empty_list_stays_on_the_question() {
    let _lock = serial();
    let dir = tempfile::tempdir().unwrap();
    let mut thread = at_site_question();
    let path = list_in(dir.path(), "list.txt", b"youtube.com\nreddit.com\nnot a domain\nnews.com\nsite.org\nthree.net\n-bad-.com\n");
    let reply = upload(&mut thread, "pick_site", &path).expect("the question is open");
    assert_eq!(
        reply,
        "Added 5 sites from list.txt. I skipped 2 lines I couldn't read. What schedule should I use for youtube.com, reddit.com and 3 more?"
    );
    assert_eq!(thread.open_node().as_deref(), Some("ask_schedule"));
    assert!(thread.saved().is_empty(), "no rule is saved before the schedule");

    // A header row of a csv is skipped and counted, not added.
    let mut thread = at_site_question();
    let path = list_in(dir.path(), "sites.csv", b"domain\r\nyoutube.com\r\n");
    let reply = upload(&mut thread, "pick_site", &path).unwrap();
    assert!(reply.starts_with("Added 1 sites from sites.csv. I skipped 1 lines I couldn't read."), "{reply}");

    // Nothing valid: say so, change nothing and stay on the question.
    let mut thread = at_site_question();
    let before = thread.ctx.dialog.frame.draft.clone();
    let path = list_in(dir.path(), "junk.txt", b"hello there\n???\n# only a comment\n\n");
    let reply = upload(&mut thread, "pick_site", &path).unwrap();
    assert_eq!(reply, "I couldn't find any sites in junk.txt.");
    assert_eq!(thread.open_node().as_deref(), Some("pick_site"));
    assert_eq!(thread.ctx.dialog.frame.draft, before);
    assert!(thread.saved().is_empty(), "a file of junk never makes an empty rule");
    println!("bad lines are skipped and counted and an empty list stays on the question: ok");
}

/// AC-008: "a wrong large or unreadable file is refused plainly and nothing changes"
#[test]
fn a_wrong_large_or_unreadable_file_is_refused_plainly_and_nothing_changes() {
    let _lock = serial();
    let dir = tempfile::tempdir().unwrap();
    let mut thread = at_site_question();
    let before = thread.ctx.dialog.frame.clone();
    let big = list_in(dir.path(), "big.txt", &vec![b'a'; 300 * 1024]);
    let huge = dir.path().join("huge.csv");
    std::fs::File::create(&huge).unwrap().set_len(50 * 1024 * 1024).unwrap();
    let mut binary = b"youtube.com\n".to_vec();
    binary.extend([0xff, 0xfe, 0x00, 0x81]);
    let cases = [
        (list_in(dir.path(), "picture.png", b"youtube.com\n"), "I can only read .txt or .csv lists."),
        (list_in(dir.path(), "notes", b"youtube.com\n"), "I can only read .txt or .csv lists."),
        (big, "big.txt is too big. Please use a list under 256 KB."),
        (huge, "huge.csv is too big. Please use a list under 256 KB."),
        (dir.path().join("missing.txt"), "I couldn't read missing.txt."),
        (list_in(dir.path(), "binary.txt", &binary), "I couldn't read binary.txt."),
        (dir.path().to_path_buf(), "I can only read .txt or .csv lists."),
    ];
    for (path, expected) in &cases {
        let reply = upload(&mut thread, "pick_site", path).expect("the question is open");
        assert_eq!(&reply, expected, "{}", path.display());
        assert_eq!(thread.open_node().as_deref(), Some("pick_site"), "{}", path.display());
        assert_eq!(thread.ctx.dialog.frame.draft, before.draft, "{}", path.display());
    }
    assert!(thread.saved().is_empty());
    // A capital .TXT is the same type; a 250 site list keeps the first 200 and says so.
    let many: String = (0..250).map(|n| format!("site{n}.com\n")).collect();
    let path = list_in(dir.path(), "LIST.TXT", many.as_bytes());
    let reply = upload(&mut thread, "pick_site", &path).unwrap();
    assert!(reply.starts_with("Added 200 sites from LIST.TXT. I kept the first 200 sites from LIST.TXT."), "{reply}");
    assert_eq!(thread.ctx.dialog.frame.draft.as_ref().unwrap().sites.len(), 200);
    assert_eq!(thread.ctx.dialog.frame.draft.as_ref().unwrap().sites[199], "site199.com");
    // The file is deleted between the pick and the read: one plain reply, no crash.
    let mut thread = at_site_question();
    let gone = list_in(dir.path(), "gone.txt", b"a.com\n");
    std::fs::remove_file(&gone).unwrap();
    assert_eq!(upload(&mut thread, "pick_site", &gone).unwrap(), "I couldn't read gone.txt.");
    println!("a wrong large or unreadable file is refused plainly and nothing changes: ok");
}

/// AC-011: "a topic list fills the custom rule topics"
#[test]
fn a_topic_list_fills_the_custom_rule_topics() {
    let _lock = serial();
    let many: String = (0..30).map(|n| format!("topic number {n}\n")).collect();
    let text = format!("# my topics\r\nGambling, crypto trading\r\ngambling\nx\n{}\n{many}", "y".repeat(61));
    let topics = topic_list::parse(&text, false);
    assert_eq!(topics.len(), 20, "{topics:?}");
    assert_eq!(&topics[..2], ["Gambling", "crypto trading"]);
    assert!(!topics.iter().any(|t| t == "gambling" || t == "x" || t.len() > 60), "{topics:?}");
    assert!(!topics.iter().any(|t| t.starts_with('#')));

    // Through the flow: an uploaded list, then a typed one, each ends at the schedule question.
    let dir = tempfile::tempdir().unwrap();
    let to_custom = || {
        let mut thread = Thread::open();
        thread.say("Do I have any rules?");
        thread.say("Yes");
        assert!(!thread.say("a custom rule").is_empty());
        assert_eq!(thread.open_node().as_deref(), Some("speak_custom"));
        thread
    };
    let mut thread = to_custom();
    let path = list_in(dir.path(), "topics.txt", b"# topics\ngambling\ncrypto trading, gambling\n");
    let reply = upload(&mut thread, "speak_custom", &path).unwrap();
    assert!(reply.starts_with("What schedule should I use for"), "{reply}");
    assert_eq!(thread.ctx.dialog.frame.draft.as_ref().unwrap().topics, ["gambling", "crypto trading"]);
    assert!(thread.ctx.dialog.frame.draft.as_ref().unwrap().sites.is_empty(), "a topic is never read as a site");
    assert_eq!(thread.open_node().as_deref(), Some("ask_schedule"));

    let mut thread = to_custom();
    let reply = thread.pick(Some("speak_custom"), "gambling, crypto trading").unwrap();
    assert!(reply.starts_with("What schedule should I use for"), "{reply}");
    assert_eq!(thread.ctx.dialog.frame.draft.as_ref().unwrap().topics, ["gambling", "crypto trading"]);

    // An upload with no topic in it stays on the question.
    let mut thread = to_custom();
    let path = list_in(dir.path(), "none.txt", b"# nothing\n\nx\n");
    assert_eq!(upload(&mut thread, "speak_custom", &path).unwrap(), "I couldn't find any topics in none.txt.");
    assert_eq!(thread.open_node().as_deref(), Some("speak_custom"));
    println!("a topic list fills the custom rule topics: ok");
}
