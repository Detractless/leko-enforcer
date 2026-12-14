//! Picked tab candidates, uploaded and typed lists, and typed app, pack and duration answers.

use leko_core::models::{Target, POLICY_PACKS};
use leko_voice::conversation::footer_of;
use leko_voice::dialog::candidates::upload_turn;

use crate::test_rig::{at_site_question, in_front, list_in, serial, Recorder, Runtime, Thread, CHROME};

fn sites_of(thread: &Thread) -> Vec<String> {
    thread.ctx.dialog.frame.draft.as_ref().map(|draft| draft.sites.clone()).unwrap_or_default()
}

fn last_user_bubble(thread: &Thread) -> String {
    thread.ctx.dialog.history.turns().last().expect("a turn").user.clone()
}

fn upload(thread: &mut Thread, node: &str, path: &std::path::Path) -> String {
    upload_turn::run(&Recorder::default(), &mut thread.ctx, node, path, &thread.rules).expect("the question is open").speech.unwrap_or_default()
}

fn to_kind(thread: &mut Thread) {
    thread.say("Do I have any rules?");
    thread.say("Yes");
}

/// AC-005: "picking a tab candidate moves on to the schedule"
#[test]
fn picking_a_tab_candidate_moves_on_to_the_schedule() {
    let _lock = serial();
    let _runtime = Runtime::with_pages(&["reddit.com", "reddit.com", "youtube.com"]);
    let _front = in_front(Some(CHROME));
    let ask = "What schedule should I use for youtube.com?";
    let mut tapped = at_site_question();
    assert_eq!(tapped.pick(Some("pick_site"), "Active tab: youtube.com").as_deref(), Some(ask));
    let mut said = at_site_question();
    assert_eq!(said.say("the active tab"), ask);
    let mut named = at_site_question();
    assert_eq!(named.say("YouTube"), ask);
    for thread in [&tapped, &said, &named] {
        assert_eq!(sites_of(thread), ["youtube.com"], "the label is never used as the site name");
        assert_eq!(thread.open_node().as_deref(), Some("ask_schedule"));
    }
    let shown: Vec<String> = footer_of(&tapped.ctx).get("options").unwrap().as_array().unwrap().iter().map(|o| o["label"].as_str().unwrap().to_string()).collect();
    // The schedule question now first asks Time-Based or Usage-Based; the lengths sit one step down.
    assert_eq!(shown, ["Time-Based", "Usage-Based"]);

    // The most-used tab works the same way, and the rule saves for the real site.
    let mut busy = at_site_question();
    assert_eq!(busy.pick(Some("pick_site"), "Most-used tab: reddit.com").as_deref(), Some("What schedule should I use for reddit.com?"));
    busy.say("two hours");
    busy.say("use suggested name");
    busy.say("save rule");
    let saved = busy.saved();
    assert_eq!(saved.len(), 1);
    assert!(matches!(&saved[0].target, Target::SpecificWebsites { sites } if sites == &["reddit.com".to_string()]), "{:?}", saved[0].target);
    println!("picking a tab candidate moves on to the schedule: ok");
}

/// AC-009: "an uploaded list fills the target and moves to the schedule"
#[test]
fn an_uploaded_list_fills_the_target_and_moves_to_the_schedule() {
    let _lock = serial();
    let _runtime = Runtime::empty();
    let dir = tempfile::tempdir().unwrap();
    let mut thread = at_site_question();
    let path = list_in(dir.path(), "list.txt", b"youtube.com\nreddit.com\nnews.com\nsite.org\nthree.net\n");
    let reply = upload(&mut thread, "pick_site", &path);
    assert!(reply.ends_with("What schedule should I use for youtube.com, reddit.com and 3 more?"), "{reply}");
    assert_eq!(sites_of(&thread).len(), 5);
    assert_eq!(thread.open_node().as_deref(), Some("ask_schedule"));
    assert!(thread.saved().is_empty(), "no rule is saved before the schedule");
    let bubble = last_user_bubble(&thread);
    assert_eq!(bubble, "youtube.com, reddit.com and 3 more");
    for word in ["upload", "click", "list.txt", "/"] {
        assert!(!bubble.to_lowercase().contains(word), "{bubble}");
    }
    thread.say("two hours");
    thread.say("use suggested name");
    thread.say("save rule");
    let saved = thread.saved();
    assert_eq!(saved.len(), 1);
    assert!(matches!(&saved[0].target, Target::SpecificWebsites { sites } if sites.len() == 5), "{:?}", saved[0].target);

    // An upload for a question that is not open changes nothing.
    let mut closed = Thread::open();
    let before = closed.ctx.dialog.frame.clone();
    assert!(upload_turn::run(&Recorder::default(), &mut closed.ctx, "pick_site", &path, &closed.rules).is_none());
    assert_eq!(closed.ctx.dialog.frame, before);
    println!("an uploaded list fills the target and moves to the schedule: ok");
}

/// AC-010: "typed websites use the same cleaning as an uploaded list"
#[test]
fn typed_websites_use_the_same_cleaning_as_an_uploaded_list() {
    let _lock = serial();
    let _runtime = Runtime::empty();
    let dir = tempfile::tempdir().unwrap();
    let lists = [
        "youtube.com, reddit.com/r/videos",
        "https://www.YouTube.com/Shorts/; reddit.com, Reddit.com/",
        "a.com, b.com, c.com, d.com, e.com",
    ];
    for (n, text) in lists.iter().enumerate() {
        let mut typed = at_site_question();
        let by_type = typed.pick(Some("pick_site"), text).expect("the question is open");
        let mut sent = at_site_question();
        let path = list_in(dir.path(), &format!("list{n}.txt"), text.as_bytes());
        let by_file = upload(&mut sent, "pick_site", &path);
        assert!(by_file.ends_with(&by_type), "typed {by_type:?} but uploaded {by_file:?}");
        assert_eq!(sites_of(&typed), sites_of(&sent), "{text}");
        assert_eq!(typed.open_node(), sent.open_node());
        assert!(sites_of(&typed).len() >= 2, "{text} must not become one odd site: {:?}", sites_of(&typed));
    }
    let mut typed = at_site_question();
    typed.pick(Some("pick_site"), "https://www.YouTube.com/Shorts/; reddit.com, Reddit.com/");
    assert_eq!(sites_of(&typed), ["youtube.com/shorts", "reddit.com"]);
    println!("typed websites use the same cleaning as an uploaded list: ok");
}

/// AC-012: "typed app pack and duration answers resolve like spoken ones"
#[test]
fn typed_app_pack_and_duration_answers_resolve_like_spoken_ones() {
    let _lock = serial();
    let installed = [("Steam", "com.valvesoftware.steam"), ("Notes", "com.apple.Notes")];
    let at_apps = || {
        let mut thread = Thread::open();
        thread.install(&installed, &[]);
        to_kind(&mut thread);
        thread.say("an app");
        assert_eq!(thread.open_node().as_deref(), Some("ask_app_kind"));
        thread.say("specific apps");
        assert_eq!(thread.open_node().as_deref(), Some("pick_app"));
        thread
    };
    // An app in the catalog: typed and spoken give the same reply and the same draft.
    let (mut spoken, mut typed) = (at_apps(), at_apps());
    let by_voice = spoken.say("Steam");
    let by_type = typed.pick(Some("pick_app"), "Steam").unwrap();
    assert_eq!(by_voice, by_type);
    assert!(by_type.starts_with("What schedule should I use for"), "{by_type}");
    assert_eq!(typed.ctx.dialog.frame.draft.as_ref().unwrap().apps.len(), 1);
    assert_eq!(typed.open_node().as_deref(), Some("ask_schedule"));

    // An app that is not installed: said back, the question stays, nothing is saved.
    let mut unknown = at_apps();
    for _ in 0..3 {
        let reply = unknown.pick(Some("pick_app"), "Flibbertigibbet Pro").unwrap();
        assert_eq!(reply, "I can't find an app called Flibbertigibbet Pro on this Mac. Which app did you mean?");
        assert_eq!(unknown.open_node().as_deref(), Some("pick_app"));
    }
    assert!(unknown.ctx.dialog.frame.draft.as_ref().is_none_or(|draft| draft.apps.is_empty()));
    assert!(unknown.saved().is_empty());

    // A pack by its spoken name.
    let name = POLICY_PACKS[0].spoken;
    let at_packs = || {
        let mut thread = Thread::open();
        to_kind(&mut thread);
        thread.say("a policy pack");
        // The pack question is node pick_topic since the True ladder (491b2be).
        assert_eq!(thread.open_node().as_deref(), Some("pick_topic"));
        thread
    };
    let (mut spoken, mut typed) = (at_packs(), at_packs());
    let by_voice = spoken.say(name);
    let by_type = typed.pick(Some("pick_topic"), name).unwrap();
    assert_eq!(by_voice, by_type);
    assert_eq!(typed.ctx.dialog.frame.draft.as_ref().unwrap().packs, [POLICY_PACKS[0].id]);
    assert_eq!(typed.open_node().as_deref(), Some("ask_schedule"));

    // A duration: typed like spoken; an unclear one gets the existing reply.
    let (mut spoken, mut typed) = (at_site_question(), at_site_question());
    spoken.say("reddit.com");
    typed.pick(Some("pick_site"), "reddit.com");
    let by_voice = spoken.say("two hours");
    let by_type = typed.pick(Some("ask_schedule"), "two hours").unwrap();
    assert_eq!(by_voice, by_type);
    spoken.say("use suggested name");
    typed.say("use suggested name");
    assert!(spoken.saved().is_empty() && typed.saved().is_empty(), "nothing saves before the save step");
    spoken.say("save rule");
    typed.say("save rule");
    assert_eq!(spoken.saved().len(), 1);
    assert_eq!(typed.saved().len(), 1);
    let mut unclear = at_site_question();
    unclear.say("reddit.com");
    let reply = unclear.pick(Some("ask_schedule"), "until 25:99").unwrap();
    assert_eq!(reply, "I couldn't read that length. Say two hours or 90 minutes.");
    assert_eq!(unclear.open_node().as_deref(), Some("ask_schedule"));
    assert!(unclear.saved().is_empty());
    println!("typed app pack and duration answers resolve like spoken ones: ok");
}
