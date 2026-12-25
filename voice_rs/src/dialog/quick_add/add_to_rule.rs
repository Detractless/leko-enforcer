//! "Add this site to Social": the front tab's site goes into a named website rule through the same
//! edit gate as every other edit. Adding a site to a block list tightens it; adding one to an
//! allow-only list loosens it, so a seal can refuse that. A duplicate, an unknown name and an app
//! rule change nothing.

use leko_core::domain::ChangeDirection;
use leko_core::models::Target;
use leko_core::store::native_json::NativeStore;

use crate::dialog::actions::turn_steps::TurnIn;
use crate::dialog::actions::undo_step::diff;
use crate::dialog::actions::DialogueFrame;
use crate::dialog::applied_edit::commit;
use crate::dialog::block_step::plain;
use crate::dialog::rule_edit::build_edit::build;
use crate::dialog::rule_edit::read_edit::Edit;
use crate::dialog::rule_form::payload;
use crate::dialog::spec;
use crate::seal_gate::load_rules;

/// The rule the words name: its whole name, else the longest rule name the words contain.
fn find(store: &NativeStore, words: &str) -> Option<usize> {
    let mut said = plain(words);
    for lead in ["the ", "my "] {
        said = said.strip_prefix(lead).unwrap_or(&said).to_string();
    }
    let said = said.strip_suffix(" rule").unwrap_or(&said).to_string();
    let named = |index: usize| plain(&store.rules[index].name);
    (0..store.rules.len())
        .find(|&index| named(index) == said)
        .or_else(|| (0..store.rules.len()).filter(|&index| !named(index).is_empty() && format!(" {said} ").contains(&format!(" {} ", named(index)))).max_by_key(|&index| named(index).len()))
}

/// The reply to "add this site to <words>" for `domain`.
pub fn run(frame: &mut DialogueFrame, input: &TurnIn, words: &str, domain: &str) -> String {
    let before = match load_rules(input.rules_path) {
        Ok(store) => store,
        Err(reply) => return reply,
    };
    let Some(index) = find(&before, words) else {
        return which_rule(frame, domain, input);
    };
    let old = before.rules[index].clone();
    let name = old.name.as_str();
    let (held, direction) = match &old.target {
        Target::SpecificWebsites { sites } => (sites.iter().any(|s| s == domain), ChangeDirection::Tighten),
        Target::AllowOnlyWebsites { allowed_sites, .. } => (allowed_sites.iter().any(|s| s == domain), ChangeDirection::Weaken),
        Target::SpecificApps { .. } | Target::AllowOnlyApps { .. } => return spec::say("quick_add.app_rule", &[("name", name)]),
        _ => return spec::say("quick_add.no_sites", &[("name", name)]),
    };
    if held {
        return spec::say("quick_add.already_in", &[("domain", domain), ("name", name)]);
    }
    let edit = Edit::Sites { sites: vec![domain.to_string()], remove: false };
    let Some(mut change) = build(&old, &edit, &input.now) else {
        return spec::say("rules.not_made", &[]);
    };
    change.direction = direction;
    change.verb = "rules.verbs.adding_sites_to";
    let mut store = before.clone();
    let committed = commit(&mut store, index, change, input.rules_path, &input.now);
    if committed.landed.is_none() {
        return committed.result.reply;
    }
    if let Ok(after) = load_rules(input.rules_path) {
        frame.undo = Some(diff(&before, &after));
    }
    frame.last_rule_id = Some(old.id.clone());
    frame.next_open = Some("quick_added".to_string());
    spec::say("quick_add.added", &[("domain", domain), ("name", name)])
}

/// An unknown rule name: ask which rule, with the rules table as the picker.
fn which_rule(frame: &mut DialogueFrame, domain: &str, input: &TurnIn) -> String {
    let snap = input.snap();
    let locked: Vec<bool> = snap.rules.iter().map(|view| view.sealed_now).collect();
    let rules: Vec<_> = snap.rules.iter().map(|view| view.rule.clone()).collect();
    let table = payload::rules_table_gated(&rules, &locked);
    frame.payload = Some(crate::dialog::rule_form::description_entry::add_to_table(table, &rules, &snap.descriptions));
    spec::say("quick_add.which_rule", &[("domain", domain)])
}
