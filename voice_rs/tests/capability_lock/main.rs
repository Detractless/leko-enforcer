//! The spec lock from the voice side: the policy file's ten hashes against the code, what the
//! dialogue hash covers, and the layout caps and protected files the lock keeps.
//! Each named test prints its name when it passes.

use std::path::Path;
use std::process::Command;

use leko_core::spec_lock::{self, hash_text, PART_NAMES};
use leko_voice::dialog::spec::{default_spec, Spec};
use leko_voice::playbook::part_hashes::{all_hashes, dialogue_text, mismatches};

/// "the policy file hashes match the code the terms the ladder and the dialogue"
#[test]
fn the_policy_file_hashes_match_the_code_the_terms_the_ladder_and_the_dialogue() {
    let policy = spec_lock::compiled();
    assert_eq!(policy.spec_version, "2026.12.22");
    let names: Vec<&str> = policy.hashes.keys().map(String::as_str).collect();
    let mut want = PART_NAMES.to_vec();
    want.sort();
    assert_eq!(names, want, "the policy file must hold exactly the ten parts");
    let computed = all_hashes();
    assert_eq!(computed.len(), 10);
    // A part that changed is named with its new hash, ready to paste into the policy file.
    let wrong = mismatches();
    assert!(wrong.is_empty(), "paste these into docs/spec/teacher_policy.toml and raise spec_version: {wrong:?}");
    println!("the policy file hashes match the code the terms the ladder and the dialogue: ok");
}

fn dialogue_hash(spec: &Spec) -> String {
    hash_text(&dialogue_text(spec))
}

/// "rewording a line keeps the dialogue hash and a new placeholder changes it"
#[test]
fn rewording_a_line_keeps_the_dialogue_hash_and_a_new_placeholder_changes_it() {
    let base: Spec = (*default_spec()).clone();
    let before = dialogue_hash(&base);
    let slotted = base.texts.iter().find(|(_, text)| text.contains('{')).map(|(key, _)| key.clone()).expect("a line with a placeholder");

    let mut reworded = base.clone();
    let text = reworded.texts.get_mut(&slotted).unwrap();
    *text = format!("Said another way: {text}");
    assert_eq!(dialogue_hash(&reworded), before, "rewording a line must keep the hash");

    let mut phrased = base.clone();
    let list = phrased.lists.keys().next().cloned().expect("a variety list");
    phrased.lists.get_mut(&list).unwrap().push("A new way to say it.".to_string());
    assert_eq!(dialogue_hash(&phrased), before, "adding a phrasing must keep the hash");

    let mut slot = base.clone();
    slot.texts.get_mut(&slotted).unwrap().push_str(" {brand_new_slot}");
    assert_ne!(dialogue_hash(&slot), before, "a new placeholder must change the hash");

    let mut key = base.clone();
    key.texts.insert("zz.brand_new_key".to_string(), "A new line.".to_string());
    assert_ne!(dialogue_hash(&key), before, "a new key must change the hash");

    let mut link = base.clone();
    let option = link.nodes.values_mut().flat_map(|node| node.options.iter_mut()).find(|option| option.next.is_some()).expect("an option with a link");
    option.next = Some("somewhere_else".to_string());
    assert_ne!(dialogue_hash(&link), before, "a moved link must change the hash");
    println!("rewording a line keeps the dialogue hash and a new placeholder changes it: ok");
}

fn repo_root() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR")).parent().expect("repo root")
}

fn git_clean(paths: &[&str]) -> bool {
    let out = Command::new("git").current_dir(repo_root()).args(["status", "--porcelain", "--"]).args(paths).output().expect("git runs");
    out.status.success() && out.stdout.is_empty()
}

/// "the spec lock keeps layout caps the lock file and protected files unchanged"
#[test]
fn the_spec_lock_keeps_layout_caps_the_lock_file_and_protected_files_unchanged() {
    let check = Command::new("python3").current_dir(repo_root()).arg("tools/contract-runtime/check_structure.py").output().expect("python3 runs");
    assert!(check.status.success(), "{}", String::from_utf8_lossy(&check.stdout));

    let main = std::fs::read_to_string(repo_root().join("voice_rs/src/main.rs")).unwrap();
    assert_eq!(main.lines().count(), 348, "voice_rs/src/main.rs gains no logic");
    let replies = std::fs::read_to_string(repo_root().join("voice_rs/src/replies.rs")).unwrap();
    assert!(replies.lines().count() < 350, "replies.rs stays under the cap");

    assert!(git_clean(&["Cargo.lock"]), "Cargo.lock changed");
    assert!(git_clean(&["src/blocker-extension", "glide/src/msi", "glide/src/pass_k/stages.rs"]), "a protected path changed");
    println!("the spec lock keeps layout caps the lock file and protected files unchanged: ok");
}
