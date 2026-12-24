use std::fs;
use std::io::{self, BufRead};
use std::path::{Path, PathBuf};
use std::thread;

pub use crate::daily_driver::settings_refresh::SettingsUpdate;
use crate::daily_driver::settings_refresh::{detect_changes, valid_anchor};
use crate::native::model_strip::strip_lists::ModelChoice;
use crate::timer_poll::{
    now_epoch_seconds, poll_step_with_threshold, try_read_config, PillSettings, TimerUpdate,
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PollSignal {
    Event(String),
    Timer(String),
    TimerStop,
    Settings(SettingsUpdate),
}

pub fn keep_last_good(previous: &PillSettings, current: &PillSettings) -> PillSettings {
    let mut next = current.clone();
    if !valid_anchor(&next.anchor) {
        next.anchor = previous.anchor.clone();
    }
    if next.theme.is_empty() {
        next.theme = previous.theme.clone();
    }
    next
}

pub fn apply_change(
    previous: &PillSettings,
    current: &PillSettings,
    position_path: &Path,
) -> SettingsUpdate {
    let update = detect_changes(previous, current);
    if update.anchor.is_some() {
        let _ = crate::move_mode::clear_saved_position(position_path);
    }
    update
}

/// One look at the settings file: the update to send, if any. A file that reads again after it
/// could not be read sends the model list once more so the Models page leaves its "can't read"
/// row; a file that is there but cannot be read keeps the last list and marks it unreadable.
pub fn settings_step(dir: &Path, settings: &mut PillSettings, unreadable: &mut bool, position_path: &Path) -> Option<SettingsUpdate> {
    if let Some(next) = try_read_config(dir) {
        let next = keep_last_good(settings, &next);
        let mut update = apply_change(settings, &next, position_path);
        if *unreadable {
            update.models = Some(next.models.clone());
            *unreadable = false;
        }
        *settings = next;
        return (update != SettingsUpdate::default()).then_some(update);
    }
    if !*unreadable && dir.join("pill-config.json").exists() {
        *unreadable = true;
        let models = ModelChoice { unreadable: true, ..settings.models.clone() };
        return Some(SettingsUpdate { models: Some(models), ..Default::default() });
    }
    None
}

/// Files whose changes wake the watcher. Writes that replace a file by rename show up
/// as a change to the folder, in-place writes as a change to the file itself.
const WATCHED: [&str; 3] = ["pill-config.json", "pill-events.json", "rules.pass-state.json"];

/// Blocks until something in `dir` changes or `timeout` passes. kqueue sleeps in the
/// kernel, so a resting pill wakes for file changes only and never polls.
#[cfg(target_os = "macos")]
fn wait_for_change(dir: &Path, armed: &mut dyn FnMut() -> Option<std::time::Duration>) {
    use std::os::unix::ffi::OsStrExt;
    let open = |p: &Path| {
        let c = std::ffi::CString::new(p.as_os_str().as_bytes()).ok()?;
        let fd = unsafe { libc::open(c.as_ptr(), libc::O_EVTONLY) };
        (fd >= 0).then_some(fd)
    };
    let fds: Vec<i32> = std::iter::once(dir.to_path_buf()).chain(WATCHED.iter().map(|f| dir.join(f))).filter_map(|p| open(&p)).collect();
    let kq = unsafe { libc::kqueue() };
    if kq < 0 {
        let timeout = armed();
        thread::sleep(timeout.unwrap_or(std::time::Duration::from_secs(1)));
    } else {
        let notes = libc::NOTE_WRITE | libc::NOTE_EXTEND | libc::NOTE_ATTRIB | libc::NOTE_RENAME | libc::NOTE_DELETE;
        let changes: Vec<libc::kevent> = fds.iter().map(|&fd| libc::kevent {
            ident: fd as usize, filter: libc::EVFILT_VNODE, flags: libc::EV_ADD | libc::EV_CLEAR,
            fflags: notes, data: 0, udata: std::ptr::null_mut(),
        }).collect();
        unsafe { libc::kevent(kq, changes.as_ptr(), changes.len() as i32, std::ptr::null_mut(), 0, std::ptr::null()) };
        let timeout = armed();
        let ts = timeout.map(|t| libc::timespec { tv_sec: t.as_secs() as libc::time_t, tv_nsec: t.subsec_nanos() as libc::c_long });
        let ts_ptr = ts.as_ref().map_or(std::ptr::null(), |t| t as *const libc::timespec);
        let mut out: [libc::kevent; 8] = unsafe { std::mem::zeroed() };
        unsafe { libc::kevent(kq, std::ptr::null(), 0, out.as_mut_ptr(), out.len() as i32, ts_ptr) };
        unsafe { libc::close(kq) };
    }
    for fd in fds { unsafe { libc::close(fd) }; }
}

#[cfg(not(target_os = "macos"))]
fn wait_for_change(_dir: &Path, armed: &mut dyn FnMut() -> Option<std::time::Duration>) {
    let timeout = armed();
    thread::sleep(timeout.unwrap_or(std::time::Duration::from_secs(1)));
}

/// Watches the support folder and sends blocked events, settings changes and the quiet
/// timer. The quiet timer is the only periodic wake: once a second while it counts down.
pub fn spawn_poll_thread<F>(dir: PathBuf, send: F)
where
    F: Fn(PollSignal) + Send + 'static,
{
    thread::spawn(move || {
        let mut timer_active = false;
        let mut unreadable = false;
        let mut settings = try_read_config(&dir).unwrap_or_default();
        let position_path = dir.join("pill-position.json");
        let events_path = dir.join("pill-events.json");
        let mut last_events = fs::read_to_string(&events_path).unwrap_or_default();
        loop {
            let mut check = || {
                let events = fs::read_to_string(&events_path).unwrap_or_default();
                if events != last_events {
                    let value: serde_json::Value = serde_json::from_str(&events).unwrap_or_default();
                    if matches!(value.get("event").and_then(|v| v.as_str()), Some("blocked" | "enforced")) {
                        send(PollSignal::Event("{\"state\":\"blocked\"}".to_string()));
                    }
                    last_events = events;
                }
                if let Some(update) = settings_step(&dir, &mut settings, &mut unreadable, &position_path) {
                    send(PollSignal::Settings(update));
                }
                match poll_step_with_threshold(settings.quiet, settings.threshold_minutes, &mut timer_active, &dir, now_epoch_seconds()) {
                    Some(TimerUpdate::Start(text)) => send(PollSignal::Timer(text)),
                    Some(TimerUpdate::Stop) => send(PollSignal::TimerStop),
                    None => {}
                }
                timer_active.then(|| std::time::Duration::from_secs(1))
            };
            wait_for_change(&dir, &mut check);
        }
    });
}


pub fn maybe_probe() -> bool {
    if !std::env::args().any(|arg| arg == "--settings-probe") {
        return false;
    }
    for line in io::stdin().lock().lines() {
        let Ok(line) = line else { continue };
        let value: serde_json::Value = serde_json::from_str(&line).unwrap_or_default();
        let Some(before) = value.get("before") else { continue };
        let Some(after) = value.get("after") else { continue };
        let Some(position) = value.get("position").and_then(|v| v.as_str()) else { continue };
        let update = apply_change(
            &PillSettings::from_value(before),
            &PillSettings::from_value(after),
            &PathBuf::from(position),
        );
        println!("{}", serde_json::json!({
            "theme_script": update.theme_script,
            "quiet_script": update.quiet_script,
            "anchor_script": update.anchor_script,
            "anchor": update.anchor,
            "position_exists": PathBuf::from(position).exists(),
        }));
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn anchor_change_clears_position_once_and_theme_change_keeps_it() {
        let dir = std::env::temp_dir().join(format!("leko-poll-refresh-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("pill-position.json");
        const BYTES: &[u8] = b"[200,300,44]";
        fs::write(&path, BYTES).unwrap();

        let before = PillSettings::from_value(&serde_json::json!({"theme":"dark","anchor":"bottom-center"}));
        let theme = PillSettings::from_value(&serde_json::json!({"theme":"light","anchor":"bottom-center"}));
        assert_eq!(apply_change(&before, &theme, &path), SettingsUpdate {
            theme_script: Some("document.body.dataset.theme='light';".to_string()),
            ..SettingsUpdate::default()
        });
        assert_eq!(fs::read(&path).unwrap(), BYTES);

        let anchor = PillSettings::from_value(&serde_json::json!({"theme":"light","anchor":"top-left"}));
        let update = apply_change(&theme, &anchor, &path);
        assert_eq!(update.anchor.as_deref(), Some("top-left"));
        assert_eq!(path.exists(), false);

        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_settings_file_that_cannot_be_read_marks_the_model_list_and_a_good_one_clears_it() {
        let dir = std::env::temp_dir().join(format!("leko-poll-unreadable-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let file = dir.join("pill-config.json");
        let position = dir.join("pill-position.json");
        let entry = |id: &str, state: &str| serde_json::json!({"id": id, "name": id, "group": "tool", "state": state});
        let good = |hidden: &[&str]| serde_json::json!({"theme": "dark", "anchor": "bottom-center", "hiddenModels": hidden, "modelList": [entry("claude", "ready"), entry("codex", "ready")]}).to_string();
        fs::write(&file, good(&["codex"])).unwrap();
        let mut settings = try_read_config(&dir).unwrap();
        let mut unreadable = false;
        assert_eq!(settings_step(&dir, &mut settings, &mut unreadable, &position), None, "nothing changed");
        // A hidden id reaches the bar's list through this path.
        fs::write(&file, good(&[])).unwrap();
        let shown = settings_step(&dir, &mut settings, &mut unreadable, &position).and_then(|u| u.models).unwrap();
        assert!(shown.hidden.is_empty() && !shown.unreadable);
        // A broken file keeps the last list, marks it, and says so only once.
        fs::write(&file, "{\"theme\":").unwrap();
        let bad = settings_step(&dir, &mut settings, &mut unreadable, &position).and_then(|u| u.models).unwrap();
        assert!(bad.unreadable && bad.entries() == shown.entries(), "the last list is kept");
        assert_eq!(settings_step(&dir, &mut settings, &mut unreadable, &position), None, "no second message");
        // The same list as before, readable again: the page is told, even though the list did not change.
        fs::write(&file, good(&[])).unwrap();
        let back = settings_step(&dir, &mut settings, &mut unreadable, &position).and_then(|u| u.models).unwrap();
        assert!(!back.unreadable && !unreadable);
        // A missing file is not a broken one.
        fs::remove_file(&file).unwrap();
        assert_eq!(settings_step(&dir, &mut settings, &mut unreadable, &position), None);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn invalid_anchor_keeps_last_good_snapshot() {
        let previous = PillSettings::from_value(&serde_json::json!({"theme":"dark","anchor":"bottom-right","quietTimer":true}));
        let current = PillSettings::from_value(&serde_json::json!({"theme":"dark","anchor":"nowhere","quietTimer":true}));
        let kept = keep_last_good(&previous, &current);
        assert_eq!(kept.anchor, "bottom-right");
        let path = std::env::temp_dir().join(format!("leko-poll-invalid-{}.json", std::process::id()));
        assert_eq!(apply_change(&previous, &kept, &path), SettingsUpdate::default());
    }
}
