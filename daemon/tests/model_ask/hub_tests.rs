//! The Hugging Face look-up and the "file on this Mac" add of `leko-model-ask`, run as a real
//! program against a stand-in web server on a loopback address. The look-up saves nothing and
//! downloads nothing; only the confirmed `add` saves an entry.

use serde_json::{json, Value};

use crate::rig::{json_out, text, Lab, Reply, Server};

const SHA: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";
const COMMIT: &str = "89abcdef0123456789abcdef0123456789abcdef";
const GB: u64 = 1_000_000_000;
const MAC: &str = "16000000000";
const FREE: &str = "100000000000";

fn file(name: &str, size: u64) -> Value { json!({ "rfilename": name, "size": size, "lfs": { "sha256": SHA, "size": size } }) }

fn model_page(files: Vec<Value>) -> String { json!({ "sha": COMMIT, "gated": false, "siblings": files }).to_string() }

fn serve(body: String) -> Server { Server::start(move |_| Reply::Json(200, body.clone())) }

fn look(lab: &Lab, repo: &str, url: &str, memory: &str, free: &str) -> std::process::Output {
    lab.run(&["look", repo], None, &["--hub-url", url, "--memory-bytes", memory, "--free-bytes", free], "")
}

fn nothing_saved(lab: &Lab) {
    assert!(!lab.list_file().exists(), "the list was written");
    assert!(!lab.support.join("models").exists(), "a model folder was made");
}

#[test]
fn one_fitting_gguf_file_is_picked_and_shown_before_any_download() {
    let lab = Lab::new();
    let server = serve(model_page(vec![
        file("m-Q8_0.gguf", 3 * GB), file("m-Q4_K_M.gguf", 2 * GB), file("mmproj-m-f16.gguf", GB / 10),
        file("big-00001-of-00003.gguf", GB), file("README.md", 10),
    ]));
    let out = look(&lab, "ggml-org/m-GGUF", &server.url, MAC, FREE);
    assert!(out.status.success(), "{}", text(&out.stderr));
    let said = json_out(&out);
    assert_eq!(said["ok"], true);
    assert_eq!((said["file"].as_str(), said["bytes"].as_u64(), said["revision"].as_str(), said["sha256"].as_str()), (Some("m-Q4_K_M.gguf"), Some(2 * GB), Some(COMMIT), Some(SHA)));
    assert_eq!((said["name"].as_str(), said["size"].as_str(), said["repo"].as_str()), (Some("m-GGUF"), Some("2.0 GB"), Some("ggml-org/m-GGUF")));
    // One read-only request with a generic agent and no other header that names anything.
    let seen = server.requests();
    assert_eq!(seen.len(), 1);
    assert_eq!((seen[0].method.as_str(), seen[0].path.as_str()), ("GET", "/api/models/ggml-org/m-GGUF?blobs=true"));
    assert_eq!(seen[0].header("user-agent"), Some("leko-model-ask"));
    assert!(seen[0].header("authorization").is_none() && seen[0].header("cookie").is_none());
    nothing_saved(&lab);
    // Only the confirm saves; it carries what the look-up showed, and still makes no folder.
    let mut confirm = said.clone();
    confirm["kind"] = json!("hub");
    let added = json_out(&lab.run(&["add"], None, &["--memory-bytes", MAC, "--free-bytes", FREE], &confirm.to_string()));
    assert_eq!((added["ok"].clone(), added["name"].as_str()), (true.into(), Some("m-GGUF")), "{added}");
    assert_eq!(lab.list_ids().len(), 1);
    assert!(!lab.support.join("models").exists(), "saving does not download");
    // A changed commit name, a short checksum and a too big size are refused, and nothing more is saved.
    for (key, bad) in [("revision", json!("main")), ("sha256", json!("abcd")), ("file", json!("../x.gguf")), ("bytes", json!(7 * GB))] {
        let mut tampered = confirm.clone();
        tampered["name"] = json!("other");
        tampered[key] = bad;
        let out = lab.run(&["add"], None, &["--memory-bytes", MAC, "--free-bytes", FREE], &tampered.to_string());
        assert!(!out.status.success(), "{key}");
        assert_eq!(json_out(&out)["ok"], false);
    }
    assert_eq!(lab.list_ids().len(), 1);
}

#[test]
fn each_kind_of_model_that_cannot_run_is_refused_with_its_reason() {
    let lab = Lab::new();
    let cases: Vec<(&str, Server, &str, &str)> = vec![
        ("no gguf file", serve(model_page(vec![file("model.safetensors", GB)])), FREE, "no_gguf"),
        ("only a vision helper", serve(model_page(vec![file("mmproj-m.gguf", GB / 10)])), FREE, "no_gguf"),
        ("only split files", serve(model_page(vec![file("m-00001-of-00002.gguf", GB), file("m-00002-of-00002.gguf", GB)])), FREE, "split_files"),
        ("too big for the memory", serve(model_page(vec![file("m.gguf", 8 * GB)])), FREE, "no_memory"),
        ("no room on the disk", serve(model_page(vec![file("m.gguf", 2 * GB)])), "2500000000", "no_room"),
        ("gated by a flag", serve(json!({ "sha": COMMIT, "gated": "manual", "siblings": [file("m.gguf", GB)] }).to_string()), FREE, "gated"),
        ("gated by the web", Server::start(|_| Reply::Json(401, "{}".to_string())), FREE, "gated"),
        ("not found", Server::start(|_| Reply::Json(404, "{}".to_string())), FREE, "not_found"),
        ("not readable", serve("<html>hello</html>".to_string()), FREE, "bad_answer"),
        ("a branch instead of a commit", serve(json!({ "sha": "main", "siblings": [file("m.gguf", GB)] }).to_string()), FREE, "bad_answer"),
        ("a redirect", Server::start(|_| Reply::Redirect("http://127.0.0.1:1/x".to_string())), FREE, "redirect"),
    ];
    for (what, server, free, why) in &cases {
        let out = look(&lab, "owner/m", &server.url, MAC, free);
        assert!(!out.status.success(), "{what}");
        let said = json_out(&out);
        assert_eq!((said["ok"].clone(), said["why"].as_str()), (false.into(), Some(*why)), "{what}");
        let line = text(&out.stderr);
        assert!(line.trim().lines().count() == 1 && !line.contains("owner/m"), "{what}: one fixed line: {line}");
    }
    // A name that is not owner/model never reaches the web.
    let server = serve(model_page(vec![file("m.gguf", GB)]));
    for bad in ["justaname", "a/b/c", "../x", "a/b?x=1", "a b/c"] {
        assert_eq!(json_out(&look(&lab, bad, &server.url, MAC, FREE))["why"], "bad_name", "{bad}");
    }
    assert_eq!(server.hits(), 0);
    // A look-up address that is not this Mac is refused before anything is sent.
    let out = lab.run(&["look", "a/b"], None, &["--hub-url", "https://huggingface.co"], "");
    assert_eq!(out.status.code(), Some(2));
    nothing_saved(&lab);
}

#[test]
fn a_model_with_no_room_is_named_with_its_real_size_and_cannot_be_added() {
    let lab = Lab::new();
    let server = serve(model_page(vec![file("x-Q4_K_M.gguf", 6_327_738_208), file("x-Q8_0.gguf", 9_573_973_632), file("x.imatrix.gguf", 10_735_008)]));
    let out = look(&lab, "owner/x-GGUF", &server.url, MAC, "6859000000");
    assert!(!out.status.success());
    let said = json_out(&out);
    assert_eq!((said["ok"].clone(), said["why"].as_str(), said["bytes"].as_u64(), said["size"].as_str()), (false.into(), Some("no_room"), Some(6_327_738_208), Some("6.3 GB")), "{said}");
    nothing_saved(&lab);
    // The confirm of the real file is refused too, and a helper file is never added in its place.
    let confirm = json!({ "kind": "hub", "name": "x-GGUF", "repo": "owner/x-GGUF", "revision": COMMIT, "file": "x-Q4_K_M.gguf", "bytes": 6_327_738_208u64, "sha256": SHA });
    let out = lab.run(&["add"], None, &["--memory-bytes", MAC, "--free-bytes", "6859000000"], &confirm.to_string());
    assert!(!out.status.success());
    assert_eq!(json_out(&out)["why"], "no_room");
    assert_eq!(lab.list_ids().len(), 0);
}

fn model_file(version: u32, total: usize) -> Vec<u8> {
    let mut bytes = b"GGUF".to_vec();
    bytes.extend(version.to_le_bytes());
    bytes.extend(3u64.to_le_bytes());
    bytes.extend(2u64.to_le_bytes());
    bytes.resize(total, 7);
    bytes
}

#[test]
fn a_picked_file_is_checked_inside_and_used_where_it_is() {
    let lab = Lab::new();
    let folder = lab.tmp.path().join("my-models");
    std::fs::create_dir_all(&folder).unwrap();
    let put = |name: &str, bytes: Vec<u8>| { let p = folder.join(name); std::fs::write(&p, bytes).unwrap(); p };
    let add = |path: &std::path::Path| lab.run(&["add"], None, &[], &json!({ "kind": "file", "path": path.to_str().unwrap() }).to_string());
    // Refused: a text file with the right ending, an old version, a short file, a missing one, a folder.
    for (what, why, path) in [
        ("renamed text", "bad_file", put("fake.gguf", vec![b'x'; 5000])),
        ("old version", "bad_file", put("old.gguf", model_file(1, 5000))),
        ("short", "bad_file", put("short.gguf", b"GGUF".to_vec())),
        ("missing", "file_gone", folder.join("none.gguf")),
        ("folder", "not_a_file", folder.clone()),
    ] {
        let out = add(&path);
        assert!(!out.status.success(), "{what}");
        assert_eq!(json_out(&out)["why"], why, "{what}");
    }
    assert!(!lab.list_file().exists());
    // Accepted: saved by its place, never copied, moved or changed.
    let good = put("Tiny-Q4.gguf", model_file(3, 8192));
    let before = (std::fs::read(&good).unwrap(), std::fs::metadata(&good).unwrap().modified().unwrap());
    // Over 40 percent of the memory: refused, though nothing would be copied.
    let small = lab.run(&["add"], None, &["--memory-bytes", "20000"], &json!({ "kind": "file", "path": good.to_str().unwrap() }).to_string());
    assert!(!small.status.success());
    assert_eq!(json_out(&small)["why"], "no_memory");
    assert!(!lab.list_file().exists());
    let said = json_out(&add(&good));
    assert_eq!((said["ok"].clone(), said["name"].as_str()), (true.into(), Some("Tiny-Q4")), "{said}");
    let list: Value = serde_json::from_str(&std::fs::read_to_string(lab.list_file()).unwrap()).unwrap();
    assert_eq!((list["models"][0]["kind"].as_str(), list["models"][0]["path"].as_str()), (Some("file"), good.to_str()));
    assert_eq!(before, (std::fs::read(&good).unwrap(), std::fs::metadata(&good).unwrap().modified().unwrap()));
    assert!(!lab.support.join("models").exists(), "the file is used in place");
    assert_eq!(std::fs::read_dir(&folder).unwrap().count(), 4, "no file was added next to it or removed");
    // The same file again is the same entry.
    assert_eq!(json_out(&add(&good))["already"], true);
    assert_eq!(lab.list_ids().len(), 1);
    // A path that is not full, or not .gguf, is never saved.
    let out = lab.run(&["add"], None, &[], &json!({ "kind": "file", "path": "relative.gguf" }).to_string());
    assert!(!out.status.success());
    assert_eq!(lab.list_ids().len(), 1);
}
