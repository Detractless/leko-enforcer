//! The Teacher: a logged in local CLI that is asked only after the local path gives up, and a
//! flywheel that turns what it said, and what the user rated down, into learned entries. All
//! settings and call limits come from `docs/spec/teacher_policy.toml` and `teacher.toml`.

pub mod cli_call;
pub mod cli_finder;
pub mod flywheel;
pub mod live_state;
pub mod policy;
pub mod prompt;
pub mod reply_json;
pub mod settings;
pub mod turn_step;

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use crate::playbook::file_store::support_dir;
use live_state::session::{of, Session};
use settings::Loaded;

static REPLY_TURN: AtomicU64 = AtomicU64::new(0);

/// Marks the turn whose reply the pill is about to show.
pub fn note_reply_turn(turn_id: u64) {
    REPLY_TURN.store(turn_id, Ordering::SeqCst);
}

/// The turn id of the reply card being built, taken once; zero when none was marked.
pub fn take_reply_turn() -> u64 {
    REPLY_TURN.swap(0, Ordering::SeqCst)
}

/// Looks for the CLI once, when the worker starts.
pub fn warm_up(support: &Path) {
    let _ = of(support).ready();
}

/// Forgets the session of `support`; the next turn looks for the CLI again.
pub fn restart(support: &Path) {
    live_state::session::restart(support);
}

/// How many times the CLI was looked for in the session of `support`.
pub fn lookups(support: &Path) -> usize {
    of(support).lookups()
}

/// Held for the length of one turn. It stops the grader, takes new thumbs down, and when the
/// turn ends it starts the idle wait after which the grader may work the queue.
pub struct TurnGuard {
    dir: PathBuf,
    session: std::sync::Arc<Session>,
    generation: u64,
}

pub fn turn_guard(decision_log_path: &Path) -> Option<TurnGuard> {
    let dir = support_dir(decision_log_path)?;
    let session = of(&dir);
    session.stop_grader.store(true, Ordering::SeqCst);
    let generation = session.generation.fetch_add(1, Ordering::SeqCst) + 1;
    session.turn_active.store(true, Ordering::SeqCst);
    if matches!(session.settings(), Loaded::Ready(_)) {
        flywheel::ratings_sync::sync(decision_log_path);
    }
    Some(TurnGuard { dir, session, generation })
}

impl Drop for TurnGuard {
    fn drop(&mut self) {
        self.session.turn_active.store(false, Ordering::SeqCst);
        let Loaded::Ready(settings) = self.session.settings() else { return };
        let waiting = std::fs::metadata(flywheel::queue_file::queue_path(&self.dir)).is_ok_and(|m| m.len() > 0);
        if !waiting {
            return;
        }
        let (dir, session, generation) = (self.dir.clone(), self.session.clone(), self.generation);
        let idle = Duration::from_millis(settings.grader_idle_ms);
        std::thread::spawn(move || {
            let started = Instant::now();
            while started.elapsed() < idle {
                if session.generation.load(Ordering::SeqCst) != generation {
                    return;
                }
                std::thread::sleep(Duration::from_millis(20));
            }
            if session.generation.load(Ordering::SeqCst) == generation {
                flywheel::grader::drain(&dir);
            }
        });
    }
}
