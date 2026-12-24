//! The steps of a download: free space, the side folder, wrong files, the folder in the way, and
//! stopping.

use std::time::Duration;

use crate::fixture_model::{start_hung, wait_with_limit, Fixture, FOLDER, WEIGHTS};
use crate::test_server::Server;
use crate::{code, stderr};

#[test]
fn too_little_free_space_ends_with_code_3_before_any_request() {
    let fixture = Fixture::new(5000, &[]);
    let server = Server::serving(fixture.served(), true);
    // The model is under 1 MB, so 1000 MB free is exactly the reserve and nothing fits.
    let out = fixture.run(&server.url, &["--free-mb", "1000"]);
    assert_eq!(code(&out), 3, "{}", stderr(&out));
    assert_eq!(server.connections(), 0, "no request before the check");
    assert!(!fixture.models().exists(), "nothing was written");
    // One more MB is enough room for it.
    let out = fixture.run(&server.url, &["--free-mb", "1001"]);
    assert_eq!(code(&out), 0, "{}", stderr(&out));
    assert!(fixture.final_dir().join(WEIGHTS).is_file());
}

#[test]
fn the_model_folder_appears_only_after_every_file_and_the_folder_check_pass() {
    // While the weights are on their way, the real folder does not exist.
    let fixture = Fixture::new(60_000, &[]);
    let (mut child, _server) = start_hung(&fixture, 30_000);
    assert!(fixture.partial().is_dir() && !fixture.final_dir().exists());
    drop(child.stdin.take());
    assert_eq!(code(&wait_with_limit(child, Duration::from_secs(20))), 6);
    assert!(!fixture.final_dir().exists());
    // Every file whole and checked, then the folder appears in one step and the side folder is gone.
    let server = Server::serving(fixture.served(), true);
    assert_eq!(code(&fixture.run(&server.url, &[])), 0);
    assert!(fixture.final_dir().is_dir() && !fixture.partial().exists());
    // Every file passes its size and checksum but the folder has no manifest: the engine check
    // refuses it, the real folder is not made and the side folder stays.
    let no_manifest = Fixture::new(2000, &["manifest.json"]);
    let server = Server::serving(no_manifest.served(), true);
    let out = no_manifest.run(&server.url, &[]);
    assert_eq!(code(&out), 5, "{}", stderr(&out));
    assert!(!no_manifest.final_dir().exists() && no_manifest.partial().join(WEIGHTS).is_file());
}

#[test]
fn a_wrong_checksum_ends_with_code_5_and_the_file_is_fetched_again_next_time() {
    let fixture = Fixture::new(40_000, &[]);
    let path = fixture.path_of(WEIGHTS);
    let mut wrong = fixture.body(WEIGHTS);
    wrong[10] ^= 0xff;
    let mut served = fixture.served();
    served.iter_mut().find(|(p, _)| *p == path).unwrap().1 = wrong;
    let bad = Server::serving(served, true);
    let out = fixture.run(&bad.url, &[]);
    assert_eq!(code(&out), 5, "{}", stderr(&out));
    assert!(!fixture.final_dir().exists());
    // The next run asks for the damaged file again from its start.
    let good = Server::serving(fixture.served(), true);
    assert_eq!(code(&fixture.run(&good.url, &[])), 0);
    let asked = good.requests().into_iter().find(|r| r.path == path).expect("the file is fetched again");
    assert_eq!(asked.header("range"), None, "from the first byte");
    assert_eq!(std::fs::read(fixture.final_dir().join(WEIGHTS)).unwrap(), fixture.body(WEIGHTS));

    // A server that ignores the resume request sends the whole file: it starts from zero.
    let resumed = Fixture::new(40_000, &[]);
    let (mut child, _hung) = start_hung(&resumed, 15_000);
    drop(child.stdin.take());
    assert_eq!(code(&wait_with_limit(child, Duration::from_secs(20))), 6);
    let deaf = Server::serving(resumed.served(), false);
    let out = resumed.run(&deaf.url, &[]);
    assert_eq!(code(&out), 0, "{}", stderr(&out));
    assert!(deaf.requests().iter().any(|r| r.path == resumed.path_of(WEIGHTS) && r.header("range").is_some()), "a resume was asked for");
    assert_eq!(std::fs::read(resumed.final_dir().join(WEIGHTS)).unwrap(), resumed.body(WEIGHTS));
}

#[test]
fn an_empty_folder_is_filled_a_broken_one_is_moved_aside_and_a_good_one_is_left_alone() {
    // Empty: filled by the rename.
    let empty = Fixture::new(3000, &[]);
    std::fs::create_dir_all(empty.final_dir()).unwrap();
    let server = Server::serving(empty.served(), true);
    assert_eq!(code(&empty.run(&server.url, &[])), 0);
    assert!(empty.final_dir().join("manifest.json").is_file());

    // Broken and not empty: moved aside with a date and time, its file kept.
    let broken = Fixture::new(3000, &[]);
    std::fs::create_dir_all(broken.final_dir()).unwrap();
    std::fs::write(broken.final_dir().join("mine.txt"), "keep me").unwrap();
    let server = Server::serving(broken.served(), true);
    let out = broken.run(&server.url, &[]);
    assert_eq!(code(&out), 0, "{}", stderr(&out));
    assert!(broken.final_dir().join("manifest.json").is_file() && !broken.final_dir().join("mine.txt").exists());
    let aside: Vec<_> = std::fs::read_dir(broken.models()).unwrap().flatten().map(|e| e.file_name().to_string_lossy().to_string()).filter(|n| n.starts_with(&format!("{FOLDER}.broken-"))).collect();
    assert_eq!(aside.len(), 1, "{aside:?}");
    let stamp = aside[0].trim_start_matches(&format!("{FOLDER}.broken-"));
    assert!(stamp.len() >= 15 && stamp[..8].chars().all(|c| c.is_ascii_digit()) && &stamp[8..9] == "-", "{stamp}");
    assert_eq!(std::fs::read_to_string(broken.models().join(&aside[0]).join("mine.txt")).unwrap(), "keep me");

    // Good, also put there by hand: never changed, no request.
    let good = Fixture::new(3000, &[]);
    std::fs::create_dir_all(good.final_dir()).unwrap();
    for (name, bytes) in &good.files { std::fs::write(good.final_dir().join(name), bytes).unwrap(); }
    let before = Fixture::snapshot(good.models().as_path());
    let server = Server::serving(good.served(), true);
    assert_eq!(code(&good.run(&server.url, &[])), 0);
    assert_eq!(server.connections(), 0);
    assert_eq!(Fixture::snapshot(good.models().as_path()), before, "not one file changed, and nothing was added");
}

#[test]
fn a_stop_or_a_closed_input_ends_with_code_6_and_keeps_the_side_folder() {
    // The input closes.
    let closed = Fixture::new(60_000, &[]);
    let (mut child, _s) = start_hung(&closed, 25_000);
    drop(child.stdin.take());
    let out = wait_with_limit(child, Duration::from_secs(20));
    assert_eq!(code(&out), 6, "{}", stderr(&out));
    assert_eq!(std::fs::metadata(closed.partial().join(WEIGHTS)).unwrap().len(), 25_000);
    assert!(!closed.final_dir().exists());
    // The stop signal arrives with the input still open.
    let signalled = Fixture::new(60_000, &[]);
    let (child, _s) = start_hung(&signalled, 25_000);
    let _ = std::process::Command::new("kill").arg("-TERM").arg(child.id().to_string()).status();
    let out = wait_with_limit(child, Duration::from_secs(20));
    assert_eq!(code(&out), 6, "{}", stderr(&out));
    assert_eq!(std::fs::metadata(signalled.partial().join(WEIGHTS)).unwrap().len(), 25_000);
    assert!(!signalled.final_dir().exists());
}
