//! Builds the words in use from the compiled default, the live file and the words in use now.
//! Each key stands alone: a key the live file lacks takes the default, a key that is broken keeps
//! the words in use now, and one log line names the file, the line and the problem. A file that
//! does not read at all, or holds nothing, changes nothing.

use std::collections::BTreeSet;

use super::fill::placeholders;
use super::model::{parse, Node, Parsed, Spec};
use super::spec_lists::merge_lists;

/// The words to use and the log lines the check produced.
pub struct Built {
    pub spec: Spec,
    pub log: Vec<String>,
}

/// The 1-based line where `needle` first starts a line or a table header, else 1.
fn line_of(src: &str, needle: &str) -> usize {
    src.lines()
        .position(|line| {
            let line = line.trim_start();
            line.starts_with(needle) || line.trim_start_matches('[').trim_start_matches('"').starts_with(needle)
        })
        .map_or(1, |index| index + 1)
}

fn line_at(src: &str, offset: usize) -> usize {
    src[..offset.min(src.len())].matches('\n').count() + 1
}

fn last_segment(key: &str) -> &str {
    key.rsplit_once('.').map_or(key, |(_, last)| last)
}

/// Why `live` cannot replace `default`, or None when it can.
fn node_problem(id: &str, live: &Node, default: &Node, ids: &BTreeSet<&str>) -> Option<String> {
    let reachable = |next: &str| next == "apply" || next == "end" || (next != id && ids.contains(next));
    if live.route.is_some() != default.route.is_some() {
        return Some("a routing node must stay a routing node".to_string());
    }
    if let Some((until, countdown)) = &live.route {
        return [until, countdown].into_iter().find(|next| !reachable(next)).map(|next| format!("`{next}` is not a node that can follow `{id}`"));
    }
    if placeholders(&live.say) != placeholders(&default.say) {
        return Some("`say` must keep the same {placeholders} as the default".to_string());
    }
    let wanted: BTreeSet<&str> = default.options.iter().map(|o| o.id.as_str()).collect();
    let found: BTreeSet<&str> = live.options.iter().map(|o| o.id.as_str()).collect();
    if wanted != found || live.options.len() != default.options.len() {
        return Some("the options must keep the same ids as the default".to_string());
    }
    for option in &live.options {
        let Some(base) = default.options.iter().find(|o| o.id == option.id) else { continue };
        if placeholders(&option.label) != placeholders(&base.label) {
            return Some(format!("label of `{}` must keep the same {{placeholders}}", option.id));
        }
        if base.source != option.source {
            return Some(format!("`source` of `{}` cannot be changed", option.id));
        }
        if let Some(next) = option.next.as_deref().filter(|next| !reachable(next)) {
            return Some(format!("`next = \"{next}\"` names a node that does not exist or loops"));
        }
        if option.next.is_none() != base.next.is_none() {
            return Some(format!("`next` of `{}` is missing", option.id));
        }
    }
    None
}

fn merge_nodes(default: &Spec, prev: &Spec, live: &Parsed, src: &str, name: &str, built: &mut Built) {
    let ids: BTreeSet<&str> = default.nodes.keys().map(String::as_str).collect();
    for (id, base) in &default.nodes {
        let header = format!("node.{id}]");
        let picked = match live.nodes.get(id) {
            None => base.clone(),
            Some(Ok(node)) => match node_problem(id, node, base, &ids) {
                None => node.clone(),
                Some(problem) => keep(built, name, line_of(src, &header), &format!("node {id}: {problem}"), prev.nodes.get(id), base),
            },
            Some(Err(problem)) => keep(built, name, line_of(src, &header), &format!("node {id}: {problem}"), prev.nodes.get(id), base),
        };
        built.spec.nodes.insert(id.clone(), picked);
    }
    for id in live.nodes.keys().filter(|id| !default.nodes.contains_key(*id)) {
        built.log.push(format!("{name}:{}: node `{id}` is not known, so it is ignored", line_of(src, &format!("node.{id}]"))));
    }
}

fn keep<T: Clone>(built: &mut Built, name: &str, line: usize, problem: &str, last: Option<&T>, default: &T) -> T {
    built.log.push(format!("{name}:{line}: {problem}, so the last good words stay"));
    last.unwrap_or(default).clone()
}

/// Takes out of `live` every part it holds exactly as `base` does. Such a part was copied from
/// an older build and never edited, so it must not hide the words of this build.
fn drop_unedited(live: &mut Parsed, base: &Parsed) {
    let same: Vec<String> = live
        .texts
        .iter()
        .filter(|(key, text)| base.texts.get(*key) == Some(*text) && base.lists.get(*key) == live.lists.get(*key))
        .map(|(key, _)| key.clone())
        .collect();
    for key in same {
        live.texts.remove(&key);
        live.lists.remove(&key);
    }
    live.nodes.retain(|id, node| !matches!((&*node, base.nodes.get(id)), (Ok(mine), Some(Ok(theirs))) if mine == theirs));
}

/// The words for `live` text over `default`, keeping `prev` where a part is broken. `live` of
/// None (the file is gone) keeps `prev`.
pub fn build(default: &Spec, prev: &Spec, live: Option<&str>, name: &str) -> Built {
    build_over(default, prev, live, None, name)
}

/// `build`, told the built-in words the live file was copied from. Only a part the file words
/// differently from `base` is an edit and overrides the default.
pub fn build_over(default: &Spec, prev: &Spec, live: Option<&str>, base: Option<&Parsed>, name: &str) -> Built {
    let mut built = Built { spec: prev.clone(), log: Vec::new() };
    let Some(src) = live else { return built };
    let mut parsed = match parse(src) {
        Ok(parsed) => parsed,
        Err((offset, why)) => {
            built.log.push(format!("{name}:{}: {why}, so the last good words stay", line_at(src, offset)));
            return built;
        }
    };
    if parsed.texts.is_empty() && parsed.nodes.is_empty() {
        built.log.push(format!("{name}:1: the file holds no words yet, so the last good words stay"));
        return built;
    }
    if let Some(base) = base {
        drop_unedited(&mut parsed, base);
    }
    built.spec = Spec::default();
    for (key, base) in &default.texts {
        let line = || line_of(src, last_segment(key));
        let text = match parsed.texts.get(key) {
            // A list is settled on its own, with its own log line, by `merge_lists`.
            None => base.clone(),
            Some(_) if parsed.lists.contains_key(key) => base.clone(),
            Some(live_text) if placeholders(live_text) == placeholders(base) => live_text.clone(),
            Some(_) => keep(&mut built, name, line(), &format!("{key}: it must keep the same {{placeholders}} as the default"), prev.texts.get(key), base),
        };
        built.spec.texts.insert(key.clone(), text);
    }
    for key in parsed.texts.keys().filter(|key| !default.texts.contains_key(*key)) {
        built.log.push(format!("{name}:{}: key `{key}` is not known, so it is ignored", line_of(src, last_segment(key))));
    }
    let list_log = merge_lists(&mut built.spec, default, prev, &parsed.texts, &parsed.lists, name);
    built.log.extend(list_log);
    for (key, why) in &parsed.problems {
        built.log.push(format!("{name}:{}: {key}: {why}", line_of(src, last_segment(key))));
    }
    merge_nodes(default, prev, &parsed, src, name, &mut built);
    built
}
