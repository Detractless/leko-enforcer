//! The learned playbook: sentences Maeve answers word for word before the router is asked. The
//! seed ships with the program; learned entries come from `learned_playbook.toml` in the support
//! folder. A turn calls `answer` after the canned replies, the screen words, the browser guard
//! and the answer to a waiting question, and before the router.

pub mod entry;
pub mod file_store;
pub mod live_values;
pub mod part_hashes;
pub mod teacher_check;
pub mod turn_hit;
pub mod turn_log;

use std::path::Path;

use leko_glide::TurnRouteOutcome;

pub use entry::Route;
pub use turn_hit::Hit;

use crate::turn_context::TurnContext;

/// The question a hit must name: the open node, or a waiting question that has no node.
fn waiting(ctx: &TurnContext) -> Option<&str> {
    ctx.dialog.frame.open.as_deref().or(ctx.dialog.frame.pending_question.as_ref().map(|_| "pending_question"))
}

/// The playbook's answer to `text`, if it has one. With no decision log path there is no
/// support folder, so only the seed answers and no file is read.
pub fn answer(ctx: &TurnContext, text: &str, rules_path: &Path, decision_log_path: &Path) -> Option<Hit> {
    let learned = file_store::support_dir(decision_log_path).map(|dir| file_store::served(&file_store::playbook_path(&dir)));
    let entries = learned.as_deref().map_or(file_store::seed(), |list| list.as_slice());
    let now = ctx.clock.proof_now();
    let live = live_values::LiveCtx { now: &now, rules_path, apps: &ctx.apps };
    turn_hit::find(entries, text, waiting(ctx), &live)
}

/// The router's own output for a route hit. The sentence goes to the same dispatch a spoken
/// request does; nothing here saves anything.
pub fn route_outcome(route: &Route) -> TurnRouteOutcome {
    TurnRouteOutcome {
        predicted: route.label.clone(),
        path: "playbook_route".to_string(),
        pivot_detected: false,
        weak_moment_abort: false,
        needs_stt_retry: false,
        skip_stt_retry: false,
        loopback: false,
        calls: 0,
        latency_ms: 0.0,
        final_payload: None,
        sub_label: route.sub_label.clone(),
        stage0: String::new(),
    }
}
