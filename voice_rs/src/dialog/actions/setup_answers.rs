//! Questions about the setup, answered from the live snapshot: "Is YouTube blocked?" tells a
//! whole-site block from a section block, an off rule, a schedule that is not active and a pass;
//! "What rules do I have?" says how many rules are saved and shows them in the table. It also
//! reads which saved rules a command means ("turn them both off", "delete the first two",
//! "everything except Reddit") from the rules themselves and what this chat showed last.

use std::path::Path;

use leko_core::domain::ProofNow;

use super::turn_off::{self, host_of};
use super::turn_steps::TurnIn;
use super::{confirm_steps, joined, DialogueFrame, PendingQuestion};
use crate::dialog::block_sites::{named_sites, say_site};
use crate::dialog::block_step::{drop_opener, is_no, plain, rule_act, RuleAct};
use crate::dialog::rule_form::payload;
use crate::dialog::setup::rule_view::pack_words;
use crate::dialog::setup::{LiveSetupSnapshot, RuleView};
use crate::dialog::spec::{self, dialogue_flow::ask};
use crate::seal_gate::rule_match::{pick, pick_word, PickMemory, PickRule, Picked};

const RULE_WORDS: &[&str] = &["rule", "rules", "blocks", "setup"];
/// Words of a rule name or target that belong to other features, so they never pick a rule alone.
const NOT_A_KEY: &[&str] = &["pomodoro", "timer", "session", "pass", "seal", "pack", "topic", "limit", "www", "m", "app"];
/// The first words of a command that changes the setup, for a politely asked one.
const COMMANDS: &[&str] = &[
    "block", "unblock", "turn", "switch", "delete", "remove", "seal", "lock", "add", "set", "pause", "make", "create", "start", "stop",
    "limit", "allow", "rename", "change", "disable", "enable", "resume",
];
/// "Pause" and "resume" also belong to timers, so they need a rule named or a word such as "rules".
const TIMER_VERBS: &[&str] = &["pause", "resume", "unpause"];
const RULE_NOUNS: &[&str] = &["rule", "rules", "ones", "them", "all", "both", "everything"];
const EVERY: &[&str] = &["all", "every", "everything"];

fn on_host(site: &str, host: &str) -> bool {
    let h = host_of(site);
    h == host || h.ends_with(&format!(".{host}"))
}

fn minutes_left(view: &RuleView, now: &ProofNow) -> Option<i64> {
    let end = view.pass_ends?;
    let secs = (end - now.moment.utc).num_seconds();
    (secs > 0).then(|| (secs + 59) / 60)
}

/// "Is YouTube blocked?" for one site.
pub fn is_blocked(site: &str, snap: &LiveSetupSnapshot, now: &ProofNow) -> String {
    if snap.unreadable {
        return spec::say("errors.unreadable", &[]);
    }
    let host = host_of(site);
    let said = say_site(host);
    let covering = snap.covering(host);
    let live: Vec<&&RuleView> = covering.iter().filter(|v| v.enabled && v.active_now).collect();
    if let Some((view, left)) = live.iter().find_map(|v| minutes_left(v, now).map(|m| (v, m))) {
        let unit = spec::say(if left == 1 { "status.unit_minute" } else { "status.unit_minutes" }, &[]);
        let left = left.to_string();
        return spec::say("status.pass_open", &[("site", &said), ("left", &left), ("unit", &unit), ("rule", &view.name)]);
    }
    if let Some(view) = live.iter().find(|v| v.sites.iter().any(|s| on_host(s, host))) {
        return spec::say("status.blocked_all", &[("site", &said), ("rule", &view.name)]);
    }
    if let Some(view) = live.first() {
        let sections: Vec<String> = view.sections.iter().filter(|s| on_host(s, host)).map(|s| say_site(s)).collect();
        return spec::say("status.blocked_section", &[("sections", &joined(&sections)), ("rule", &view.name), ("site", &said)]);
    }
    if let Some(view) = covering.iter().find(|v| v.enabled) {
        return spec::say("status.schedule_inactive", &[("rule", &view.name), ("site", &said)]);
    }
    if let Some(view) = covering.first() {
        return spec::say("status.rule_off", &[("rule", &view.name), ("site", &said)]);
    }
    spec::say("status.nothing_blocks", &[("site", &said)])
}

/// Puts the rules table in the reply card, which is what puts the list in view for a pick.
fn show_table(frame: &mut DialogueFrame, snap: &LiveSetupSnapshot) -> Vec<leko_core::TechnologyManagementRule> {
    let rules: Vec<_> = snap.rules.iter().map(|view| view.rule.clone()).collect();
    let locked: Vec<bool> = snap.rules.iter().map(|view| view.sealed_now).collect();
    let table = payload::rules_table_gated(&rules, &locked);
    frame.payload = Some(crate::dialog::rule_form::description_entry::add_to_table(table, &rules, &snap.descriptions));
    frame.shown_rule_ids = rules.iter().map(|rule| rule.id.clone()).collect();
    rules
}

/// "What rules do I have?": a short count line, and the rules table in the reply card. The rules
/// are never listed in the text. The line counts every saved rule, on or off, because the
/// question is what exists; the table shows which are on. Only with no rule at all does it offer one.
pub fn rule_list(frame: &mut DialogueFrame, snap: &LiveSetupSnapshot) -> String {
    if snap.unreadable {
        return spec::say("errors.unreadable", &[]);
    }
    let rules = show_table(frame, snap);
    frame.last_picked.clear();
    if rules.is_empty() {
        frame.pending_question = Some(PendingQuestion::OfferStart);
        return ask(frame, "offer_first_rule", &[]);
    }
    if rules.len() == 1 {
        return spec::say("status.table_summary_one", &[]);
    }
    spec::say("status.table_summary", &[("n", &rules.len().to_string())])
}

/// An inspect turn: pack and custom rule lists first, then a named site, then the rule list.
/// None when the sentence asks about none of these.
pub fn inspect(frame: &mut DialogueFrame, text: &str, snap: &LiveSetupSnapshot, rules_path: &Path, now: &ProofNow) -> Option<String> {
    if let Some(reply) = crate::custom_rules::list(text, rules_path) {
        return Some(reply);
    }
    let lower = text.to_lowercase();
    if lower.contains("pass") && !lower.contains("block") {
        return None;
    }
    if let Some(site) = named_sites(text).first() {
        return Some(is_blocked(site, snap, now));
    }
    let words: Vec<&str> = lower.split(|c: char| !c.is_alphanumeric()).collect();
    if words.iter().any(|w| RULE_WORDS.contains(w)) {
        return Some(rule_list(frame, snap));
    }
    None
}

fn split(text: &str) -> Vec<String> {
    plain(text).split(' ').filter(|word| !word.is_empty()).map(str::to_string).collect()
}

/// Every saved rule as the pick reader sees it: its name, and the single words that point at it.
fn pick_rules(snap: &LiveSetupSnapshot) -> Vec<PickRule> {
    let rule = |view: &RuleView| {
        let name = split(&view.name);
        let mut keys = name.clone();
        for site in view.sites.iter().chain(&view.sections) {
            let host = host_of(site);
            keys.extend(host.split('.').next().map(str::to_string));
            keys.extend(split(&say_site(host)));
        }
        for id in &view.apps {
            keys.extend(snap.apps.iter().filter(|app| &app.bundle_id == id).flat_map(|app| split(&app.name)));
        }
        keys.extend(view.pack.iter().flat_map(|pack| split(&pack_words(pack))));
        keys.retain(|word| !confirm_steps::GENERIC.contains(&word.as_str()) && !NOT_A_KEY.contains(&word.as_str()) && !pick_word(word));
        PickRule { id: view.id.clone(), on: view.enabled, name, keys }
    };
    snap.rules.iter().map(rule).collect()
}

/// True when a sentence with its polite opener dropped starts like a command and names a site,
/// an installed app or a saved rule: "Can you block YouTube for an hour?" asks for a change.
pub fn names_target(rest: &str, input: &TurnIn) -> bool {
    let words = split(rest);
    if !words.first().is_some_and(|word| COMMANDS.contains(&word.as_str())) {
        return false;
    }
    if !named_sites(rest).is_empty() {
        return true;
    }
    let snap = input.snap();
    let padded = format!(" {} ", words.join(" "));
    let app = |name: &str| !plain(name).is_empty() && padded.contains(&format!(" {} ", plain(name)));
    snap.apps.iter().any(|a| app(&a.name)) || pick_rules(&snap).iter().any(|rule| rule.keys.iter().any(|key| words.contains(key)))
}

/// "Which ones do you mean?", and the action waits one turn for the pick. Nothing changes. The
/// rules are shown with the question, so "both", "the first one" or a name can answer it.
fn ask_which(frame: &mut DialogueFrame, act: RuleAct, key: &str, snap: &LiveSetupSnapshot) -> String {
    match &snap.rules[..] {
        [] => spec::say("status.list_none_plain", &[]),
        _ if key.starts_with("switch.none_") => spec::say(key, &[]),
        rules => {
            frame.pick_asked = Some(act);
            frame.pick_basis = Some("asked");
            show_table(frame, snap);
            match rules {
                [only] => spec::say("switch.which_rules_one", &[("name", &only.name)]),
                _ => spec::say(key, &[("n", &rules.len().to_string())]),
            }
        }
    }
}

/// A command about saved rules, answered before the router: on, off, delete or seal for the
/// rules the sentence picks by name, by place in the list last shown, by "all", "both", "them",
/// "the others", "except" or by state. None when it is not one, so the usual handling runs. It
/// never guesses: a pick that fits nothing the user has is asked about.
pub fn pick_answer(frame: &mut DialogueFrame, input: &TurnIn) -> Option<String> {
    let asked = frame.pick_due.take();
    let busy = frame.pending_question.is_some() || frame.edit.is_some() || frame.draft.as_ref().is_some_and(|draft| !draft.is_applied());
    if busy || input.rules_path.as_os_str().is_empty() {
        return None;
    }
    let said = plain(&drop_opener(input.text).0.replace(['\'', '\u{2019}'], ""));
    if asked.is_some() && is_no(&said) {
        return Some(spec::say("general.cancel", &[]));
    }
    let (act, words, state) = rule_act(&said).or_else(|| asked.map(|act| (act, split(&said), None)))?;
    if words.iter().any(|word| matches!(word.as_str(), "pack" | "packs" | "topic" | "topics")) {
        return None;
    }
    let snap = input.snap();
    if snap.unreadable {
        return None;
    }
    let rules = pick_rules(&snap);
    let memory = PickMemory { shown: &frame.shown_rule_ids, picked: &frame.last_picked, last: frame.last_rule_id.as_deref() };
    // "Pause it" belongs to a timer unless a rule is named or the sentence says "rules".
    let timer_only = said.split(' ').next().is_some_and(|verb| TIMER_VERBS.contains(&verb)) && !words.iter().any(|word| RULE_NOUNS.contains(&word.as_str()));
    let (ids, minus, by_name, basis) = match pick(&words, state, &rules, &memory) {
        Picked::Nothing => return None,
        Picked::Unclear(_) if timer_only => return None,
        Picked::Unclear(key) => return Some(ask_which(frame, act, key, &snap)),
        Picked::Rules { by_name: false, .. } if timer_only => return None,
        Picked::Rules { ids, minus, by_name, basis } => (ids, minus, by_name, basis),
    };
    if ids.is_empty() {
        return match act {
            RuleAct::Delete => None,
            _ => Some(ask_which(frame, act, "switch.which_rules", &snap)),
        };
    }
    frame.pick_basis = Some(basis);
    let now = &input.now;
    match act {
        RuleAct::Off | RuleAct::On => {
            // A rule named by its site keeps the sentences "Turn off YouTube" always had.
            let sites = named_sites(input.text);
            let covered = |id: &String| sites.iter().any(|site| snap.covering(host_of(site)).iter().any(|view| &view.id == id));
            if act == RuleAct::Off && by_name && !sites.is_empty() && ids.iter().all(covered) {
                return turn_off::turn_off(frame, &sites, &snap, input.rules_path, now);
            }
            Some(turn_off::switch(frame, &ids, act == RuleAct::On, &minus, &snap, input.rules_path, now))
        }
        // "Delete all rules" keeps its own question, with one rule saved too.
        RuleAct::Delete | RuleAct::Seal if ids.len() == 1 && !(act == RuleAct::Delete && words.iter().any(|w| EVERY.contains(&w.as_str()))) => {
            frame.last_rule_id = ids.first().cloned();
            Some(match act {
                RuleAct::Delete => confirm_steps::ask_delete(frame, "", &[], &snap, now),
                _ => confirm_steps::ask_seal(frame, "", &[], &snap, now),
            })
        }
        RuleAct::Seal => {
            frame.pick_asked = Some(RuleAct::Seal);
            show_table(frame, &snap);
            Some(spec::say("switch.seal_one", &[]))
        }
        RuleAct::Delete => Some(confirm_steps::ask_delete_all(frame, &snap, (ids.len() < snap.rules.len()).then_some(&ids[..]))),
    }
}
