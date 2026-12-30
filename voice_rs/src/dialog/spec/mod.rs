//! Everything Maeve says lives in `core/dialogue/maeve.toml`. This module is the one way the
//! rest of the crate reads it: `say("key", &[("slot", value)])` for a sentence and `node(id)` for
//! an open question. The file is compiled in as the default and a live copy can override it.

mod fill;
mod footer;
pub mod dialogue_flow;
mod live_file;
mod merge;
mod model;
mod pick;
mod store;
pub mod spec_lists;
pub mod spec_wording;

use std::sync::Arc;

pub use fill::{fill, placeholders};
pub use footer::{current_footer, empty_footer, footer_for, set_footer};
pub use live_file::{base_path, ensure_created, live_path, renew_unedited};
pub use merge::{build, build_over, Built};
pub use model::{parse, Node, OptionDef, Parsed, Spec};
pub use pick::{only_an_option, pick_option};
pub use store::{attach, current, default_spec, detach, live_log, refresh_live, start_live, LiveSpec};

/// The tracked default words, compiled into the program.
pub const DEFAULT_SOURCE: &str = include_str!("../../../../core/dialogue/maeve.toml");

/// The sentence for `key` with its placeholders filled from `slots`. An unknown key speaks
/// nothing and logs one line.
pub fn say(key: &str, slots: &[(&str, &str)]) -> String {
    say_in(&current(), key, slots)
}

/// Same as `say`, from a given set of words.
pub fn say_in(spec: &Spec, key: &str, slots: &[(&str, &str)]) -> String {
    let Some(text) = spec.texts.get(key) else { return unknown(key) };
    let text = match spec.lists.get(key) {
        Some(lines) if lines.len() > 1 => &lines[spec_lists::next_index(key, lines.len())],
        _ => text,
    };
    fill_line(spec, key, text, slots)
}

/// Line number `index` of a variety key's list (the first when the key has one line), filled
/// from `slots`. Tests use this to read any line without stepping the rotation.
pub fn say_line(key: &str, index: usize, slots: &[(&str, &str)]) -> String {
    let spec = current();
    let Some(first) = spec.texts.get(key) else { return unknown(key) };
    let text = spec.lists.get(key).and_then(|lines| lines.get(index)).unwrap_or(first);
    fill_line(&spec, key, text, slots)
}

fn fill_line(spec: &Spec, key: &str, text: &str, slots: &[(&str, &str)]) -> String {
    let section = key.rsplit_once('.').map_or("", |(section, _)| section);
    let sibling = |name: &str| spec.texts.get(&format!("{section}.{name}")).cloned();
    fill(text, slots, &sibling)
}

fn unknown(key: &str) -> String {
    eprintln!("[leko-voice] dialogue key `{key}` is not in the dialogue file");
    String::new()
}

/// The open question `id` as now worded.
pub fn node(id: &str) -> Option<Node> {
    current().nodes.get(id).cloned()
}

/// What a question node says, filled from `slots`: `node_say("confirm_delete", &[("name", n)])`.
pub fn node_say(id: &str, slots: &[(&str, &str)]) -> String {
    let spec: Arc<Spec> = current();
    match spec.nodes.get(id) {
        Some(node) => fill(&node.say, slots, &|_| None),
        None => unknown(id),
    }
}
