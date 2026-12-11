//! `leko add-custom-rule`: saves one enabled custom website rule to the daemon's rules file.

use std::io::Write;

use leko_core::models::{Pass, Penalty, Schedule, Seal, Target};
use leko_core::TechnologyManagementRule;

use crate::arguments::{CliArgs, EXIT_REFUSED};
use crate::clock::CliClock;
use crate::commands::custom_rules::{check_flags, is_custom, load, reply, rules_path, save, usage_error};
use crate::commands::{refused, CommandResult};

const OWN_FLAGS: &[&str] = &["text", "yes-description", "no-description", "name", "id"];
const ID_WORDS: usize = 6;
const ID_CHARS: usize = 48;
const NAME_CHARS: usize = 60;

/// Lowercase ASCII letters and digits joined by single dashes.
fn slug(words: &str) -> String {
    let mut out = String::new();
    for value in words.chars() {
        if value.is_ascii_alphanumeric() {
            out.push(value.to_ascii_lowercase());
        } else if !out.is_empty() && !out.ends_with('-') {
            out.push('-');
        }
    }
    let mut cut: String = out.chars().take(ID_CHARS).collect();
    while cut.ends_with('-') {
        cut.pop();
    }
    if cut.is_empty() { "custom-rule".to_string() } else { cut }
}

/// A free id: the slug, then slug-2, slug-3 and so on.
fn free_id(store_ids: &[&str], base: &str) -> String {
    if !store_ids.contains(&base) {
        return base.to_string();
    }
    (2..)
        .map(|number| format!("{}-{}", base, number))
        .find(|candidate| !store_ids.contains(&candidate.as_str()))
        .unwrap_or_else(|| base.to_string())
}

/// The first non-blank line of the text, cut to a short display name.
fn default_name(text: &str) -> String {
    let line = text.lines().map(str::trim).find(|line| !line.is_empty()).unwrap_or("Rule from your words");
    let cut: String = line.chars().take(NAME_CHARS).collect();
    cut.trim_end().to_string()
}

/// An optional text flag: absent is none, present but blank is a usage error.
fn optional_text(args: &CliArgs, flag: &str) -> Result<Option<String>, (String, i32)> {
    match args.flags.get(flag) {
        None => Ok(None),
        Some(value) if value.trim().is_empty() => {
            Err(usage_error(args, &format!("The flag --{} needs text.", flag)))
        }
        Some(value) => Ok(Some(value.clone())),
    }
}

pub fn run(args: &CliArgs, out: &mut dyn Write) -> CommandResult {
    check_flags(args, OWN_FLAGS, false)?;
    let text = match args.flags.get("text") {
        Some(text) if !text.trim().is_empty() => text.clone(),
        Some(_) => return Err(usage_error(args, "The rule text is blank.")),
        None => return Err(usage_error(args, "The flag --text is required.")),
    };
    let yes_description = optional_text(args, "yes-description")?;
    let no_description = optional_text(args, "no-description")?;
    let name = optional_text(args, "name")?;
    let wanted_id = optional_text(args, "id")?;
    let clock = CliClock::from_args(args).map_err(|error| refused(error, EXIT_REFUSED))?;

    let path = rules_path(args);
    let mut store = load(&path)?;
    let same_text = store.rules.iter().find(|rule| {
        is_custom(rule)
            && matches!(&rule.target, Target::CustomWebsiteRule { text: saved, .. } if saved.trim() == text.trim())
    });
    if let Some(existing) = same_text {
        return Err(refused(format!("That rule already exists as {}.", existing.id), EXIT_REFUSED));
    }
    let ids: Vec<&str> = store.rules.iter().map(|rule| rule.id.as_str()).collect();
    let id = match wanted_id {
        Some(id) if ids.contains(&id.as_str()) => {
            return Err(refused(format!("A rule with the id {} already exists.", id), EXIT_REFUSED));
        }
        Some(id) => id,
        None => {
            let source = match &name {
                Some(name) => name.clone(),
                None => text.split_whitespace().take(ID_WORDS).collect::<Vec<_>>().join(" "),
            };
            free_id(&ids, &slug(&source))
        }
    };

    let timestamp = clock.timestamp();
    let rule = TechnologyManagementRule {
        id: id.clone(),
        name: name.unwrap_or_else(|| default_name(&text)),
        enabled: true,
        target: Target::CustomWebsiteRule { text, yes_description, no_description },
        schedule: Schedule::default(),
        penalty: Some(Penalty::ForceClosePenalty),
        pass: Pass::default(),
        seal: Seal::NoSeal,
        created_at: timestamp.clone(),
        updated_at: timestamp,
    };
    rule.validate().map_err(|error| refused(error.to_string(), EXIT_REFUSED))?;
    store.rules.push(rule);
    save(&path, &store)?;
    reply(args, &format!("Added custom rule {}.", id), out)
}
