//! The true concept ladder, read from docs/vocab/leko-ladder.json: which rung an answer names,
//! looking only at the rungs under the open question's rung.

use std::collections::HashMap;
use std::sync::OnceLock;

use serde_json::Value;

use crate::dialog::spec::pick::{contains_run, words};
use crate::dialog::spec::{pick_option, Node};

const FILE: &str = include_str!("../../../../../../docs/vocab/leko-ladder.json");

struct Rung {
    id: String,
    layer: u64,
    parent: Option<String>,
    phrases: Vec<Vec<String>>,
}

struct Ladder {
    rungs: Vec<Rung>,
    questions: HashMap<String, String>,
}

fn ladder() -> &'static Ladder {
    static LADDER: OnceLock<Ladder> = OnceLock::new();
    LADDER.get_or_init(|| {
        let json: Value = serde_json::from_str(FILE).unwrap_or(Value::Null);
        let text = |value: &Value, key: &str| value.get(key).and_then(Value::as_str).map(str::to_string);
        let rungs = json["rungs"]
            .as_array()
            .map(|list| {
                list.iter()
                    .filter_map(|rung| {
                        let mut names = vec![text(rung, "display_name")?];
                        names.extend(rung["aliases"].as_array().into_iter().flatten().filter_map(|a| a.as_str().map(str::to_string)));
                        Some(Rung {
                            id: text(rung, "id")?,
                            layer: rung["layer"].as_u64()?,
                            parent: text(rung, "parent"),
                            phrases: names.iter().map(|name| words(name)).collect(),
                        })
                    })
                    .collect()
            })
            .unwrap_or_default();
        let questions = json["questions"]
            .as_object()
            .map(|map| map.iter().filter_map(|(node, rung)| Some((node.clone(), rung.as_str()?.to_string()))).collect())
            .unwrap_or_default();
        Ladder { rungs, questions }
    })
}

/// The rung a question node asks about.
pub fn question_rung(node: &str) -> Option<&'static str> {
    ladder().questions.get(node).map(String::as_str)
}

fn is_under(rung: &Rung, under: &str) -> bool {
    let mut parent = rung.parent.as_deref();
    while let Some(id) = parent {
        if id == under {
            return true;
        }
        parent = ladder().rungs.iter().find(|r| r.id == id).and_then(|r| r.parent.as_deref());
    }
    false
}

/// The rung under `under`, at most `max_layer` deep, that `text` names. The longest phrase wins;
/// a tie goes to the shallower rung.
pub fn rung_under(text: &str, under: &str, max_layer: u64) -> Option<&'static str> {
    let said = words(text);
    let mut best: Option<(usize, u64, &'static str)> = None;
    for rung in ladder().rungs.iter().filter(|r| r.layer <= max_layer && r.id != "apps_and_websites" && is_under(r, under)) {
        for phrase in rung.phrases.iter().filter(|p| contains_run(&said, p)) {
            let better = best.is_none_or(|(len, layer, _)| phrase.len() > len || (phrase.len() == len && rung.layer < layer));
            if better {
                best = Some((phrase.len(), rung.layer, rung.id.as_str()));
            }
        }
    }
    best.map(|(_, _, id)| id)
}

/// The words of `text` without the longest phrase that names `rung`: what an answer says besides
/// its choice ("use my sketch pad application" leaves "use my sketch pad"). Empty when no phrase
/// of the rung is said.
pub fn rest_after(text: &str, rung: &str) -> String {
    let said = words(text);
    let phrase = ladder().rungs.iter().filter(|r| r.id == rung).flat_map(|r| r.phrases.iter()).filter(|p| contains_run(&said, p)).max_by_key(|p| p.len());
    let at = phrase.and_then(|p| said.windows(p.len()).position(|heard| heard == p.as_slice()).map(|at| (at, p.len())));
    at.map_or_else(String::new, |(at, len)| [&said[..at], &said[at + len..]].concat().join(" "))
}

/// What `text` answers for the open question: a rung id from the ladder, else the id of a plain
/// option of the node that the words name.
pub fn choose(node: &Node, node_id: &str, text: &str, max_layer: u64) -> Option<String> {
    if let Some(rung) = question_rung(node_id).and_then(|under| rung_under(text, under, max_layer)) {
        return Some(rung.to_string());
    }
    let option = pick_option(node, text)?;
    option.source.is_none().then(|| option.id.clone())
}
