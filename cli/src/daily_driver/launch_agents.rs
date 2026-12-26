use std::fs;
use std::path::PathBuf;

use leko_core::enforcement::browser_guard::{events_path, heartbeat_dir};

use crate::daily_driver::{xml, write_atomic, Paths, DAEMON_LABEL, ENFORCER_LABEL, PILL_LABEL};

const DOCTYPE: &str = "<!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \
\"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">";

#[derive(Clone, Debug)]
pub struct Planned {
    pub label: &'static str,
    pub path: PathBuf,
    pub content: String,
}

#[derive(Clone, Debug)]
pub struct ServiceStatus {
    pub label: &'static str,
    pub present: bool,
    pub plist: PathBuf,
}

fn wrap(body: &str) -> String {
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n{}\n<plist version=\"1.0\">\n<dict>\n{}\n</dict>\n</plist>\n",
        DOCTYPE, body
    )
}

fn kv(key: &str, value: &str) -> String {
    format!("  <key>{}</key>\n  <string>{}</string>", key, xml(value))
}

fn array(items: &[String]) -> String {
    let values = items
        .iter()
        .map(|item| format!("    <string>{}</string>", xml(item)))
        .collect::<Vec<_>>()
        .join("\n");
    format!("  <key>ProgramArguments</key>\n  <array>\n{}\n  </array>", values)
}

fn environment(vars: &[(&str, String)]) -> String {
    let values = vars
        .iter()
        .map(|(key, value)| format!("    <key>{}</key>\n    <string>{}</string>", key, xml(value)))
        .collect::<Vec<_>>()
        .join("\n");
    format!("  <key>EnvironmentVariables</key>\n  <dict>\n{}\n  </dict>", values)
}

fn enforcer(paths: &Paths) -> String {
    let exe = paths.bin_dir.join("leko");
    let logs = paths.pill_config_dir.join("logs");
    let body = [
        kv("Label", ENFORCER_LABEL),
        array(&[
            exe.display().to_string(),
            "enforce".to_string(),
            paths.rules_path().display().to_string(),
            "--pill-events".to_string(),
            paths.pill_events_path().display().to_string(),
            "--heartbeats".to_string(),
            heartbeat_dir(&paths.pill_config_dir).display().to_string(),
            "--guard-events".to_string(),
            events_path(&paths.pill_config_dir).display().to_string(),
        ]),
        "  <key>RunAtLoad</key>\n  <true/>".to_string(),
        "  <key>KeepAlive</key>\n  <true/>".to_string(),
        "  <key>ThrottleInterval</key>\n  <integer>10</integer>".to_string(),
        kv("StandardErrorPath", &logs.join("com.leko.enforcer.err.log").display().to_string()),
        kv("StandardOutPath", &logs.join("com.leko.enforcer.out.log").display().to_string()),
    ]
    .join("\n");
    wrap(&body)
}

fn daemon(paths: &Paths) -> String {
    let logs = paths.pill_config_dir.join("logs");
    let daemon_bin = paths.bin_dir.join("leko-daemon").display().to_string();
    let path_value = format!(
        "{}:{}",
        paths.bin_dir.display(),
        std::env::var("PATH").unwrap_or_default()
    );
    let body = [
        kv("Label", DAEMON_LABEL),
        array(&[
            daemon_bin,
            "--port".to_string(),
            paths.daemon_port.to_string(),
        ]),
        kv("WorkingDirectory", &paths.project_root.display().to_string()),
        kv("StandardErrorPath", &logs.join("com.leko.daemon.err.log").display().to_string()),
        kv("StandardOutPath", &logs.join("com.leko.daemon.out.log").display().to_string()),
        environment(&[
            ("LEKO_DAEMON_PORT", paths.daemon_port.to_string()),
            ("PATH", path_value),
        ]),
        "  <key>RunAtLoad</key>\n  <true/>".to_string(),
        "  <key>KeepAlive</key>\n  <true/>".to_string(),
        "  <key>ThrottleInterval</key>\n  <integer>10</integer>".to_string(),
    ]
    .join("\n");
    wrap(&body)
}

fn pill(paths: &Paths) -> String {
    let logs = paths.pill_config_dir.join("logs");
    let voice_bin = paths.bin_dir.join("leko-voice").display().to_string();
    let path_value = format!(
        "{}:{}",
        paths.bin_dir.display(),
        std::env::var("PATH").unwrap_or_default()
    );
    let body = [
        kv("Label", PILL_LABEL),
        array(&[voice_bin, "--ui".to_string()]),
        kv("WorkingDirectory", &paths.project_root.display().to_string()),
        kv("LimitLoadToSessionType", "Aqua"),
        // The pill answers clicks and speech. Without this macOS runs it below every app.
        kv("ProcessType", "Interactive"),
        kv("StandardErrorPath", &logs.join("com.leko.pill.err.log").display().to_string()),
        kv("StandardOutPath", &logs.join("com.leko.pill.out.log").display().to_string()),
        environment(&[
            ("LEKO_STT_BACKEND", "kroko".to_string()),
            ("LEKO_KROKO_MODEL_DIR", paths.model_dir().display().to_string()),
            ("LEKO_BACKGROUND_DICTATION", "1".to_string()),
            ("PATH", path_value),
        ]),
        "  <key>RunAtLoad</key>\n  <true/>".to_string(),
        "  <key>KeepAlive</key>\n  <true/>".to_string(),
        "  <key>ThrottleInterval</key>\n  <integer>10</integer>".to_string(),
    ]
    .join("\n");
    wrap(&body)
}

pub fn plan(paths: &Paths) -> Vec<Planned> {
    vec![
        Planned { label: ENFORCER_LABEL, path: paths.plist_path(ENFORCER_LABEL), content: enforcer(paths) },
        Planned { label: DAEMON_LABEL, path: paths.plist_path(DAEMON_LABEL), content: daemon(paths) },
        Planned { label: PILL_LABEL, path: paths.plist_path(PILL_LABEL), content: pill(paths) },
    ]
}

fn is_ours(label: &str, text: &str) -> bool {
    text.contains(&format!("<string>{}</string>", label))
}

pub fn check(_paths: &Paths, plans: &[Planned]) -> Result<(), String> {
    for item in plans {
        if item.path.exists() {
            let text = fs::read_to_string(&item.path).map_err(|e| e.to_string())?;
            if !is_ours(item.label, &text) {
                return Err(format!(
                    "Refusing to overwrite unrelated file {}.",
                    item.path.display()
                ));
            }
        }
    }
    Ok(())
}

pub fn write_all(paths: &Paths, plans: &[Planned]) -> Result<(Vec<String>, Vec<String>), String> {
    check(paths, plans)?;
    let mut changed = Vec::new();
    let mut unchanged = Vec::new();
    for item in plans {
        if write_atomic(&item.path, item.content.as_bytes())? {
            changed.push(item.label.to_string());
        } else {
            unchanged.push(item.label.to_string());
        }
    }
    Ok((changed, unchanged))
}

pub fn load(paths: &Paths, plans: &[Planned]) -> Vec<String> {
    if !paths.load_services {
        return Vec::new();
    }
    let mut result = Vec::new();
    for item in plans {
        let path = item.path.to_string_lossy().into_owned();
        let _ = std::process::Command::new("launchctl").args(["unload", &path]).output();
        match std::process::Command::new("launchctl").args(["load", &path]).output() {
            Ok(output) if output.status.success() => result.push(format!("loaded {}", item.label)),
            _ => result.push(format!("load deferred for {}", item.label)),
        }
    }
    result
}

pub fn status(paths: &Paths) -> Vec<ServiceStatus> {
    crate::daily_driver::LABELS
        .iter()
        .map(|label| ServiceStatus {
            label,
            present: paths.plist_path(label).exists(),
            plist: paths.plist_path(label),
        })
        .collect()
}

pub fn uninstall(paths: &Paths) -> Vec<String> {
    let mut removed = Vec::new();
    for label in crate::daily_driver::LABELS {
        let path = paths.plist_path(label);
        if let Ok(text) = fs::read_to_string(&path) {
            if is_ours(label, &text) && fs::remove_file(&path).is_ok() {
                removed.push(label.to_string());
            }
        }
    }
    removed
}

#[cfg(test)]
mod tests {
    use super::*;

    fn root(label: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("leko-plist-{}-{}", label, std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn unrelated_plists_are_refused_without_any_write() {
        let dir = root("clobber");
        let paths = Paths::for_test(&dir);
        let plans = plan(&paths);
        fs::create_dir_all(&paths.launch_agents_dir).unwrap();
        let victim = paths.plist_path(ENFORCER_LABEL);
        fs::write(&victim, "<plist><string>com.example.Other</string></plist>").unwrap();
        assert!(write_all(&paths, &plans).is_err());
        assert!(fs::read_to_string(&victim).unwrap().contains("com.example.Other"));
        assert!(!paths.plist_path(DAEMON_LABEL).exists());
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn repeat_writes_produce_identical_plist_bytes() {
        let dir = root("bytes");
        let paths = Paths::for_test(&dir);
        let plans = plan(&paths);
        let first = write_all(&paths, &plans).unwrap();
        assert_eq!(first.0.len(), 3);
        let second = write_all(&paths, &plans).unwrap();
        assert_eq!(second.1.len(), 3);
        let bytes = fs::read(paths.plist_path(PILL_LABEL)).unwrap();
        assert!(String::from_utf8(bytes).unwrap().contains("LimitLoadToSessionType"));
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn enforcer_uses_the_rules_store_and_pill_logs_errors() {
        let dir = root("store");
        let paths = Paths::for_test(&dir);
        let plans = plan(&paths);
        let enforcer = plans.iter().find(|item| item.label == ENFORCER_LABEL).unwrap();
        assert!(enforcer.content.contains(&paths.rules_path().display().to_string()));
        assert!(!enforcer.content.contains("leko-settings.json"));
        let pill = plans.iter().find(|item| item.label == PILL_LABEL).unwrap();
        assert!(pill.content.contains("com.leko.pill.err.log"));
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn daemon_keeps_node_on_path_and_logs_failures() {
        let dir = root("daemon-path");
        let paths = Paths::for_test(&dir);
        let plans = plan(&paths);
        let daemon = plans.iter().find(|item| item.label == DAEMON_LABEL).unwrap();
        assert!(daemon.content.contains("PATH"));
        assert!(daemon.content.contains("com.leko.daemon.err.log"));
        fs::remove_dir_all(dir).unwrap();
    }
}
