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
    assert_eq!((f.focus, f.lines().last().map(String::as_str)), (2, Some("Add")), "no line is said; the cursor stays in the empty row");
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
    t.key(TAB, None, false);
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
        f.key(TAB, None, false); // the key form moves off its service row, the others wake from rest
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

#[test]
fn a_form_that_starts_with_a_text_row_opens_with_no_cursor_until_a_click_tab_or_arrow() {
    for way in [Way::Tool, Way::File, Way::Hub] {
        let fresh = || Form::new(way);
        let f = fresh();
        assert!(f.rest && f.box_field().is_none() && f.lit().is_none(), "{way:?} opens at rest");
        // A letter or a paste is dropped, so nothing is typed into a row nobody picked.
        let mut g = fresh();
        let shown = g.lines();
        assert_eq!(g.key(0, Some('x'), false), Step::Stay);
        g.paste("abc");
        assert!(g.rest && g.lines() == shown && g.box_field().is_none(), "{way:?}: nothing typed at rest");
        // Tab, Down and Return put the cursor in the first row.
        for code in [TAB, DOWN, RETURN] {
            let mut g = fresh();
            g.key(code, None, false);
            assert!(!g.rest && g.focus == 0 && g.box_field() == Some(g.rows()[0]), "{way:?}: key {code}");
        }
        // Up and Shift-Tab light Add, which takes no cursor.
        for (code, shift) in [(UP, false), (TAB, true)] {
            let mut g = fresh();
            g.key(code, None, shift);
            assert!(!g.rest && g.rows()[g.focus] == Field::Send && g.box_field().is_none(), "{way:?}: key {code} shift {shift}");
        }
        // A click on a row ends rest and puts the cursor in it.
        let mut g = fresh();
        g.tap(0);
        assert!(!g.rest && g.box_field() == Some(g.rows()[0]), "{way:?}: a click");
        // A letter now goes in, once the cursor is somewhere (the File row takes it as a path).
        g.key(0, Some('x'), false);
        assert!(g.lines()[0].contains('x'), "{way:?}");
    }
}

#[test]
fn add_with_an_empty_row_puts_the_cursor_in_the_first_empty_row_and_says_nothing() {
    assert_eq!(words::reason_line("missing_field", &[]), words::reason_line("never_heard_of_it", &[]), "the general line");
    assert_eq!(words::reason_line("bad_field", &[]), "That model could not be added");
    for way in [Way::Key, Way::Tool, Way::Hub, Way::File] {
        for last in [false, true] {
            let mut f = Form::new(way);
            let send = f.rows().len() - 1;
            if last { f.tap(send); } else { f.key(TAB, None, true); f.key(RETURN, None, false); }
            if f.rows()[f.focus] == Field::Send && !last { f.key(RETURN, None, false); }
            let first_empty = f.rows().iter().position(|r| r.is_text()).unwrap();
            assert_eq!((f.focus, f.rest, f.phase.clone()), (first_empty, false, Phase::Fields), "{way:?} last {last}");
            assert!(f.lines().iter().all(|l| !l.contains("Fill in")), "{way:?}: {:?}", f.lines());
            assert_eq!(f.lines().last().map(String::as_str), Some("Add"));
        }
    }
}

#[test]
fn the_api_key_form_still_opens_on_its_service_row_with_no_box() {
    let f = Form::new(Way::Key);
    assert!(!f.rest && f.focus == 0 && f.rows()[0] == Field::Service && f.box_field().is_none());
    assert_eq!(f.lit(), Some(0), "the service row is lit at open");
}

#[test]
fn return_in_an_empty_file_row_opens_the_file_window_and_with_a_path_it_adds() {
    let mut f = Form::new(Way::File);
    f.tap(0);
    assert_eq!(f.key(RETURN, None, false), Step::Pick, "an empty File row asks for the window");
    f.paste("   ");
    assert_eq!(f.key(ENTER, None, false), Step::Pick, "spaces are still empty");
    f.picked(Some("/data/a/model.gguf".to_string()));
    assert_eq!((f.focus, f.box_field(), f.box_words(Field::File).as_str()), (0, Some(Field::File), "/data/a/model.gguf"));
    let Step::Send(payload) = f.key(RETURN, None, false) else { panic!("Return with a path adds") };
    let v: serde_json::Value = serde_json::from_str(&payload).unwrap();
    assert_eq!((v["kind"].as_str(), v["path"].as_str()), (Some("file"), Some("/data/a/model.gguf")));
}

#[test]
fn a_refused_path_shows_its_plain_line_keeps_what_was_typed_and_puts_the_cursor_in_the_file_row() {
    for (why, line) in [("file_gone", "No file at that path"), ("not_a_file", "That is a folder, not a model file")] {
        let mut f = Form::new(Way::File);
        f.tap(0);
        type_in(&mut f, "/data/nowhere/a.gguf");
        assert!(matches!(f.key(RETURN, None, false), Step::Send(_)));
        f.focus = 1; // the cursor may have moved to Add while it checked
        f.reply(false, why, &[]);
        assert_eq!(f.lines().last().map(String::as_str), Some(line), "{why}");
        assert_eq!((f.focus, f.box_field(), f.rest), (0, Some(Field::File), false), "{why}: the cursor is in the File row");
        assert_eq!(f.box_words(Field::File), "/data/nowhere/a.gguf", "{why}: what was typed stays");
        type_in(&mut f, "x");
        assert_eq!(f.lines().last().map(String::as_str), Some("Add"), "{why}: the next letter clears the line");
        assert_eq!(f.box_words(Field::File), "/data/nowhere/a.ggufx", "the letter joins the kept words");
    }
    // A path that does not start with / or ~/ is refused here, sends nothing and says why.
    let mut f = Form::new(Way::File);
    f.tap(0);
    type_in(&mut f, "models/a.gguf");
    assert_eq!(f.key(RETURN, None, false), Step::Stay);
    assert_eq!((f.lines().last().map(String::as_str), f.focus, f.box_field()), (Some("Start the path with / or ~/"), 0, Some(Field::File)));
}
