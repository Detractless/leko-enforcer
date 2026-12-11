//! Everything Maeve says lives in `voice_rs/dialogue/maeve.toml`. This module is the one way the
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

use std::sync::Arc;

pub use fill::{fill, placeholders};
pub use footer::{current_footer, empty_footer, footer_for, set_footer};
pub use live_file::{ensure_created, live_path};
pub use merge::{build, Built};
pub use model::{parse, Node, OptionDef, Spec};
pub use pick::pick_option;
pub use store::{attach, current, default_spec, detach, live_log, refresh_live, start_live, LiveSpec};

/// The tracked default words, compiled into the program.
pub const DEFAULT_SOURCE: &str = include_str!("../../../dialogue/maeve.toml");

/// The sentence for `key` with its placeholders filled from `slots`. An unknown key speaks
/// nothing and logs one line.
pub fn say(key: &str, slots: &[(&str, &str)]) -> String {
    say_in(&current(), key, slots)
}

/// Same as `say`, from a given set of words.
pub fn say_in(spec: &Spec, key: &str, slots: &[(&str, &str)]) -> String {
    let Some(text) = spec.texts.get(key) else { return unknown(key) };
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

/// What a question node says, filled from `slots`.
pub fn node_say(id: &str, slots: &[(&str, &str)]) -> String {
    let spec: Arc<Spec> = current();
    match spec.nodes.get(id) {
        Some(node) => fill(&node.say, slots, &|_| None),
        None => unknown(id),
    }
}
