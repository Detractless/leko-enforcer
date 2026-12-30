use std::io::Write;

use leko_core::models::{Pass, PassCap, PassLength, PassRequirement, Penalty, Schedule, Seal, Target};
use leko_core::TechnologyManagementRule;

use crate::arguments::{CliArgs, EXIT_USAGE};
use crate::clock::CliClock;
use leko_core::store::rules_migration::allocate_rule_id;

use crate::commands::{emit_json, emit_text, load, refused, save, store_path, CommandResult};
use crate::services::{output_human, output_json};

const POMODORO_USAGE: &str = "Usage: leko create-rule --name NAME --target JSON --schedule '{\"time_based\":{\"kind\":\"pomodoro_schedule\",\"work_minutes\":25,\"break_minutes\":5,\"cycles\":4}}' with work 5 to 180 minutes, break 1 to 60, cycles 1 to 12 and started_at empty or RFC 3339";

fn slug(name: &str) -> String {
    name.to_lowercase()
        .chars()
        .map(|value| if value.is_alphanumeric() { value } else { '-' })
        .collect::<String>()
        .trim_matches('-')
        .to_string()
}

pub fn parse_engagement_pass(args: &CliArgs) -> Result<Pass, (String, i32)> {
    let raw_targets = args
        .flags
        .get("engagement-targets")
        .ok_or_else(|| refused("The flag --engagement-targets needs a value.", 2))?;
    let targets: Vec<String> = if raw_targets.trim_start().starts_with('[') {
        serde_json::from_str(raw_targets)
            .map_err(|_| refused("The flag --engagement-targets must be valid JSON or comma-separated.", 2))?
    } else {
        raw_targets
            .split(',')
            .map(|part| part.trim().to_string())
            .filter(|part| !part.is_empty())
            .collect()
    };
    if targets.is_empty() {
        return Err(refused("An Engagement Pass needs at least one target.", 2));
    }
    let required_seconds = args
        .flags
        .get("engagement-pass-seconds")
        .ok_or_else(|| refused("The flag --engagement-pass-seconds needs a positive number.", 2))?
        .parse::<u64>()
        .ok()
        .filter(|value| *value > 0)
        .ok_or_else(|| refused("The flag --engagement-pass-seconds needs a positive whole number.", 2))?;
    let length = if args.flags.contains_key("rest-of-day-pass") {
        PassLength::RestOfDayPass
    } else {
        let minutes = match args.flags.get("timed-pass-minutes") {
            None => 10,
            Some(raw) => raw
                .parse::<u32>()
                .ok()
                .filter(|v| *v > 0)
                .ok_or_else(|| refused("The flag --timed-pass-minutes needs a positive whole number.", 2))?,
        };
        PassLength::TimedPass { minutes }
    };
    let cap = match args.flags.get("limited-passes") {
        None => PassCap::UnlimitedPasses,
        Some(raw) => {
            let max_per_window = raw
                .parse::<u32>()
                .ok()
                .filter(|v| *v > 0)
                .ok_or_else(|| refused("The flag --limited-passes needs a positive whole number.", 2))?;
            PassCap::LimitedPasses { max_per_window }
        }
    };
    Ok(Pass::EarnPass {
        requirement: PassRequirement::EngagementPass { targets, required_seconds },
        length,
        cap,
    })
}

pub fn run(args: &CliArgs, out: &mut dyn Write) -> CommandResult {
    let name = args
        .flags
        .get("name")
        .ok_or_else(|| refused("The flag --name needs a value.", 2))?;
    let target_text = args
        .flags
        .get("target")
        .ok_or_else(|| refused("The flag --target needs a value.", 2))?;
    let target: Target = serde_json::from_str(target_text)
        .map_err(|error| refused(format!("Invalid target: {}", error), 1))?;
    let schedule: Schedule = match args.flags.get("schedule") {
        Some(value) if value.contains("pomodoro_schedule") => serde_json::from_str(value)
            .map_err(|error| refused(format!("Invalid Pomodoro schedule: {}. {}", error, POMODORO_USAGE), EXIT_USAGE))?,
        Some(value) => serde_json::from_str(value)
            .map_err(|error| refused(format!("Invalid schedule: {}", error), 1))?,
        None => Schedule::default(),
    };
    schedule
        .time_based
        .check()
        .map_err(|problem| refused(format!("Invalid Pomodoro schedule: {}. {}", problem, POMODORO_USAGE), EXIT_USAGE))?;
    let penalty: Option<Penalty> = match args.flags.get("penalty") {
        Some(value) => serde_json::from_str(value)
            .map(Some)
            .map_err(|error| refused(format!("Invalid penalty: {}", error), 1))?,
        None => None,
    };
    let pass: Pass = match args.flags.get("pass") {
        Some(value) => serde_json::from_str(value)
            .map_err(|error| refused(format!("Invalid pass: {}", error), 1))?,
        None if args.flags.contains_key("engagement-pass") => parse_engagement_pass(args)?,
        None => Pass::default(),
    };
    let seal: Seal = match args.flags.get("seal") {
        Some(value) => serde_json::from_str(value)
            .map(|seal| leko_core::domain::seal_eval::with_hashed_password(&seal))
            .map_err(|error| refused(format!("Invalid seal: {}", error), 1))?,
        None => Seal::default(),
    };

    let clock = CliClock::from_args(args).map_err(|error| refused(error, 1))?;
    let wanted_id = args.flags.get("id").cloned();
    // A placeholder that only lets validation run; the real id comes from the counter below.
    let mut id = wanted_id.clone().unwrap_or_else(|| slug(name));
    let timestamp = clock.timestamp();
    let mut rule = TechnologyManagementRule {
        id: id.clone(),
        name: name.clone(),
        enabled: true,
        target,
        schedule,
        penalty,
        pass,
        seal,
        created_at: timestamp.clone(),
        updated_at: timestamp,
    };
    rule.validate().map_err(|error| refused(error.to_string(), 1))?;

    let rules_file = store_path(args);
    let before = load(args)?;
    let mut store = before.clone();
    if wanted_id.is_none() {
        let taken: Vec<String> = store.rules.iter().map(|existing| existing.id.clone()).collect();
        id = allocate_rule_id(&rules_file, &taken).map_err(|error| refused(error.to_string(), 1))?;
        rule.id = id.clone();
    }
    if store.rules.iter().any(|existing| existing.id == id) {
        return Err(refused(format!("A rule with the id {} already exists.", id), 1));
    }
    store.rules.push(rule);
    save(args, &before, &store)?;

    if args.flags.contains_key("json") {
        emit_json(output_json::message(&format!("Created rule {}.", id)), out)
    } else {
        emit_text(
            &format!("Created rule {} with target {}.", id, output_human::target_name(&store.rules.last().unwrap().target)),
            out,
        )
    }
}
