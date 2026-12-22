//! Exercises rated turns through the production text pipeline and a local Q8 scorer.
#[path = "../dialogue_spec/scripted_thread.rs"]
#[allow(dead_code)]
mod scripted_thread;

use std::path::{Path, PathBuf};
use leko_glide::types::{ExecutionProvider, GlideConfig};
use leko_glide::GlideEngine;
use leko_voice::dialog::rule_draft::RuleDraft;
use leko_voice::replies::handle_text_turn;
use leko_voice::workers::TtsBackend;
use scripted_thread::{site_rule, Thread};

struct Silent;
impl TtsBackend for Silent {
    fn speak(&self, _: &str) -> Result<(), String> { Ok(()) }
    fn is_loaded(&self) -> bool { false }
    fn unload(&self) {}
}

struct Case {
    id: &'static str,
    waiting: Option<&'static str>,
    text: &'static str,
    expected: &'static str,
}

const CASES: &[Case] = &[
    Case { id: "cancel", waiting: Some("ask_target_kind"), text: "None, never mind.", expected: "no changes made" },
    Case { id: "pass_types", waiting: Some("ask_target_kind"), text: "What types of passes are there?", expected: "rest of the day" },
    Case { id: "app_info", waiting: Some("ask_target_kind"), text: "What is FluidVoice?", expected: "is an app" },
    Case { id: "list_rules", waiting: None, text: "what are my rules", expected: "rule" },
    Case { id: "add_target", waiting: None, text: "I would like to add a target.", expected: "target" },
    Case { id: "set_up_target", waiting: None, text: "I would like to set up a target.", expected: "target" },
    Case { id: "term_menu", waiting: None, text: "What else can you explain?", expected: "I can explain" },
    Case { id: "seal_types", waiting: None, text: "What types of seals are there?", expected: "countdown" },
    Case { id: "target_types", waiting: None, text: "What types of targets are there?", expected: "Whole Device" },
    Case { id: "capability", waiting: None, text: "Hey there, I think I might want to block something. Can you help with that?", expected: "target" },
    Case { id: "app_kind", waiting: None, text: "An app.", expected: "app" },
    Case { id: "zero_limit", waiting: Some("ask_time_limit"), text: "0 minutes", expected: "" },
    Case { id: "delete_all", waiting: None, text: "Delete all rules.", expected: "Rule 012" },
    Case { id: "usage", waiting: None, text: "What does my usage look like?", expected: "" },
    Case { id: "multi_slot", waiting: None, text: "Add a rule for chatgpt.com, I want it limited to five minutes of usability per day with no seal.", expected: "chatgpt.com" },
    Case { id: "specific_apps", waiting: None, text: "What is specific apps?", expected: "apps" },
    Case { id: "unhandled_create", waiting: None, text: "I would like to create an app role.", expected: "app rule" },
    Case { id: "add_seal", waiting: Some("rule_applied"), text: "Add Seal", expected: "seal" },
];

/// One row of `rated_down.toml`, the status list of every thumbs down.
#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct Row {
    turn: u64,
    rated: String,
    state: String,
    said: String,
    #[serde(default)]
    case: String,
    #[serde(default)]
    earlier: Vec<String>,
    #[serde(default)]
    expect: String,
    #[serde(default)]
    never: String,
    #[serde(default)]
    open: String,
    #[serde(default)]
    days: usize,
    /// The thread starts with a second rule, Block Reddit, for sentences such as "both".
    #[serde(default)]
    two_rules: bool,
}

#[derive(serde::Deserialize)]
struct StatusList {
    row: Vec<Row>,
}

/// One row of `abilities.toml`, the list of what Maeve can do that the Teacher is shown.
#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct Ability {
    does: String,
    label: String,
    say: String,
    expect: String,
    #[serde(default)]
    open: String,
    #[serde(default)]
    days: usize,
}

#[derive(serde::Deserialize)]
struct Abilities {
    ability: Vec<Ability>,
}

/// Says the sentences in order on a fresh thread with one rule, or two. Gives the last reply,
/// the open question afterwards and the days of a usage card.
fn replay(scorer: &GlideEngine, sentences: &[&String], two_rules: bool) -> (String, String, usize) {
    let mut rules = vec![site_rule("012", "Rule 012", &["example.com"], true)];
    rules.extend(two_rules.then(|| site_rule("013", "Block Reddit", &["reddit.com"], true)));
    let mut thread = Thread::with(rules);
    thread.install(&[("FluidVoice", "org.example.fluidvoice")], &[]);
    let empty = Path::new("");
    let mut reply = String::new();
    for text in sentences {
        reply = handle_text_turn(scorer, &Silent, &mut thread.ctx, text, &thread.rules, empty, empty, None).unwrap().speech.unwrap_or_default();
    }
    let frame = &thread.ctx.dialog.frame;
    let days = frame.payload.as_ref().and_then(|card| card["usage_card"]["days"].as_array().map(Vec::len)).unwrap_or(0);
    (reply, frame.open.clone().unwrap_or_default(), days)
}

/// Says every model sentence of the abilities list in a real turn. A sentence the Teacher is told
/// works must work, so each one that fails is a problem.
fn replay_abilities(scorer: &GlideEngine) -> Vec<String> {
    let list: Abilities = toml::from_str(include_str!("../../dialogue/abilities.toml")).expect("abilities.toml reads");
    let mut problems = Vec::new();
    for row in &list.ability {
        let (reply, open, days) = replay(scorer, &[&row.say], false);
        let known = leko_voice::teacher::prompt::ROUTE_LABELS.contains(&row.label.as_str()) && !row.does.is_empty();
        let passes = known && !reply.is_empty() && reply != "Done." && reply.to_lowercase().contains(&row.expect.to_lowercase())
            && (row.open.is_empty() || row.open == open) && (row.days == 0 || row.days == days);
        println!("ABILITY {}", serde_json::json!({"label":row.label, "say":row.say, "reply":reply, "open":open, "days":days, "pass":passes}));
        if !passes {
            problems.push(format!("{:?} does not work: {reply:?} (open {open:?}, {days} days)", row.say));
        }
    }
    println!("ABILITIES {} sentences, {} work", list.ability.len(), list.ability.len() - problems.len());
    problems
}

/// Replays the status list. A "fixed" row that fails and an "open" row that passes are both
/// problems, so the list always says what the current build does.
fn replay_status_list(scorer: &GlideEngine) -> Vec<String> {
    let list: StatusList = toml::from_str(include_str!("rated_down.toml")).expect("rated_down.toml reads");
    let mut problems = Vec::new();
    let count = |state: &str| list.row.iter().filter(|row| row.state == state).count();
    for row in &list.row {
        if !["fixed", "open", "not_understanding"].contains(&row.state.as_str()) {
            problems.push(format!("turn {}: unknown state {:?}", row.turn, row.state));
        }
        if row.state == "not_understanding" {
            continue;
        }
        if !row.case.is_empty() {
            if !CASES.iter().any(|case| case.id == row.case) {
                problems.push(format!("turn {}: no case {:?}", row.turn, row.case));
            }
            continue;
        }
        let sentences: Vec<&String> = row.earlier.iter().chain([&row.said]).collect();
        let started = std::time::Instant::now();
        let (reply, open, days) = replay(scorer, &sentences, row.two_rules);
        let ms = started.elapsed().as_millis() as u64;
        let lower = reply.to_lowercase();
        let passes = !reply.is_empty() && reply != "Done." && lower.contains(&row.expect.to_lowercase())
            && (row.never.is_empty() || !lower.contains(&row.never.to_lowercase()))
            && (row.open.is_empty() || row.open == open) && (row.days == 0 || row.days == days);
        println!("RATED {}", serde_json::json!({"turn":row.turn, "rated":row.rated, "state":row.state, "user":row.said,
                 "reply":reply, "open":open, "days":days, "ms":ms, "pass":passes}));
        if passes != (row.state == "fixed") {
            problems.push(format!("turn {} {:?} is marked {} but {}", row.turn, row.said, row.state, if passes { "passes" } else { "fails" }));
        }
    }
    println!("STATUS LIST {} rows: {} fixed, {} open, {} not understanding", list.row.len(), count("fixed"), count("open"), count("not_understanding"));
    // With the saved ratings file named, a thumbs down that has no row yet is listed.
    if let Some(text) = std::env::var_os("LEKO_RATINGS_FILE").and_then(|path| std::fs::read_to_string(path).ok()) {
        let rated: Vec<serde_json::Value> = text.lines().filter_map(|line| serde_json::from_str(line).ok()).collect();
        let down = rated.iter().filter(|r| r["rating"] == "down").filter_map(|r| r["turn_id"].as_u64());
        let missing: std::collections::BTreeSet<u64> = down.filter(|turn| !list.row.iter().any(|row| row.turn == *turn)).collect();
        println!("NOT IN THE LIST YET {missing:?}");
    }
    problems
}

#[test]
fn historical_turns_on_q8() {
    let Some(model) = std::env::var_os("LEKO_TRACK_A_Q8_DIR") else {
        eprintln!("Not run: set LEKO_TRACK_A_Q8_DIR to an isolated Q8 model folder");
        return;
    };
    let scorer = GlideEngine::open(GlideConfig {
        model_dir: Some(PathBuf::from(model)),
        execution_provider: ExecutionProvider::default_for_platform(),
        idle_timeout: None,
        verify_sha256: false,
        ..GlideConfig::default()
    }).unwrap();
    scorer.ensure_loaded().unwrap();
    assert_eq!(scorer.msi_weights_kind(), Some("q8"));
    let mut failures = Vec::new();

    for case in CASES {
        let mut thread = Thread::with(vec![site_rule("012", "Rule 012", &["example.com"], true)]);
        thread.install(&[("FluidVoice", "org.example.fluidvoice")], &[]);
        let frame = &mut thread.ctx.dialog.frame;
        frame.open = case.waiting.map(str::to_owned);
        if case.waiting == Some("ask_target_kind") {
            frame.draft = Some(RuleDraft::default());
        }
        if case.id == "zero_limit" {
            frame.draft = Some(RuleDraft { sites: vec!["example.com".into()], ..Default::default() });
        }
        if case.id == "add_seal" {
            frame.last_rule_id = Some("012".into());
        }
        let empty = Path::new("");
        let result = handle_text_turn(scorer.as_ref(), &Silent, &mut thread.ctx, case.text, &thread.rules, empty, empty, None).unwrap();
        let reply = result.speech.unwrap_or_default();
        let frame = &thread.ctx.dialog.frame;
        let draft_json = frame.draft.as_ref().and_then(|draft| draft.usage.as_ref())
            .map(|usage| serde_json::to_string(usage).unwrap()).unwrap_or_default();
        let passes = !reply.is_empty() && reply.to_lowercase().contains(&case.expected.to_lowercase()) && reply != "Done.";
        let state_ok = match case.id {
            "cancel" => frame.open.is_none() && frame.draft.is_none(),
            "app_info" => frame.open.as_deref() == case.waiting && frame.draft.as_ref().is_some_and(|d| d.apps.is_empty()),
            "zero_limit" => draft_json.contains("\"minutes\":0"),
            "term_menu" => result.predicted == "explain_term",
            "usage" => frame.open.as_deref() == Some("usage_card"),
            "multi_slot" => frame.draft.as_ref().is_some_and(|draft| draft.sites == ["chatgpt.com"])
                && draft_json.contains("\"minutes\":5") && !reply.contains("10 minute"),
            "list_rules" => frame.payload.as_ref().is_some_and(|card| card["rules_table"]["rows"].to_string().contains("Rule 012")),
            "add_seal" => reply.ends_with("Which seal should I use?") && frame.pending_question.is_some(),
            "delete_all" => frame.open.as_deref() == Some("confirm_delete_all"),
            _ => true,
        };
        println!("REPLAY {}", serde_json::json!({"id":case.id, "waiting":case.waiting, "user":case.text,
                 "reply":reply, "pass":passes && state_ok, "exact_historical_rule_store":false}));
        if !passes || !state_ok {
            failures.push(case.id);
        }
        if case.id == "multi_slot" {
            assert_eq!(thread.saved().len(), 1, "new rule must await review");
            for answer in ["Use suggested name", "Save Rule"] {
                handle_text_turn(scorer.as_ref(), &Silent, &mut thread.ctx, answer, &thread.rules, empty, empty, None).unwrap();
            }
            let saved = thread.saved();
            assert_eq!(saved.len(), 2);
            let rule = saved.iter().find(|rule| rule.id != "012").unwrap();
            assert_eq!(rule.target, leko_core::models::Target::SpecificWebsites { sites: vec!["chatgpt.com".into()] });
            assert_eq!(rule.seal, leko_core::models::Seal::NoSeal);
            assert!(matches!(rule.schedule.usage_based,
                Some(leko_core::models::UsageLimit::TimeLimit { minutes: 5, period: leko_core::models::Period::Daily, .. })));
        }
    }
    assert!(failures.is_empty(), "Failed historical cases: {failures:?}");
    let problems = replay_status_list(scorer.as_ref());
    assert!(problems.is_empty(), "The status list is out of date: {problems:#?}");
    let problems = replay_abilities(scorer.as_ref());
    assert!(problems.is_empty(), "The abilities list names sentences that do not work: {problems:#?}");

    for (answer, expected) in [
        ("10 minute countdown", leko_core::models::Seal::CountdownSeal { wait_seconds: 600, unseal_requested_at: None }),
        ("never mind", leko_core::models::Seal::NoSeal),
        ("delay", leko_core::models::Seal::QueuedDelaySeal { delay_seconds: 300, pending_edits: Vec::new() }),
    ] {
        let mut thread = Thread::with(vec![
            site_rule("012", "Rule 012", &["example.com"], true),
            site_rule("013", "Other rule", &["example.org"], true),
        ]);
        let frame = &mut thread.ctx.dialog.frame;
        frame.open = Some("rule_applied".into());
        frame.last_rule_id = Some("012".into());
        let empty = Path::new("");
        let say = |thread: &mut Thread, text: &str| {
            handle_text_turn(scorer.as_ref(), &Silent, &mut thread.ctx, text, &thread.rules, empty, empty, None)
                .unwrap().speech.unwrap()
        };
        let first = say(&mut thread, "Add Seal");
        assert!(first.ends_with("Which seal should I use?"));
        assert_eq!(thread.saved()[0].seal, leko_core::models::Seal::NoSeal);
        assert!(thread.ctx.dialog.frame.pending_question.is_some());
        thread.ctx.dialog.frame.last_rule_id = Some("013".into());
        let second = say(&mut thread, answer);
        println!("SEAL TRANSCRIPT {first:?} -> {answer:?} -> {second:?}");
        if answer == "delay" {
            assert!(second.contains("How long"));
            assert_eq!(thread.saved()[0].seal, leko_core::models::Seal::NoSeal);
            println!("SEAL DURATION {:?}", say(&mut thread, "5 minutes"));
        }
        let rules = thread.saved();
        assert_eq!(rules[0].seal, expected);
        assert_eq!(rules[1].seal, leko_core::models::Seal::NoSeal);
        assert!(thread.ctx.dialog.frame.pending_question.is_none());
    }

    let mut interrupted = Thread::open();
    let draft = RuleDraft { sites: vec!["example.com".into()], ..Default::default() };
    interrupted.ctx.dialog.frame.open = Some("ask_schedule".into());
    interrupted.ctx.dialog.frame.draft = Some(draft.clone());
    let empty = Path::new("");
    handle_text_turn(scorer.as_ref(), &Silent, &mut interrupted.ctx, "Turn off the, um.",
        &interrupted.rules, empty, empty, None).unwrap();
    assert_eq!(interrupted.ctx.dialog.frame.draft.as_ref(), Some(&draft));
    assert!(interrupted.saved().is_empty());

}
