//! The shape of the dialogue file and the reader that turns TOML into it. Plain tables are
//! flattened into dotted text keys ("seal.sealed_until"); `[node.NAME]` tables become question
//! nodes with their options; `[option_sets.NAME]` tables are shared option lists nodes reuse.

use std::collections::BTreeMap;

use toml::{Table, Value};

const MODES: [&str; 3] = ["select", "type", "upload"];
const NODE_KEYS: [&str; 9] = ["say", "option_set", "yes_next", "no_next", "option", "kind", "to_until", "to_countdown", "replay"];
const OPTION_KEYS: [&str; 8] = ["id", "label", "mode", "next", "hears", "source", "value", "primary"];

/// One tappable or sayable answer of a question node.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OptionDef {
    pub id: String,
    pub label: String,
    pub mode: String,
    pub next: Option<String>,
    pub hears: Vec<String>,
    pub source: Option<String>,
    pub value: Option<String>,
    /// The pill draws this chip as the main action.
    pub primary: bool,
}

/// A question node: what Maeve says and the answers it offers. A routing node has no words and
/// names the two nodes it can go to.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Node {
    pub say: String,
    pub options: Vec<OptionDef>,
    pub route: Option<(String, String)>,
    /// A late pick for this node reopens it instead of getting the timed out reply.
    pub replay: bool,
}

/// The words in use: every sentence by dotted key and every node by id.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Spec {
    /// One sentence per key; for a key with a list this is the list's first line.
    pub texts: BTreeMap<String, String>,
    /// The lines of each variety key that has more than one, in file order.
    pub lists: BTreeMap<String, Vec<String>>,
    pub nodes: BTreeMap<String, Node>,
}

/// A file as read, before any part is trusted. A node that did not read keeps its problem.
#[derive(Debug, Default)]
pub struct Parsed {
    pub texts: BTreeMap<String, String>,
    /// Keys written as a list: all their lines (the first is also in `texts`).
    pub lists: BTreeMap<String, Vec<String>>,
    pub nodes: BTreeMap<String, Result<Node, String>>,
    /// Problems with parts that are not texts or nodes: (where to look, what is wrong).
    pub problems: Vec<(String, String)>,
}

/// Reads the file. A syntax error returns the byte offset and the problem.
pub fn parse(src: &str) -> Result<Parsed, (usize, String)> {
    let table: Table = toml::from_str(src).map_err(|e| (e.span().map_or(0, |s| s.start), e.message().to_string()))?;
    let mut out = Parsed::default();
    let sets = read_sets(table.get("option_sets"), &mut out);
    for (key, value) in &table {
        match (key.as_str(), value) {
            ("option_sets", _) => {}
            ("node", Value::Table(nodes)) => {
                for (id, node) in nodes {
                    let read = node.as_table().ok_or_else(|| "a node must be a table".to_string()).and_then(|t| read_node(t, &sets));
                    out.nodes.insert(id.clone(), read);
                }
            }
            _ => flatten(key, value, &mut out),
        }
    }
    Ok(out)
}

fn flatten(path: &str, value: &Value, out: &mut Parsed) {
    match value {
        Value::String(text) => {
            out.texts.insert(path.to_string(), text.clone());
        }
        Value::Table(table) => {
            for (key, inner) in table {
                flatten(&format!("{path}.{key}"), inner, out);
            }
        }
        Value::Array(items) => match super::spec_lists::read_list(items) {
            Ok(lines) => {
                out.texts.insert(path.to_string(), lines[0].clone());
                out.lists.insert(path.to_string(), lines);
            }
            Err(why) => out.problems.push((path.to_string(), why)),
        },
        _ => out.problems.push((path.to_string(), "this must be text between quotes".to_string())),
    }
}

fn read_sets(value: Option<&Value>, out: &mut Parsed) -> BTreeMap<String, Vec<OptionDef>> {
    let mut sets = BTreeMap::new();
    let Some(Value::Table(all)) = value else { return sets };
    for (name, set) in all {
        let list = set.get("option").and_then(Value::as_array).map(|items| items.iter().map(read_option).collect::<Result<Vec<_>, _>>());
        match list {
            Some(Ok(options)) => {
                sets.insert(name.clone(), options);
            }
            Some(Err(why)) => out.problems.push((name.clone(), why)),
            None => out.problems.push((name.clone(), "an option set needs [[option]] entries".to_string())),
        }
    }
    sets
}

fn text_of(table: &Table, key: &str) -> Result<String, String> {
    table.get(key).and_then(Value::as_str).map(str::to_string).ok_or_else(|| format!("`{key}` must be text between quotes"))
}

fn read_option(value: &Value) -> Result<OptionDef, String> {
    let table = value.as_table().ok_or_else(|| "an option must be a table".to_string())?;
    if let Some(bad) = table.keys().find(|k| !OPTION_KEYS.contains(&k.as_str())) {
        return Err(format!("unknown option key `{bad}`"));
    }
    let mode = text_of(table, "mode")?;
    if !MODES.contains(&mode.as_str()) {
        return Err(format!("mode `{mode}` is not select, type or upload"));
    }
    let hears = match table.get("hears") {
        None => Vec::new(),
        Some(Value::Array(items)) => items
            .iter()
            .map(|item| item.as_str().map(str::to_string).ok_or_else(|| "`hears` must hold text".to_string()))
            .collect::<Result<_, _>>()?,
        Some(_) => return Err("`hears` must be a list".to_string()),
    };
    let optional = |key: &str| table.get(key).and_then(Value::as_str).map(str::to_string);
    let primary = table.get("primary").and_then(Value::as_bool).unwrap_or(false);
    Ok(OptionDef { id: text_of(table, "id")?, label: text_of(table, "label")?, mode, next: optional("next"), hears, source: optional("source"), value: optional("value"), primary })
}

fn read_node(table: &Table, sets: &BTreeMap<String, Vec<OptionDef>>) -> Result<Node, String> {
    if let Some(bad) = table.keys().find(|k| !NODE_KEYS.contains(&k.as_str())) {
        return Err(format!("unknown key `{bad}`"));
    }
    if table.get("kind").and_then(Value::as_str) == Some("route") {
        return Ok(Node { route: Some((text_of(table, "to_until")?, text_of(table, "to_countdown")?)), ..Node::default() });
    }
    let mut options = Vec::new();
    if let Some(set) = table.get("option_set") {
        let name = set.as_str().ok_or_else(|| "`option_set` must be text".to_string())?;
        for option in sets.get(name).ok_or_else(|| format!("option set `{name}` does not exist"))? {
            let key = if option.id == "yes" { "yes_next" } else { "no_next" };
            options.push(OptionDef { next: Some(text_of(table, key)?), ..option.clone() });
        }
    }
    match table.get("option") {
        None => {}
        Some(Value::Array(items)) => {
            for item in items {
                options.push(read_option(item)?);
            }
        }
        Some(_) => return Err("`option` must be a list of tables".to_string()),
    }
    let replay = table.get("replay").and_then(Value::as_bool).unwrap_or(false);
    Ok(Node { say: text_of(table, "say")?, options, route: None, replay })
}
