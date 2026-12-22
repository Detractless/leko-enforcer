//! Capital L in "Leko app", rule names, and the words that are gone from spoken lines.

use std::path::Path;

use leko_core::models::Seal;
use leko_voice::dialog::spec::{self, spec_wording::boundary};
use leko_voice::turn_context::execute_core_command;

use crate::scripted_thread::{config_root, serial, site_rule, Thread};

/// Every spoken string in the default words, with its key.
fn spoken() -> Vec<(String, String)> {
    let spec = spec::default_spec();
    let mut out: Vec<(String, String)> = spec.texts.iter().map(|(k, v)| (k.clone(), v.clone())).collect();
    for (key, lines) in &spec.lists {
        out.extend(lines.iter().map(|line| (key.clone(), line.clone())));
    }
    out.extend(spec.nodes.iter().map(|(id, node)| (format!("node.{id}"), node.say.clone())));
    out
}

/// AC-009: "Leko app" has a capital L, and the voice limits wording lives in one key.
pub fn check_leko_app() {
    let all = spoken();
    let lowercase: Vec<_> = all.iter().filter(|(_, text)| text.contains("leko app")).collect();
    assert!(lowercase.is_empty(), "lowercase leko app: {lowercase:?}");
    let words = spec::default_spec();
    let mut capital: Vec<&str> = words.texts.iter().filter(|(_, t)| t.contains("Leko app")).map(|(k, _)| k.as_str()).collect();
    capital.sort();
    assert_eq!(capital.len(), 5, "the lines that name the Leko app: {capital:?}");
    let by_voice: Vec<&str> = words.texts.iter().filter(|(_, t)| t.contains("By voice")).map(|(k, _)| k.as_str()).collect();
    assert_eq!(by_voice, ["errors.by_voice_limits"], "the voice limits wording stays in one key");
    for key in ["boundary.online", "boundary.device", "boundary.notifications", "general.unsupported"] {
        assert!(spec::default_spec().lists[key].iter().all(|line| !line.to_lowercase().contains("leko app")), "{key}");
    }
    assert!(boundary::unsupported_reply("mute notifications").len() > 10);
}

fn turn_off_by(rule_name: &str, said: &str) -> bool {
    let mut thread = Thread::with(vec![site_rule("yt", rule_name, &["youtube.com"], true)]);
    thread.say(said);
    !thread.saved()[0].enabled
}

/// AC-017: a voice made rule is named after its site, and older names still match.
pub fn check_rule_names() {
    let _guard = serial();
    config_root();
    let mut thread = Thread::open();
    thread.say("Block YouTube for 1 hour");
    assert_eq!(thread.saved()[0].name, "YouTube");
    let listed = thread.say("What rules do I have?");
    // The list is one sentence; the rule itself is named in the rules table payload.
    assert_eq!(listed, "You have 1 rule. You can manage it below, or ask me to make a change.");
    let table = thread.ctx.dialog.frame.payload.as_ref().map(|p| format!("{p:?}")).unwrap_or_default();
    assert!(table.contains("YouTube"), "the table names the rule: {table}");
    assert!(!listed.contains("YouTube blocks YouTube"), "{listed:?}");
    // A rule already saved as "Block YouTube" keeps its name.
    let mut old = Thread::with(vec![site_rule("yt", "Block YouTube", &["youtube.com"], true)]);
    old.say("What rules do I have?");
    assert_eq!(old.saved()[0].name, "Block YouTube");
    for name in ["YouTube", "Block YouTube"] {
        assert!(turn_off_by(name, "Turn off YouTube"), "{name}: turn off YouTube");
        assert!(turn_off_by(name, "Turn off Block YouTube"), "{name}: turn off Block YouTube");
    }
    let mut sealed = site_rule("yt", "YouTube", &["youtube.com"], true);
    sealed.seal = Seal::CountdownSeal { wait_seconds: 600, unseal_requested_at: None };
    // The seal is shown in the rules table payload, not in the one-sentence reply.
    let mut seal_thread = Thread::with(vec![sealed]);
    let listed = seal_thread.say("What rules do I have?");
    assert_eq!(listed, "You have 1 rule. You can manage it below, or ask me to make a change.");
    let table = seal_thread.ctx.dialog.frame.payload.as_ref().map(|p| p.to_string()).unwrap_or_default();
    assert!(table.contains("\"sealed\":true"), "the table marks the seal: {table}");
}

/// AC-018: the theme and corner replies have no pill or anchor jargon.
pub fn check_theme_and_corner() {
    let _guard = serial();
    let root = config_root().join("pill-jargon");
    std::fs::create_dir_all(&root).unwrap();
    let config = root.join("pill-config.json");
    let says = |text: &str| execute_core_command("change_state", text, Path::new(""), &config);
    assert_eq!(says("switch to light mode").as_deref(), Some("Switched to light mode."));
    assert_eq!(says("switch to dark mode").as_deref(), Some("Switched to dark mode."));
    assert_eq!(says("move it to the top right").as_deref(), Some("Moved to the top right."));
    for (key, text) in &spec::default_spec().texts {
        if key.starts_with("pill.") && key != "pill.speaking_label" {
            let lower = text.to_lowercase();
            assert!(!lower.contains("pill") && !lower.contains("anchor"), "{key}: {text:?}");
        }
    }
    let gone = &spec::default_spec().texts["edit.rule_gone"];
    assert!(gone.contains("rule") && !gone.to_lowercase().contains("block"), "{gone:?}");
}

/// AC-019: replies that already say no change drop the tail; the three that need it keep it.
pub fn check_no_change_tail() {
    let texts = &spec::default_spec().texts;
    let tail = "so nothing changed";
    for key in [
        "custom.already_exists", "custom.unknown_rule", "custom.many_match", "packs.unknown", "packs.not_saved",
        "edit.rule_gone", "errors.no_rule_matches", "errors.gone",
    ] {
        assert!(!texts[key].contains(tail), "{key}: {:?}", texts[key]);
    }
    for key in ["seal.seal_failed", "errors.unsaved", "errors.clock"] {
        assert!(texts[key].contains(tail), "{key}: {:?}", texts[key]);
    }
}
