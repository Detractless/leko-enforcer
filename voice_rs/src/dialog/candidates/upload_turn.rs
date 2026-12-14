//! The turn for an uploaded list file. It reads the file, fills the draft of the open question
//! (sites for `pick_site`, topics for `speak_custom`) and asks for the schedule. The user's bubble
//! shows the short list, never the file path. A file that is refused changes nothing and the
//! question stays open.

use std::path::Path;

use super::list_file::{self, file_name};
use super::{settle, site_list, topic_list};
use crate::dialog::spec::dialogue_flow::{ask, draft_of, target_slot};
use crate::dialog::spec;
use crate::replies::VoiceTurnResult;
use crate::turn_context::TurnContext;
use crate::workers::TtsBackend;

/// What a file added: the words about it and the target the schedule question names.
struct Added {
    notes: String,
    target: String,
    bubble: String,
}

/// Fills the draft of `node` from the file text, or says why nothing was found.
fn fill(ctx: &mut TurnContext, node: &str, text: &str, file: &str) -> Result<Added, String> {
    let frame = &mut ctx.dialog.frame;
    if node == "pick_site" {
        let parsed = site_list::parse(text);
        if parsed.sites.is_empty() {
            return Err(spec::say("errors.list_empty", &[("file", file)]));
        }
        let mut draft = draft_of(frame);
        for site in &parsed.sites {
            if !draft.sites.contains(site) {
                draft.sites.push(site.clone());
            }
        }
        let count = parsed.sites.len().to_string();
        let skipped = parsed.skipped().to_string();
        let key = if parsed.skipped() > 0 { "errors.list_added_skipped" } else { "errors.list_added" };
        let mut notes = spec::say(key, &[("count", &count), ("file", file), ("skipped", &skipped)]);
        if parsed.truncated {
            notes = format!("{notes} {}", spec::say("errors.list_truncated", &[("file", file)]));
        }
        let short = site_list::short_list(&draft.sites);
        frame.draft = Some(draft);
        return Ok(Added { notes, target: short.clone(), bubble: short });
    }
    let topics = topic_list::parse(text, false);
    if topics.is_empty() {
        return Err(spec::say("errors.topics_empty", &[("file", file)]));
    }
    let mut draft = draft_of(frame);
    for topic in topics {
        if !draft.topics.contains(&topic) {
            draft.topics.push(topic);
        }
    }
    let target = target_slot(&draft);
    frame.draft = Some(draft);
    Ok(Added { notes: String::new(), target: target.clone(), bubble: target })
}

/// Runs the upload of `path` as an answer to the open question `node`. None when `node` is not the
/// open question any more, or is not one that takes a list.
pub fn run(tts: &dyn TtsBackend, ctx: &mut TurnContext, node: &str, path: &Path, rules_path: &Path) -> Option<VoiceTurnResult> {
    let now = ctx.clock.instant();
    ctx.expire_if_needed(now);
    let open = ctx.dialog.frame.open.clone().filter(|open| open == node && matches!(node, "pick_site" | "speak_custom"))?;
    let file = file_name(path);
    let outcome = match list_file::read(path) {
        Ok(text) => fill(ctx, &open, &text, &file),
        Err(refusal) => Err(spec::say(refusal.key(), &[("file", &file)])),
    };
    let (reply, bubble) = match outcome {
        Ok(added) => {
            let question = ask(&mut ctx.dialog.frame, "ask_schedule", &[("target", &added.target)]);
            let reply = if added.notes.is_empty() { question } else { format!("{} {question}", added.notes) };
            (reply, added.bubble)
        }
        Err(reply) => {
            ctx.dialog.frame.next_open = Some(open);
            (reply, file)
        }
    };
    let _ = tts.speak(&reply);
    ctx.dialog.note_turn(&bubble, Some(&reply));
    let asked = ctx.dialog.frame.next_open.take();
    settle(&mut ctx.dialog.frame, asked, rules_path, &ctx.apps);
    ctx.note_reply(&reply, ctx.clock.instant());
    Some(VoiceTurnResult { predicted: "change_state".to_string(), speech: Some(reply), draft_preserved: true })
}
