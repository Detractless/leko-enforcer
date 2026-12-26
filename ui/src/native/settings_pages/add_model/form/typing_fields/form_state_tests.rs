//! The older form tests, a child of `form_state` so they keep its private access.

use super::*;
use crate::native::model_strip::strip_sizes::name_width;
use crate::native::settings_pages::one_model::info_lines::narrow_room as line_room;

fn type_in(form: &mut Form, text: &str) { for c in text.chars() { form.key(0, Some(c), false); } }

#[test]
fn a_form_is_filled_sent_and_left_by_keyboard_alone() {
    let mut f = Form::new(Way::Key);
    assert_eq!((f.rows(), f.phase.clone()), (vec![Field::Service, Field::Model, Field::Key, Field::Send], Phase::Fields));
    // Right steps the service, Other adds the address row, Left steps back.
    for _ in 0..4 { f.key(RIGHT, None, false); }
    assert_eq!(f.rows()[1], Field::Address);
    f.key(LEFT, None, false);
    assert_eq!(SERVICES[f.service].0, "openrouter");
    // Tab reaches the model row, letters go in, Backspace takes one out, Shift-Tab goes up.
    f.key(TAB, None, false);
    type_in(&mut f, "gpt-4o!");
    f.key(BACKSPACE, None, false);
    assert_eq!(f.model, "gpt-4o");
    f.key(TAB, None, true);
    assert_eq!(f.focus, 0);
    // Return on the model row goes on to the key row; an empty key is not sent, and its row is lit.
    f.key(DOWN, None, false);
    assert_eq!(f.key(RETURN, None, false), Step::Stay);
    assert_eq!(f.focus, 2);
    assert_eq!(f.key(RETURN, None, false), Step::Stay, "an empty key is not sent");
    assert_eq!((f.focus, f.lines().last().map(String::as_str)), (2, Some(words::FILL_IN)));
    f.paste("sk-test-123\n");
    let Step::Send(payload) = f.key(RETURN, None, false) else { panic!("Return on the last field sends") };
    let v: serde_json::Value = serde_json::from_str(&payload).unwrap();
    assert_eq!((v["kind"].as_str(), v["service"].as_str(), v["model"].as_str(), v["key"].as_str()), (Some("key"), Some("openrouter"), Some("gpt-4o"), Some("sk-test-123")));
    assert_eq!(f.phase, Phase::Checking);
    assert_eq!(f.lines().last().map(String::as_str), Some("Checking"));
    assert_eq!(f.key(TAB, None, false), Step::Stay, "keys wait while it checks");
    f.reply(false, "key_refused", &[]);
    assert_eq!((f.lines().last().map(String::as_str), f.rows()[f.focus]), (Some("That key was refused"), Field::Key));
    f.reply(true, "", &[]);
    assert!(matches!(f.phase, Phase::Failed(_)), "an answer after the first is ignored");
    assert_eq!(f.key(ESC, None, false), Step::Leave);
    // The tool form: name and command, then the Add row by tap.
    let mut t = Form::new(Way::Tool);
    type_in(&mut t, "My tool");
    t.key(TAB, None, false);
    type_in(&mut t, "/usr/bin/true");
    let Step::Send(payload) = t.tap(2) else { panic!("a tap on Add sends") };
    assert!(payload.contains("\"kind\":\"tool\"") && payload.contains("/usr/bin/true"));
    t.reply(true, "", &[]);
    assert_eq!(t.phase, Phase::Done);
}

#[test]
fn every_form_state_and_error_line_fits_the_bar() {
    let codes = ["bad_request", "missing_field", "bad_field", "bad_key", "bad_address", "not_https", "bad_args", "key_refused", "no_model", "offline", "slow",
        "redirect", "too_big", "limit", "service_error", "list_broken", "list_save", "keychain", "tool_missing", "tool_not_run", "tool_failed", "empty", "unknown_model", "no_key", "kind_unsupported", "zzz"];
    let long = vec!["a-very-long-model-name-with-many-parts-1".repeat(2); 3];
    for way in [Way::Key, Way::Tool] {
        for service in 0..SERVICES.len() {
            let mut f = Form::new(way);
            f.service = service;
            for field in f.rows() { if let Some(t) = f.text_mut(field) { ff::push_all(field, t, &"w".repeat(100)); } }
            let mut states = vec![f.clone()];
            states.extend(codes.iter().map(|c| { let mut g = f.clone(); g.phase = Phase::Checking; g.reply(false, c, &long); g }));
            for phase in [Phase::Done, Phase::Checking] { let mut g = f.clone(); g.phase = phase; states.push(g); }
            for state in states {
                for (i, line) in state.lines().iter().enumerate() {
                    assert!(!line.is_empty() && name_width(line) <= line_room(), "{way:?} {service} row {i}: {line:?}");
                }
            }
        }
    }
    for code in codes { assert!(!words::reason_line(code, &[]).is_empty() && name_width(&words::reason_line(code, &[])) <= line_room(), "{code}"); }
}

#[test]
fn each_typed_letter_changes_what_the_bar_compares_before_it_draws() {
    for way in [Way::Key, Way::Tool, Way::Hub] {
        let mut f = Form::new(way);
        if way == Way::Key { f.key(TAB, None, false); }
        for c in "ab".chars() { let before = format!("{f:?}"); type_in(&mut f, &c.to_string()); assert_ne!(format!("{f:?}"), before, "{way:?}"); }
    }
}

#[test]
fn the_key_is_never_drawn_printed_or_posted() {
    const SECRET: &str = "sk-SECRETSECRET-12345";
    let mut f = Form::new(Way::Key);
    f.key(TAB, None, false);
    type_in(&mut f, "gpt-4o");
    f.key(TAB, None, false);
    type_in(&mut f, SECRET);
    let shown = f.lines().join("\n");
    assert!(!shown.contains(SECRET) && !shown.contains("SECRET") && shown.contains("Key: \u{2022}\u{2022}"), "dots only: {shown}");
    assert!(shown.matches('\u{2022}').count() == SECRET.len());
    assert!(!format!("{f:?}").contains("SECRET") && format!("{f:?}").contains("21 dots"), "{f:?}");
    let Step::Send(payload) = f.key(RETURN, None, false) else { panic!("sent") };
    assert!(payload.contains(SECRET), "the helper's input holds it");
    assert!(!format!("{f:?}").contains("SECRET") && !f.lines().join("").contains("SECRET"), "kept only for a refusal, still never shown");
    assert!(f.lines()[2].starts_with("Key: \u{2022}"));
    f.reply(true, "", &[]);
    assert!(f.key.is_empty(), "wiped once the key is saved");
}

#[test]
fn a_key_with_spaces_or_quotes_stays_out_of_debug_text_and_every_line_shown() {
    const ODD: &str = "sk-QWERTY a\"b'c\\d";
    for refused in [false, true] {
        let mut f = Form::new(Way::Key);
        f.key(TAB, None, false);
        type_in(&mut f, "gpt-4o");
        f.key(TAB, None, false);
        type_in(&mut f, ODD);
        assert_eq!(f.key, ODD, "every printable letter is kept as typed");
        let Step::Send(payload) = f.key(RETURN, None, false) else { panic!("sent") };
        assert!(payload.contains("QWERTY"), "only the helper's input holds it");
        if refused { f.reply(false, "key_chars", &[]); }
        let (debug, lines) = (format!("{f:?}"), f.lines().join("\n"));
        for text in [&debug, &lines] {
            assert!(!text.contains("QWERTY") && !text.contains("a\"b") && !text.contains("c\\d") && !text.contains("sk-"), "{text}");
        }
        assert!(debug.contains("17 dots"), "{debug}");
    }
}
