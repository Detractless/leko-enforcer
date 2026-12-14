//! glide-layer-bench-and-routing: the help sub labels, the absent chat log, Stage 0 and the
//! exact parsers in front of it, all with mock routers.

use std::collections::BTreeMap;

use leko_glide::scoring::Scorer;
use leko_glide::{route_turn, ChoiceRequest, ChoiceResult, DecisionError, NoulRequest, NoulResult, Prompter};
use leko_voice::dialog::{spec, RuleDraft, Dialog, FRAME_CHARS};

use crate::scripted_router::{ScriptedRouter, Thread};
use crate::thread_with_draft;

/// A block still being built: the site is known and the length is not.
fn thread_building() -> Thread {
    let mut thread = Thread::open();
    assert_eq!(thread.say("I want to block something"), spec::node_say("ask_target_kind", &[]));
    assert_eq!(thread.say("YouTube Shorts"), spec::node_say("ask_schedule", &[("target", "YouTube Shorts")]));
    thread
}

/// Picks the first preferred label a stage offers, leading the runner-up by `lead`; every other
/// stage goes to the scripted router. Every prompt lands in `inner.seen`.
struct Picks {
    prefer: Vec<&'static str>,
    lead: f64,
    inner: ScriptedRouter,
}

impl Picks {
    fn new(prefer: &[&'static str], lead: f64) -> Picks {
        Picks { prefer: prefer.to_vec(), lead, inner: ScriptedRouter::default() }
    }
}

impl Scorer for Picks {
    fn score_choice(&self, req: &ChoiceRequest) -> Result<ChoiceResult, DecisionError> {
        let Some(pick) = self.prefer.iter().find(|p| req.options.iter().any(|(k, _)| k == *p)) else {
            return self.inner.score_choice(req);
        };
        self.inner.seen.lock().unwrap().push(req.clone());
        let runner = req.options.iter().map(|(k, _)| k).find(|k| k != pick).cloned().unwrap_or_default();
        let mut probabilities = BTreeMap::new();
        for (key, _) in &req.options {
            let p = if key == pick { 0.5 + self.lead / 2.0 } else if *key == runner { 0.5 - self.lead / 2.0 } else { 0.0 };
            probabilities.insert(key.clone(), p);
        }
        Ok(ChoiceResult { predicted: pick.to_string(), probabilities, margin: self.lead, latency_ms: 0.0 })
    }

    fn score_noul(&self, _req: &NoulRequest) -> Result<NoulResult, DecisionError> {
        Ok(NoulResult { noul: 0.1, confidence: 0.8, latency_ms: 0.0 })
    }
}

fn render(seen: &[ChoiceRequest]) -> Vec<String> {
    let prompter = Prompter::default_codes();
    seen.iter().map(|q| prompter.format_choice(q).unwrap()).collect()
}

fn is_stage0(q: &ChoiceRequest) -> bool {
    q.options.iter().any(|(k, _)| k == "new_topic")
}

/// The prompts the same phrase sends as the first turn of a fresh thread.
fn first_turn_prompts(text: &str) -> Vec<String> {
    let mut fresh = Thread::open();
    fresh.say(text);
    let seen = fresh.router.seen.lock().unwrap();
    render(&seen)
}

/// "help sub labels reach their own reply branch"
#[test]
fn help_sub_labels_reach_their_own_reply_branch() {
    let mut replies = Vec::new();
    let focus_help = spec::node_say("focus_rule", &[("sites", "YouTube and Reddit")]);
    for (sub, want) in [("explain_term", spec::say("terms.menu", &[])), ("ask_capability", spec::say("general.capability", &[])), ("practical_focus_help", focus_help)] {
        let router = Picks::new(&["in_scope_blocker_or_habits", "conversation_or_help", sub], 0.8);
        let mut thread = Thread::open();
        let result = thread.turn_with(&router, "Help me out with this please");
        let speech = result.speech.unwrap_or_default();
        assert_eq!(result.predicted, "conversation_or_help", "{sub}");
        assert_eq!(speech, want, "{sub} reaches its own branch");
        assert_ne!(speech, spec::say("general.coaching", &[]),"{sub} no longer gets the Take a breath reply");
        replies.push(speech);
    }
    replies.dedup();
    assert_eq!(replies.len(), 3, "three distinct replies: {replies:?}");
    println!("help sub labels reach their own reply branch: ok");
}

/// "the raw chat log never reaches a router prompt"
#[test]
fn the_raw_chat_log_never_reaches_a_router_prompt() {
    let phrases = [
        "I want to block something", "YouTube Shorts", "What can you do?", "for two hours", "Add Reddit too",
        "yes", "Make the block longer", "What is a seal?", "weather number 1", "Block TikTok for an hour",
        "Can you help me focus?", "Drop Reddit from the block", "What rules do I have?", "weather number 2",
    ];
    let mut thread = Thread::open();
    for (n, text) in phrases.iter().enumerate() {
        assert_eq!(thread.ctx.dialog.history.len(), n.min(12), "history length before turn {n}");
        thread.say(text);
        for prompt in render(&thread.router.seen.lock().unwrap()) {
            for banned in ["Earlier in this conversation", "User:", "Maeve:"] {
                assert!(!prompt.contains(banned), "turn {n} ({text}) sent {banned:?}: {prompt}");
            }
        }
    }
    println!("the raw chat log never reaches a router prompt: ok");
}

/// "stage 0 runs only with an open frame and a first turn is unchanged"
#[test]
fn stage_0_runs_only_with_an_open_frame_and_a_first_turn_is_unchanged() {
    // No frame, even with turns in the history: the same calls with the same prompts.
    let mut thread = Thread::open();
    thread.say("weather number 1");
    for text in ["What can you do?", "weather number 2", "Block Reddit for two hours"] {
        thread.router.seen.lock().unwrap().clear();
        thread.say(text);
        let direct = ScriptedRouter::default();
        route_turn(&direct, &leko_voice::spoken_to_written::normalize_written_text(text), "tier1_outcome", "").unwrap();
        let ours = thread.router.seen.lock().unwrap().clone();
        assert!(!ours.iter().any(is_stage0), "{text}: no Stage 0 without a frame");
        assert_eq!(render(&ours), render(&direct.seen.lock().unwrap()), "{text}: byte for byte the first turn prompts");
    }

    // An open draft: exactly one Stage 0 call first, fed the short summary.
    let mut thread = thread_with_draft();
    thread.router.seen.lock().unwrap().clear();
    thread.say("Change the length to three hours");
    let seen = thread.router.seen.lock().unwrap().clone();
    assert!(is_stage0(&seen[0]) && seen.iter().filter(|q| is_stage0(q)).count() == 1, "one Stage 0 call");
    let summary = seen[0].state.strip_prefix("Open: ").and_then(|s| s.split("\nLatest words: ").next()).unwrap();
    // Rewritten by setup-aware-dialogue-and-actions: the complete command was applied at once.
    assert!(summary.starts_with("A block of YouTube Shorts for 2 hours was applied earlier in this thread."), "{summary}");
    assert!(summary.chars().count() <= FRAME_CHARS);

    // A draft with many sites is still cut to the limit; nothing open means no summary.
    let sites = (1..=20).map(|n| format!("site{n}.com")).collect();
    let mut big = Dialog::default();
    big.frame.draft = Some(RuleDraft { sites, minutes: Some(90), ..RuleDraft::default() });
    assert_eq!(big.frame_summary(None).unwrap().chars().count(), FRAME_CHARS);
    assert_eq!(Dialog::default().frame_summary(None), None);
    assert!(Dialog::default().frame_summary(Some("Block Steam")).unwrap().starts_with("A change is waiting for a yes"));
    println!("stage 0 runs only with an open frame and a first turn is unchanged: ok");
}

/// "a topic switch routes with first turn prompts and changes nothing pending"
#[test]
fn a_topic_switch_routes_with_first_turn_prompts_and_changes_nothing_pending() {
    // A clear new topic, an unsure follow up and one-word noise, each on a pending draft.
    let cases = [("new_topic", 0.8, "Block Reddit for one hour"), ("changes_current", 0.10, "Change the length to three hours"), ("new_topic", 0.8, "Um.")];
    // Rewritten by setup-aware-dialogue-and-actions: a complete command now applies at once, so
    // the pending draft here is one still being built.
    for (label, lead, text) in cases {
        let mut thread = thread_building();
        let before = thread.draft();
        let router = Picks::new(&[label], lead);
        thread.turn_with(&router, text);
        let seen = router.inner.seen.lock().unwrap().clone();
        assert!(is_stage0(&seen[0]), "{text}: Stage 0 ran first");
        assert_eq!(render(&seen[1..]), first_turn_prompts(text), "{text}: first turn prompts after Stage 0");
        assert_eq!(thread.ctx.dialog.frame.draft.as_ref(), Some(&before), "{text}: the pending draft is unchanged");
    }

    // An unsure Stage 0 on an applied block leaves the saved rule as it was.
    let mut thread = thread_with_draft();
    let saved = std::fs::read(&thread.rules).unwrap();
    let router = Picks::new(&["changes_current"], 0.10);
    thread.turn_with(&router, "Change the length to three hours");
    assert_eq!(std::fs::read(&thread.rules).unwrap(), saved, "the earlier rule is unchanged");
    assert_eq!(thread.draft().minutes, Some(120));
    println!("a topic switch routes with first turn prompts and changes nothing pending: ok");
}

/// "plain yes no and length answers skip stage 0"
#[test]
fn plain_yes_no_and_length_answers_skip_stage_0() {
    let mut thread = Thread::open();
    assert_eq!(thread.say("I want to block something"), spec::node_say("ask_target_kind", &[]));
    thread.say("YouTube");
    assert_eq!(thread.draft().sites, vec!["youtube.com"]);
    let calls = thread.router.seen.lock().unwrap().len();
    // Rewritten by setup-aware-dialogue-and-actions: the length question offers "until you turn
    // it off", and a plain length completes the block and applies it at once.
    assert_eq!(thread.say("yes"), spec::node_say("ask_schedule", &[("target", "YouTube")]),"a yes on an unfinished draft asks for the rest");
    // The guided flow now asks for the rule name before it saves (the penalty is for apps only).
    thread.say("for two hours");
    assert_eq!(thread.ctx.dialog.frame.open.as_deref(), Some("ask_rule_name"));
    thread.say("use suggested name");
    assert!(thread.say("save rule").starts_with("Blocked YouTube for 2 hours, until "));
    assert_eq!(thread.router.seen.lock().unwrap().len(), calls, "no model call for yes or a length");

    for text in ["no", "cancel"] {
        let mut thread = thread_building();
        let calls = thread.router.seen.lock().unwrap().len();
        assert!(spec::default_spec().lists["general.cancel"].contains(&thread.say(text)));
        assert!(thread.ctx.dialog.frame.draft.is_none(), "{text} drops the draft");
        assert_eq!(thread.router.seen.lock().unwrap().len(), calls, "{text}: no model call");
    }
    println!("plain yes no and length answers skip stage 0: ok");
}
