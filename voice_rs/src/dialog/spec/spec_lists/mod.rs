//! Lists of lines for the 12 variety keys. A key in `maeve.toml` is one quoted line or, for a
//! variety key only, a list of 2 to 5 lines Maeve rotates through. The first line stands in for
//! the key wherever one sentence is needed, so every one-line key and every older reader works
//! as before. A live file may reword a list or give one line; a bad list is ignored.

mod rotation;

use std::collections::BTreeMap;

use toml::Value;

use super::fill::placeholders;
use super::model::Spec;
pub use rotation::{next_index, start_launch_rotation, start_launch_rotation_at, stop_launch_rotation, Rotation};

/// The only keys that may be lists.
pub const VARIETY_KEYS: [&str; 12] = [
    "general.greeting",
    "general.presence",
    "general.ack",
    "general.unsupported",
    "boundary.online",
    "boundary.device",
    "boundary.notifications",
    "general.gibberish",
    "general.cancel",
    "urge.calm",
    "general.coaching",
    "focus.covered",
];

pub fn is_variety(key: &str) -> bool {
    VARIETY_KEYS.contains(&key)
}

/// The lines of a TOML list: 2 to 5 pieces of text, or the problem.
pub fn read_list(items: &[Value]) -> Result<Vec<String>, String> {
    if !(2..=5).contains(&items.len()) {
        return Err(format!("a list needs 2 to 5 lines, this has {}", items.len()));
    }
    items.iter().map(|item| item.as_str().map(str::to_string).ok_or_else(|| "every line of a list must be text between quotes".to_string())).collect()
}

/// True when every line uses exactly the placeholders `base` uses.
fn same_slots(lines: &[String], base: &str) -> bool {
    let wanted = placeholders(base);
    lines.iter().all(|line| placeholders(line) == wanted)
}

/// Settles the lists of `spec` (already holding the merged one line texts) from the live file:
/// a list or a single line of a variety key replaces the built-in list when its placeholders
/// match, a list on any other key is ignored. Returns one log line per problem.
pub fn merge_lists(spec: &mut Spec, default: &Spec, prev: &Spec, live_texts: &BTreeMap<String, String>, live_lists: &BTreeMap<String, Vec<String>>, name: &str) -> Vec<String> {
    let mut log = Vec::new();
    for key in live_lists.keys().filter(|key| !is_variety(key)) {
        if let Some(base) = default.texts.get(key) {
            spec.texts.insert(key.clone(), base.clone());
            log.push(format!("{name}: {key}: only the reply variety keys may be lists, so the built-in line stays"));
        }
    }
    for key in VARIETY_KEYS {
        let Some(base_lines) = default.lists.get(key) else { continue };
        let kept = prev.lists.get(key).cloned().or_else(|| prev.texts.get(key).map(|text| vec![text.clone()])).unwrap_or_else(|| base_lines.clone());
        let live = live_lists.get(key).cloned().or_else(|| live_texts.get(key).map(|text| vec![text.clone()]));
        let lines = match live {
            None => base_lines.clone(),
            Some(lines) if same_slots(&lines, &base_lines[0]) => lines,
            Some(_) => {
                log.push(format!("{name}: {key}: every line must keep the same {{placeholders}} as the built-in lines, so the last good lines stay"));
                kept
            }
        };
        spec.texts.insert(key.to_string(), lines[0].clone());
        if lines.len() > 1 {
            spec.lists.insert(key.to_string(), lines);
        } else {
            spec.lists.remove(key);
        }
    }
    log
}
