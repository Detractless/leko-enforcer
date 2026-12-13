//! The wording rules every line of a list must pass, and which keys may be lists at all.

use std::collections::BTreeSet;

use leko_voice::dialog::spec::spec_lists::VARIETY_KEYS;
use leko_voice::dialog::spec::{build, default_spec, placeholders, Spec};

use crate::serial;

/// Words that must not reach a spoken line: the old names for things the user now sees as rules.
const BANNED: [&str; 5] = ["pill", "anchor", "policy pack", "custom rule", "pomodoro"];

fn sentences(text: &str) -> usize {
    let chars: Vec<char> = text.chars().collect();
    (0..chars.len()).filter(|&i| matches!(chars[i], '.' | '?' | '!') && chars.get(i + 1).is_none_or(|next| next.is_whitespace())).count()
}

/// Everything wrong with the lines of one list.
fn line_problems(key: &str, lines: &[String]) -> Vec<String> {
    let mut problems = Vec::new();
    let wanted: BTreeSet<String> = lines.first().map(|line| placeholders(line)).unwrap_or_default();
    let mut seen = BTreeSet::new();
    for line in lines {
        if placeholders(line) != wanted {
            problems.push(format!("{key}: `{line}` uses other placeholders than the first line"));
        }
        if line.contains('\u{2014}') || line.contains('\u{2013}') {
            problems.push(format!("{key}: a dash in `{line}`"));
        }
        if let Some(word) = BANNED.iter().find(|word| line.to_lowercase().contains(*word)) {
            problems.push(format!("{key}: banned word `{word}` in `{line}`"));
        }
        if sentences(line) > 2 || line.trim().is_empty() {
            problems.push(format!("{key}: `{line}` is empty or has more than 2 sentences"));
        }
        if !seen.insert(line.as_str()) {
            problems.push(format!("{key}: `{line}` is in the list twice"));
        }
    }
    problems
}

/// "every line of a list has the same placeholders no dash and no banned word"
#[test]
fn every_line_of_a_list_has_the_same_placeholders_no_dash_and_no_banned_word() {
    let _lock = serial();
    let words = default_spec();
    let mut problems = Vec::new();
    for key in VARIETY_KEYS {
        problems.extend(line_problems(key, &words.lists[key]));
    }
    assert!(problems.is_empty(), "{} problems:\n{}", problems.len(), problems.join("\n"));

    // The check itself catches each way a line can go wrong.
    let lists = |lines: &[&str]| lines.iter().map(|line| line.to_string()).collect::<Vec<_>>();
    assert!(!line_problems("k", &lists(&["Sealed {name}.", "Sealed it."])).is_empty(), "a dropped placeholder is caught");
    assert!(!line_problems("k", &lists(&["One.", "Two \u{2014} three."])).is_empty(), "a dash is caught");
    assert!(!line_problems("k", &lists(&["One.", "Moved the pill."])).is_empty(), "a banned word is caught");
    assert!(!line_problems("k", &lists(&["One.", "One."])).is_empty(), "a repeated line is caught");
    assert!(!line_problems("k", &lists(&["One.", "A. B. C."])).is_empty(), "a long line is caught");
    println!("every line of a list has the same placeholders no dash and no banned word: ok");
}

/// "only the twelve variety keys may be lists"
#[test]
fn only_the_twelve_variety_keys_may_be_lists() {
    let _lock = serial();
    let default = default_spec();
    let lists: BTreeSet<&str> = default.lists.keys().map(String::as_str).collect();
    assert_eq!(lists, VARIETY_KEYS.iter().copied().collect::<BTreeSet<_>>(), "the built-in file lists exactly the twelve variety keys");
    for (id, node) in &default.nodes {
        assert!(!node.say.is_empty() || node.route.is_some(), "{id} says nothing");
    }

    // A list on any other key is ignored in the live file: one logged problem, built-in line kept.
    for key in ["general.done", "seal.sealed_until", "errors.gone", "terms.menu"] {
        let (section, name) = key.split_once('.').unwrap();
        let live = format!("[{section}]\n{name} = [\"Reworded one.\", \"Reworded two.\"]\n");
        let built = build(&default, &default, Some(&live), "live.toml");
        let kept = built.spec.texts.get(key).cloned();
        assert_eq!(kept, default.texts.get(key).cloned(), "{key}: the built-in line stays");
        assert!(!built.spec.lists.contains_key(key), "{key} became a list");
        let about: Vec<&String> = built.log.iter().filter(|line| line.contains(key)).collect();
        assert_eq!(about.len(), 1, "{key}: one logged problem, got {:?}", built.log);
    }
    // A list on a variety key is taken, with its lines in order.
    let live = "[general]\ncancel = [\"First new.\", \"Second new.\"]\n";
    let built: Spec = build(&default, &default, Some(live), "live.toml").spec;
    assert_eq!(built.lists["general.cancel"], ["First new.", "Second new."]);
    assert_eq!(built.texts["general.cancel"], "First new.");
    println!("only the twelve variety keys may be lists: ok");
}
