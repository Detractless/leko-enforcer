use leko_glide::{compose_pack_verdict, CliRequest, CustomRuleSpec};

fn parse(line: &str) -> CliRequest {
    serde_json::from_str(line).unwrap_or_else(|error| panic!("{line}: {error}"))
}

fn rules_of(request: CliRequest) -> (String, Vec<CustomRuleSpec>, Vec<String>) {
    match request {
        CliRequest::CustomRules { text, rules, packs } => (text, rules, packs),
        other => panic!("not a custom rules request: {other:?}"),
    }
}

/// AC-012: "glide and the daemon read old and new message keys"
#[test]
fn glide_and_the_daemon_read_old_and_new_message_keys() {
    let old = r#"{"mode":"custom_rules","text":"page","rules":[{"rule":"no cats","threshold":0.5}],"packs":["games"]}"#;
    let new = r#"{"mode":"custom_website_rules","text":"page","custom_website_rules":[{"custom_website_rule":"no cats","threshold":0.5}],"packs":["games"]}"#;
    let mixed = r#"{"mode":"custom_website_rules","text":"page","rules":[{"rule":"no cats","threshold":0.5}],"packs":["games"]}"#;
    let (text, rules, packs) = rules_of(parse(old));
    assert_eq!((rules[0].rule.as_str(), packs.as_slice(), text.as_str()), ("no cats", &["games".to_string()][..], "page"));
    for line in [new, mixed] {
        let (new_text, new_rules, new_packs) = rules_of(parse(line));
        assert_eq!((new_text, new_rules, new_packs), (text.clone(), rules.clone(), packs.clone()), "{line}");
    }

    let single_old = parse(r#"{"mode":"custom_rule","text":"page","rule":"no cats"}"#);
    let single_new = parse(r#"{"mode":"custom_website_rule","text":"page","custom_website_rule":"no cats"}"#);
    assert_eq!(format!("{single_old:?}"), format!("{single_new:?}"));
    assert!(serde_json::from_str::<CliRequest>(r#"{"mode":"custom_things","text":"page"}"#).is_err());

    let verdict = compose_pack_verdict(&[], &[], &rules, &[0.9]);
    let written = serde_json::to_value(&verdict).unwrap();
    assert!(written.get("policy_triggered").is_some(), "the old key is still written");
    assert!(written.get("blocked_index").is_some());
    assert!(written.get("rule_triggered").is_none(), "glide still writes only the old keys");
    println!("glide and the daemon read old and new message keys: ok");
}
