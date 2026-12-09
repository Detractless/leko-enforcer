//! `leko list-custom-rules`: prints only custom website rules, in file order.

use std::io::Write;

use leko_core::models::Target;
use serde_json::{json, Map, Value};

use crate::arguments::CliArgs;
use crate::commands::custom_rules::{check_flags, load, rules_path};
use crate::commands::{emit_json, emit_text, refused, CommandResult};

const NONE_LINE: &str = "No custom website rules.";

/// Keeps one rule on one line: newlines and tabs are shown as escapes.
fn one_line(text: &str) -> String {
    text.replace('\\', "\\\\").replace('\n', "\\n").replace('\r', "\\r").replace('\t', "\\t")
}

pub fn run(args: &CliArgs, out: &mut dyn Write, err: &mut dyn Write) -> CommandResult {
    check_flags(args, &[], false)?;
    let path = rules_path(args);
    let empty_file = std::fs::metadata(&path).map(|meta| meta.is_file() && meta.len() == 0).unwrap_or(false);
    let rules = if empty_file {
        writeln!(err, "The rules file {} is empty.", path.display()).map_err(|error| refused(error.to_string(), 1))?;
        Vec::new()
    } else {
        load(&path)?.rules
    };

    let mut rows = Vec::new();
    for rule in &rules {
        if let Target::CustomWebsiteRule { text, yes_description, no_description } = &rule.target {
            rows.push((rule.id.as_str(), rule.enabled, text, yes_description, no_description));
        }
    }

    if args.flags.contains_key("json") {
        let items: Vec<Value> = rows
            .iter()
            .map(|(id, enabled, text, yes, no)| {
                let mut item = Map::new();
                item.insert("id".into(), json!(id));
                item.insert("enabled".into(), json!(enabled));
                item.insert("text".into(), json!(text));
                if let Some(yes) = yes {
                    item.insert("yes_description".into(), json!(yes));
                }
                if let Some(no) = no {
                    item.insert("no_description".into(), json!(no));
                }
                Value::Object(item)
            })
            .collect();
        return emit_json(Value::Array(items), out);
    }

    if rows.is_empty() {
        return emit_text(NONE_LINE, out);
    }
    for (id, enabled, text, yes, no) in rows {
        let state = if enabled { "On" } else { "Off" };
        emit_text(&format!("- {} [{}] {}", id, state, one_line(text)), out)?;
        if let Some(yes) = yes {
            emit_text(&format!("    Yes: {}", one_line(yes)), out)?;
        }
        if let Some(no) = no {
            emit_text(&format!("    No: {}", one_line(no)), out)?;
        }
    }
    Ok(())
}
