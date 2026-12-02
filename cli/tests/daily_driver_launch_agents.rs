use std::fs;

use leko_cli::daily_driver::{binaries, launch_agents, Paths};

#[test]
fn daemon_plist_targets_native_leko_daemon_binary() {
    let root = std::env::temp_dir().join(format!("leko-cli-daemon-test-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    let mut paths = Paths::for_test(&root);
    let release = paths.target_dir.join("release");
    fs::create_dir_all(&release).unwrap();
    for name in ["leko", "leko-pill", "leko-daemon", "glide-eval-cli", "leko-voice"] {
        fs::write(release.join(name), b"").unwrap();
    }
    let bin_plan = binaries::plan(&paths).expect("binary plan");
    assert_eq!(bin_plan.len(), 5);

    paths.load_services = false;
    let plans = launch_agents::plan(&paths);
    launch_agents::write_all(&paths, &plans).expect("write plists");
    let daemon_plist = fs::read_to_string(paths.plist_path("com.leko.daemon")).unwrap();
    assert!(daemon_plist.contains("leko-daemon"));
    assert!(!daemon_plist.contains("src.daemon.server"));
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn pill_plist_targets_native_leko_voice_binary() {
    let root = std::env::temp_dir().join(format!("leko-cli-pill-test-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    let mut paths = Paths::for_test(&root);
    paths.load_services = false;
    let plans = launch_agents::plan(&paths);
    launch_agents::write_all(&paths, &plans).expect("write plists");
    let pill_plist = fs::read_to_string(paths.plist_path("com.leko.pill")).unwrap();
    assert!(pill_plist.contains("leko-voice"));
    assert!(!pill_plist.contains("voice.session.runtime"));
    let _ = fs::remove_dir_all(&root);
}
