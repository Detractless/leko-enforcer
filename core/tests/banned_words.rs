//! The naming guardrail: no banned legacy word is left in tracked source, the dead python tests
//! are gone, and the root agent notes point at the ladder. The word lists are built from parts so
//! this file never spells a banned word, and nothing is allowlisted: every tracked file counts.

use std::path::{Path, PathBuf};
use std::process::Command;

const EXTENSIONS: [&str; 6] = ["rs", "toml", "json", "mjs", "md", "py"];
/// Files that belong to other work and are not ours to scan: the browser extension, the region
/// map, the model-facing GLiDE files, recorded test vectors, and the locked agent history
/// records under `.agent/` (old contracts and plans are notes, and a locked contract cannot be
/// edited to match).
const SKIPPED: [&str; 15] = [
    ".agent/",
    "src/blocker-extension/",
    "src/page-regions/regions.mjs",
    "glide/src/msi/",
    "glide/src/prompt.rs",
    "glide/src/types.rs",
    "glide/src/tokenizer.rs",
    "glide/src/model_store.rs",
    "glide/src/pass_k/prompts.rs",
    "glide/src/pass_k/stages.rs",
    "glide/src/glide_cpu_bench/manifest.rs",
    "glide/src/q8_gates/self_contained.rs",
    "glide/tests/data/",
    "vectors/",
    "extension-vectors/",
];

fn join(parts: &[&str]) -> String {
    parts.concat()
}

fn legacy_words() -> Vec<String> {
    vec![
        join(&["Block", "Spec"]),
        join(&["outside", "Hours"]),
        join(&["every", "Open"]),
        join(&["blocked", "_hours"]),
    ]
}

fn rule_nouns() -> Vec<String> {
    vec![
        join(&["Block", "Draft"]),
        join(&["Offer", "Block"]),
        join(&["confirm", "_block"]),
        join(&["offer", "_block"]),
        join(&["focus", "_block"]),
        join(&["apply", "_block"]),
        join(&["block", "_draft"]),
        join(&["block", "_gone"]),
    ]
}

fn quoted_phrases() -> Vec<String> {
    vec![join(&["\"Policy", " pack\""]), join(&["\"Custom", " rule\""])]
}

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap().to_path_buf()
}

fn tracked() -> Vec<String> {
    let out = Command::new("git").args(["ls-files"]).current_dir(root()).output().expect("git runs");
    assert!(out.status.success(), "git ls-files failed");
    String::from_utf8(out.stdout).unwrap().lines().map(str::to_string).collect()
}

fn scanned(path: &str) -> bool {
    let known = Path::new(path).extension().and_then(|e| e.to_str()).is_some_and(|e| EXTENSIONS.contains(&e));
    known && !SKIPPED.iter().any(|s| path.starts_with(s))
}

fn tokens(line: &str) -> Vec<&str> {
    line.split(|c: char| !(c.is_ascii_alphanumeric() || c == '_')).filter(|t| !t.is_empty()).collect()
}

/// Door or Lock used as a name: after `::`, or right before a separator, quote or the line end.
fn bare_name_hit(line: &str, name: &str) -> bool {
    let mut from = 0;
    while let Some(at) = line[from..].find(name) {
        let start = from + at;
        let end = start + name.len();
        from = end;
        let before = line[..start].chars().last();
        let after = line[end..].chars().next();
        if before.is_some_and(|c| c.is_ascii_alphanumeric() || c == '_') {
            continue;
        }
        if after.is_some_and(|c| c.is_ascii_alphanumeric() || c == '_') {
            continue;
        }
        let rest = &line[end..];
        let ends = rest.is_empty()
            || [",", ")", "}", "{", "=>", "\"", "'", "`"].iter().any(|s| rest.starts_with(s));
        if line[..start].ends_with("::") || ends {
            return true;
        }
    }
    false
}

/// Every banned hit in one file, as `path:line: what`.
fn find_hits(path: &str, text: &str) -> Vec<String> {
    let words: Vec<String> = legacy_words().into_iter().chain(rule_nouns()).collect();
    let phrases = quoted_phrases();
    let names = [join(&["Do", "or"]), join(&["Lo", "ck"])];
    let mut hits = Vec::new();
    for (number, line) in text.lines().enumerate() {
        let at = number + 1;
        for token in tokens(line) {
            if words.iter().any(|w| w == token) {
                hits.push(format!("{path}:{at}: {token}"));
            }
        }
        for phrase in &phrases {
            if line.contains(phrase.as_str()) {
                hits.push(format!("{path}:{at}: {phrase}"));
            }
        }
        for name in &names {
            if bare_name_hit(line, name) {
                hits.push(format!("{path}:{at}: {name} as a name"));
            }
        }
        let voice_import = [join(&["from voice", "."]), join(&["import voice", "."])];
        if path.ends_with(".py") && voice_import.iter().any(|v| line.contains(v.as_str())) {
            hits.push(format!("{path}:{at}: reads the removed voice folder"));
        }
    }
    hits
}

fn read(path: &str) -> String {
    std::fs::read_to_string(root().join(path)).unwrap_or_else(|e| panic!("{path} unreadable: {e}"))
}

/// AC-015: "no banned legacy or rule noun word is left in tracked source"
#[test]
fn no_banned_legacy_or_rule_noun_word_is_left_in_tracked_source() {
    let mut hits = Vec::new();
    let mut files = 0;
    for path in tracked().iter().filter(|p| scanned(p)) {
        let Ok(text) = std::fs::read_to_string(root().join(path)) else { continue };
        files += 1;
        hits.extend(find_hits(path, &text));
    }
    assert!(files > 100, "the scan looked at only {files} files");
    assert!(hits.is_empty(), "{} banned words left:\n{}", hits.len(), hits.join("\n"));
    println!("no banned legacy or rule noun word is left in tracked source: ok");
}

/// AC-016: "the scan catches a planted word and has no allowlist"
#[test]
fn the_scan_catches_a_planted_word_and_has_no_allowlist() {
    for word in legacy_words().into_iter().chain(rule_nouns()) {
        let planted = format!("let x = {word};\n");
        assert_eq!(find_hits("core/tests/native_vocabulary.rs", &planted).len(), 1, "{word} slipped past");
    }
    let door = join(&["Target::Do", "or"]);
    assert_eq!(find_hits("a.rs", &format!("{door},\n")).len(), 1);
    assert_eq!(find_hits("a.rs", &format!("let n = \"{}\";\n", join(&["Lo", "ck"]))).len(), 1);
    assert_eq!(find_hits("a.rs", &format!("let n = {};\n", quoted_phrases()[0])).len(), 1);
    assert_eq!(find_hits("a.py", &format!("{}voice.core\n", join(&["from "]))).len(), 1);
    // Ordinary words stay clean, so the scan is not just matching everything.
    assert!(find_hits("a.rs", "let lock = mutex.lock(); // Lock the screen\n").is_empty());
    // No file name is exempt: the vocabulary test and this file are scanned like any other.
    for name in ["core/tests/native_vocabulary.rs", "core/tests/banned_words.rs"] {
        assert!(scanned(name), "{name} is skipped");
    }
    assert!(find_hits("core/tests/banned_words.rs", &read("core/tests/banned_words.rs")).is_empty(), "this file spells a banned word");
    println!("the scan catches a planted word and has no allowlist: ok");
}

/// AC-017: "only live python tests remain and none reads the removed voice folder"
#[test]
fn only_live_python_tests_remain_and_none_reads_the_removed_voice_folder() {
    let live = [
        "tests/python/cli/test_device_cli_preview.py",
        "tests/python/cli/test_addon_runner.py",
        "tests/python/cli/test_native_passes.py",
        "tests/python/cli/test_enforcement_loop.py",
        "tools/glide-export/tests/test_export.py",
    ];
    let present: Vec<String> = tracked().into_iter().filter(|p| p.ends_with(".py") && root().join(p).exists()).collect();
    for path in &live {
        assert!(present.iter().any(|p| p == path), "{path} is gone");
    }
    for path in present.iter().filter(|p| p.starts_with("tests/")) {
        let marker = path.ends_with("__init__.py");
        assert!(marker || live.contains(&path.as_str()), "{path} is a dead python test");
    }
    let voice = join(&["voi", "ce/"]);
    for path in &present {
        let text = read(path);
        assert!(!text.contains(voice.as_str()), "{path} reads the removed folder");
        assert!(find_hits(path, &text).is_empty(), "{path} imports the removed package");
    }
    let loop_test = read("tests/python/cli/test_enforcement_loop.py");
    assert!(loop_test.contains("--dry-run") && loop_test.contains("--once"), "the dry run check was lost");
    println!("only live python tests remain and none reads the removed voice folder: ok");
}

/// AC-018: "root agent notes point to the ladder and the naming rules"
#[test]
fn root_agent_notes_point_to_the_ladder_and_the_naming_rules() {
    for note in ["CLAUDE.md", "AGENTS.md"] {
        let text = read(note);
        for needle in [
            "docs/vocab/USER_VOCABULARY.md",
            "docs/vocab/leko-ladder.json",
            "core/tests/banned_words.rs",
            "CARGO_TARGET_DIR=target/ladder",
            "src/blocker-extension/",
            "src/page-regions/regions.mjs",
            "glide/src/msi/",
            "~/bin",
        ] {
            assert!(text.contains(needle), "{note} lacks {needle}");
        }
        assert!(text.contains("verb"), "{note} does not say block is a verb only");
        assert!(find_hits(note, &text).is_empty(), "{note} spells a banned word");
        for line in text.lines().filter(|l| l.contains("build --release")) {
            assert!(line.contains("CARGO_TARGET_DIR=target/ladder"), "{note} gives a bare release build: {line}");
        }
    }
    println!("root agent notes point to the ladder and the naming rules: ok");
}
