//! Start-up paths written into the LaunchAgents by `leko agent install`.

use std::fs;
use std::path::PathBuf;

use leko_cli::arguments::parse;
use leko_cli::daily_driver::{commands as daily, Paths};

fn temp_dir(label: &str) -> PathBuf {
    let path = std::env::temp_dir().join(format!("leko-cli-agent-paths-{}-{}", std::process::id(), label));
    let _ = fs::remove_dir_all(&path);
    fs::create_dir_all(&path).unwrap();
    path
}

/// The value of one `EnvironmentVariables` key in a plist written by the installer.
fn plist_env(plist: &str, key: &str) -> Option<String> {
    let at = plist.find(&format!("<key>{key}</key>"))?;
    let rest = &plist[at..];
    let start = rest.find("<string>")? + "<string>".len();
    let end = rest[start..].find("</string>")?;
    Some(rest[start..start + end].to_string())
}

#[test]
fn the_pill_launch_agent_points_kroko_at_the_folder_that_holds_the_krokom_file() {
    println!("the pill launch agent points kroko at the folder that holds the krokom file");
    let dir = temp_dir("kroko");
    let paths = Paths::for_test(&dir);
    let release = paths.target_dir.join("release");
    fs::create_dir_all(&release).unwrap();
    for name in ["leko", "leko-pill", "leko-daemon", "glide-eval-cli", "leko-voice"] {
        fs::write(release.join(name), b"binary").unwrap();
    }
    let models = paths.pill_config_dir.join("models");
    fs::create_dir_all(&models).unwrap();
    fs::write(models.join("kroko-asr-xl-en.krokom"), b"not a real model").unwrap();
    let args: Vec<String> = ["agent", "install", "--write", "--json"].iter().map(|s| s.to_string()).collect();
    let (mut out, mut err) = (Vec::new(), Vec::new());
    daily::agent(&parse(&args).unwrap(), &mut out, &mut err, &paths).unwrap();
    let pill = fs::read_to_string(paths.plist_path("com.leko.pill")).unwrap();
    let kroko_dir = PathBuf::from(plist_env(&pill, "LEKO_KROKO_MODEL_DIR").expect("LEKO_KROKO_MODEL_DIR is set"));
    assert_eq!(kroko_dir, models, "kroko must point at the models folder inside the pill config folder");
    assert!(kroko_dir.join("kroko-asr-xl-en.krokom").is_file(), "the folder must hold the krokom file");
    assert!(!pill.contains("kroko-asr-xl-en-offline"), "the removed sherpa folder must not be named: {pill}");
    fs::remove_dir_all(dir).unwrap();
}
