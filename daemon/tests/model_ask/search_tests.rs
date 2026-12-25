//! The `search` and `about` words of `leko-model-ask`, run as a real program against a stand-in
//! web server on a loopback address. Both only read; the confirmed `add` is the one that saves.

use serde_json::{json, Value};

use crate::rig::{dead_address, json_out, text, Lab, Reply, Server};

const SHA: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";
const COMMIT: &str = "89abcdef0123456789abcdef0123456789abcdef";
const MAC: &str = "16000000000";
const FREE: &str = "100000000000";

fn listed(id: &str, params: u64) -> Value {
    json!({ "id": id, "author": "unsloth", "createdAt": "2025-04-29T10:00:00.000Z", "gated": false, "tags": ["gguf", "license:apache-2.0", "base_model:quantized:Qwen/Qwen3-4B"], "gguf": { "total": params } })
}

fn search(lab: &Lab, url: &str, words: &[&str]) -> std::process::Output {
    let mut all = vec!["search"];
    all.extend_from_slice(words);
    lab.run(&all, None, &["--hub-url", url, "--memory-bytes", MAC, "--free-bytes", FREE], "")
}

fn names(said: &Value) -> Vec<&str> { said["models"].as_array().unwrap().iter().map(|m| m["repo"].as_str().unwrap()).collect() }

#[test]
fn the_first_list_holds_only_popular_models_that_fit_this_mac() {
    let lab = Lab::new();
    let body = json!([
        listed("unsloth/Qwen3-4B-GGUF", 4_000_000_000), listed("a/Huge-70B-GGUF", 70_000_000_000u64), listed("a/Tiny-GGUF", 500_000_000),
        listed("a/Spicy-uncensored-GGUF", 4_000_000_000u64), listed("a/Free-abliterated-GGUF", 4_000_000_000u64), listed("a/Odd-heretic-GGUF", 4_000_000_000u64),
        listed("ggml-org/Phi-4-mini-instruct-GGUF", 3_800_000_000u64),
    ]).to_string();
    let server = Server::start(move |_| Reply::Json(200, body.clone()));
    let out = search(&lab, &server.url, &[]);
    assert!(out.status.success(), "{}", text(&out.stderr));
    let said = json_out(&out);
    assert_eq!(names(&said), ["unsloth/Qwen3-4B-GGUF", "ggml-org/Phi-4-mini-instruct-GGUF"], "the order of the answer, nothing left that does not fit");
    let first = &said["models"][0];
    assert_eq!((first["name"].as_str(), first["maker"].as_str(), first["author"].as_str(), first["size"].as_str(), first["tested"].clone()), (Some("Qwen3 4B"), Some("Qwen"), Some("unsloth"), Some("about 2.5 GB"), json!(false)));
    assert_eq!(said["models"][1]["name"], "Phi-4 mini instruct");
    // One read-only request, the fixed popular GGUF list with no search words and a generic agent.
    let seen = server.requests();
    assert_eq!(seen.len(), 1);
    assert!(seen[0].path.starts_with("/api/models?filter=gguf&pipeline_tag=text-generation&sort=downloads&limit=60"), "{}", seen[0].path);
    assert!(!seen[0].path.contains("search=") && seen[0].path.contains("expand[]=gguf"), "{}", seen[0].path);
    assert_eq!(seen[0].header("user-agent"), Some("leko-model-ask"));
    assert!(seen[0].header("authorization").is_none() && seen[0].header("cookie").is_none());
    // A search finds everything, and a model that is too big is marked, not hidden.
    let found = json_out(&search(&lab, &server.url, &["qwen 3"]));
    assert_eq!(found["models"].as_array().unwrap().len(), 7);
    assert_eq!((found["models"][1]["too_big"].clone(), found["models"][0]["too_big"].clone()), (json!(true), json!(false)));
    assert!(server.requests()[1].path.ends_with("&search=qwen+3"), "{}", server.requests()[1].path);
    assert!(!lab.list_file().exists() && !lab.support.join("models").exists(), "searching saves nothing");
}

fn model_page() -> String {
    json!({ "sha": COMMIT, "gated": false, "author": "unsloth", "createdAt": "2025-04-29T10:00:00.000Z", "tags": ["license:apache-2.0", "base_model:quantized:Qwen/Qwen3-4B"], "gguf": { "total": 4_000_000_000u64 },
        "siblings": [{ "rfilename": "m-Q8_0.gguf", "size": 4_000_000_000u64, "lfs": { "sha256": SHA, "size": 4_000_000_000u64 } },
                     { "rfilename": "m-Q4_K_M.gguf", "size": 2_500_000_000u64, "lfs": { "sha256": SHA, "size": 2_500_000_000u64 } }] }).to_string()
}

fn pages(readme: &'static str) -> Server {
    Server::start(move |req| if req.path.contains("README.md") { Reply::Json(200, readme.to_string()) } else { Reply::Json(200, model_page()) })
}

fn about(lab: &Lab, url: &str, repo: &str) -> std::process::Output {
    lab.run(&["about", repo], None, &["--hub-url", url, "--memory-bytes", MAC, "--free-bytes", FREE], "")
}

#[test]
fn the_page_names_the_exact_file_and_a_second_add_starts_nothing() {
    let lab = Lab::new();
    let server = pages("---\nlicense: mit\n---\n# Qwen3\n\nQwen3 is a small model that reads and writes well.");
    let out = about(&lab, &server.url, "unsloth/m-GGUF");
    assert!(out.status.success(), "{}", text(&out.stderr));
    let said = json_out(&out);
    assert_eq!((said["file"].as_str(), said["bytes"].as_u64(), said["revision"].as_str(), said["size"].as_str(), said["add"].as_str()), (Some("m-Q4_K_M.gguf"), Some(2_500_000_000), Some(COMMIT), Some("2.5 GB"), Some("ok")));
    assert_eq!((said["about"]["maker"].as_str(), said["about"]["license"].as_str(), said["about"]["description"].as_str()), (Some("Qwen"), Some("apache-2.0"), Some("Qwen3 is a small model that reads and writes well.")));
    let paths: Vec<String> = server.requests().iter().map(|r| r.path.clone()).collect();
    assert_eq!(paths, ["/api/models/unsloth/m-GGUF?blobs=true", "/unsloth/m-GGUF/raw/main/README.md"]);
    assert!(!lab.list_file().exists(), "looking saves nothing");
    // The confirm sends back what the page showed. The second one starts nothing and keeps one entry.
    let mut confirm = said.clone();
    confirm["kind"] = json!("hub");
    let first = json_out(&lab.run(&["add"], None, &["--memory-bytes", MAC, "--free-bytes", FREE], &confirm.to_string()));
    assert_eq!((first["ok"].clone(), first["already"].clone()), (json!(true), json!(false)), "{first}");
    let again = json_out(&lab.run(&["add"], None, &["--memory-bytes", MAC, "--free-bytes", FREE], &confirm.to_string()));
    assert_eq!((again["id"].clone(), again["already"].clone()), (first["id"].clone(), json!(true)), "{again}");
    assert_eq!(lab.list_ids().len(), 1);
    assert!(!lab.support.join("models").exists(), "adding downloads nothing here");
    let saved: Value = serde_json::from_str(&std::fs::read_to_string(lab.list_file()).unwrap()).unwrap();
    assert_eq!((saved["models"][0]["file"].as_str(), saved["models"][0]["about"]["maker"].as_str()), (Some("m-Q4_K_M.gguf"), Some("Qwen")), "the facts are saved in the same write");
    // A model too big for this Mac says so and still shows its facts; a missing README only means no description.
    let big = Server::start(|req| if req.path.contains("README.md") { Reply::Json(404, "{}".into()) } else { Reply::Json(200, model_page()) });
    let small_mac = lab.run(&["about", "unsloth/m-GGUF"], None, &["--hub-url", &big.url, "--memory-bytes", "4000000000", "--free-bytes", FREE], "");
    let said = json_out(&small_mac);
    assert_eq!((said["too_big"].clone(), said["add"].as_str(), said["about"]["description"].clone()), (json!(true), Some("no_memory"), Value::Null));
    assert_eq!(said["about"]["maker"], "Qwen");
}

#[test]
fn text_from_the_network_is_cleaned_and_cut_before_it_is_shown() {
    let lab = Lab::new();
    let mut row = listed("a/Odd-GGUF", 4_000_000_000);
    row["author"] = json!("<b>evil</b>\u{202E}guy\u{0007}");
    row["tags"] = json!(["license:mit\u{0000}\u{202E}x", "base_model:quantized:<i>Own</i>er/m"]);
    let body = json!([row]).to_string();
    let server = Server::start(move |_| Reply::Json(200, body.clone()));
    let said = json_out(&search(&lab, &server.url, &[]));
    let shown = said["models"][0].to_string();
    for bad in ["<", ">", "\\u202e", "\\u0007", "\\u0000"] { assert!(!shown.contains(bad), "{bad} in {shown}"); }
    assert_eq!(said["models"][0]["author"].as_str(), Some("evil guy"));
    // A long description is cut to 300 characters; markup and a link in it are gone.
    let long = format!("<p>x</p>\n\nThis [model](https://evil.example/x) is {} <script>alert(1)</script> fine.", "very ".repeat(200));
    let long: &'static str = Box::leak(long.into_boxed_str());
    let out = about(&lab, &pages(long).url, "a/m-GGUF");
    let desc = json_out(&out)["about"]["description"].as_str().unwrap().to_string();
    assert!(desc.chars().count() <= 300 && desc.starts_with("This model is very") && !desc.contains('<') && !desc.contains("evil.example"), "{desc}");
    // What the confirm brings back is cleaned again and only the five known facts are saved.
    let mut confirm = json_out(&about(&lab, &pages("A short model for plain questions.").url, "a/m-GGUF"));
    confirm["kind"] = json!("hub");
    confirm["about"] = json!({ "maker": "<b>Qwen</b>\u{202E}", "description": "x".repeat(900), "extra": "no", "since": "2025-04-29" });
    let added = json_out(&lab.run(&["add"], None, &["--memory-bytes", MAC, "--free-bytes", FREE], &confirm.to_string()));
    assert_eq!(added["ok"], true, "{added}");
    let saved: Value = serde_json::from_str(&std::fs::read_to_string(lab.list_file()).unwrap()).unwrap();
    let about = &saved["models"][0]["about"];
    assert_eq!((about["maker"].as_str(), about["description"].as_str().map(|d| d.chars().count()), about.get("extra")), (Some("Qwen"), Some(300), None));
}

#[test]
fn the_new_words_print_usage_and_give_up_in_time() {
    let lab = Lab::new();
    // Wrong words: exit 2, the usage on stderr, nothing on stdout.
    for words in [&["search", "a", "b"][..], &["about"], &["about", "a", "b"]] {
        let out = lab.run(words, None, &[], "");
        assert_eq!(out.status.code(), Some(2), "{words:?}");
        let (err, said) = (text(&out.stderr), text(&out.stdout));
        assert!(err.contains("usage:") && err.contains("search [words]") && err.contains("about <owner/model>") && said.is_empty(), "{err}");
    }
    // A name that is not owner/model: exit 1, one plain line on stderr, the answer on stdout.
    let out = lab.run(&["about", "nothing"], None, &[], "");
    assert_eq!(out.status.code(), Some(1));
    assert_eq!(text(&out.stderr).trim().lines().count(), 1);
    assert_eq!(json_out(&out)["why"], "bad_name");
    // Nothing answers in time: the word gives up with its own code and one line (a test shortens the 15 s).
    let hang = Server::start(|_| Reply::Hang);
    let started = std::time::Instant::now();
    for word in [&["search", "qwen"][..], &["about", "a/m-GGUF"]] {
        let out = lab.run(word, None, &["--hub-url", &hang.url, "--memory-bytes", MAC, "--free-bytes", FREE, "--timeout-ms", "300"], "");
        assert_eq!(out.status.code(), Some(1), "{word:?}");
        assert_eq!(json_out(&out)["why"], "slow");
        assert_eq!(text(&out.stderr).trim().lines().count(), 1, "{}", text(&out.stderr));
    }
    assert!(started.elapsed().as_secs() < 10);
    // No connection and a sent-away request are told apart; answers go to stdout and nothing to stderr when it works.
    let out = lab.run(&["search"], None, &["--hub-url", &dead_address(), "--memory-bytes", MAC, "--free-bytes", FREE], "");
    assert_eq!((out.status.code(), json_out(&out)["why"].clone()), (Some(1), json!("offline")));
    let away = Server::start(|_| Reply::Redirect("http://127.0.0.1:1/x".into()));
    let out = search(&lab, &away.url, &[]);
    assert_eq!((out.status.code(), json_out(&out)["why"].clone()), (Some(1), json!("redirect")));
    assert_eq!(away.hits(), 1, "the redirect was not followed");
    let fine = Server::start(|_| Reply::Json(200, "[]".into()));
    let out = search(&lab, &fine.url, &[]);
    assert!(out.status.success() && text(&out.stderr).is_empty(), "{}", text(&out.stderr));
}
