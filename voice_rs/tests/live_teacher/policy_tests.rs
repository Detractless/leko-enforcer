//! What the policy file and `teacher.toml` decide: the backend, the flags, the models, the
//! environment, the efforts, and what a broken file does.

use leko_voice::teacher::cli_call::{invoke, Role};
use leko_voice::teacher::live_state::session::of;
use leko_voice::teacher::settings::{Loaded, Settings};

use crate::harness::{Lab, UNSUPPORTED};

fn ready(lab: &Lab) -> std::sync::Arc<Settings> {
    match of(lab.dir()).settings() {
        Loaded::Ready(settings) => settings,
        Loaded::Off(why) => panic!("the teacher is off: {why}"),
    }
}

fn off(lab: &Lab) -> bool {
    matches!(of(lab.dir()).settings(), Loaded::Off(_))
}

/// The argument lines the fake CLI recorded.
fn argv(lab: &Lab) -> Vec<String> {
    lab.recorded("argv").lines().map(str::to_string).collect()
}

fn after<'a>(args: &'a [String], flag: &str) -> Option<&'a String> {
    args.iter().position(|a| a == flag).and_then(|i| args.get(i + 1))
}

fn backend_settings(lab: &Lab, name: &str) -> Settings {
    lab.toml(&format!("cli_backend = \"{name}\""));
    (*ready(lab)).clone()
}

pub fn flags_and_models_come_from_the_policy_file() {
    let mut lab = Lab::new();
    let claude = backend_settings(&lab, "claude");
    let all: Vec<Settings> = ["codex", "gemini", "custom"].iter().map(|n| backend_settings(&lab, n)).collect();
    assert!(all.iter().all(|s| s.args != claude.args || s.args.is_empty()), "each backend has its own flags");
    assert!(all.iter().all(|s| s.backend != claude.backend));
    // A model named in teacher.toml reaches the command line through the {model} slot.
    lab.toml("live_model = \"model-from-the-file\"");
    lab.say(UNSUPPORTED);
    assert_eq!(after(&argv(&lab), "--model").map(String::as_str), Some("model-from-the-file"));
    // An unknown backend turns the Teacher off and is reported once.
    lab.toml("cli_backend = \"nothing-like-it\"");
    let before = lab.calls();
    for text in ["what is the capital of Spain", "what is the capital of Italy"] {
        lab.say(text);
    }
    assert_eq!(lab.calls(), before, "no process for an unknown backend");
    assert!(off(&lab));
    assert_eq!(of(lab.dir()).reports(), 1, "one log line for the unknown backend");
    crate::source_scan::no_rust_file_names_a_backend();
}

pub fn words_go_on_stdin_and_arguments_are_policy_flags() {
    let mut lab = Lab::new();
    lab.say(UNSUPPORTED);
    let (settings, args) = (ready(&lab), argv(&lab));
    assert!(lab.recorded("stdin").contains(UNSUPPORTED), "the words are on stdin");
    assert!(!args.iter().any(|a| a.contains("capital")), "no argument holds the user's words: {args:?}");
    let slots = |a: &String| a.replace("{model}", &settings.live_model).replace("{effort}", &settings.live_effort).replace("{system}", &settings.system_prompt);
    let expected: Vec<String> = settings.args.iter().chain(&settings.live_extra_args).chain(&settings.args_tail).map(slots).collect();
    assert_eq!(args, expected, "the argument list is the policy's, nothing else");
    // A refused flag stops the load, wherever it comes from.
    for line in ["args_tail = [\"--bare\"]", "live_extra_args = [\"--bare\"]", "grader_extra_args = [\"--bare=1\"]"] {
        lab.toml(line);
        assert!(off(&lab), "{line} is refused at load");
    }
    let calls = lab.calls();
    lab.say("what is the capital of Spain");
    assert_eq!(lab.calls(), calls);
}

pub fn each_backend_runs_tool_free_in_an_empty_folder_with_a_short_environment() {
    let mut lab = Lab::new();
    std::env::set_var("CLAUDECODE", "1");
    std::env::set_var("LEKO_SESSION_SECRET", "x");
    lab.say(UNSUPPORTED);
    let args = argv(&lab);
    for (flag, value) in [("--tools", ""), ("--setting-sources", ""), ("--settings", "{\"disableAllHooks\":true}")] {
        assert_eq!(after(&args, flag).map(String::as_str), Some(value), "{flag}");
    }
    for flag in ["--strict-mcp-config", "--no-session-persistence", "--disable-slash-commands"] {
        assert!(args.iter().any(|a| a == flag), "{flag} in {args:?}");
    }
    // The child ran in a new temp folder that is gone afterwards.
    let cwd = std::path::PathBuf::from(lab.recorded("cwd").trim());
    let temp = std::fs::canonicalize(std::env::temp_dir()).unwrap();
    assert!(cwd.starts_with(&temp), "{cwd:?} is under {temp:?}");
    assert!(cwd.file_name().unwrap().to_string_lossy().starts_with("leko-teacher-"), "{cwd:?}");
    assert!(!cwd.exists(), "the folder is removed afterwards");
    // The environment is an allow list plus the search path.
    let keys: Vec<String> = lab.recorded("env").lines().filter_map(|l| l.split_once('=')).map(|(k, _)| k.to_string()).collect();
    let allowed = ["HOME", "USER", "LANG", "TMPDIR", "PATH", "PWD", "SHLVL", "_", "OLDPWD"];
    assert!(keys.iter().all(|k| allowed.contains(&k.as_str())), "only allowed names: {keys:?}");
    assert!(keys.iter().any(|k| k == "PATH"));
    assert!(lab.recorded("env").lines().any(|l| l.starts_with("PATH=") && l.ends_with(":/usr/bin:/bin")), "the search path is the path set in the file");
    std::env::remove_var("CLAUDECODE");
    std::env::remove_var("LEKO_SESSION_SECRET");
    // Every backend table names a way to run without tools or files.
    for (name, marker) in [("claude", "--tools"), ("codex", "read-only"), ("gemini", "--sandbox")] {
        let settings = backend_settings(&lab, name);
        assert!(settings.args.iter().any(|a| a == marker), "{name} is tool free");
    }
}

pub fn a_broken_teacher_file_turns_it_off_and_is_left_untouched() {
    let mut lab = Lab::new();
    // A missing file means the defaults.
    std::fs::remove_file(lab.dir().join("teacher.toml")).unwrap();
    let defaults = ready(&lab);
    assert_eq!((defaults.backend.as_str(), defaults.live_timeout_ms, defaults.live_effort.as_str()), ("claude", 8000, "medium"));
    // Partial and older version files still load.
    lab.put("teacher.toml", "live_effort = \"low\"\nretired_key = 3\n");
    assert_eq!(ready(&lab).live_effort, "low");
    // An empty or broken file is reported once and left byte for byte.
    for text in ["", "this is = = not [toml", "live_timeout_ms = \"slow\"\n"] {
        lab.put("teacher.toml", text);
        let reports = of(lab.dir()).reports();
        for sentence in [UNSUPPORTED, "what is the capital of Spain", "hello"] {
            lab.say(sentence);
        }
        assert!(off(&lab), "{text:?} turns the teacher off");
        assert_eq!(of(lab.dir()).reports(), reports + 1, "{text:?} is reported once for three turns");
        assert_eq!(lab.file("teacher.toml"), text, "the file is untouched");
    }
    assert_eq!(lab.calls(), 0);
}

pub fn a_stream_result_is_read_on_the_event_or_one_level_down() {
    use leko_voice::teacher::reply_json::model_text;
    let lab = Lab::new();
    let settings = backend_settings(&lab, "gemini");
    let nested = "{\"event\":\"start\"}\n{\"event\":\"result\",\"result\":{\"status\":\"SUCCESS\",\"response\":\"nested words\"}}\n";
    assert_eq!(model_text(&settings, nested, None).as_deref(), Ok("nested words"));
    let flat = "{\"event\":\"result\",\"response\":\"flat words\"}\n";
    assert_eq!(model_text(&settings, flat, None).as_deref(), Ok("flat words"));
    let empty = "{\"event\":\"result\",\"result\":{\"status\":\"SUCCESS\"}}\n";
    assert!(model_text(&settings, empty, None).is_err(), "no text is a named reason");
}

pub fn effort_comes_from_the_policy_file_and_defaults_to_medium_and_high() {
    let mut lab = Lab::new();
    let settings = ready(&lab);
    assert_eq!((settings.live_effort.as_str(), settings.grader_effort.as_str()), ("medium", "high"));
    lab.say(UNSUPPORTED);
    assert_eq!(after(&argv(&lab), "--effort").map(String::as_str), Some("medium"));
    // The grader's call uses the grader's effort and model.
    let cli = lab.fake.clone();
    invoke(&settings, &cli, Role::Grade, "grade this", &|| false);
    assert_eq!(after(&argv(&lab), "--effort").map(String::as_str), Some("high"));
    assert_eq!(after(&argv(&lab), "--model").map(String::as_str), Some(settings.grader_model.as_str()));
    // A changed effort and extra arguments land after the sandbox flags.
    lab.toml("live_effort = \"low\"\nlive_extra_args = [\"--extra-one\", \"two\"]\nargs_tail = [\"--last\"]");
    lab.say("what is the capital of Spain");
    let args = argv(&lab);
    assert_eq!(after(&args, "--effort").map(String::as_str), Some("low"));
    let at = |flag: &str| args.iter().position(|a| a == flag).unwrap();
    assert!(at("--extra-one") > at("--no-session-persistence") && at("--extra-one") > at("--disable-slash-commands"));
    assert_eq!(args.last().map(String::as_str), Some("--last"));
    // An effort the backend does not list turns the Teacher off.
    for line in ["live_effort = \"ultra\"", "grader_effort = \"ultra\""] {
        lab.toml(line);
        assert!(off(&lab), "{line}");
    }
}
