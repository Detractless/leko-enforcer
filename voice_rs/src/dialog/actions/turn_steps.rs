//! One turn through the dialogue frame. Before routing, a yes, a no or a plain length answers
//! the waiting question or draft with no model call. After routing, a change turn runs the
//! matching action: undo, delete, seal, turn off, a follow up on the last rule or a new block.
//! A complete tightening command applies at once; anything that loosens asks or goes through
//! the seal gate.

use std::path::Path;

use leko_core::domain::ProofNow;

use super::{apply_rule, confirm_steps, setup_answers, turn_off, undo_step, DialogueFrame, PendingQuestion};
use crate::dialog::block_step::{is_no, is_yes, only_a_length, plain, VAGUE};
use crate::dialog::{applied_edit, block_sites::named_sites, rule_draft::{RuleDraft, Said}, rule_edit, rule_form::shortcut, setup::rule_view::unlock_step, term_help::focus_offer};
use crate::dialog::setup::{snapshot, AppCatalog, LiveSetupSnapshot};
use crate::dialog::slots::{read_aim, read_span, Span};
use crate::dialog::spec::{self, dialogue_flow::{self, ask}};

const DELEGATE: &[&str] = &[
    "start unlock", "start unseal", "start the unlock", "start an unlock", "start pomodoro", "start a pomodoro",
    "start my pomodoro", "pass", "unblock", "turn on", "switch on", "enable", "resume",
];
const OFF: &[&str] = &["turn off", "switch off", "disable", "stop blocking", "pause"];
const OFF_IT: &[&str] = &["turn it off", "turn that off", "turn them off", "switch it off"];
const FOLLOW_CUES: &[&str] = &["add", "also", "too", "plus", "remove", "drop", "without", "except", "make", "change", "extend", "longer", "shorter"];

/// What one turn works with: the sentence, the folder it may change and the turn's clock.
pub struct TurnIn<'a> {
    pub text: &'a str,
    pub rules_path: &'a Path,
    pub apps: &'a AppCatalog,
    pub now: ProofNow,
}

impl TurnIn<'_> {
    pub fn snap(&self) -> LiveSetupSnapshot {
        snapshot(self.rules_path, self.apps, &self.now)
    }

    fn words(&self) -> Vec<String> {
        plain(self.text).split(' ').map(str::to_string).collect()
    }

    fn says(&self, phrases: &[&str]) -> bool {
        let padded = format!(" {} ", plain(self.text));
        phrases.iter().any(|p| padded.contains(&format!(" {p} ")))
    }
}

/// Applies a complete draft, or keeps it and asks for what is missing.
fn finish(frame: &mut DialogueFrame, draft: RuleDraft, input: &TurnIn) -> String {
    if draft.is_complete() {
        return apply_rule::apply(frame, draft, input.rules_path, &input.now);
    }
    let reply = apply_rule::ask_missing(frame, &draft);
    frame.draft = Some(draft);
    reply
}

/// A plain "yes" to the waiting question does exactly what was asked.
fn answer_yes(frame: &mut DialogueFrame, question: PendingQuestion, input: &TurnIn) -> String {
    match question {
        PendingQuestion::OfferRule { sites } => {
            let draft = RuleDraft { sites, ..RuleDraft::default() };
            let reply = apply_rule::ask_missing(frame, &draft);
            frame.draft = Some(draft);
            reply
        }
        PendingQuestion::OfferStart => {
            frame.draft = Some(RuleDraft::default());
            ask(frame, "ask_target_kind", &[])
        }
        PendingQuestion::Clash { app, site, span } => {
            let reply = clash_question(frame, &app.name, &site);
            frame.pending_question = Some(PendingQuestion::Clash { app, site, span });
            reply
        }
        PendingQuestion::Seal { rule_id, seal } => confirm_steps::seal_now(frame, &rule_id, seal, input.rules_path, &input.now),
        question @ PendingQuestion::SelectSeal { .. } => confirm_steps::answer_seal_selection(frame, question, input),
        PendingQuestion::Delete { rule_id } => confirm_steps::delete_now(frame, &rule_id, &input.snap(), input.rules_path, &input.now),
        PendingQuestion::DeleteAll { rule_ids } => confirm_steps::delete_all_now(frame, &rule_ids, input.rules_path, &input.now),
        PendingQuestion::FocusBlock { sites } => focus_offer::block_now(frame, sites, input.rules_path, &input.now),
        PendingQuestion::TurnOnFor { rule_id } => focus_offer::turn_on_now(frame, &rule_id, input.rules_path, &input.now),
        PendingQuestion::TurnRules { rule_ids, on } => turn_off::switch(frame, &rule_ids, on, &[], &input.snap(), input.rules_path, &input.now),
    }
}

fn clash_question(frame: &mut DialogueFrame, app: &str, site: &str) -> String {
    ask(frame, "clash", &[("app", app), ("site", site)])
}

/// "The app", "the website" or "both" after a clash question.
fn answer_clash(frame: &mut DialogueFrame, question: &PendingQuestion, input: &TurnIn) -> Option<String> {
    let PendingQuestion::Clash { app, site, span } = question else { return None };
    let words = input.words();
    let has = |w: &str| words.iter().any(|x| x == w || x.strip_suffix('s') == Some(w));
    let (apps, sites) = match (has("both"), has("app"), has("website") || has("site")) {
        (true, _, _) | (false, true, true) => (vec![app.clone()], vec![site.clone()]),
        (false, true, false) => (vec![app.clone()], vec![]),
        (false, false, true) => (vec![], vec![site.clone()]),
        _ => return None,
    };
    frame.pending_question = None;
    let mut draft = RuleDraft { sites, apps, ..RuleDraft::default() };
    draft.set_span(*span);
    Some(finish(frame, draft, input))
}

pub fn before_route(frame: &mut DialogueFrame, input: &TurnIn) -> Option<String> {
    let said = plain(input.text);
    frame.model_asked = false;
    if let Some(reply) = crate::dialog::quick_add::answer(frame, input) {
        return Some(reply);
    }
    if let Some(reply) = crate::conversation::footer::target_kind::what_targets(frame, input.text) {
        return Some(reply);
    }
    if let Some(reply) = rule_edit::undo_chips::answer(frame, input).or_else(|| crate::dialog::rule_form::target_ids::take(frame, input)) {
        return Some(reply);
    }
    if let Some(reply) = dialogue_flow::answer(frame, input) {
        return Some(reply);
    }
    if frame.edit.is_some() {
        if let Some(reply) = rule_edit::edit_turn::turn(frame, input) {
            return Some(reply);
        }
    }
    if let Some(reply) = crate::conversation::footer::target_kind::open_for_create(frame, input) {
        return Some(reply);
    }
    let timed_out = std::mem::take(&mut frame.timed_out);
    if timed_out && is_yes(&said) && !frame.is_open() {
        return Some(spec::say("general.timed_out", &[]));
    }
    if let Some(question) = frame.pending_question.clone().filter(|_| !dialogue_flow::is_question(input.text)) {
        if is_yes(&said) {
            frame.pending_question = None;
            return Some(answer_yes(frame, question, input));
        }
        if is_no(&said) {
            frame.cancel_waiting();
            return Some(spec::say("general.cancel", &[]));
        }
        if let Some(reply) = answer_clash(frame, &question, input) {
            return Some(reply);
        }
    }
    let draft = frame.draft.clone().filter(|d| !d.is_applied() && !dialogue_flow::is_question(input.text))?;
    if is_no(&said) {
        frame.draft = None;
        return Some(spec::say("general.cancel", &[]));
    }
    if is_yes(&said) {
        return Some(finish(frame, draft, input));
    }
    let span = read_span(input.text, &input.now.moment);
    let plain_length = only_a_length(&said) || said.starts_with("until ") || (span == Span::AlwaysOn && said.split(' ').count() <= 6);
    if !plain_length {
        return None;
    }
    if span == Span::Unclear {
        return Some(spec::say("errors.ask_length_again", &[]));
    }
    let mut draft = draft;
    draft.set_span(span);
    Some(finish(frame, draft, input))
}

fn delegate(input: &TurnIn) -> Option<String> {
    let site = named_sites(input.text).into_iter().next();
    crate::seal_gate::run_at(&input.text.to_lowercase(), site, input.rules_path, &input.now)
}

/// A follow up on the rule this thread made last, through the edit gate. The undo step keeps
/// the rule as it was before.
fn follow_up(frame: &mut DialogueFrame, input: &TurnIn) -> String {
    let mut draft = frame.draft.clone().filter(RuleDraft::is_applied).unwrap_or_else(|| RuleDraft {
        applied_rule_id: frame.last_rule_id.clone(),
        ..RuleDraft::default()
    });
    let mut said = Said::read(input.text);
    said.add = !said.remove;
    let before = crate::seal_gate::load_rules(input.rules_path).ok();
    let result = applied_edit::run(&mut draft, &said, input.rules_path, &input.now);
    let mut reply = result.reply;
    if let (Some(before), Ok(after)) = (before, crate::seal_gate::load_rules(input.rules_path)) {
        let step = undo_step::diff(&before, &after);
        if !step.changes.is_empty() {
            frame.undo = Some(step);
        }
    }
    if result.sealed {
        let snap = input.snap();
        if let Some(view) = draft.applied_rule_id.as_deref().and_then(|id| snap.rule(id)) {
            reply = format!("{} {}", reply, unlock_step(view, &input.now));
        }
    }
    frame.last_rule_id = draft.applied_rule_id.clone();
    if draft.is_applied() {
        frame.draft = Some(draft);
    }
    reply
}

/// Edits the draft being built with what the sentence adds.
fn edit_draft(frame: &mut DialogueFrame, mut draft: RuleDraft, input: &TurnIn) -> String {
    let said = Said::read(input.text);
    let aim = read_aim(input.text, &input.apps.apps());
    let span = read_span(input.text, &input.now.moment);
    draft.edit(&said);
    for app in aim.apps {
        if !draft.apps.iter().any(|a| a.bundle_id == app.bundle_id) {
            draft.apps.push(app);
        }
    }
    if span == Span::Unclear {
        frame.draft = Some(draft);
        return spec::say("errors.ask_length_again", &[]);
    }
    draft.set_span(span);
    finish(frame, draft, input)
}

/// A new block from one sentence.
fn new_block(frame: &mut DialogueFrame, input: &TurnIn) -> Option<String> {
    let extras = shortcut::read(input.text);
    let aim = read_aim(&extras.rest, &input.apps.apps());
    let routine = dialogue_flow::value_parse::routine(&extras.rest);
    let span = if routine.is_some() { Span::Absent } else { read_span(&extras.rest, &input.now.moment) };
    if aim.delegate {
        return crate::custom_rules::handle(input.text, input.rules_path, &input.now.moment);
    }
    if let Some((app, site)) = aim.clash.clone() {
        let reply = clash_question(frame, &app.name, &site);
        frame.pending_question = Some(PendingQuestion::Clash { app, site, span });
        return Some(reply);
    }
    if !aim.is_empty() {
        let mut draft = RuleDraft { sites: aim.sites, apps: aim.apps, routine, penalty: extras.penalty, name: extras.name, ..RuleDraft::default() };
        if span == Span::Unclear {
            frame.draft = Some(draft);
            return Some(spec::say("errors.ask_length_again", &[]));
        }
        draft.set_span(span);
        return Some(finish(frame, draft, input));
    }
    if let Some(name) = aim.unknown {
        return Some(spec::say("errors.unknown_app", &[("name", &name)]));
    }
    let words = input.words();
    if words.iter().any(|w| w == "block") {
        let lower = plain(input.text);
        if VAGUE.iter().any(|v| lower.contains(v)) {
            frame.draft = Some(RuleDraft::default());
        }
        return Some(ask(frame, "ask_target_kind", &[]));
    }
    None
}

fn change(frame: &mut DialogueFrame, input: &TurnIn) -> Option<String> {
    let (kept, refused) = shortcut::without_refusals(input.text);
    let input = &shortcut::with_text(input, &kept);
    if refused && kept.is_empty() {
        return Some(spec::say("general.refused_extra", &[]));
    }
    let sites = named_sites(input.text);
    let words = input.words();
    let has = |w: &str| words.iter().any(|x| x == w);
    if input.says(DELEGATE) {
        return delegate(input);
    }
    if has("undo") {
        return Some(undo_step::undo(frame, input.rules_path, &input.now));
    }
    let every = has("all") && (has("rules") || has("blocks")) || has("everything");
    if (has("delete") || has("remove")) && every && sites.is_empty() {
        return Some(confirm_steps::ask_delete_all(frame, &input.snap(), None));
    }
    if has("delete") || (has("remove") && (has("rule") || has("block") && sites.is_empty())) {
        return Some(confirm_steps::ask_delete(frame, input.text, &sites, &input.snap(), &input.now));
    }
    if has("seal") || has("lock") {
        return Some(confirm_steps::ask_seal(frame, input.text, &sites, &input.snap(), &input.now));
    }
    if input.says(OFF) || (input.says(OFF_IT) && !has("until")) {
        return turn_off::turn_off(frame, &sites, &input.snap(), input.rules_path, &input.now).or_else(|| delegate(input));
    }
    if let Some(draft) = frame.draft.clone().filter(|d| !d.is_applied()) {
        return Some(edit_draft(frame, draft, input));
    }
    if let Some(reply) = rule_edit::edit_turn::turn(frame, input) {
        return Some(reply);
    }
    let on_last = frame.draft.as_ref().is_some_and(RuleDraft::is_applied) || frame.last_rule_id.is_some();
    let length_only = sites.is_empty() && matches!(read_span(input.text, &input.now.moment), Span::Minutes(_));
    if on_last && (length_only || (input.says(FOLLOW_CUES) && !has("block"))) {
        return Some(follow_up(frame, input));
    }
    if length_only && !has("block") {
        return Some(ask(frame, "ask_target_kind", &[]));
    }
    new_block(frame, input).or_else(|| delegate(input))
}

/// After routing said "change_state". A new topic runs on an empty frame, so it never changes
/// the draft that is still waiting; its new rule and undo step are kept.
pub fn after_route(frame: &mut DialogueFrame, stage0: &str, input: &TurnIn) -> Option<String> {
    if input.rules_path.as_os_str().is_empty() {
        return None;
    }
    frame.pending_question = None;
    if stage0 != "new_topic" {
        return change(frame, input);
    }
    let mut scratch = DialogueFrame { undo: frame.undo.clone(), ..DialogueFrame::default() };
    let reply = change(&mut scratch, input);
    if scratch.draft.is_some() && frame.draft.as_ref().is_none_or(RuleDraft::is_applied) {
        frame.draft = scratch.draft;
    }
    if scratch.last_rule_id.is_some() {
        frame.last_rule_id = scratch.last_rule_id;
    }
    if scratch.pending_question.is_some() {
        frame.pending_question = scratch.pending_question;
    }
    if scratch.next_open.is_some() {
        frame.next_open = scratch.next_open;
    }
    frame.undo = scratch.undo;
    reply
}

/// A change turn nothing took: a create with no target opens the target question, anything
/// else asks what to change. Never a "Done." for a change that did not happen.
pub fn unhandled_change(frame: &mut DialogueFrame, sub_label: &str, text: &str) -> String {
    const MAKES: &[&str] = &["add", "create", "make", "set", "new", "block", "target", "rule", "targets", "rules"];
    if sub_label == "create_rule" && plain(text).split(' ').any(|w| MAKES.contains(&w)) {
        return ask(frame, "ask_target_kind", &[]);
    }
    spec::say("general.unclear_change", &[])
}

pub fn inspect(frame: &mut DialogueFrame, input: &TurnIn) -> Option<String> {
    if input.rules_path.as_os_str().is_empty() {
        return None;
    }
    setup_answers::inspect(frame, input.text, &input.snap(), input.rules_path, &input.now)
}
