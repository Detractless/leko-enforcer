use std::fs;
use std::os::unix::fs::symlink;
use std::path::PathBuf;

use crate::daily_driver::Paths;

#[derive(Clone, Debug)]
pub struct BinaryPlan {
    pub name: &'static str,
    pub source: PathBuf,
    pub target: PathBuf,
}

const NAMES: [&str; 5] = ["leko", "leko-pill", "leko-daemon", "glide-eval-cli", "leko-voice"];

/// Linked when it was built, so an older build without the native host still installs.
const OPTIONAL_NAMES: [&str; 1] = ["leko-nmh"];

fn release_sources(paths: &Paths) -> Option<PathBuf> {
    let release = paths.target_dir.join("release");
    if NAMES.iter().all(|name| release.join(name).exists()) {
        return Some(release);
    }
    let debug = paths.target_dir.join("debug");
    if NAMES.iter().all(|name| debug.join(name).exists()) {
        return Some(debug);
    }
    None
}

pub fn plan(paths: &Paths) -> Result<Vec<BinaryPlan>, String> {
    let source_dir = release_sources(paths).ok_or_else(|| {
        format!(
            "Build the binaries before install: {} or {} is missing.",
            paths.target_dir.join("release").display(),
            paths.target_dir.join("debug").display()
        )
    })?;
    Ok(NAMES
        .iter()
        .chain(OPTIONAL_NAMES.iter().filter(|name| source_dir.join(name).exists()))
        .map(|name| BinaryPlan {
            name,
            source: source_dir.join(name),
            target: paths.bin_dir.join(name),
        })
        .collect())
}

pub fn is_our_link(target: &PathBuf, source: &PathBuf) -> bool {
    fs::symlink_metadata(target)
        .map(|meta| meta.file_type().is_symlink())
        .unwrap_or(false)
        && fs::read_link(target).map(|link| link == *source).unwrap_or(false)
}

pub fn install(paths: &Paths) -> Result<(Vec<String>, Vec<String>), String> {
    let plans = plan(paths)?;
    for item in &plans {
        if item.target.exists() || fs::symlink_metadata(&item.target).is_ok() {
            if !is_our_link(&item.target, &item.source) {
                return Err(format!(
                    "Refusing to replace unrelated file {}.",
                    item.target.display()
                ));
            }
        }
    }
    fs::create_dir_all(&paths.bin_dir).map_err(|e| e.to_string())?;
    let mut changed = Vec::new();
    let mut unchanged = Vec::new();
    for item in &plans {
        if is_our_link(&item.target, &item.source) {
            unchanged.push(item.name.to_string());
            continue;
        }
        let temporary = paths.bin_dir.join(format!(".{}.{}.link", item.name, std::process::id()));
        let _ = fs::remove_file(&temporary);
        symlink(&item.source, &temporary).map_err(|e| e.to_string())?;
        fs::rename(&temporary, &item.target).map_err(|e| e.to_string())?;
        changed.push(item.name.to_string());
    }
    Ok((changed, unchanged))
}

pub fn uninstall(paths: &Paths) -> Vec<String> {
    let mut removed = Vec::new();
    for name in NAMES.iter().chain(OPTIONAL_NAMES.iter()).copied() {
        let target = paths.bin_dir.join(name);
        let Ok(link) = fs::read_link(&target) else {
            continue;
        };
        let source_ok = link.file_name().and_then(|n| n.to_str()) == Some(name)
            && link
                .ancestors()
                .any(|part| part.file_name().and_then(|n| n.to_str()) == Some("target"));
        if source_ok && fs::remove_file(&target).is_ok() {
            removed.push(name.to_string());
        }
    }
    removed
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn symlinks_are_created_atomically_and_removed_only_when_ours() {
        let dir = std::env::temp_dir().join(format!("leko-bin-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let paths = Paths::for_test(&dir);
        let release = paths.target_dir.join("release");
        fs::create_dir_all(&release).unwrap();
        for name in NAMES {
            fs::write(release.join(name), b"binary").unwrap();
        }
        let (changed, unchanged) = install(&paths).unwrap();
        assert_eq!(changed.len(), 5);
        assert!(unchanged.is_empty());
        assert_eq!(install(&paths).unwrap().1.len(), 5);
        assert!(fs::read_link(paths.bin_dir.join("leko")).is_ok());
        assert_eq!(uninstall(&paths).len(), 5);
        assert!(release.join("leko").exists());

        fs::write(paths.bin_dir.join("leko"), b"user file").unwrap();
        assert!(install(&paths).is_err());
        assert_eq!(fs::read(paths.bin_dir.join("leko")).unwrap(), b"user file");
        assert!(uninstall(&paths).is_empty());
        fs::remove_dir_all(dir).unwrap();
    }
}
