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
