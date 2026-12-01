use std::fs;
use std::path::{Path, PathBuf};

pub mod binaries;
pub mod commands;
pub mod launch_agents;
pub mod pill_config;

pub const ENFORCER_LABEL: &str = "com.leko.enforcer";
pub const DAEMON_LABEL: &str = "com.leko.daemon";
pub const PILL_LABEL: &str = "com.leko.pill";
pub const LABELS: [&str; 3] = [ENFORCER_LABEL, DAEMON_LABEL, PILL_LABEL];

pub const DEFAULT_PILL_PYTHON: &str =
    "/Users/calibro/.t3/scratch/phone-pilot/talk-venv/bin/python3";
pub const DEFAULT_DAEMON_PORT: u16 = 8765;

#[derive(Clone, Debug)]
pub struct Paths {
    pub launch_agents_dir: PathBuf,
    pub bin_dir: PathBuf,
    pub daemon_port: u16,
    pub pill_config_dir: PathBuf,
    pub pill_python: PathBuf,
    pub target_dir: PathBuf,
    pub project_root: PathBuf,
    pub load_services: bool,
}

impl Paths {
    pub fn from_env() -> Result<Self, String> {
        let home = std::env::var_os("HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("."));
        let launch_agents_dir = std::env::var_os("LEKO_LAUNCH_AGENTS_DIR")
            .map(PathBuf::from)
            .unwrap_or_else(|| home.join("Library").join("LaunchAgents"));
        let bin_dir = std::env::var_os("LEKO_BIN_DIR")
            .map(PathBuf::from)
            .unwrap_or_else(|| home.join("bin"));
        let daemon_port = match std::env::var("LEKO_DAEMON_PORT") {
            Ok(text) => text.parse::<u16>().map_err(|_| {
                format!("The daemon port {} is not a valid port.", text)
            })?,
            Err(_) => DEFAULT_DAEMON_PORT,
        };
        let pill_config_dir = std::env::var_os("LEKO_PILL_CONFIG_DIR")
            .map(PathBuf::from)
            .unwrap_or_else(|| home.join("Library/Application Support/Leko"));
        let pill_python = std::env::var_os("LEKO_PILL_PYTHON")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from(DEFAULT_PILL_PYTHON));
        let project_root = project_root();
        let target_dir = project_root.join("target");
        let load_services = std::env::var_os("LEKO_LAUNCH_AGENTS_DIR").is_none();
        Ok(Self {
            launch_agents_dir,
            bin_dir,
            daemon_port,
            pill_config_dir,
            pill_python,
            target_dir,
            project_root,
            load_services,
        })
    }

    pub fn for_test(root: &Path) -> Self {
        Self {
            launch_agents_dir: root.join("launch-agents"),
            bin_dir: root.join("bin"),
            daemon_port: DEFAULT_DAEMON_PORT,
            pill_config_dir: root.join("support"),
            pill_python: root.join("venv/bin/python3"),
            target_dir: root.join("target"),
            project_root: root.to_path_buf(),
            load_services: false,
        }
    }

    pub fn plist_path(&self, label: &str) -> PathBuf {
        self.launch_agents_dir.join(format!("{}.plist", label))
    }

    pub fn pill_config_path(&self) -> PathBuf {
        self.pill_config_dir.join("pill-config.json")
    }

    pub fn settings_path(&self) -> PathBuf {
        self.pill_config_dir.join("leko-settings.json")
    }

    pub fn rules_path(&self) -> PathBuf {
        let configured = fs::read_to_string(self.settings_path())
            .ok()
            .and_then(|text| serde_json::from_str::<serde_json::Value>(&text).ok())
            .and_then(|value| value.get("store_path").and_then(|item| item.as_str()).map(str::to_string));
        match configured {
            Some(path) if Path::new(&path).is_absolute() => PathBuf::from(path),
            _ => self.pill_config_dir.join("rules.json"),
        }
    }

    pub fn pill_events_path(&self) -> PathBuf {
        self.pill_config_dir.join("pill-events.json")
    }

    pub fn model_dir(&self) -> PathBuf {
        self.pill_config_dir.join("models/kroko-asr-xl-en-offline")
    }
}

pub fn project_root() -> PathBuf {
    if let Ok(exe) = std::env::current_exe() {
        for ancestor in exe.ancestors() {
            if ancestor.join("src/daemon/server.py").exists() {
                return ancestor.to_path_buf();
            }
        }
    }
    std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."))
}

pub fn write_atomic(path: &Path, bytes: &[u8]) -> Result<bool, String> {
    if path.exists() && fs::read(path).map_err(|e| e.to_string())? == bytes {
        return Ok(false);
    }
    let parent = path.parent().ok_or_else(|| "The path has no parent folder.".to_string())?;
    fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("leko-write");
    let temp = parent.join(format!(".{}.{}.tmp", name, std::process::id()));
    fs::write(&temp, bytes).map_err(|e| e.to_string())?;
    fs::rename(&temp, path).map_err(|e| e.to_string())?;
    Ok(true)
}

pub fn xml(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn atomic_write_replaces_the_whole_file_and_is_idempotent() {
        let root = std::env::temp_dir().join(format!("leko-daily-core-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).unwrap();
        let path = root.join("child/file.json");
        assert!(write_atomic(&path, b"old contents that are longer").unwrap());
        assert!(write_atomic(&path, b"new").unwrap());
        assert_eq!(fs::read(&path).unwrap(), b"new");
        assert!(!write_atomic(&path, b"new").unwrap());
        assert_eq!(root.read_dir().unwrap().count(), 1);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn xml_escapes_paths_before_they_enter_a_plist() {
        assert_eq!(xml("a&b<c>\"d\""), "a&amp;b&lt;c&gt;&quot;d&quot;");
    }
}
