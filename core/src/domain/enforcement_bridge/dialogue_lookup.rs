//! Core never holds a spoken sentence. It asks for a dialogue key such as `pomodoro.started`
//! and fills the slots. The default words are the compiled-in `core/dialogue/maeve.toml`;
//! the voice program may register its own resolver so a live edit of that file applies here too.

use std::collections::HashMap;
use std::sync::{OnceLock, RwLock};

/// Looks up `key` and fills `{slot}` placeholders.
pub type Resolver = fn(&str, &[(&str, &str)]) -> String;

const DEFAULT_DIALOGUE: &str = include_str!("../../../dialogue/maeve.toml");

static RESOLVER: RwLock<Option<Resolver>> = RwLock::new(None);
static DEFAULTS: OnceLock<HashMap<String, String>> = OnceLock::new();

/// Replaces the compiled-in words with the caller's resolver (the voice program's live dialogue).
pub fn set_resolver(resolver: Resolver) {
    if let Ok(mut slot) = RESOLVER.write() {
        *slot = Some(resolver);
    }
}

fn defaults() -> &'static HashMap<String, String> {
    DEFAULTS.get_or_init(|| {
        let mut lines = HashMap::new();
        let Ok(table) = DEFAULT_DIALOGUE.parse::<toml::Table>() else { return lines };
        for (section, body) in &table {
            collect(section, body, &mut lines);
        }
        lines
    })
}

/// Every line below `key`, such as `rules.verbs.changing`. A list gives its first line.
fn collect(key: &str, value: &toml::Value, lines: &mut HashMap<String, String>) {
    match value {
        toml::Value::String(text) => {
            lines.insert(key.to_string(), text.clone());
        }
        toml::Value::Array(items) => {
            if let Some(first) = items.first().and_then(|first| first.as_str()) {
                lines.insert(key.to_string(), first.to_string());
            }
        }
        toml::Value::Table(body) => body.iter().for_each(|(name, value)| collect(&format!("{key}.{name}"), value, lines)),
        _ => {}
    }
}

fn fill(text: &str, slots: &[(&str, &str)]) -> String {
    let mut text = text.to_string();
    for (name, value) in slots {
        text = text.replace(&format!("{{{name}}}"), value);
    }
    text
}

/// The line for `key` with `slots` filled. An unknown key gives an empty line.
pub fn say(key: &str, slots: &[(&str, &str)]) -> String {
    let resolver = RESOLVER.read().ok().and_then(|slot| *slot);
    if let Some(resolver) = resolver {
        return resolver(key, slots);
    }
    match defaults().get(key) {
        Some(text) => fill(text, slots),
        None => {
            eprintln!("[leko-core] dialogue key `{key}` is not in the dialogue file");
            String::new()
        }
    }
}

/// `one` or `many` line of a counted phrase: `counted("pomodoro.minute", 1)` gives "1 minute".
pub fn counted(base: &str, count: u32) -> String {
    let key = format!("{base}_{}", if count == 1 { "one" } else { "many" });
    say(&key, &[("n", &count.to_string())])
}
