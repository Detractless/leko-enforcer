//! An added model is fetched by commit, size and checksum from its entry in the added models
//! list, into a folder named after its id, and the folder is checked as a model file folder.

use std::process::{Command, Stdio};
use std::time::Duration;

use serde_json::json;

use crate::fixture_model::{sha_hex, wait_with_limit, REVISION};
use crate::test_server::Server;
use crate::{code, stderr, stdout};

const ID: &str = "own-small";
const FILE: &str = "small-Q4_K_M.gguf";

fn model_bytes(size: usize) -> Vec<u8> {
    let mut b = b"GGUF".to_vec();
    b.extend(3u32.to_le_bytes());
    b.extend(2u64.to_le_bytes());
    b.extend(1u64.to_le_bytes());
    b.resize(size, 5);
    b
}

struct Lab {
    tmp: tempfile::TempDir,
}

impl Lab {
    fn new(bytes: &[u8], listed_sha: &str) -> Lab {
        let tmp = tempfile::tempdir().unwrap();
        let list = json!({ "version": 1, "models": [
            { "id": ID, "name": "Small", "kind": "hub", "repo": "owner/small", "revision": REVISION, "file": FILE, "bytes": bytes.len(), "sha256": listed_sha },
            { "id": "own-mine", "name": "Mine", "kind": "file", "path": "/x/mine.gguf" },
        ] });
        std::fs::write(tmp.path().join("added-models.json"), list.to_string()).unwrap();
        Lab { tmp }
    }
    fn models(&self) -> std::path::PathBuf { self.tmp.path().join("models") }
    fn run(&self, id: &str, base: &str, extra: &[&str]) -> std::process::Output {
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_leko-model-fetch"));
        cmd.arg(id).arg("--models-dir").arg(self.models()).arg("--base-url").arg(base).arg("--added-dir").arg(self.tmp.path()).args(extra);
        let mut child = cmd.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().unwrap();
        let held = child.stdin.take();
        let out = wait_with_limit(child, Duration::from_secs(60));
        drop(held);
        out
    }
}

fn serve(bytes: &[u8]) -> Server { Server::serving(vec![(format!("/owner/small/resolve/{REVISION}/{FILE}"), bytes.to_vec())], true) }

#[test]
fn an_added_model_is_fetched_by_version_size_and_checksum() {
    let bytes = model_bytes(30_000);
    let lab = Lab::new(&bytes, &sha_hex(&bytes));
    let server = serve(&bytes);
    let out = lab.run(ID, &server.url, &[]);
    assert_eq!(code(&out), 0, "{}", stderr(&out));
    // The file is asked for by the commit, and lands in a folder named after the id.
    assert!(server.requests().iter().all(|r| r.path == format!("/owner/small/resolve/{REVISION}/{FILE}")), "{:?}", server.requests().iter().map(|r| r.path.clone()).collect::<Vec<_>>());
    assert_eq!(std::fs::read(lab.models().join(ID).join(FILE)).unwrap(), bytes);
    assert!(!lab.models().join(format!("{ID}.partial")).exists());
    let last: serde_json::Value = serde_json::from_str(stdout(&out).lines().last().unwrap()).unwrap();
    assert_eq!((last["id"].as_str(), last["percent"].as_u64(), last["total"].as_u64()), (Some(ID), Some(100), Some(30_000)));
    // Run again: the good folder is kept and nothing is fetched.
    let hits = server.hits();
    assert_eq!(code(&lab.run(ID, &server.url, &[])), 0);
    assert_eq!(server.hits(), hits);

    // A file that does not match its checksum is never put in place.
    let wrong = Lab::new(&bytes, &sha_hex(b"something else"));
    let out = wrong.run(ID, &serve(&bytes).url, &[]);
    assert_eq!(code(&out), 5, "{}", stderr(&out));
    assert!(!wrong.models().join(ID).exists());
    // A size that does not match is refused too.
    let mut longer = bytes.clone();
    longer.extend([0u8; 10]);
    let short = Lab::new(&bytes, &sha_hex(&bytes));
    assert_ne!(code(&short.run(ID, &serve(&longer).url, &[])), 0);
    assert!(!short.models().join(ID).exists());
    // A file of the right checksum that is not a model file is refused by the folder check.
    let text = vec![b'a'; 30_000];
    let fake = Lab::new(&text, &sha_hex(&text));
    assert_eq!(code(&fake.run(ID, &serve(&text).url, &[])), 5);
    assert!(!fake.models().join(ID).exists());
    // No room: the reserve of 1000 MB counts, and nothing is fetched.
    let full = Lab::new(&bytes, &sha_hex(&bytes));
    let quiet = serve(&bytes);
    assert_eq!(code(&full.run(ID, &quiet.url, &["--free-mb", "1000"])), 3);
    assert_eq!(quiet.hits(), 0);
    // A file model has nothing to fetch, and an unknown id is a usage error.
    for id in ["own-mine", "own-none"] {
        let out = lab.run(id, &server.url, &[]);
        assert_eq!(code(&out), 2, "{id}");
    }
}
