//! The Exit row's word `app_exit`: stop the turn, the speech and the tool, end the bar, then run
//! `launchctl bootout gui/<uid>/com.leko.pill` as the last step and end the service. It names no
//! other service, writes no file and changes no plist. A failed unload still ends everything and
//! says so in one stderr line.

use std::io::Write;
use std::path::Path;
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::{Arc, Mutex};

use crate::conversation::pill_actions::{silence, Silence};
use crate::ui_bridge::TurnRunner;
use crate::conversation::Conversation;
use std::sync::atomic::AtomicBool;

/// The one launch entry Exit unloads.
pub const PILL_LABEL: &str = "com.leko.pill";
const LAUNCHCTL: &str = "/bin/launchctl";

/// The pill's input pipe, shared with the main loop.
pub type BarSink = Arc<Mutex<Option<ChildStdin>>>;

/// The unload command: the `launchctl` program and the user number.
pub struct Unload<'a> {
    pub launchctl: &'a Path,
    pub uid: &'a str,
}

/// Ends the bar (closes its input, then stops its process), then runs the unload last.
/// A failure is reported in one line on `err` and never stops the caller.
pub fn end_bar_then_unload(sink: &BarSink, bar: &mut Option<Child>, unload: &Unload, err: &mut dyn Write) {
    if let Ok(mut pipe) = sink.lock() { *pipe = None; }
    if let Some(mut child) = bar.take() {
        let _ = child.kill();
        let _ = child.wait();
    }
    let target = format!("gui/{}/{PILL_LABEL}", unload.uid);
    let done = Command::new(unload.launchctl).args(["bootout", &target]).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status();
    let why = match done {
        Ok(status) if status.success() => return,
        Ok(status) => format!("launchctl said {status}"),
        Err(e) => format!("launchctl did not run: {e}"),
    };
    let _ = writeln!(err, "[leko-voice] app exit: unload of {PILL_LABEL} failed ({why}); ending anyway");
}

/// The user number from `id -u`.
fn live_uid() -> Option<String> {
    let out = Command::new("id").arg("-u").output().ok().filter(|o| o.status.success())?;
    Some(String::from_utf8_lossy(&out.stdout).trim().to_string()).filter(|s| !s.is_empty())
}

/// The whole Exit: stop the turn, the speech and the tool, end the bar, unload last, end the service.
pub fn run(conv: &mut Conversation, runner: &mut TurnRunner, speech_cancel: &AtomicBool, sink: &BarSink, bar: &mut Option<Child>) {
    silence(Silence::Stop, conv, runner, speech_cancel, crate::bluetooth_output::live());
    crate::model_choice::downloads::stop_live();
    let uid = live_uid().unwrap_or_default();
    let mut stderr = std::io::stderr();
    if uid.is_empty() {
        end_bar_then_unload(sink, bar, &Unload { launchctl: Path::new("/nonexistent/launchctl"), uid: "" }, &mut stderr);
    } else {
        end_bar_then_unload(sink, bar, &Unload { launchctl: Path::new(LAUNCHCTL), uid: &uid }, &mut stderr);
    }
    std::process::exit(0);
}
