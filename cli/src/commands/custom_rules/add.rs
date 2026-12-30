//! `leko add-custom-rule`: saves one enabled custom website rule to the daemon's rules file.

use std::io::Write;

use leko_core::models::{Pass, Penalty, Schedule, Seal, Target};
use leko_core::store::rules_migration::allocate_rule_id;
use leko_core::TechnologyManagementRule;

use crate::arguments::{CliArgs, EXIT_REFUSED};
use crate::clock::CliClock;
use crate::commands::custom_rules::{check_flags, is_custom, load, reply, rules_path, save, usage_error};
use crate::commands::{refused, CommandResult};

const OWN_FLAGS: &[&str] = &["text", "yes-description", "no-description", "name", "id"];
const NAME_CHARS: usize = 60;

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
    let before = load(&path)?;
    let mut store = before.clone();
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
            let taken: Vec<String> = ids.iter().map(|id| id.to_string()).collect();
            allocate_rule_id(&path, &taken).map_err(|error| refused(error.to_string(), EXIT_REFUSED))?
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
    save(&path, &before, &store)?;
    reply(args, &format!("Added custom rule {}.", id), out)
}
