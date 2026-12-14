//! Checks on the default words: old sentences by key, sentence length, known slots, and the
//! layout rules of the changed files.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::process::Command;

use leko_voice::dialog::spec::{self, placeholders, DEFAULT_SOURCE};

use crate::guardrail::rust_files;

/// Old location, new key and the sentence as it was, one row per line (from the key map).
const OLD_SENTENCES: &str = include_str!("fixtures/old_sentences.tsv");

/// Sentences the owner approved to change: (key, old sentence, new sentence).
pub const APPROVED: &[(&str, &str, &str)] = &[
    // FLAG 1: both voice seal paths use one 10 minute countdown (AC-019).
    ("seal.sealed_countdown", "Sealed {name} with a 5-minute countdown.", "Sealed {name} with a 10 minute countdown seal."),
    // AC-017: at most two sentences, so the three sentence reply is joined into two.
    (
        "errors.which_rule",
        "Which rule? Say its site or its name. Nothing changed.",
        "Which rule? Nothing changed, so say its site or its name.",
    ),
    // True ladder: rule names are the plain targets, and the results come from the ladder.
    ("rules.name_sites", "Block {sites}", "{sites}"),
    ("rules.name_apps", "Block the {apps} app", "{apps}"),
    ("custom.list_on", "Custom rules on: {rules}.", "Custom Website Rules on: {rules}."),
    ("packs.list_on", "Policy packs on: {packs}.", "Topics on: {packs}."),
    ("node.pick_site", "Which website should I block?", "Which websites should I use?"),
    ("node.rule_applied", "Blocked {targets} {span}.", "{result}"),
    ("node.offer_first_rule", "You have no rules yet. Want me to make one?", "You have no rules yet, want me to make one?"), // AC-007 one sentence
    ("node.offer_rule_none_on", "You have no rules on right now. Want me to make one?", "You have no rules on right now, want me to make one?"),
    // The term list comes from the term file: the five pillars.
    (
        "terms.menu",
        "I can explain target, schedule, seal, pass, policy pack, custom rule and Pomodoro. Which one?",
        "I can explain rule, target, schedule, penalty, pass and seal. Which one?",
    ),
    // teacher-spec-lock-and-playbook: plain wording, singular counts and no repeated tails.
    ("general.unsupported", "I can't do that yet. I can help with blocking rules, schedules, timers, and passes.", "I'm not built for that. I can help with blocking rules, schedules, timers and passes."),
    ("pill.theme_light", "Switched the pill to light theme.", "Switched to light mode."),
    ("pill.theme_dark", "Switched the pill to dark theme.", "Switched to dark mode."),
    ("pill.anchor_moved", "Moved the pill anchor to {corner}.", "Moved to the {corner}."),
    (
        "pass.needs_focus",
        "No pass for {name} yet: it needs {required} focus seconds and {done} are done.",
        "No pass for {name} yet. It needs {required} of focus, and you have {done} so far.",
    ),
    ("pass.refused", "No pass for {name}: {error}.", "I couldn't give a pass for {name}."),
    ("custom.already_exists", "A rule for {topic} already exists, so nothing changed.", "A rule for {topic} already exists."),
    ("custom.unknown_rule", "I couldn't find that custom rule, so nothing changed.", "I couldn't find that custom rule."),
    (
        "custom.many_match",
        "{count} custom rules match, so nothing changed. Which one: {first} or {second}?",
        "{count} custom rules match. Which one: {first} or {second}?",
    ),
    ("packs.unknown", "I don't know a pack by that name, so nothing changed.", "I don't know a pack by that name."),
    ("packs.not_saved", "{name} isn't saved, so nothing changed.", "{name} isn't saved."),
    ("edit.rule_gone", "That block is gone, so nothing changed.", "That rule is gone."),
    ("errors.no_rule_matches", "No rule matches {site}, so nothing changed.", "No rule matches {site}."),
    ("errors.gone", "That rule is gone, so nothing changed.", "That rule is gone."),
    ("pass.reason_countdown", "its {seconds} second countdown has to run in the leko app.", "its {seconds} second countdown has to run in the Leko app."),
    ("pass.reason_other", "its requirement has to be done in the leko app.", "its requirement has to be done in the Leko app."),
    (
        "unlock.needs_challenge",
        "{name} has a seal that needs a typed check, a password or a verifier, so unlock it in the leko app. Nothing changed.",
        "{name} has a seal that needs a typed check, a password or a verifier, so unlock it in the Leko app. Nothing changed.",
    ),
    ("unlock.step_fallback", "Unlock it in the leko app.", "Unlock it in the Leko app."),
    (
        "errors.by_voice_limits",
        "By voice I can turn a rule on or off, seal it, delete it, ask for its pass or start its countdown unlock. Other changes go through the leko app.",
        "By voice I can turn a rule on or off, seal it, delete it, ask for its pass or start its countdown unlock. Other changes go through the Leko app.",
    ),    ("terms.term_list", "target, schedule, seal, pass, policy pack, custom rule and Pomodoro", "rule, target, schedule, penalty, pass and seal"),
    // AC-014 (decision T-D7): canonical words, no "policy pack" and no "seal a block".
    ("general.capability_actions", "I can block a site, an app or a policy pack for a set time, seal a block, and check or list your rules.", "I can block apps, websites or the whole device for a set time or on a schedule, seal a rule so it can't be turned off early, and check or list your rules."),
    ("rules.phrase_app", "the {app} app", "the application {app}"), // AC-012
    // Dialog bugfix pass: an app target reads "the application Anki", so "the {target} block" said "the the".
    ("node.confirm_seal_until", "Seal the {target} block until {time}? You won't be able to turn it off or delete it before then.", "Seal the block on {target} until {time}? You won't be able to turn it off or delete it before then."),
    ("node.confirm_seal_countdown", "Seal the {target} block with a 10 minute countdown seal? Turning it off would then take a 10 minute wait.", "Seal the block on {target} with a 10 minute countdown seal? Turning it off would then take a 10 minute wait."),
    ("node.confirm_delete", "Delete the {target} rule? {Target} will be open again right away.", "Delete the rule for {target}? {Target} will be open again right away."),
];

#[test]
fn the_capability_answer_uses_only_canonical_words_and_no_rule_example() {
    let _lock = crate::scripted_thread::serial();
    let said = crate::scripted_thread::Thread::with(vec![crate::scripted_thread::site_rule("v", "Block the Vivaldi app", &["vivaldi.com"], true)]).say("what can you do");
    assert_eq!(said, spec::say("general.capability", &[]), "the same words for every setup");
    for bad in ["policy pack", "seal a block", "Vivaldi", "vivaldi.com", "Your ", "such as", "Block the"] { assert!(!said.contains(bad), "{bad} in {said}"); }
    println!("the capability answer uses only canonical words and no rule example: ok");
}

pub fn crate_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn workspace() -> PathBuf {
    crate_root().parent().unwrap().to_path_buf()
}

/// Keys of the default words whose sentence is not today's sentence and not an approved edit.
pub fn old_sentence_problems() -> Vec<String> {
    let words = spec::default_spec();
    let mut problems = Vec::new();
    let mut seen = 0;
    for row in OLD_SENTENCES.lines() {
        let [key, location, old] = row.splitn(3, '\t').collect::<Vec<_>>()[..] else {
            problems.push(format!("bad row: {row}"));
            continue;
        };
        seen += 1;
        let wanted = APPROVED.iter().find(|(k, was, _)| *k == key && *was == old).map_or(old, |(_, _, new)| *new);
        if let Some(id) = key.strip_prefix("node.") {
            match words.nodes.get(id) {
                Some(node) if node.say == wanted => {}
                other => problems.push(format!("{key} ({location}): wanted `{wanted}`, the default says {:?}", other.map(|n| &n.say))),
            }
            continue;
        }
        if key == "(retired)" {
            let alive = words.texts.values().chain(words.nodes.values().map(|n| &n.say)).any(|text| text == old);
            if alive {
                problems.push(format!("retired sentence is still in the default: {old}"));
            }
            continue;
        }
        if key.starts_with("option_sets.") {
            continue;
        }
        match words.texts.get(key) {
            Some(text) if text == wanted => {}
            Some(text) => problems.push(format!("{key} ({location}): wanted `{wanted}`, the default says `{text}`")),
            None => problems.push(format!("{key} ({location}) is missing from the default")),
        }
    }
    for (key, old, new) in APPROVED {
        if !OLD_SENTENCES.lines().any(|row| row.starts_with(&format!("{key}\t")) && row.ends_with(old)) {
            problems.push(format!("approved edit {key} does not match a row of the old sentences"));
        }
        let now = match key.strip_prefix("node.") {
            Some(id) => words.nodes.get(id).map(|node| node.say.as_str()),
            None => words.texts.get(*key).map(String::as_str),
        };
        if now != Some(new) {
            problems.push(format!("approved edit {key} is not in the default"));
        }
    }
    assert!(seen > 200, "only {seen} old sentences are in the table");
    problems
}

/// How many sentences `text` has: a full stop, question mark or exclamation mark that ends a word.
pub fn sentence_count(text: &str) -> usize {
    let chars: Vec<char> = text.chars().collect();
    chars
        .iter()
        .enumerate()
        .filter(|(i, c)| matches!(c, '.' | '?' | '!') && chars.get(i + 1).is_none_or(|next| next.is_whitespace()))
        .count()
}

/// The slot names each key is filled with in `src`, for the call sites that list their slots.
fn call_sites() -> BTreeMap<String, BTreeSet<String>> {
    let mut files = Vec::new();
    rust_files(&crate_root().join("src"), &mut files);
    let sources: Vec<String> = files.iter().map(|f| std::fs::read_to_string(f).unwrap()).collect();
    let words = spec::default_spec();
    let names: Vec<&String> = words.texts.keys().chain(words.nodes.keys()).collect();
    let mut found: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for name in names {
        let quoted = format!("\"{name}\"");
        for source in &sources {
            for (at, _) in source.match_indices(&quoted) {
                let rest = source[at + quoted.len()..].trim_start_matches([',', ' ', '\n']);
                let Some(list) = rest.strip_prefix("&[") else { continue };
                let end = list.find("])").unwrap_or(list.len());
                let slots = list[..end].split("(\"").skip(1).filter_map(|part| part.split('"').next()).map(str::to_string);
                found.entry(name.clone()).or_default().extend(slots);
            }
        }
    }
    found
}

/// Every default reply that is too long, has a dash, or holds a placeholder the code never fills.
pub fn reply_problems() -> Vec<String> {
    let words = spec::default_spec();
    let sites = call_sites();
    let header = DEFAULT_SOURCE.split("\n[").next().unwrap_or_default();
    let mut everything: BTreeSet<String> = sites.values().flatten().cloned().collect();
    everything.extend(placeholders(header));
    let mut problems = Vec::new();
    let mut check = |name: &str, text: &str, extra: &[&str]| {
        if sentence_count(text) > 2 {
            problems.push(format!("{name}: more than 2 sentences: {text}"));
        }
        if text.contains('\u{2014}') || text.contains('\u{2013}') {
            problems.push(format!("{name}: a dash in: {text}"));
        }
        let section = name.rsplit_once('.').map_or("", |(section, _)| section);
        let known = sites.get(name).unwrap_or(&everything);
        let unused = !sites.contains_key(name);
        for slot in placeholders(text) {
            let lower = format!("{}{}", slot[..1].to_lowercase(), &slot[1..]);
            let sibling = words.texts.contains_key(&format!("{section}.{lower}"));
            let documented = unused && everything.contains(&lower);
            if !known.contains(&slot) && !known.contains(&lower) && !sibling && !documented && !extra.contains(&lower.as_str()) {
                problems.push(format!("{name}: no code fills {{{slot}}}"));
            }
        }
    };
    for (key, text) in &words.texts {
        check(key, text, &[]);
    }
    for (id, node) in &words.nodes {
        check(id, &node.say, &[]);
        for option in &node.options {
            check(&format!("{id}.{}", option.id), &option.label, &["domain", "app", "pack"]);
        }
    }
    problems
}

/// The default text with every sentence reworded and every placeholder kept, so a test can run the
/// same talk on different words.
pub fn reworded_source() -> String {
    const KEPT: [&str; 13] = [
        "id", "label", "mode", "next", "hears", "source", "value", "option_set", "yes_next", "no_next", "kind", "to_until", "to_countdown",
    ];
    let mut out = String::new();
    // Inside a multi line list of lines (`greeting = [` ... `]`) every quoted line is reworded.
    let mut in_list = false;
    for line in DEFAULT_SOURCE.lines() {
        let bare_key = line.split_once(" = [").filter(|(_, rest)| rest.trim().is_empty()).map(|(key, _)| key.trim());
        if bare_key.is_some_and(|key| !KEPT.contains(&key) && !key.starts_with('#')) {
            in_list = true;
        } else if in_list && line.trim() == "]" {
            in_list = false;
        } else if in_list && line.trim_start().starts_with('"') {
            let inner = line.trim().trim_end_matches(',');
            let slots: String = placeholders(inner).iter().map(|p| format!(" {{{p}}}")).collect();
            out.push_str(&format!("  \"Reworded here{slots}\",\n"));
            continue;
        }
        let reworded = line.split_once(" = \"").filter(|(key, value)| {
            let bare = key.trim();
            !line.trim_start().starts_with('#') && !KEPT.contains(&bare) && value.ends_with('"') && !value.ends_with("\\\"")
        });
        match reworded {
            Some((key, value)) => {
                let inner = &value[..value.len() - 1];
                let slots: String = placeholders(inner).iter().map(|p| format!(" {{{p}}}")).collect();
                out.push_str(&format!("{key} = \"Reworded here{slots}\"\n"));
            }
            None => {
                out.push_str(line);
                out.push('\n');
            }
        }
    }
    out
}

fn git(args: &[&str]) -> String {
    let output = Command::new("git").args(args).current_dir(workspace()).output().expect("git runs");
    String::from_utf8_lossy(&output.stdout).to_string()
}

fn packages(lock: &str) -> usize {
    lock.lines().filter(|line| *line == "[[package]]").count()
}

fn snake_case(name: &str) -> bool {
    !name.is_empty() && name.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
}

fn files_under(folder: &Path, extensions: &[&str], out: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(folder).unwrap().flatten() {
        let path = entry.path();
        let skip = path.file_name().is_some_and(|n| n == "target");
        if path.is_dir() && !skip {
            files_under(&path, extensions, out);
        } else if path.extension().is_some_and(|e| extensions.contains(&e.to_str().unwrap_or(""))) {
            out.push(path);
        }
    }
}

/// Everything that breaks the layout rules or touches a protected path.
pub fn layout_problems() -> Vec<String> {
    let root = crate_root();
    let mut problems = Vec::new();
    let mut code = Vec::new();
    files_under(&root, &["rs"], &mut code);
    let mut per_folder: BTreeMap<PathBuf, usize> = BTreeMap::new();
    for file in &code {
        let text = std::fs::read_to_string(file).unwrap();
        let shown = file.strip_prefix(&root).unwrap().display().to_string();
        if text.lines().count() > 349 {
            problems.push(format!("{shown}: {} lines, at most 349", text.lines().count()));
        }
        let stem = file.file_stem().unwrap().to_str().unwrap();
        if !snake_case(stem) {
            problems.push(format!("{shown}: the name is not snake_case"));
        }
        *per_folder.entry(file.parent().unwrap().to_path_buf()).or_default() += 1;
    }
    for (folder, count) in &per_folder {
        if *count > 8 {
            problems.push(format!("{}: {count} code files, at most 8", folder.strip_prefix(&root).unwrap().display()));
        }
    }
    if per_folder[&root.join("src")] != 8 {
        problems.push(format!("voice_rs/src holds {} files, exactly 8 are kept", per_folder[&root.join("src")]));
    }
    let main_lines = std::fs::read_to_string(root.join("src/main.rs")).unwrap().lines().count();
    if main_lines != 348 {
        problems.push(format!("voice_rs/src/main.rs has {main_lines} lines, it stays at 348"));
    }
    for line in git(&["status", "--porcelain", "-uall", "--", "voice_rs/src"]).lines().filter(|l| l.starts_with("??")) {
        let path = line[3..].trim();
        let allowed = ["voice_rs/src/dialog/spec/", "voice_rs/src/dialog/candidates/", "voice_rs/src/conversation/footer/", "voice_rs/src/app_catalog/", "voice_rs/src/playbook/", "voice_rs/src/teacher/", "voice_rs/src/spoken_wording/", "voice_rs/src/dialog/rule_form/", "voice_rs/src/dialog/rule_edit/", "voice_rs/src/conversation/rule_footer/"];
        // The two files renamed for the rule words (a plain move shows as new until it is saved).
        let renamed = ["voice_rs/src/dialog/rule_draft.rs", "voice_rs/src/dialog/actions/apply_rule.rs"];
        if !allowed.iter().any(|folder| path.starts_with(folder)) && !renamed.contains(&path) {
            problems.push(format!("{path}: new code lives in one of {allowed:?}"));
        }
    }
    if packages(&std::fs::read_to_string(workspace().join("Cargo.lock")).unwrap()) != packages(&git(&["show", "HEAD:Cargo.lock"])) {
        problems.push("Cargo.lock gained or lost a package".to_string());
    }
    let protected = ["src/blocker-extension", "src/page-regions/regions.mjs", "enforcers", "daemon/src/page_facts.rs"];
    for path in protected {
        let changed = git(&["status", "--porcelain", "--", path]);
        if !changed.trim().is_empty() {
            problems.push(format!("protected path {path} changed: {}", changed.trim()));
        }
    }
    let mut text_files = Vec::new();
    files_under(&root, &["rs", "md", "toml", "tsv"], &mut text_files);
    for file in text_files {
        let text = std::fs::read_to_string(&file).unwrap();
        if text.contains('\u{2014}') || text.contains('\u{2013}') {
            problems.push(format!("{}: an em or en dash", file.strip_prefix(&root).unwrap().display()));
        }
    }
    problems
}
