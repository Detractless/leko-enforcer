//! site-limit-sharing: the Rule Form's Limit field and its edit.

use leko_core::models::{Seal, Sharing, UsageLimit, Period};
use leko_core::TechnologyManagementRule as Rule;
use serde_json::Value;

use crate::{site_rule, Thread};

fn line(node: &str, id: &str) -> String {
    format!(r#"{{"action":"footer_pick","node":"{node}","id":"{id}"}}"#)
}

fn pick(t: &mut Thread, node: &str, id: &str) {
    assert!(t.pick(&line(node, id)).is_some(), "{node} {id} ran");
}

fn limited(id: &str, sites: &[&str]) -> Rule {
    let mut rule = site_rule(id, "Social", sites, Seal::NoSeal);
    rule.schedule.usage_based = Some(UsageLimit::TimeLimit { minutes: 5, period: Period::Daily, sharing: Sharing::Shared });
    rule
}

fn limit_field(t: &Thread) -> Option<Value> {
    let form = t.payload()?["rule_form"].clone();
    form["fields"].as_array()?.iter().find(|f| f["field"] == "sharing").cloned()
}

/// AC-008: "The Rule Form shows "Limit: Shared" or "Limit: Separate" for such a rule, and the user can change it by editing the rule."
#[test]
fn rule_form_shows_and_edits_sharing() {
    let mut t = Thread::with(vec![limited("rule-001", &["chatgpt.com", "gemini.google.com"]), limited("rule-002", &["x.com"])]);
    pick(&mut t, "rules_table", "edit:rule-001");
    assert_eq!(t.node(), "edit_card");
    let field = limit_field(&t).expect("a sharing field");
    assert_eq!(field["label"], "Limit");
    assert_eq!(field["value"], "Shared");
    assert_eq!(field["locked"], false);
    assert_eq!(field["choices"].as_array().unwrap().len(), 2);

    pick(&mut t, "rule_form", "set:sharing:separate");
    pick(&mut t, "edit_card", "save_changes");
    let saved = t.saved();
    let Some(UsageLimit::TimeLimit { sharing, minutes, .. }) = saved[0].schedule.usage_based.clone() else { panic!("no time limit") };
    assert_eq!((sharing, minutes), (Sharing::Separate, 5));

    // The form now reads Separate.
    pick(&mut t, "rules_table", "edit:rule-001");
    assert_eq!(limit_field(&t).unwrap()["value"], "Separate");

    // A one-site rule shows no Limit field.
    pick(&mut t, "edit_card", "cancel_edit");
    pick(&mut t, "rules_table", "edit:rule-002");
    assert!(limit_field(&t).is_none());
    println!("rule_form_shows_and_edits_sharing: ok");
}
