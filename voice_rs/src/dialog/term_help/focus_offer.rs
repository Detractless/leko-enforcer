//! Practical focus help built from the setup. A rule that is off is offered back on for an hour;
//! with none, one or two common sites that nothing blocks yet are offered for an hour. The offer
//! waits as a Yes or No question in the dialogue frame, and "yes" carries it out.

use std::path::Path;

use leko_core::domain::ProofNow;
use leko_core::models::Seal;

use crate::dialog::actions::apply_block::{self, schedule_for};
use crate::dialog::actions::undo_step::save_noted;
use crate::dialog::actions::{DialogueFrame, PendingQuestion};
use crate::dialog::block_draft::BlockDraft;
use crate::dialog::block_sites::{say_site, say_sites};
use crate::dialog::setup::rule_view::clock_time;
use crate::dialog::setup::LiveSetupSnapshot;
use crate::dialog::slots::Span;
use crate::dialog::spec::{self, dialogue_flow::ask};
use crate::seal_gate::load_rules;

const ASKS: &[&str] = &[
    "help me focus", "help me concentrate", "help me stay focused", "help me get focused", "help me get work done",
    "keep getting distracted", "i m distracted", "im distracted", "i am distracted", "so distracted", "too distracted",
    "can t focus", "cant focus", "cannot focus", "can t concentrate", "cant concentrate", "need to focus", "want to focus",
];
const COMMON: &[&str] = &["youtube.com", "reddit.com", "x.com", "tiktok.com", "instagram.com"];
const AN_HOUR: Span = Span::Minutes(60);

/// True when the plain sentence asks for help to focus.
pub fn asks(plain: &str) -> bool {
    let padded = format!(" {plain} ");
    ASKS.iter().any(|a| padded.contains(&format!(" {a} ")))
}

/// The concrete offer for this setup, left waiting in the frame.
pub fn offer(frame: &mut DialogueFrame, snap: &LiveSetupSnapshot) -> String {
    if !snap.unreadable {
        let off = snap.rules.iter().find(|v| !v.enabled && v.rule.seal == Seal::NoSeal && matches!(v.kind, "websites" | "apps" | "pack" | "custom"));
        if let Some(view) = off {
            frame.pending_question = Some(PendingQuestion::TurnOnFor { rule_id: view.id.clone() });
            return ask(frame, "focus_turn_on", &[("name", &view.name)]);
        }
    }
    let free: Vec<String> = COMMON
        .iter()
        .filter(|site| !snap.covering(site).iter().any(|v| v.enabled && v.active_now))
        .take(2)
        .map(|s| s.to_string())
        .collect();
    if free.is_empty() {
        return spec::say("focus.covered", &[]);
    }
    let reply = ask(frame, "focus_block", &[("sites", &say_sites(&free))]);
    frame.pending_question = Some(PendingQuestion::FocusBlock { sites: free });
    reply
}

/// A site the user craves that nothing blocks: offer to block it for an hour.
pub fn offer_site(frame: &mut DialogueFrame, site: &str) -> String {
    frame.pending_question = Some(PendingQuestion::FocusBlock { sites: vec![site.to_string()] });
    ask(frame, "urge_offer_site", &[("site", &say_site(site))])
}

/// "Yes" to a block offer: the sites are blocked for an hour.
pub fn block_now(frame: &mut DialogueFrame, sites: Vec<String>, rules_path: &Path, now: &ProofNow) -> String {
    let mut draft = BlockDraft { sites, ..BlockDraft::default() };
    draft.set_span(AN_HOUR);
    apply_block::apply(frame, draft, rules_path, now)
}

/// "Yes" to a turn on offer: the rule is on for the next hour. Turning a rule on only tightens,
/// so no seal is asked; the undo step keeps the rule as it was.
pub fn turn_on_now(frame: &mut DialogueFrame, rule_id: &str, rules_path: &Path, now: &ProofNow) -> String {
    let before = match load_rules(rules_path) {
        Ok(store) => store,
        Err(reply) => return reply,
    };
    let mut after = before.clone();
    let Some(rule) = after.rules.iter_mut().find(|r| r.id == rule_id) else { return spec::say("errors.gone", &[]) };
    if rule.enabled {
        return spec::say("rules.is_already_on", &[("name", &rule.name)]);
    }
    let Some(time_based) = schedule_for(AN_HOUR, now) else { return spec::say("errors.gone", &[]) };
    rule.enabled = true;
    rule.schedule.time_based = time_based;
    rule.updated_at = now.moment.utc.to_rfc3339();
    let name = rule.name.clone();
    if let Err(reply) = save_noted(frame, rules_path, &before, &after) {
        return reply;
    }
    frame.last_rule_id = Some(rule_id.to_string());
    let end = now.moment.utc + chrono::Duration::minutes(60);
    spec::say("focus.turned_on", &[("name", &name), ("time", &clock_time(end, now))])
}
