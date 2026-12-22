//! "Turn off YouTube" from the real setup: with no rule for it, an offer to block it; with a
//! rule that is already off, a sentence that says so; with an
//! unsealed rule, that rule goes off through the seal gate; with a sealed rule, nothing changes
//! and the reply names the seal and the exact step to unlock it.

use std::path::Path;

use leko_core::domain::ProofNow;
use leko_core::models::Seal;

use super::undo_step::save_noted;
use super::{joined, DialogueFrame, PendingQuestion};
use crate::dialog::block_sites::{say_site, say_sites};
use crate::dialog::setup::rule_view::{unlock_step, with_article};
use crate::dialog::setup::{LiveSetupSnapshot, RuleView};
use crate::seal_gate::gated_change::{apply, Change};
use crate::seal_gate::unlock_start::passive;
use crate::dialog::spec::{self, dialogue_flow::ask};
use crate::seal_gate::load_rules;

/// The host part of a site or section: `youtube.com/shorts` gives `youtube.com`.
pub fn host_of(site: &str) -> &str {
    site.split('/').next().unwrap_or(site)
}

/// True when a seal stops a change right now; a queued delay seal queues it instead.
pub fn holds(view: &RuleView) -> bool {
    view.sealed_now && !matches!(view.rule.seal, Seal::QueuedDelaySeal { .. })
}

/// "Block YouTube has a 10 minute countdown seal, so it stays on. Say start unlock ..."
/// `outcome_key` is the key of the outcome phrase, such as `seal.outcome_stays_on`.
pub fn sealed_reply(view: &RuleView, outcome_key: &str, now: &ProofNow) -> String {
    let outcome = spec::say(outcome_key, &[]);
    let (seal, step) = (with_article(view.seal_kind), unlock_step(view, now));
    spec::say("seal.sealed_reply", &[("name", &view.name), ("seal", &seal), ("outcome", &outcome), ("step", &step)])
}

/// The rules that are on and cover one of `sites`, without repeats.
pub fn covering_on<'a>(snap: &'a LiveSetupSnapshot, sites: &[String]) -> Vec<&'a RuleView> {
    let mut found: Vec<&RuleView> = Vec::new();
    for site in sites {
        for view in snap.covering(host_of(site)) {
            if view.enabled && !found.iter().any(|f| f.id == view.id) {
                found.push(view);
            }
        }
    }
    found
}

/// Turns off the rules in `ids` through the seal gate and saves once. Returns the reply.
fn turn_off_ids(frame: &mut DialogueFrame, ids: &[String], snap: &LiveSetupSnapshot, rules_path: &Path, now: &ProofNow) -> String {
    let before = match load_rules(rules_path) {
        Ok(store) => store,
        Err(reply) => return reply,
    };
    let mut after = before.clone();
    let mut replies = Vec::new();
    for id in ids {
        if let Some(view) = snap.rule(id).filter(|v| holds(v)) {
            replies.push(sealed_reply(view, "seal.outcome_stays_on", now));
            continue;
        }
        let Some(index) = after.rules.iter().position(|r| &r.id == id) else { continue };
        let proof = passive(&after.rules[index], rules_path, now);
        let (reply, _) = apply(&mut after, index, Change::TurnOff, &now.moment, &proof);
        replies.push(reply);
    }
    if after != before {
        if let Err(reply) = save_noted(frame, rules_path, &before, &after) {
            return reply;
        }
        frame.last_rule_id = ids.first().cloned();
    }
    replies.join(" ")
}

/// Turns the picked rules on or off through the seal gate, with one save and so one undo step.
/// One rule gets its usual sentence. Several get one line for what changed, then the rules a
/// seal keeps on, the rules an "except" left alone, or the hint that undo brings them back.
pub fn switch(frame: &mut DialogueFrame, ids: &[String], on: bool, minus: &[String], snap: &LiveSetupSnapshot, rules_path: &Path, now: &ProofNow) -> String {
    let before = match load_rules(rules_path) {
        Ok(store) => store,
        Err(reply) => return reply,
    };
    let mut after = before.clone();
    let (mut changed, mut already, mut held, mut said) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    for id in ids {
        let (Some(view), Some(index)) = (snap.rule(id), after.rules.iter().position(|r| &r.id == id)) else { continue };
        if !on && view.enabled && holds(view) {
            held.push(view.name.clone());
            said.push(sealed_reply(view, "seal.outcome_stays_on", now));
            continue;
        }
        let proof = passive(&after.rules[index], rules_path, now);
        let (reply, _) = apply(&mut after, index, if on { Change::TurnOn } else { Change::TurnOff }, &now.moment, &proof);
        said.push(reply);
        // A queued change leaves the rule as it is for now, so it is named with the sealed ones.
        let list = if view.enabled == on { &mut already } else if after.rules[index].enabled == on { &mut changed } else { &mut held };
        list.push(view.name.clone());
    }
    if after != before {
        if let Err(reply) = save_noted(frame, rules_path, &before, &after) {
            return reply;
        }
    }
    frame.last_picked = ids.to_vec();
    let state = if on { "on" } else { "off" };
    let left: Vec<String> = minus.iter().filter_map(|id| snap.rule(id)).map(|view| view.name.clone()).collect();
    let left_alone = || spec::say("switch.left_alone", &[("names", &joined(&left))]);
    if let [only] = &said[..] {
        frame.last_rule_id = ids.first().cloned();
        return if changed.is_empty() || left.is_empty() { only.clone() } else { format!("{only} {}", left_alone()) };
    }
    // "Both rules are off now." and "All 4 rules are already on." only for every rule the user
    // has; a part of them is named, or counted when the names would be a long list.
    let line = |names: &[String], kind: &str| match names.len() {
        1 => spec::say(&format!("rules.is_{kind}{state}"), &[("name", &names[0])]),
        2 if snap.rules.len() == 2 => spec::say(&format!("switch.both_{kind}{state}"), &[]),
        n if n == snap.rules.len() => spec::say(&format!("switch.all_{kind}{state}"), &[("n", &n.to_string())]),
        n if n > 4 => spec::say(&format!("switch.count_{kind}{state}"), &[("n", &n.to_string())]),
        _ => spec::say(&format!("switch.some_{kind}{state}"), &[("names", &joined(names))]),
    };
    let kept = joined(&held);
    let first = match (changed.is_empty(), already.is_empty()) {
        (false, _) => line(&changed, "now_"),
        (true, false) => line(&already, "already_"),
        (true, true) => return spec::say("switch.sealed_all", &[("names", &kept)]),
    };
    let second = if !held.is_empty() {
        spec::say("switch.sealed_stay", &[("names", &kept)])
    } else if !changed.is_empty() && !already.is_empty() {
        line(&already, "already_")
    } else if !left.is_empty() {
        left_alone()
    } else if changed.len() > 1 {
        spec::say(&format!("switch.undo_{state}"), &[])
    } else {
        return first;
    };
    format!("{first} {second}")
}

/// "Turn off X". With no site named it turns off the rule this thread touched last; None when
/// there is none, so the usual change handling runs.
pub fn turn_off(frame: &mut DialogueFrame, sites: &[String], snap: &LiveSetupSnapshot, rules_path: &Path, now: &ProofNow) -> Option<String> {
    if snap.unreadable {
        return Some(spec::say("errors.unreadable", &[]));
    }
    if sites.is_empty() {
        let id = frame.last_rule_id.clone()?;
        snap.rule(&id)?;
        return Some(turn_off_ids(frame, &[id], snap, rules_path, now));
    }
    let on = covering_on(snap, sites);
    if on.is_empty() {
        // A saved rule that is already off is named, so no second rule is offered for its site.
        let off = sites.iter().find_map(|site| snap.covering(host_of(site)).first().map(|view| (view.name.clone(), say_site(host_of(site)))));
        if let Some((rule, site)) = off {
            return Some(spec::say("status.rule_off", &[("rule", &rule), ("site", &site)]));
        }
        let said = say_sites(sites);
        frame.pending_question = Some(PendingQuestion::OfferRule { sites: sites.to_vec() });
        return Some(ask(frame, "offer_rule", &[("sites", &said)]));
    }
    let ids: Vec<String> = on.iter().map(|v| v.id.clone()).collect();
    Some(turn_off_ids(frame, &ids, snap, rules_path, now))
}
