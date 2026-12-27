//! The guided "make a rule" flow, driven only by what is said and tapped: kind, target,
//! schedule, the applied reply and the seal that follows.

use leko_core::models::{Seal, TimeBasedSchedule};
use leko_voice::conversation::footer_of;
use leko_voice::dialog::spec;
use leko_voice::seal_gate::VOICE_SEAL_SECONDS;

use crate::scripted_thread::{serial, site_rule, Thread};

const NO_RULES: &str = "You have no rules yet, want me to make one?";
const KIND_OPTIONS: [&str; 3] = ["Apps", "Websites", "Whole Device"];

/// The (label, mode) pairs of the question the thread has open.
fn options(thread: &Thread) -> Vec<(String, String)> {
    let footer = footer_of(&thread.ctx);
    footer["options"]
        .as_array()
        .unwrap()
        .iter()
        .map(|o| (o["label"].as_str().unwrap().to_string(), o["mode"].as_str().unwrap().to_string()))
        .collect()
}

fn labels(thread: &Thread) -> Vec<String> {
    options(thread).into_iter().map(|(label, _)| label).collect()
}

/// A thread with no rules that has been asked for the target kind.
fn at_kind_question() -> Thread {
    let mut thread = Thread::open();
    assert_eq!(thread.say("Do I have any rules?"), NO_RULES);
    assert_eq!(thread.say("Yes"), "What target should I use?");
    thread
}

fn end_seconds(thread: &Thread) -> i64 {
    match &thread.saved().last().unwrap().schedule.time_based {
        TimeBasedSchedule::OneTimeSchedule { start_at, end_at } => {
            let parse = |t: &String| chrono::DateTime::parse_from_rfc3339(t).unwrap();
            (parse(end_at) - parse(start_at)).num_seconds()
        }
        other => panic!("not a one time schedule: {other:?}"),
    }
}

/// AC-008: "yes to a first rule asks for the target kind not a site"
#[test]
fn yes_to_a_first_rule_asks_for_the_target_kind_not_a_site() {
    let _lock = serial();
    let mut none = Thread::open();
    assert_eq!(none.say("Do I have any rules?"), NO_RULES);
    assert!(labels(&none).is_empty(), "an offer is answered in words, so it has no buttons");
    assert_eq!(none.say("Yes"), "What target should I use?");
    assert_eq!(labels(&none), KIND_OPTIONS);
    assert!(none.saved().is_empty(), "asking saves nothing");

    // "No thanks" ends the offer: nothing is asked next and nothing is saved.
    let mut declined = Thread::open();
    assert_eq!(declined.say("Do I have any rules?"), NO_RULES);
    declined.say("No thanks");
    assert_eq!(declined.open_node(), None, "no question is left open");
    assert!(declined.saved().is_empty());

    // A rule that is saved but off still counts as a rule, so no first rule is offered.
    let mut off = Thread::with(vec![site_rule("a", "Block YouTube", &["youtube.com"], false)]);
    let reply = off.say("Do I have any rules?");
    assert_eq!(reply, "You have 1 rule. You can manage it below, or ask me to make a change.");
    assert!(labels(&off).is_empty(), "no yes or no is offered");

    // A bare "block something" asks for the kind too, not for a site.
    let mut bare = Thread::open();
    assert_eq!(bare.say("Block something"), "What target should I use?");
    assert_eq!(labels(&bare), KIND_OPTIONS);
    println!("yes to a first rule asks for the target kind not a site: ok");
}

/// AC-009: "spoken target kinds pick the right next question"
#[test]
fn spoken_target_kinds_pick_the_right_next_question() {
    let _lock = serial();
    let cases = [
        ("apps", "What kind of app rule should I use?"),
        ("websites", "What kind of website rule should I use?"),
        ("whole device", "What should the device do?"),
        ("an app", "What kind of app rule should I use?"),
        ("a website", "What kind of website rule should I use?"),
        ("Whole Device", "What should the device do?"),
    ];
    for (said, asks) in cases {
        let mut thread = at_kind_question();
        assert_eq!(thread.say(said), asks, "said: {said}");
    }
    // Anything else asks again once.
    let mut thread = at_kind_question();
    assert_eq!(thread.say("purple"), "What target should I use?");
    assert_eq!(thread.open_node().as_deref(), Some("ask_target_kind"));
    // "No" and "never mind" end it.
    for said in ["No", "never mind"] {
        let mut thread = at_kind_question();
        let reply = thread.say(said);
        assert!(spec::default_spec().lists["general.cancel"].contains(&reply), "said: {said}, got: {reply}");
        assert_eq!(thread.open_node(), None);
        assert!(thread.saved().is_empty());
    }
    println!("spoken target kinds pick the right next question: ok");
}

/// AC-010: "each target kind asks its own question with its own options"
#[test]
fn each_target_kind_asks_its_own_question_with_its_own_options() {
    let _lock = serial();
    let mut site = at_kind_question();
    assert_eq!(site.say("websites"), "What kind of website rule should I use?");
    assert_eq!(site.say("specific websites"), "Which websites should I use?");
    let site_options = options(&site);
    let tail: Vec<_> = site_options.iter().rev().take(2).rev().cloned().collect();
    assert_eq!(tail, [("Type websites…".into(), "type".into()), ("Upload site list…".into(), "upload".into())]);

    // Six apps are installed: all six are offered, the running one first.
    let mut app = at_kind_question();
    let names = ["Alpha", "Bravo", "Charlie", "Delta", "Echo", "Foxtrot"];
    let installed: Vec<(&str, String)> = names.iter().map(|n| (*n, format!("com.test.{n}"))).collect();
    let refs: Vec<(&str, &str)> = installed.iter().map(|(n, id)| (*n, id.as_str())).collect();
    app.install(&refs, &["Foxtrot"]);
    assert_eq!(app.say("apps"), "What kind of app rule should I use?");
    assert_eq!(app.say("specific apps"), "Which apps should I use?");
    let offered = labels(&app);
    assert_eq!(offered.len(), 7, "{offered:?}");
    assert_eq!(offered[0], "Foxtrot", "running apps first");
    assert_eq!(offered[1], "Alpha", "then A to Z");
    assert_eq!(offered[6], "Type app name…");

    let mut pack = at_kind_question();
    pack.say("websites");
    assert_eq!(pack.say("topic detected websites"), "Which topic should I use?");
    let packs = labels(&pack);
    let blocks: Vec<_> = leko_core::models::POLICY_PACKS.iter().filter(|p| p.kind == leko_core::models::PackKind::Block).collect();
    assert_eq!(packs.len(), blocks.len() + 1);
    assert_eq!(packs.last().unwrap(), "Type topic…");
    assert_eq!(packs[0], blocks[0].display_name());

    let mut custom = at_kind_question();
    custom.say("websites");
    assert_eq!(custom.say("custom website rule"), "What topic should the custom rule use?");
    assert_eq!(labels(&custom), ["Type custom rule…", "Upload topic list…"]);

    // A spoken name gives the same answer as a tap or typed text.
    let named = [("specific websites", "pick_site", "Reddit"), ("custom website rule", "speak_custom", "gambling")];
    for (kind, node, name) in named {
        let (mut spoken, mut typed) = (at_kind_question(), at_kind_question());
        for thread in [&mut spoken, &mut typed] {
            thread.say("websites");
            thread.say(kind);
        }
        let by_voice = spoken.say(name);
        let by_pick = typed.pick(Some(node), name).expect("the node is open");
        assert_eq!(by_voice, by_pick, "{node}");
        assert!(by_voice.starts_with("What schedule should I use for"), "{by_voice}");
    }
    println!("each target kind asks its own question with its own options: ok");
}

/// Walks one target path (the two kind answers) to the schedule question and answers it with `length`.
fn through_schedule(kind: &str, name: &str, length: &str) -> (Thread, String, String) {
    let mut thread = at_kind_question();
    thread.install(&[("Steam", "com.valvesoftware.steam")], &[]);
    let (pillar, rung) = kind.split_once('/').expect("pillar/rung");
    thread.say(pillar);
    thread.say(rung);
    let asked = thread.say(name);
    assert_eq!(thread.open_node().as_deref(), Some("ask_schedule"), "{asked}");
    let mut applied = thread.say(length);
    // Guided setup asks for the penalty (apps) and the rule name before it saves; Force Close and the
    // suggested name keep these checks as they were.
    if thread.open_node().as_deref() == Some("ask_penalty") {
        thread.say("force close");
    }
    if thread.open_node().as_deref() == Some("ask_rule_name") {
        applied = thread.say("use suggested name");
    }
    // The review stage holds the rule until Save Rule.
    if thread.open_node().as_deref() == Some("review_rule") {
        applied = thread.say("save rule");
    }
    (thread, asked, applied)
}

/// AC-011: "the schedule question applies the rule for every target kind"
#[test]
fn the_schedule_question_applies_the_rule_for_every_target_kind() {
    let _lock = serial();
    let pack = leko_core::models::POLICY_PACKS[0].display_name();
    let kinds = [
        ("websites/specific websites", "Reddit"),
        ("apps/specific apps", "Steam"),
        ("websites/topic detected websites", pack),
        ("websites/custom website rule", "gambling"),
    ];
    for (kind, name) in kinds {
        let (thread, asked, applied) = through_schedule(kind, name, "one hour");
        let target_text = asked.strip_prefix("What schedule should I use for ").and_then(|t| t.strip_suffix('?')).unwrap();
        assert_eq!(asked, spec::node_say("ask_schedule", &[("target", target_text)]), "{kind}");
        assert!(applied.starts_with("Blocked "), "{kind}: {applied}");
        assert!(applied.ends_with('.'), "{kind}: {applied}");
        assert_eq!(thread.saved().len(), 1, "{kind}: one rule is saved");
        assert_eq!(thread.open_node().as_deref(), Some("rule_applied"), "{kind}");
        assert_eq!(labels(&thread), ["Add Seal", "Add Pass", "Undo", "Show Rules"], "{kind}");
        assert_eq!(end_seconds(&thread), 3600, "{kind}");
    }
    // A tapped schedule option works like the spoken length.
    let mut tapped = at_kind_question();
    tapped.say("websites");
    tapped.say("specific websites");
    tapped.say("Reddit");
    assert_eq!(tapped.pick(Some("ask_schedule"), "2 hours").expect("open"), spec::node_say("ask_rule_name", &[("suggested", "Reddit"), ("default", "Rule 001")]));
    tapped.pick(Some("ask_rule_name"), "Use suggested name").expect("open");
    let reply = tapped.pick(Some("review_rule"), "Save Rule").expect("open");
    assert!(reply.starts_with("Blocked Reddit"), "{reply}");
    assert_eq!(end_seconds(&tapped), 7200);
    println!("the schedule question applies the rule for every target kind: ok");
}

/// AC-012: "after a rule is made add seal is offered and voice follow ups still work"
#[test]
fn after_a_rule_is_made_add_seal_is_offered_and_voice_follow_ups_still_work() {
    let _lock = serial();
    let (mut thread, _, applied) = through_schedule("websites/specific websites", "Reddit", "one hour");
    assert!(applied.starts_with("Blocked Reddit"), "{applied}");
    assert_eq!(labels(&thread), ["Add Seal", "Add Pass", "Undo", "Show Rules"]);

    let longer = thread.say("Make it 3 hours");
    assert!(longer.starts_with("Blocked") || longer.contains("3 hours"), "{longer}");
    assert_eq!(end_seconds(&thread), 3 * 3600);

    thread.say("Add YouTube too");
    let sites = |t: &Thread| match &t.saved()[0].target {
        leko_core::models::Target::SpecificWebsites { sites } => sites.clone(),
        other => panic!("{other:?}"),
    };
    assert_eq!(sites(&thread), ["reddit.com", "youtube.com"]);

    thread.say("Undo that");
    assert_eq!(sites(&thread), ["reddit.com"], "undo takes the last change back");

    // Saying "add seal" starts the seal flow, with no site question in the way.
    let (mut sealing, _, _) = through_schedule("websites/specific websites", "Reddit", "one hour");
    let ask = sealing.pick(Some("rule_applied"), "Add Seal").expect("rule_applied is open");
    assert!(!ask.contains("Which website"), "{ask}");
    println!("after a rule is made add seal is offered and voice follow ups still work: ok");
}

/// AC-019: "both voice seal paths use one ten minute countdown"
#[test]
fn both_voice_seal_paths_use_one_ten_minute_countdown() {
    let _lock = serial();
    assert_eq!(VOICE_SEAL_SECONDS, 600);
    assert_eq!(
        spec::say("seal.sealed_countdown", &[("name", "Block Reddit")]),
        "Sealed Block Reddit with a 10 minute countdown seal."
    );
    let source = spec::DEFAULT_SOURCE.to_lowercase();
    for old in ["5 minute", "five minute", "5-minute", "five-minute", "300 second"] {
        let standalone = source.match_indices(old).any(|(at, _)| !source[..at].ends_with(|c: char| c.is_ascii_digit()));
        assert!(!standalone, "the default words still say `{old}`");
    }

    // A rule made for an hour is sealed until that hour ends, not by a countdown.
    let (mut timed, _, _) = through_schedule("websites/specific websites", "Reddit", "one hour");
    let ask = timed.pick(Some("rule_applied"), "Add Seal").expect("rule_applied is open");
    assert!(ask.contains("Active Schedule Seal") && ask.ends_with("Which seal should I use?"), "{ask}");
    assert!(timed.say("active schedule seal").starts_with("Sealed "));
    assert!(matches!(timed.saved()[0].seal, Seal::ActiveScheduleSeal { .. }));

    // Path one: the question and its yes, for a rule with no end.
    let mut existing = Thread::with(vec![site_rule("r", "Block Reddit", &["reddit.com"], true)]);
    let ask = existing.say("Seal Block Reddit");
    assert!(ask.contains("10 minute countdown seal"), "{ask}");
    let done = existing.say("Yes");
    assert!(done.contains("10 minute countdown"), "{done}");
    assert_countdown(&existing);

    // Path two: the direct spoken change that goes straight through the seal gate.
    let direct = Thread::with(vec![site_rule("r", "Block Reddit", &["reddit.com"], true)]);
    let done = leko_voice::seal_gate::run_at("seal block reddit", Some("reddit.com".into()), &direct.rules, &crate::scripted_thread::start_now())
        .expect("a reply");
    assert!(done.to_lowercase().contains("seal"), "{done}");
    assert_countdown(&direct);
    println!("both voice seal paths use one ten minute countdown: ok");
}

fn assert_countdown(thread: &Thread) {
    match &thread.saved()[0].seal {
        Seal::CountdownSeal { wait_seconds, .. } => assert_eq!(*wait_seconds, 600),
        other => panic!("not a countdown seal: {other:?}"),
    }
}
