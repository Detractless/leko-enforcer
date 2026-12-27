//! The pieces a card payload carries next to its rows: the settle summary every card collapses
//! into, the outcome of a finished change, the stage and done steps of the guided form and the
//! target picker lists. All of them ride as top level keys of the one held payload.

use std::path::Path;

use leko_core::models::{policy_pack, Sharing, UsageLimit};
use serde_json::{json, Value};

use super::payload;
use crate::conversation::time_style;
use crate::dialog::actions::apply_rule::per_key;
use crate::dialog::candidates::{history_tail, Candidates};
use crate::dialog::rule_draft::{NameChoice, RuleDraft};
use crate::dialog::setup::{AppCatalog, InstalledApp};
use crate::dialog::spec;
use crate::dialog::spoken_length::say_minutes;
use crate::times_and_lists::day_words::day_names;
use crate::times_and_lists::target_count::first_and_count;

/// The most characters a setup line has; a longer one is cut and ends in an ellipsis.
const LINE_CHARS: usize = 34;

/// The order the guided setup asks its steps in.
const ASKED: [&str; 4] = ["target", "schedule", "penalty", "name"];

/// Sites offered after the active tab and the recent pages.
const COMMON_SITES: &[&str] = &["youtube.com", "reddit.com", "x.com", "tiktok.com", "instagram.com", "facebook.com", "netflix.com", "twitch.tv"];

/// `{icon, text}`: the one line a card collapses into.
pub fn settle(icon: &str, text: &str) -> Value {
    json!({ "icon": icon, "text": text })
}

/// `payload` with its settle summary added; a payload that is not an object is returned as it was.
pub fn with_settle(mut payload: Value, icon: &str, text: &str) -> Value {
    if let Some(object) = payload.as_object_mut() {
        object.insert("settle".to_string(), settle(icon, text));
    }
    payload
}

/// The payload of a finished change: its `icon` (check, trash, plus or x) and its text, also the
/// settle summary.
pub fn outcome_card(icon: &str, text: &str) -> Value {
    json!({ "outcome": settle(icon, text), "settle": settle(icon, text) })
}

/// `payload` with an `outcome` card text added next to its own keys; its settle stays as it was.
pub fn add_outcome(mut payload: Value, icon: &str, text: &str) -> Value {
    if let Some(object) = payload.as_object_mut() {
        object.insert("outcome".to_string(), settle(icon, text));
    }
    payload
}

/// The line of `key` for `n` things; exactly one thing has its own `<key>_one` line.
fn counted(key: &str, n: usize) -> String {
    let one = format!("{key}_one");
    spec::say(if n == 1 { &one } else { key }, &[("n", &n.to_string())])
}

/// The settle summary of a rules table of `n` rows; no rows has its own line.
pub fn rules_settle(n: usize) -> Value {
    let text = if n == 0 { spec::say("card.settle_rules_none", &[]) } else { counted("card.settle_rules", n) };
    settle("list", &text)
}

/// The settle summary of an edit card.
pub fn edit_settle(name: &str) -> Value {
    settle("edit", &spec::say("card.settle_edit", &[("name", name)]))
}

/// The settle summary of the delete confirmation.
pub fn delete_settle(name: &str) -> Value {
    settle("trash", &spec::say("card.settle_delete", &[("name", name)]))
}

/// The most rules the delete confirmation lists by name; the rest are a count, so the card
/// stays short.
pub const DELETE_LINES: usize = 4;

/// The delete confirmation of several rules, each a `(name, target, schedule)`. `node` is the
/// question the card's Cancel and Delete answer.
pub fn delete_many(node: &str, rules: &[(String, String, String)]) -> Value {
    let listed: Vec<Value> = rules
        .iter()
        .take(DELETE_LINES)
        .map(|(name, target, schedule)| json!({ "name": name, "target": target, "schedule": schedule }))
        .collect();
    json!({
        "delete_confirm": { "node": node, "rules": listed, "more": rules.len().saturating_sub(DELETE_LINES) },
        "settle": settle("trash", &counted("card.settle_delete_many", rules.len())),
    })
}

/// The seal confirmation: the rule, its target and the seal in words. `node` is the question the
/// card's Cancel and Seal answer.
pub fn seal_confirm(node: &str, name: &str, target: &str, seal: &str) -> Value {
    json!({
        "seal_confirm": { "node": node, "name": name, "target": target, "seal": seal },
        "settle": settle("edit", &spec::say("card.settle_seal", &[("name", name)])),
    })
}

/// The settle summary of a rule card that is not being edited.
pub fn rule_settle(name: &str) -> Value {
    settle("check", &spec::say("card.settle_rule", &[("name", name)]))
}

/// The card of a rule that was just saved: its form, the outcome text and the "Created" summary.
pub fn created_card(form: Value, name: &str, outcome: &str) -> Value {
    add_outcome(with_settle(form, "check", &spec::say("card.settle_created", &[("name", name)])), "plus", outcome)
}

/// The `card.<key>` line, filled from `slots`.
fn say(key: &str, slots: &[(&str, &str)]) -> String {
    spec::say(&format!("card.{key}"), slots)
}

/// The target the draft holds as a setup line with its icon; None while it holds none.
fn target_line(draft: &RuleDraft) -> Option<(&'static str, String)> {
    if let Some(device) = draft.device {
        return Some(("edit", spec::say("card.settle_set_device", &[("value", device.display_name())])));
    }
    let apps: Vec<String> = draft.apps.iter().map(|app| app.name.clone()).collect();
    let topic = |id: &String| {
        let said = policy_pack(id).map_or(id.as_str(), |pack| pack.spoken);
        said.chars().take(1).flat_map(char::to_uppercase).chain(said.chars().skip(1)).collect::<String>()
    };
    let packs: Vec<String> = draft.packs.iter().map(topic).collect();
    let kinds = [("settle_set_apps", &apps), ("settle_set_sites", &draft.sites), ("settle_set_topic", &packs), ("settle_set_custom", &draft.topics)];
    let held: Vec<_> = kinds.iter().filter(|(_, names)| !names.is_empty()).collect();
    let (key, names) = match held.as_slice() {
        [] => return None,
        [(key, names)] => (*key, (*names).clone()),
        _ => ("settle_set_target", held.iter().flat_map(|(_, names)| names.iter().cloned()).collect()),
    };
    let icon = if matches!(key, "settle_set_apps" | "settle_set_sites") { "apps" } else { "edit" };
    Some((icon, say(key, &[("value", &first_and_count(&names))])))
}

/// The schedule the draft holds as a setup line; None while it holds none.
fn schedule_line(draft: &RuleDraft) -> Option<String> {
    if draft.pomodoro {
        let (work, rest, cycles) = draft.pomodoro_cycle.unwrap_or((25, 5, 4));
        return Some(spec::say("card.settle_set_pomodoro", &[("work", &work.to_string()), ("break", &rest.to_string()), ("cycles", &cycles.to_string())]));
    }
    if let Some((days, window)) = &draft.routine {
        // A whole hour reads "9 AM", so the days fit on the line too.
        let hour = |minute: u32| payload::clock(minute).replace(":00 ", " ");
        let hours = format!("{} to {}", hour(window.start_minute), hour(window.end_minute));
        let full = spec::say("card.settle_set_hours", &[("days", &day_names(days)), ("hours", &hours)]);
        return Some(if full.chars().count() <= LINE_CHARS { full } else { spec::say("card.settle_set_hours_short", &[("hours", &hours)]) });
    }
    match &draft.usage {
        Some(UsageLimit::TimeLimit { minutes, period, .. }) => {
            return Some(spec::say("card.settle_set_limit", &[("value", &say_minutes(*minutes)), ("period", &spec::say(per_key(period), &[]))]));
        }
        Some(UsageLimit::SessionLimit { max_sessions, period }) => {
            let key = if *max_sessions == 1 { "settle_set_sessions_one" } else { "settle_set_sessions" };
            return Some(say(key, &[("n", &max_sessions.to_string()), ("period", &spec::say(per_key(period), &[]))]));
        }
        None => {}
    }
    if draft.always_on {
        return Some(say("settle_set_always_on", &[]));
    }
    if let Some(minutes) = draft.minutes {
        return Some(spec::say("card.settle_set_length", &[("value", &say_minutes(minutes))]));
    }
    let end = draft.until?.with_timezone(&chrono::Local).format(time_style::pattern()).to_string();
    Some(spec::say("card.settle_set_until", &[("value", &end)]))
}

/// The penalty the user chose, else shared or separate once that was answered.
fn penalty_or_sharing_line(draft: &RuleDraft) -> Option<String> {
    if let Some(penalty) = draft.penalty {
        return Some(spec::say("card.settle_set_penalty", &[("value", penalty.display_name().trim_end_matches(" Penalty"))]));
    }
    match &draft.usage {
        Some(UsageLimit::TimeLimit { sharing, .. }) if draft.sharing_asked => {
            Some(say(if *sharing == Sharing::Separate { "settle_set_separate" } else { "settle_set_shared" }, &[]))
        }
        _ => None,
    }
}

/// The settle summary of the card that asks `node`: what the message before it set, read from the
/// question and the draft. A question with no line of its own gets the general setup line.
fn setup_settle(draft: &RuleDraft, node: &str, rules_path: &Path) -> Value {
    let edit = |text: String| ("edit", text);
    let fixed = |key: &str| spec::current().texts.contains_key(&format!("card.{key}")).then(|| edit(say(key, &[])));
    let line = match node {
        "ask_target_kind" => fixed(if draft.returning { "settle_reopened_target" } else { "settle_started" }),
        "ask_schedule" if draft.returning => fixed("settle_reopened_schedule"),
        "ask_penalty" if draft.returning => fixed("settle_reopened_penalty"),
        "ask_rule_name" if draft.returning => fixed("settle_reopened_name"),
        "ask_schedule" => target_line(draft),
        "ask_time_kind" if draft.device.is_some() => target_line(draft),
        "ask_penalty" | "ask_limit_sharing" => schedule_line(draft).map(edit),
        "ask_rule_name" => penalty_or_sharing_line(draft).or_else(|| schedule_line(draft)).map(edit),
        "review_rule" => match draft.reopened {
            Some("target") => target_line(draft),
            Some("schedule") => schedule_line(draft).map(edit),
            Some("penalty") => penalty_or_sharing_line(draft).map(edit),
            _ => Some(edit(spec::say("card.settle_set_name", &[("value", &review_name(draft, rules_path))]))),
        },
        "pick_app" | "pick_site" if draft.allow_only => fixed(&format!("settle_at_{node}_allow")),
        _ => fixed(&format!("settle_at_{node}")),
    };
    let (icon, mut text) = line.unwrap_or_else(|| edit(say("settle_setup", &[])));
    if text.chars().count() > LINE_CHARS {
        text = text.chars().take(LINE_CHARS - 1).chain(['\u{2026}']).collect();
    }
    settle(icon, &text)
}

/// The stable id of an installed app: two apps with one name in different folders differ.
pub fn app_id(app: &InstalledApp) -> String {
    format!("app:{}", app.path.display())
}

/// The name the draft will be saved with, for the review card.
fn review_name(draft: &RuleDraft, rules_path: &Path) -> String {
    use crate::dialog::actions::apply_rule::{default_name, suggested_name};
    match &draft.name {
        Some(NameChoice::Typed(text)) => text.clone(),
        Some(NameChoice::Default) => default_name(&crate::dialog::spec::dialogue_flow::guided_finish::preview_id(rules_path)),
        _ => suggested_name(draft),
    }
}

/// The guided form with its `stage` ("step" while asking, "review" once every question is
/// answered) and `done`: the answered steps in the order they were asked. The review stage also
/// shows the name the rule will get.
pub fn draft_card(draft: &RuleDraft, node: &str, rules_path: &Path) -> Option<Value> {
    let mut card = payload::draft_form(draft, node)?;
    let review = node == "review_rule";
    let name = review.then(|| review_name(draft, rules_path));
    let form = card.get_mut("rule_form")?.as_object_mut()?;
    if let (Some(name), Some(fields)) = (name, form.get_mut("fields").and_then(Value::as_array_mut)) {
        if let Some(field) = fields.iter_mut().find(|f| f["field"] == "name") {
            field["value"] = Value::from(name);
        }
    }
    let fields = form.get("fields").and_then(Value::as_array).cloned().unwrap_or_default();
    let done: Vec<Value> = ASKED
        .iter()
        .filter_map(|key| fields.iter().find(|f| f["field"] == *key && f["chosen"] == true)?.as_object().cloned())
        .map(|mut step| {
            step.remove("chosen");
            Value::Object(step)
        })
        .collect();
    form.insert("stage".to_string(), Value::from(if review { "review" } else { "step" }));
    form.insert("done".to_string(), Value::Array(done));
    card["settle"] = setup_settle(draft, node, rules_path);
    Some(card)
}

/// The apps picker: every installed app, running ones first, each with a stable id.
fn app_items(apps: &AppCatalog) -> Vec<Value> {
    let mut list = apps.apps().to_vec();
    list.sort_by_key(|app| !app.running);
    list.iter()
        .map(|app| {
            let mut item = json!({ "id": app_id(app), "name": app.name });
            if app.running {
                item["tag"] = Value::from("Running");
            }
            item
        })
        .collect()
}

/// The websites picker: the active tab of a browser in front, then the recent pages, then the
/// common sites, each site once.
fn site_items(tabs: &Candidates) -> Vec<Value> {
    let mut seen: Vec<String> = Vec::new();
    let mut items = Vec::new();
    let mut add = |domain: &str, tag: Option<&str>| {
        if seen.iter().any(|s| s == domain) {
            return;
        }
        seen.push(domain.to_string());
        let mut item = json!({ "id": domain, "name": domain });
        if let Some(tag) = tag {
            item["tag"] = Value::from(tag);
        }
        items.push(item);
    };
    if let Some(active) = tabs.active.as_deref() {
        add(active, Some("Active tab"));
    }
    for row in history_tail::recent(&history_tail::log_path()).iter().rev().filter(|row| row.web) {
        add(&row.domain, None);
    }
    for site in COMMON_SITES {
        add(site, None);
    }
    items
}

/// The target picker of `node` (`pick_app` or `pick_site`) with what the draft already holds as
/// `chosen`. None for any other node.
pub fn target_picker(node: &str, draft: &RuleDraft, tabs: &Candidates, apps: &AppCatalog) -> Option<Value> {
    let (kind, items, chosen) = match node {
        "pick_app" => ("apps", app_items(apps), draft.apps.iter().map(app_id).collect::<Vec<_>>()),
        "pick_site" => ("sites", site_items(tabs), draft.sites.clone()),
        _ => return None,
    };
    Some(json!({ "target_picker": { "kind": kind, "items": items, "chosen": chosen } }))
}

/// The payload of a guided question: the form, plus the picker while a target is being picked.
/// The card settles into the form's summary, which says the kind of rule the user chose.
pub fn step_payload(draft: &RuleDraft, node: &str, rules_path: &Path, tabs: &Candidates, apps: &AppCatalog) -> Option<Value> {
    let mut card = draft_card(draft, node, rules_path);
    if let Some(picker) = target_picker(node, draft, tabs, apps) {
        let base = card.get_or_insert_with(|| json!({}));
        if let (Some(base), Some(extra)) = (base.as_object_mut(), picker.as_object()) {
            base.extend(extra.clone());
        }
    }
    card
}
